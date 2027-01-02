//! The app: where one is in it, what is to be seen there, and what a tap changes.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use aperio_host::{HostEvent, HostObserver};
use cal_core::event_zone_form::{EdgePick, ZoneFormKind};
use cal_core::failure_words::{read_failed, write_failed_said, Failure};
use cal_core::message::Message;
use cal_core::question::{Answers, Said};
use cal_core::settings::{LanguageChoice, Settings};
use cal_core::task_grouping::TaskGroupBy;
use cal_core::zone_picker::ZonesAsked;
use cal_core::{CalendarZones, Zone};
use chrono::{NaiveDate, Utc};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::accounts::Accounts;
use crate::calendar::Calendar;
use crate::check_in::{CheckIn, OfCheckIn, Points};
use crate::device::Device;
use crate::editor::{Editor, Turned};
use crate::engine::{taken, Answer, Engine};
use crate::errand::{is_sure, may_keep_secrets, Come, Errand, Question, Step};
use crate::event_editor::{self, Birthday, EventEditor};
use crate::join::Join;
use crate::kept;
use crate::layout::{self, Layout};
use crate::page::{Led, Page};
use crate::pick::{self, CITY};
use crate::screen::{Act, Back, Block, Icon, Screen, Sent, Tab, Typed, View};
use crate::secrets::{self, FileSecrets};
use crate::settings::{self, Setting};
use crate::shelf::Shelf;
use crate::syncing::{self, Syncing};
use crate::task_editor::TaskEditor;
use crate::tasks::{self, Tasks};
use crate::words::{self, own, Words};
use crate::zone;

/// How long it waits for more of the same before it draws what is new: much comes at once, and
/// drawing is slow there.
const SETTLES_WITHIN: Duration = Duration::from_secs(1);
/// How long it says that something was done, as the desktop does.
const SAYS_FOR: Duration = Duration::from_millis(if cfg!(test) { 50 } else { 10_000 });

/// What the app is told from beside: whoever runs it hands it back with [`App::hear`].
pub enum News {
    /// Something is another now.
    Told(HostEvent),
    /// What was sent off is answered.
    Came(Answer<Value>),
    /// The same of what runs beside, by its number.
    CameBeside(u64, Answer<Value>),
    /// What became of the tap on the box of this task.
    Pressed(String, Answer<Value>),
    /// What changed lately is to be read now.
    Settled,
    /// The notice of this number was there for long enough.
    Faded(u64),
}

/// Takes the news, from any thread.
type Ear = Arc<dyn Fn(News) + Send + Sync>;

struct Listener(Ear);

impl HostObserver for Listener {
    fn told(&self, event: HostEvent) {
        (self.0)(News::Told(event));
    }
}

pub struct App {
    device: Device,
    dir: PathBuf,
    ear: Ear,
    pub(crate) words: Words,
    /// What the tablet is set to ("de_DE").
    locale: String,
    /// Opened once the time zone is known: the core asks for it as it starts.
    engine: Option<Engine>,
    pub(crate) place: Place,
    /// What the calendar showed last; today where no day is named.
    looked_at: (View, Option<NaiveDate>),
    /// The way back from the menu leads to the task list.
    was_in_tasks: bool,
    group_by: TaskGroupBy,
    layout: Layout,
    /// The groups of the task list whose tasks are hidden.
    folded: HashSet<String>,
    /// The tasks whose box was tapped, until it is known what came of it.
    pressed: HashSet<String>,
    /// Something changed, and [`News::Settled`] is on its way.
    is_settling: bool,
    /// The accounts are being asked for what is new.
    is_fetching: bool,
    /// What is under way.
    errand: Option<Errand>,
    /// What is read beside everything else, and its number: only the last one counts.
    beside: Option<Errand>,
    besides: u64,
    /// It asks before it does what was tapped, and does that with the answer.
    asking: Option<(Question, Act)>,
    /// What was answered to it so far.
    answers: Answers,
    /// What came of the last tap, until the next one at most.
    notice: Option<String>,
    /// How many there were so far.
    notices: u64,
}

/// Where one is.
pub(crate) enum Place {
    /// Choosing the time zone, by what was typed.
    Zone {
        query: String,
    },
    Calendar(Box<Calendar>),
    Tasks(Box<Tasks>),
    /// A task is written.
    Task(Box<TaskEditor>),
    /// An appointment is written.
    Event(Box<EventEditor>),
    Birthday(Box<Birthday>),
    /// The menu, and all there is before the calendar holds anything.
    Home,
    /// How the calendar is laid out, and which calendars and lists are shown.
    Look,
    /// What is set for all devices alike, and what of it was opened, the innermost last.
    Settings(Vec<Setting>),
    /// What a day was like.
    CheckIn(CheckIn),
    /// The points for that.
    Points(Box<Points>),
    Accounts {
        page: Box<Accounts>,
        /// The way back leads to where the tablet syncs: one for that was missing.
        is_for_sync: bool,
    },
    Syncing(Box<Syncing>),
    Join(Box<Join>),
    /// It cannot start, for this reason.
    Failed(String),
}

impl Place {
    fn editor(&mut self) -> Option<&mut dyn Editor> {
        match self {
            Self::Task(editor) => Some(editor.as_mut()),
            Self::Event(editor) => Some(editor.as_mut()),
            _ => None,
        }
    }

    fn page(&mut self) -> Option<&mut dyn Page> {
        match self {
            Self::CheckIn(page) => Some(page),
            Self::Points(page) => Some(page.as_mut()),
            Self::Accounts { page, .. } => Some(page.as_mut()),
            Self::Syncing(page) => Some(page.as_mut()),
            Self::Join(page) => Some(page.as_mut()),
            _ => None,
        }
    }
}

/// What became of something done with a task (`host_core::task_actions::TaskDone`).
#[derive(Deserialize)]
struct TaskDone {
    said: Message,
    stands: String,
}

impl App {
    /// What it keeps is in `dir`. Nothing is opened before the interface is there.
    pub fn new(dir: PathBuf, ear: impl Fn(News) + Send + Sync + 'static) -> Self {
        Self::on(Device::here(), dir, ear)
    }

    /// As it is on this `device`.
    pub fn on(device: Device, dir: PathBuf, ear: impl Fn(News) + Send + Sync + 'static) -> Self {
        Self {
            device,
            group_by: kept::read(&dir, tasks::FILE),
            layout: kept::read(&dir, layout::FILE),
            dir,
            ear: Arc::new(ear),
            words: Words::of(""),
            locale: String::new(),
            engine: None,
            place: Place::Home,
            looked_at: Default::default(),
            was_in_tasks: false,
            folded: tasks::folded_at_first(),
            pressed: HashSet::new(),
            is_settling: false,
            is_fetching: false,
            errand: None,
            beside: None,
            besides: 0,
            asking: None,
            answers: Answers::new(),
            notice: None,
            notices: 0,
        }
    }

    /// Do what the interface asks for.
    pub fn take(&mut self, sent: Sent) {
        match sent {
            Sent::Hello { language } => {
                self.locale = language;
                self.speak();
                if self.engine.is_none() {
                    self.start();
                } else if let Place::Calendar(_) = self.place {
                    // It was closed, and is opened to see what is on today.
                    self.look_at(self.looked_at.0, None);
                } else {
                    self.look_again();
                }
            }
            // One thing after the other.
            Sent::Tapped { .. } if self.is_running() => {}
            // The display is slow, so this tap was meant for the screen before the question.
            Sent::Tapped { act, .. } if self.asked().is_some_and(|it| !it.is_answered_by(&act)) => {
            }
            Sent::Tapped { act, typed } => {
                self.notice = None;
                if !matches!(act, Act::Answer { .. }) {
                    self.answers.clear();
                }
                let done = self.tapped(act, &typed);
                self.say_unread(done);
            }
        }
    }

    pub fn hear(&mut self, news: News) {
        match news {
            News::Told(event) => self.told(event),
            News::Faded(number) if number == self.notices => self.notice = None,
            News::Faded(_) => {}
            News::Settled => {
                self.is_settling = false;
                self.speak();
                self.look_again();
            }
            News::Pressed(task, answer) => {
                self.pressed.remove(&task);
                match answer.and_then(taken) {
                    Ok(TaskDone { said, stands }) => self.tell(&said, &stands),
                    Err(failure) => self.failed_to_write(&failure),
                }
                self.look_again();
            }
            News::Came(answer) => {
                if let Some(errand) = self.errand.take() {
                    self.go_on(errand.came(answer));
                }
            }
            News::CameBeside(number, answer) if number == self.besides => {
                if let Some(errand) = self.beside.take() {
                    self.go_on(errand.came(answer));
                }
            }
            News::CameBeside(..) => {}
        }
    }

    fn told(&mut self, event: HostEvent) {
        match event {
            HostEvent::SyncStatus(news) if !news.said.0.is_empty() => match news.urgent {
                true => self.warn(&news.said),
                false => self.say(&news.said),
            },
            HostEvent::RefreshFailures(said) if !said.0.is_empty() => self.warn(&said),
            HostEvent::CacheRefresh(status) => self.is_fetching = status.refreshing,
            HostEvent::CacheUpdated(_)
            | HostEvent::Settings(_)
            | HostEvent::Upcoming
            | HostEvent::DayMarkers => {
                if let (false, Some(engine)) = (self.is_settling, &self.engine) {
                    self.is_settling = true;
                    let ear = self.ear.clone();
                    engine.later(SETTLES_WITHIN, move || ear(News::Settled));
                }
            }
            _ => {}
        }
    }

    /// Whether something is under way that will be heard of.
    pub fn is_busy(&self) -> bool {
        self.is_running() || self.beside.is_some() || !self.pressed.is_empty()
    }

    /// Whether everything else waits for what is under way.
    fn is_running(&self) -> bool {
        let errand = self.errand.as_ref();
        errand.is_some_and(|errand| errand.question.is_none())
    }

    /// The question that is open.
    fn asked(&self) -> Option<&Question> {
        let errand = self.errand.as_ref().and_then(|it| it.question.as_ref());
        errand.or(self.asking.as_ref().map(|(question, _)| question))
    }

    /// Send what is new here before the app ends.
    pub fn leave(&self) {
        if let Some(engine) = &self.engine {
            engine.leave();
        }
    }

    fn tapped(&mut self, act: Act, typed: &Typed) -> Answer<()> {
        if let Some(page) = self.place.page() {
            page.take(typed);
        } else if let Some(editor) = self.place.editor() {
            editor.take(typed, &self.words);
        }
        // The display is slow: who taps twice meant the screen before, and would open it twice.
        let is_once = matches!(
            act,
            Act::Choose { .. }
                | Act::OpenSetting { .. }
                | Act::TakeZone { .. }
                | Act::Accounts { .. }
                | Act::Syncing { .. }
        );
        if is_once && !self.screen().offers(&act) {
            return Ok(());
        }
        if self.is_for_the_form(&act)? || self.is_for_the_page(&act)? {
            return Ok(());
        }
        // A screen that is opened from another one is named after it. What becomes something else
        // while it is new keeps its title.
        let is_opened = matches!(
            act,
            Act::NewTask { .. }
                | Act::OpenTask { .. }
                | Act::NewEvent { .. }
                | Act::OpenEvent { .. }
        );
        let (from, title) = match self.place.editor() {
            Some(editor) => (editor.from().to_owned(), editor.title().to_owned()),
            None if is_opened => (self.screen().name, String::new()),
            None => Default::default(),
        };
        match (act, &self.engine, &mut self.place) {
            (Act::Answer { choice, .. }, ..) => {
                if let Some(errand) = self.errand.take() {
                    self.go_on(errand.answered(choice));
                } else if let Some((question, act)) = self.asking.take() {
                    let Some(choice) = choice else {
                        self.answers.clear();
                        self.say(&question.left.unwrap_or_default());
                        return Ok(());
                    };
                    self.answers.insert(question.id, choice);
                    self.tapped(act, &Typed::new())?;
                }
            }
            (Act::ChangeZone, ..) => {
                self.place = Place::Zone {
                    query: String::new(),
                };
            }
            (Act::FindZone, ..) => {
                let query = typed.get(CITY).cloned().unwrap_or_default();
                self.place = Place::Zone { query };
            }
            (Act::TakeZone { zone }, None, _) => match zone::keep(&self.dir, &zone) {
                Ok(()) => self.start(),
                Err(err) => self.place = Place::Failed(format!("{err:#}")),
            },
            (Act::TakeZone { zone }, Some(_), _) => {
                let kept = zone::keep(&self.dir, &zone);
                if kept.is_ok() {
                    // The way back leads where it did before.
                    let was_in = (self.looked_at, self.was_in_tasks);
                    self.start();
                    (self.looked_at, self.was_in_tasks) = was_in;
                }
                if self.engine.is_some() {
                    self.place = Place::Settings(Vec::new());
                }
                if let Err(err) = kept {
                    self.put(format!("{err:#}"));
                }
            }
            (Act::Show { view, day }, ..) => self.show(view, day)?,
            (Act::OpenTasks, ..) => self.show_tasks()?,
            (Act::GroupTasks { by }, ..) => {
                self.group_by = by;
                kept::keep(&self.dir, tasks::FILE, &by);
                self.show_tasks()?;
            }
            (Act::Fold { group }, ..) => {
                if !self.folded.remove(&group) {
                    self.folded.insert(group);
                }
                self.show_tasks()?;
            }
            (Act::Press { task: id }, Some(engine), place) => {
                let shown = match place {
                    Place::Calendar(calendar) => calendar.task(&id),
                    Place::Tasks(tasks) => tasks.task(&id),
                    _ => None,
                };
                let Some(task) = shown else { return Ok(()) };
                // A second tap is the first again: of one that repeats it would do the next turn.
                if self.pressed.insert(id.clone()) {
                    let ear = self.ear.clone();
                    let change = json!({ "task": task, "today": self.words.today() });
                    let change = json!({ "change": change });
                    engine.send("change_task_status", &change, move |answer| {
                        ear(News::Pressed(id, answer));
                    });
                }
            }
            (Act::NewTask { day }, Some(engine), _) => {
                let editor = TaskEditor::new(day, title, from, engine, &self.words)?;
                self.place = Place::Task(Box::new(editor));
            }
            (Act::NewEvent { day }, ..) => {
                let new = json!({ "opens": "new", "day": day, "title": title });
                self.open_event(new, from, Act::NewEvent { day })?;
            }
            (Act::OpenEvent { id, calendar, at }, ..) => {
                let row = json!({ "opens": "row", "id": id, "calendar_id": calendar, "at": at });
                self.open_event(row, from, Act::OpenEvent { id, calendar, at })?;
            }
            (Act::OpenTask { task: id }, Some(engine), place) => {
                let shown = match place {
                    Place::Calendar(calendar) => calendar.task(&id),
                    Place::Tasks(tasks) => tasks.task(&id),
                    _ => None,
                };
                let Some(task) = shown.cloned() else {
                    return Ok(());
                };
                let editor = TaskEditor::of(task, from, engine, &self.words)?;
                self.place = Place::Task(Box::new(editor));
            }
            (Act::Back, _, Place::Home | Place::Look | Place::Birthday(_) | Place::CheckIn(_)) => {
                self.go_back();
            }
            (Act::Back, _, Place::Points(page)) => {
                self.place = match page.day {
                    Some(day) => Place::CheckIn(CheckIn(day)),
                    None => Place::Settings(Vec::new()),
                };
            }
            (Act::CheckIn { of }, ..) => match of {
                OfCheckIn::Day { day } => self.place = Place::CheckIn(CheckIn(day)),
                OfCheckIn::Points { day } => {
                    self.place = Place::Points(Box::new(Points::new(day)));
                }
                // From a page that is not there any more.
                _ => {}
            },
            (Act::Back, _, Place::Settings(open)) if !open.is_empty() => {
                open.pop();
            }
            (Act::Back, _, Place::Accounts { is_for_sync, .. }) if *is_for_sync => {
                self.place = Place::Syncing(Box::new(Syncing::places()));
            }
            (Act::Back, _, Place::Zone { .. } | Place::Accounts { .. } | Place::Syncing(_))
            | (Act::OpenSettings, ..) => {
                self.place = Place::Settings(Vec::new());
            }
            // Tapped twice.
            (Act::OpenAccounts, _, Place::Accounts { .. }) => {}
            (Act::OpenAccounts, _, place) => {
                let is_for_sync = matches!(place, Place::Syncing(_));
                let page = Box::default();
                self.place = Place::Accounts { page, is_for_sync };
            }
            (Act::OpenSyncing, ..) => self.place = Place::Syncing(Box::default()),
            (Act::OpenSetting { setting }, _, Place::Settings(open)) => open.push(setting),
            (Act::Change { change }, Some(engine), Place::Settings(open)) => {
                match settings::set(change, engine) {
                    Ok(besides) => {
                        if open.last().is_some_and(Setting::is_one_value) {
                            open.pop();
                        }
                        self.speak();
                        self.say(&besides);
                    }
                    Err(failure) => self.failed_to_write(&failure),
                }
            }
            (Act::Back | Act::OpenMenu, ..) => self.place = Place::Home,
            (Act::OpenLook, ..) => self.place = Place::Look,
            (Act::LayOut { layout }, ..) => {
                self.layout = layout;
                kept::keep(&self.dir, layout::FILE, &layout);
            }
            (Act::ShowSource { kind, id, shown }, Some(engine), _) => {
                let shown = json!({ "kind": kind, "ids": [id], "shown": shown });
                engine.ask::<Value>("show", &shown)?;
            }
            (Act::OpenJoin, Some(engine), _) => {
                self.place = Place::Join(Box::new(Join::open(engine, &self.words)?));
            }
            (Act::SyncNow, ..) => self.run(syncing::round(&self.words)),
            // From a screen that is not there any more.
            _ => {}
        }
        Ok(())
    }

    /// Whether `act` is one for the form that is open, which has done it then.
    fn is_for_the_form(&mut self, act: &Act) -> Answer<bool> {
        let words = &self.words;
        let is_one_already = match &self.place {
            Place::Task(_) => matches!(act, Act::NewTask { .. }),
            _ => matches!(act, Act::NewEvent { .. }),
        };
        let (Some(engine), Some(editor)) = (&self.engine, self.place.editor()) else {
            return Ok(false);
        };
        match act {
            _ if is_one_already => {}
            Act::NewTask { .. } | Act::NewEvent { .. } => {
                if !editor.is_changed(true) || is_sure(&self.answers) {
                    return Ok(false);
                }
                self.asking = Some((Question::to_discard(), act.clone()));
            }
            Act::Choose { field } => match editor.missing(field, words) {
                Some(errand) => self.run(errand),
                None => editor.choose(field.clone()),
            },
            Act::Turn { to } => editor.choosing().turn(*to),
            Act::Set { field, value } | Act::Take { field, value } => {
                let said = Said {
                    answers: self.answers.clone(),
                    go: false,
                };
                match editor.set(field, value.clone(), &said, engine, words)? {
                    Turned::Done(said) => {
                        if matches!(act, Act::Take { .. }) {
                            editor.choosing().close();
                        }
                        self.say(&said);
                    }
                    Turned::Stays(why) => self.warn(&why),
                    Turned::Asks(question) => self.asking = Some((question, act.clone())),
                    Turned::Fetches(errand) => self.run(errand),
                }
            }
            // The city was taken with everything that was typed.
            Act::FindZone => {}
            Act::Save => match editor.save(words) {
                Ok(errand) => self.run(errand),
                Err(why) => self.warn(&why),
            },
            Act::Delete => {
                let errand = editor.delete(words);
                self.run(errand);
            }
            Act::Back => {
                if editor.choosing().close() {
                } else if editor.is_changed(false) && !is_sure(&self.answers) {
                    self.asking = Some((Question::to_discard(), Act::Back));
                } else {
                    self.go_back();
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The same for the page that is open.
    fn is_for_the_page(&mut self, act: &Act) -> Answer<bool> {
        let (Some(engine), Some(page)) = (&self.engine, self.place.page()) else {
            return Ok(false);
        };
        if *act == Act::Back && page.is_changed() && !is_sure(&self.answers) {
            self.asking = Some((Question::to_discard(), Act::Back));
            return Ok(true);
        }
        match page.tapped(act, engine, &self.words)? {
            Led::Past => return Ok(false),
            Led::Done => {}
            Led::Came(done) => self.tell(&done.said, &done.stands),
            Led::Runs(errand) => {
                let is_open = !self.device.encrypts && errand.brings_secrets();
                let may_keep = may_keep_secrets(&self.answers);
                // Said once it holds, also where nothing came of what it was said for.
                if is_open && may_keep {
                    kept::keep(&self.dir, secrets::MAY_KEEP, &true);
                }
                let is_known: bool = kept::read(&self.dir, secrets::MAY_KEEP);
                let is_first = || !is_known && FileSecrets::in_dir(&self.dir).is_empty();
                if is_open && !may_keep && is_first() {
                    self.asking = Some((Question::to_keep_secrets(), act.clone()));
                } else {
                    self.run(*errand);
                }
            }
        }
        Ok(true)
    }

    /// Go where `open` says (`aperio_host::calls::event_editor::EventToOpen`), or ask before, as
    /// `act` was tapped for it.
    fn open_event(&mut self, open: Value, from: String, act: Act) -> Answer<()> {
        let Some(engine) = &self.engine else {
            return Ok(());
        };
        let asked = json!({
            "open": open,
            "said": { "answers": self.answers, "go": false },
            "device": self.words.clock.name(),
            "language": self.words.language,
        });
        match engine.ask("open_event", &asked)? {
            Step::Ask(question) => self.asking = Some((question, act)),
            Step::Refused { why } => self.warn(&why),
            Step::Done(it) => {
                self.place = event_editor::opened(it, from, engine, &self.words)?;
            }
            // Nothing is written by it.
            Step::Ready => {}
        }
        Ok(())
    }

    pub(crate) fn engine(&self) -> Option<&Engine> {
        self.engine.as_ref()
    }

    /// Show it for a while, or until the next tap.
    pub(crate) fn say(&mut self, said: &Message) {
        self.put(self.words.say(said));
        if let (Some(_), Some(engine)) = (&self.notice, &self.engine) {
            let (ear, number) = (self.ear.clone(), self.notices);
            engine.later(SAYS_FOR, move || ear(News::Faded(number)));
        }
    }

    /// Show what somebody has to know, until the next tap.
    pub(crate) fn warn(&mut self, why: &Message) {
        self.put(self.words.say(why));
    }

    /// Show what became of something, of which so much `stands` (`cal_core::outcome::Stands`).
    pub(crate) fn tell(&mut self, said: &Message, stands: &str) {
        match stands {
            "whole" => self.say(said),
            _ => self.warn(said),
        }
    }

    fn put(&mut self, notice: String) {
        self.notices += 1;
        self.notice = Some(notice).filter(|notice| !notice.is_empty());
    }

    /// Read the calendar and go there.
    fn show(&mut self, view: View, day: Option<NaiveDate>) -> Answer<()> {
        let Some(engine) = &self.engine else {
            return Ok(());
        };
        let day = day.unwrap_or_else(|| self.words.today());
        let calendar = Calendar::read(view, day, self.layout, engine, &self.words)?;
        self.looked_at = (view, Some(day));
        self.was_in_tasks = false;
        self.place = Place::Calendar(Box::new(calendar));
        Ok(())
    }

    /// Read the task list and go there.
    fn show_tasks(&mut self) -> Answer<()> {
        let Some(engine) = &self.engine else {
            return Ok(());
        };
        let today = self.words.today();
        let tasks = Tasks::read(self.group_by, &self.folded, today, engine, &self.words)?;
        self.was_in_tasks = true;
        self.place = Place::Tasks(Box::new(tasks));
        Ok(())
    }

    /// From now on in the language that is set, or else in the tablet's.
    fn speak(&mut self) {
        let engine = self.engine.as_ref();
        let settings = engine.and_then(|engine| engine.ask("settings", &json!({})).ok());
        let language = match settings.map(|settings: Settings| settings.language) {
            Some(LanguageChoice::De) => "de",
            Some(LanguageChoice::En) => "en",
            Some(LanguageChoice::System) | None => words::language_of(&self.locale),
        };
        if self.words.language != language {
            let clock = self.words.clock;
            self.words = Words::of(language);
            self.words.clock = clock;
        }
    }

    /// To the calendar, or to the task list, whichever one was in.
    pub(crate) fn go_back(&mut self) {
        let shown = match self.was_in_tasks {
            true => self.show_tasks(),
            false => self.show(self.looked_at.0, self.looked_at.1),
        };
        self.say_unread(shown);
    }

    /// The same where nobody tapped for it: what cannot be read is said under what is there.
    fn look_at(&mut self, view: View, day: Option<NaiveDate>) {
        let shown = self.show(view, day);
        self.say_unread(shown);
    }

    /// Read again what is looked at.
    fn look_again(&mut self) {
        let shown = match self.place {
            Place::Calendar(_) => self.show(self.looked_at.0, self.looked_at.1),
            Place::Tasks(_) => self.show_tasks(),
            _ => Ok(()),
        };
        self.say_unread(shown);
    }

    fn say_unread(&mut self, shown: Answer<()>) {
        if let Err(failure) = shown {
            self.failed_to_read(&failure);
        }
    }

    pub(crate) fn failed_to_read(&mut self, failure: &Failure) {
        self.warn(&read_failed(failure));
    }

    /// To the calendar of today, or to the first steps where there is nothing in it yet.
    pub(crate) fn go_in(&mut self) {
        self.place = Place::Home;
        let Some(engine) = &self.engine else { return };
        // Where it cannot say, the first steps cannot either, and tell why.
        if let Ok(false) = engine.ask("is_fresh_instance", &json!({})) {
            self.look_at(self.looked_at.0, None);
        }
    }

    fn go_on(&mut self, come: Come) {
        match come {
            Come::On(errand) => self.run(errand),
            Come::Left(said) => self.say(&said),
            Come::Refused(why) => self.warn(&why),
            Come::Through(through, answer) => through(self, answer),
        }
    }

    /// Send it off, or ask first what it wants to know.
    pub(crate) fn run(&mut self, errand: Errand) {
        let Some(engine) = &self.engine else { return };
        if errand.is_beside {
            self.besides += 1;
            let (ear, number) = (self.ear.clone(), self.besides);
            engine.send(errand.call, &errand.arguments(), move |answer| {
                ear(News::CameBeside(number, answer));
            });
            self.beside = Some(errand);
            return;
        }
        if errand.question.is_none() {
            let ear = self.ear.clone();
            engine.send(errand.call, &errand.arguments(), move |answer| {
                ear(News::Came(answer));
            });
        }
        self.errand = Some(errand);
    }

    /// Something that was to be written, or sent, was not.
    pub(crate) fn failed_to_write(&mut self, failure: &Failure) {
        self.warn(&write_failed_said(failure));
    }

    /// Open the engine on the clock of the zone that was chosen; ask for one where none was.
    fn start(&mut self) {
        // The one before ran on another clock, and nothing may run beside as it changes.
        self.engine = None;
        self.beside = None;
        let opened = zone::kept(&self.dir).and_then(|kept| {
            let Some(name) = kept else {
                return Ok(None);
            };
            zone::run_on(name);
            self.words.clock = Zone::named(name).unwrap_or(Zone::UTC);
            let engine = Engine::open(&self.dir, Arc::new(Listener(self.ear.clone())))?;
            Ok(Some(engine))
        });
        self.is_settling = false;
        // What the one before was still at is not heard of any more.
        self.pressed.clear();
        match opened {
            Ok(Some(engine)) => {
                engine.is_looked_at();
                self.engine = Some(engine);
                self.speak();
                self.go_in();
            }
            Ok(None) => {
                self.place = Place::Zone {
                    query: String::new(),
                };
            }
            Err(err) => self.place = Place::Failed(format!("{err:#}")),
        }
    }

    /// What is to be seen now.
    pub fn screen(&self) -> Screen {
        let or_why = |screen: Answer<Screen>| {
            screen.unwrap_or_else(|failure| Screen {
                title: self.words.own("home.title"),
                back: self.back(),
                ..self.failed(&self.words.say(&read_failed(&failure)))
            })
        };
        let page = |page: &dyn Page| Screen {
            back: self.back(),
            ..or_why(self.page(page))
        };
        let mut screen = match &self.place {
            Place::Zone { query } => self.zones(query),
            Place::Task(editor) => editor.screen(&self.words),
            Place::Event(editor) => editor.screen(&self.words),
            Place::Birthday(birthday) => Screen {
                back: self.back(),
                ..birthday.screen(&self.words)
            },
            Place::Calendar(calendar) => Screen {
                action: Some(self.new_event(calendar.new_on(self.words.today()))),
                bar: vec![
                    calendar.tabs(&self.words),
                    self.views(Some(calendar.view)),
                    self.more(),
                ],
                ..calendar.screen(self.is_fetching, &self.words)
            },
            Place::Tasks(tasks) => Screen {
                action: Some(self.new_task()),
                bar: vec![tasks.tabs(&self.words), self.views(None), self.more()],
                ..tasks.screen(self.is_fetching, &self.folded, &self.words)
            },
            Place::Home => or_why(self.home()),
            Place::Look => Screen {
                back: self.back(),
                ..or_why(self.look())
            },
            Place::Settings(open) => Screen {
                back: self.back(),
                ..or_why(self.settings(open))
            },
            Place::CheckIn(check_in) => page(check_in),
            Place::Points(points) => page(points.as_ref()),
            Place::Accounts { page: accounts, .. } => page(accounts.as_ref()),
            Place::Syncing(syncing) => page(syncing.as_ref()),
            Place::Join(join) => page(join.as_ref()),
            Place::Failed(reason) => self.failed(reason),
        };
        if let Some(question) = self.asked() {
            screen = question.screen(&screen.name, &self.words);
        }
        for block in &mut screen.body {
            if let Block::Entry(entry) = block {
                if let Some(Act::Press { task }) = &entry.press {
                    entry.is_pressed = self.pressed.contains(task);
                }
            }
        }
        screen.notice = match &self.errand {
            Some(errand) if errand.question.is_none() => Some(errand.busy.clone()),
            _ => self.notice.clone(),
        };
        screen
    }

    fn new_event(&self, day: Option<NaiveDate>) -> Tab {
        let text = self.words.text("toolbar.newEvent");
        Tab::new(text, Act::NewEvent { day }).icon(Icon::New)
    }

    fn new_task(&self) -> Tab {
        let text = self.words.text("toolbar.newTask");
        Tab::new(text, Act::NewTask { day: None }).icon(Icon::New)
    }

    /// The way to everything one looks at. `seen` is the view of the calendar that is shown;
    /// without one it is the task list.
    fn views(&self, seen: Option<View>) -> Vec<Tab> {
        let words = &self.words;
        let view = |view, name: &str| {
            let day = self.looked_at.1;
            let text = words.text(&format!("toolbar.views.{name}"));
            Tab::new(text, Act::Show { view, day }).taken(seen == Some(view))
        };
        vec![
            view(View::Day, "day"),
            view(View::Week, "week"),
            Tab::new(words.text("views.tasks.title"), Act::OpenTasks).taken(seen.is_none()),
        ]
    }

    /// The way to what is not looked at every day.
    fn more(&self) -> Vec<Tab> {
        vec![
            Tab::new(self.words.own("look.title"), Act::OpenLook),
            Tab::new(self.words.own("home.open"), Act::OpenMenu),
        ]
    }

    fn back(&self) -> Option<Back> {
        // There is nothing behind the first question.
        self.engine.is_some().then(|| Back {
            text: self.words.own("back"),
            act: Act::Back,
        })
    }

    fn zones(&self, query: &str) -> Screen {
        let words = &self.words;
        let now = Utc::now();
        let asked = ZonesAsked {
            kind: ZoneFormKind::Single,
            at: now,
            today: now,
            stored: None,
            device: None,
            calendar_zones: CalendarZones::Every,
            keeps_zone: false,
        };
        // The first question, or opened from the settings.
        let name = match self.engine {
            None => "zone",
            Some(_) => "settings/zone",
        };
        let mut screen = Screen {
            name: name.into(),
            title: words.own("zone.title"),
            back: self.back(),
            ..Screen::default()
        };
        screen.text(words.own("zone.why"));
        let take = |pick| match pick {
            EdgePick::Zone { zone: Some(zone) } => Some(Act::TakeZone { zone }),
            // "No zone of its own" is what an event may have, but no tablet.
            _ => None,
        };
        pick::zones(&asked, query, take, words, &mut screen);
        screen
    }

    fn look(&self) -> Answer<Screen> {
        let words = &self.words;
        let mut screen = Screen {
            name: "look".into(),
            title: words.own("look.title"),
            ..Screen::default()
        };
        self.layout.show(words, &mut screen);
        if let Some(engine) = &self.engine {
            Shelf::read(engine, words)?.show_sources(engine, words, &mut screen)?;
        }
        Ok(screen)
    }

    fn settings(&self, open: &[Setting]) -> Answer<Screen> {
        match &self.engine {
            Some(engine) => settings::screen(open, engine, &self.words),
            None => Ok(Screen::default()),
        }
    }

    fn page(&self, page: &dyn Page) -> Answer<Screen> {
        match &self.engine {
            Some(engine) => page.screen(engine, &self.words),
            None => Ok(Screen::default()),
        }
    }

    fn home(&self) -> Answer<Screen> {
        let words = &self.words;
        let mut screen = Screen {
            name: "home".into(),
            title: words.own("home.title"),
            ..Screen::default()
        };
        if let Some(engine) = &self.engine {
            let sync = syncing::place(engine, words)?;
            let is_fresh = engine.ask("is_fresh_instance", &json!({}))?;
            if is_fresh {
                screen.text(words.own("home.empty"));
            } else {
                screen.back = self.back();
                let many = |name| -> Answer<u32> {
                    let rows: Vec<Value> = engine.ask(name, &json!({}))?;
                    Ok(rows.len().try_into().unwrap_or(u32::MAX))
                };
                let holds = own("home.holds")
                    .with("calendars", many("list_calendars")?)
                    .with("lists", many("list_task_lists")?);
                screen.text(words.say(&holds.into()));
                screen.text(words.say(&sync.state));
                screen.text(words.say(&sync.through.unwrap_or_default()));
            }
            match sync.current {
                Some(_) => screen.button(words.text("dialogs.settings.sync.syncNow"), Act::SyncNow),
                None => screen.button(words.own("join.title"), Act::OpenJoin),
            }
            screen.button(words.text("dialogs.settings.title"), Act::OpenSettings);
        }
        let version = own("home.version")
            .with("version", env!("CARGO_PKG_VERSION"))
            .with("core", cal_core::VERSION);
        screen.text(words.say(&version.into()));
        Ok(screen)
    }

    fn failed(&self, reason: &str) -> Screen {
        let mut screen = Screen {
            name: "failed".into(),
            title: self.words.own("failed.title"),
            ..Screen::default()
        };
        screen.text(reason.to_owned());
        screen
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::mpsc::{channel, Receiver};
    use std::sync::Mutex;

    use super::*;

    /// The clock is one for the whole process, so who sets it goes alone.
    static CLOCK: Mutex<()> = Mutex::new(());

    /// The app, and somebody who uses it.
    struct Device {
        app: App,
        news: Receiver<News>,
    }

    impl Device {
        fn new(dir: &Path) -> Self {
            let (told, news) = channel();
            let app = App::new(dir.to_owned(), move |news| {
                let _ = told.send(news);
            });
            let mut device = Self { app, news };
            device.app.take(Sent::Hello {
                language: "de_DE".into(),
            });
            device
        }

        fn in_berlin(dir: &Path) -> Self {
            zone::keep(dir, "Europe/Berlin").unwrap();
            let device = Self::new(dir);
            assert_eq!(device.app.screen().name, "home");
            device
        }

        fn tap(&mut self, act: Act) -> Screen {
            self.type_and_tap(&[], act)
        }

        /// What is to be seen once all of it is through.
        fn type_and_tap(&mut self, typed: &[(&str, &str)], act: Act) -> Screen {
            let typed = typed.iter().map(|(id, it)| ((*id).into(), (*it).into()));
            let typed = typed.collect();
            self.app.take(Sent::Tapped { act, typed });
            while self.app.is_busy() {
                self.app.hear(self.news.recv().unwrap());
            }
            self.app.screen()
        }
    }

    fn rows(screen: &Screen) -> Vec<(&str, &Act)> {
        let rows = screen.body.iter().filter_map(|block| match block {
            Block::Row { text, act } => Some((text.as_str(), act)),
            _ => None,
        });
        rows.collect()
    }

    fn says(screen: &Screen, said: &str) -> bool {
        let text = Block::Text { text: said.into() };
        screen.body.contains(&text)
    }

    #[test]
    fn it_asks_for_the_zone_once_and_starts_on_its_clock() {
        let _alone = CLOCK.lock().unwrap_or_else(|err| err.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let mut first = Device::new(dir.path());
        let screen = first.app.screen();
        assert_eq!(
            (screen.name.as_str(), screen.title.as_str()),
            ("zone", "Wo bist du?")
        );
        assert_eq!(screen.back, None);
        // The groups, each with a zone behind it.
        assert!(rows(&screen).len() > 40);
        assert!(!dir.path().join("aperio.sqlite").exists());

        let screen = first.type_and_tap(&[("city", "berl")], Act::FindZone);
        let berlin = Act::TakeZone {
            zone: "Europe/Berlin".into(),
        };
        assert!(rows(&screen)[0].0.starts_with("Berlin, Europa, UTC+0"));
        assert_eq!(rows(&screen)[0].1, &berlin);

        // Two taps are one: the second one was meant for the same list.
        first.tap(berlin.clone());
        let screen = first.tap(berlin);
        assert_eq!(screen.name, "home");
        assert_eq!(first.app.words.clock.name(), "Europe/Berlin");
        #[cfg(unix)]
        assert_eq!(
            ical_mapping::zone_definitions::device_zone(),
            Some("Europe/Berlin")
        );

        // Another one, while it runs. This time there is a way back.
        assert_eq!(first.tap(Act::ChangeZone).name, "settings/zone");
        assert_eq!(first.tap(Act::Back).name, "settings");
        assert_eq!(first.tap(Act::Back).name, "home");
        // What was tapped is not heard of again, and may be tapped anew.
        first.app.pressed.insert("a task".into());
        let auckland = Act::TakeZone {
            zone: "Pacific/Auckland".into(),
        };
        let take = |device: &mut Device| {
            device.app.take(Sent::Tapped {
                act: Act::ChangeZone,
                typed: Typed::new(),
            });
            let typed = [("city".to_owned(), "auckl".to_owned())].into();
            let act = Act::FindZone;
            device.app.take(Sent::Tapped { act, typed });
            let (act, typed) = (auckland.clone(), Typed::new());
            device.app.take(Sent::Tapped { act, typed });
            device.app.screen()
        };
        assert_eq!(take(&mut first).name, "settings");
        assert!(first.app.pressed.is_empty());
        assert_eq!(first.app.words.clock.name(), "Pacific/Auckland");

        // One that cannot be kept is not taken, and says why.
        let file = dir.path().join("zone");
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir(&file).unwrap();
        let screen = take(&mut first);
        assert_eq!(screen.name, "settings");
        assert!(screen.notice.unwrap().starts_with("keep the time zone"));
        std::fs::remove_dir(&file).unwrap();
        take(&mut first);
        drop(first);

        // The next start knows it.
        let next = Device::new(dir.path());
        assert_eq!(next.app.screen().name, "home");
        assert_eq!(next.app.words.clock.name(), "Pacific/Auckland");
    }

    #[test]
    fn a_city_nobody_knows_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let mut device = Device::new(dir.path());
        let screen = device.type_and_tap(&[("city", "xyzzy")], Act::FindZone);
        assert!(says(&screen, "Keine Zeitzone passt zu „xyzzy“."));
    }

    #[test]
    fn what_was_done_is_said_for_a_while_and_what_was_not_until_the_next_tap() {
        let _alone = CLOCK.lock().unwrap_or_else(|err| err.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let mut device = Device::in_berlin(dir.path());
        let hear_it_fade = |device: &mut Device| loop {
            let news = device.news.recv().unwrap();
            let is_it = matches!(news, News::Faded(_));
            device.app.hear(news);
            if is_it {
                return device.app.screen().notice;
            }
        };
        let (done, failed) = (words::own("saving").into(), words::own("deleting").into());
        device.app.tell(&done, "whole");
        assert!(device.app.screen().notice.is_some());
        assert_eq!(hear_it_fade(&mut device), None);

        // The time of the one before is not that of the next.
        device.app.tell(&done, "whole");
        device.app.tell(&failed, "nothing");
        let notice = device.app.screen().notice;
        assert!(notice.is_some());
        assert_eq!(hear_it_fade(&mut device), notice);
        assert_eq!(device.tap(Act::OpenLook).notice, None);
    }

    #[test]
    fn what_keeps_it_from_starting_is_said() {
        let _alone = CLOCK.lock().unwrap_or_else(|err| err.into_inner());
        let dir = tempfile::tempdir().unwrap();
        zone::keep(dir.path(), "Europe/Berlin").unwrap();
        // No database, and none can be made.
        std::fs::create_dir(dir.path().join("aperio.sqlite")).unwrap();
        let screen = Device::new(dir.path()).app.screen();
        assert_eq!(screen.title, "Aperio konnte nicht starten");
        assert!(!screen.body.is_empty());
    }

    /// Two tablets: the first begins a dataset in a folder, the second joins it there, with
    /// everything it asks on the way.
    #[test]
    fn a_second_device_joins_the_sync_of_the_first() {
        let _alone = CLOCK.lock().unwrap_or_else(|err| err.into_inner());
        let [place, one, two] = [(); 3].map(|()| tempfile::tempdir().unwrap());
        let place = place.path().to_str().unwrap();
        let folder = Act::TakeKind {
            kind: "local".into(),
        };

        let mut first = Device::in_berlin(one.path());
        assert!(says(
            &first.app.screen(),
            &first.app.words.own("home.empty")
        ));
        let screen = first.tap(Act::OpenJoin);
        assert_eq!(screen.name, "join");
        let screen = first.tap(folder.clone());
        let path = screen.body.iter().find_map(|block| match block {
            Block::Field { id, .. } if id.starts_with("form.") => Some(id.clone()),
            _ => None,
        });
        let path = path.expect("a folder has a path");
        let typed = [(path.as_str(), place), ("passphrase", "sesame")];
        let screen = first.type_and_tap(&typed, Act::Join);
        assert!(screen.name.starts_with("day-"), "{screen:?}");
        let begun = "Neuen Datensatz auf diesem Ziel angelegt.";
        assert_eq!(screen.notice.as_deref(), Some(begun));
        assert_eq!(first.tap(Act::OpenMenu).name, "home");
        let screen = first.tap(Act::SyncNow);
        assert_eq!(screen.name, "home");

        // Without its passphrase the dataset says so, and what was typed is still there.
        let mut second = Device::in_berlin(two.path());
        second.tap(Act::OpenJoin);
        second.tap(folder);
        let screen = second.type_and_tap(&[(path.as_str(), place)], Act::Join);
        assert_eq!(screen.name, "join");
        let encrypted = "Dieser Datensatz ist verschlüsselt.";
        assert!(screen.notice.unwrap().starts_with(encrypted));
        let has_path = |block: &Block| matches!(block, Block::Field { id, value, .. } if *id == path && value == place);
        assert!(screen.body.iter().any(has_path));

        // With it, it asks before it goes on. Whoever takes nothing is back at the form.
        let screen = second.type_and_tap(&[("passphrase", "sesame")], Act::Join);
        assert_eq!(screen.name, "join/question");
        assert_eq!(screen.title, "Diesem Datensatz beitreten?");
        let answer = |screen: &Screen, answer: &str| {
            let act = screen.body.iter().find_map(|block| match block {
                Block::Button { text, act } if text == answer => Some(act.clone()),
                _ => None,
            });
            act.unwrap_or_else(|| panic!("{answer}: {screen:?}"))
        };
        // What was tapped before the question was to be seen does nothing.
        let screen = second.tap(Act::Back);
        assert_eq!(screen.name, "join/question");
        assert_eq!(second.tap(answer(&screen, "Abbrechen")).name, "join");
        let screen = second.tap(Act::Join);
        let screen = second.tap(answer(&screen, "Beitreten"));
        assert!(screen.name.starts_with("day-"), "{screen:?}");
        let joined = "Dem Datensatz auf diesem Ziel beigetreten.";
        assert_eq!(screen.notice.as_deref(), Some(joined));
        second.app.leave();
    }
}
