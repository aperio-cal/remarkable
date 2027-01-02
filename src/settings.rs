//! What is set for all devices alike, as far as this one follows it. How the calendar is laid out
//! and what is shown is chosen under "View", for this tablet alone.

use cal_core::message::{key, Message};
use cal_core::settings::{setting_choices, CheckoffMode, LanguageChoice, Settings};
use cal_core::task_priority::PriorityScale;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::calendar::minute;
use crate::engine::{Answer, Engine};
use crate::layout::is_whole_day;
use crate::screen::{Act, Block, Cell, Choice, OfCheckIn, Screen};
use crate::sources::Sources;
use crate::words::Words;

/// The days of a week as `Settings::week_starts_on` counts them.
const DAYS: [&str; 7] = [
    "sunday",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
];
const HALF_AN_HOUR: u16 = 30;
const HALF_HOURS: u16 = 48;
const BESIDE: usize = 6;

/// What has a screen of its own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Setting {
    Language,
    WeekStart,
    TimeStep,
    Refresh,
    DayStart,
    DayEnd,
    Checkoff,
    /// All the task lists, each with what it has of its own.
    Lists,
    List {
        id: String,
    },
    /// Nothing to be set: what Aperio is and is built from.
    About,
    /// The licence of one library, by its place in their list.
    Library {
        at: usize,
    },
}

impl Setting {
    /// It holds one value, and is done once that is chosen.
    pub fn is_one_value(&self) -> bool {
        !matches!(
            self,
            Self::Lists | Self::List { .. } | Self::About | Self::Library { .. }
        )
    }

    fn name(&self) -> &'static str {
        match self {
            Self::Language => "language",
            Self::WeekStart => "week_start",
            Self::TimeStep => "time_step",
            Self::Refresh => "refresh",
            Self::DayStart => "day_start",
            Self::DayEnd => "day_end",
            Self::Checkoff => "checkoff",
            Self::Lists => "lists",
            Self::List { .. } => "list",
            Self::About => "about",
            Self::Library { .. } => "library",
        }
    }

    /// What the core calls it.
    fn label(&self) -> &'static str {
        match self {
            Self::Language => "dialogs.settings.general.languageLabel",
            Self::WeekStart => "dialogs.settings.general.weekStartLabel",
            Self::TimeStep => "dialogs.settings.general.timeStepLabel",
            Self::Refresh => "dialogs.settings.general.refreshIntervalLabel",
            Self::DayStart => "dialogs.settings.calendars.dayWindow.startLabel",
            Self::DayEnd => "dialogs.settings.calendars.dayWindow.endLabel",
            Self::Checkoff => "dialogs.tasks.checkoffMode.heading",
            Self::Lists | Self::List { .. } => "dialogs.tasks.perList.heading",
            Self::About | Self::Library { .. } => "dialogs.settings.tabs.about",
        }
    }
}

/// What a tap sets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    /// As the core has it (`cal_core::settings::SettingChange`).
    Whole(Value),
    /// One thing that a task list has of its own, or no longer. What else it has stays as it is
    /// then, and not as it was on the screen: that may be behind, as the display is slow.
    OfList {
        list: String,
        of: OfList,
        on: Option<bool>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OfList {
    Cascade,
    AutoDate,
}

/// Set `name` to `to`.
fn change(name: &str, to: impl Serialize) -> Act {
    Act::Change {
        change: Change::Whole(json!({ "set": name, "to": to })),
    }
}

/// Do it, and say what moved along with it.
pub(crate) fn set(change: Change, engine: &Engine) -> Answer<Message> {
    /// `aperio_host::calls::settings::SettingSet`.
    #[derive(Deserialize)]
    struct SettingSet {
        besides: Message,
    }
    let change = match change {
        Change::Whole(change) => change,
        Change::OfList { list, of, on } => {
            let settings: Settings = engine.ask("settings", &json!({}))?;
            let own = settings.list_overrides.get(&list).copied();
            let mut own = own.unwrap_or_default();
            match of {
                OfList::Cascade => own.cascade = on,
                OfList::AutoDate => own.auto_date = on,
            }
            json!({ "set": "listOverride", "to": { "listId": list, "own": own } })
        }
    };
    let set: SettingSet = engine.ask("set_setting", &json!({ "change": change }))?;
    Ok(set.besides)
}

/// What is set, on the way to the last of `open`.
pub(crate) fn screen(open: &[Setting], engine: &Engine, words: &Words) -> Answer<Screen> {
    let settings: Settings = engine.ask("settings", &json!({}))?;
    let name = open.iter().fold("settings".to_owned(), |name, setting| {
        format!("{name}/{}", setting.name())
    });
    let mut screen = Screen {
        name,
        title: words.text(open.last().map_or("dialogs.settings.title", Setting::label)),
        ..Screen::default()
    };
    match open.last() {
        None => all(&settings, words, &mut screen),
        Some(Setting::Lists) => lists(engine, words, &mut screen)?,
        Some(Setting::List { id }) => {
            let sources = Sources::read(engine, words)?;
            // One that is gone has nothing to be set.
            if let Some(list) = sources.list(id) {
                screen.title.clone_from(&list.name);
                one_list(id, &settings, words, &mut screen);
            }
        }
        Some(Setting::About) => about(engine, words, &mut screen)?,
        Some(Setting::Library { at }) => library(*at, engine, words, &mut screen)?,
        Some(edge @ (Setting::DayStart | Setting::DayEnd)) => {
            half_hours(edge, &settings, &mut screen);
        }
        Some(setting) => screen.choice(String::new(), options(setting, &settings, words)),
    }
    Ok(screen)
}

fn all(settings: &Settings, words: &Words, screen: &mut Screen) {
    let line = |setting: Setting, screen: &mut Screen| {
        let label = words.text(setting.label());
        let value = match setting {
            Setting::DayStart => minute(settings.day_start_min as u16),
            Setting::DayEnd => minute(settings.day_end_min as u16),
            _ => {
                let mut options = options(&setting, settings, words).into_iter();
                let taken = options.find(|option| option.taken);
                taken.map_or(String::new(), |option| option.text)
            }
        };
        screen.line(label, value, Some(Act::OpenSetting { setting }));
    };
    let switch = |label: &str, on: bool, name: &str, screen: &mut Screen| {
        screen.body.push(Block::Switch {
            text: words.text(label),
            on,
            act: change(name, !on),
        });
    };

    let accounts = words.own("accounts.title");
    screen.line(accounts, String::new(), Some(Act::OpenAccounts));
    let sync = words.own("sync.title");
    screen.line(sync, String::new(), Some(Act::OpenSyncing));
    let of = OfCheckIn::Points { day: None };
    let check_in = words.text("dialogs.settings.dayMarkers.heading");
    screen.line(check_in, String::new(), Some(Act::CheckIn { of }));

    screen.heading(words.text("dialogs.settings.tabs.general"), None);
    screen.text(words.own("settings.everywhere"));
    line(Setting::Language, screen);
    line(Setting::WeekStart, screen);
    line(Setting::TimeStep, screen);
    line(Setting::Refresh, screen);
    let label = "dialogs.settings.general.weekNumbersLabel";
    switch(label, settings.week_numbers, "weekNumbers", screen);

    screen.heading(words.text("dialogs.settings.tabs.calendars"), None);
    line(Setting::DayStart, screen);
    line(Setting::DayEnd, screen);
    if is_whole_day(settings) {
        screen.text(words.own("settings.wholeDay"));
    }
    let label = "dialogs.settings.general.showCancelledLabel";
    let on = settings.show_cancelled_events;
    switch(label, on, "showCancelledEvents", screen);
    let label = "dialogs.settings.general.showHiddenCalendarTargetsLabel";
    let on = settings.show_hidden_calendar_targets;
    switch(label, on, "showHiddenCalendarTargets", screen);

    screen.heading(words.text("dialogs.settings.tabs.tasks"), None);
    line(Setting::Checkoff, screen);
    let label = "dialogs.tasks.statusCoupling.label";
    switch(label, settings.cascade_enabled, "cascadeEnabled", screen);
    let label = "dialogs.tasks.autoDate.label";
    switch(label, settings.auto_date, "autoDate", screen);
    let label = "dialogs.tasks.autoSelfAssign.label";
    switch(label, settings.auto_self_assign, "autoSelfAssign", screen);
    let is_two = settings.priority_scale == PriorityScale::Two;
    screen.body.push(Block::Switch {
        text: words.text("dialogs.tasks.twoLevelPriority.label"),
        on: is_two,
        act: change("priorityScale", if is_two { "three" } else { "two" }),
    });
    let label = "dialogs.tasks.showHiddenTaskListTargets.label";
    let on = settings.show_hidden_task_list_targets;
    switch(label, on, "showHiddenTaskListTargets", screen);
    let setting = Setting::Lists;
    let label = words.text(setting.label());
    screen.line(label, String::new(), Some(Act::OpenSetting { setting }));

    screen.heading(words.own("settings.here"), None);
    let zone = words.clock.name().to_owned();
    screen.line(words.own("settings.zone"), zone, Some(Act::ChangeZone));

    let setting = Setting::About;
    let label = words.text(setting.label());
    screen.line(label, String::new(), Some(Act::OpenSetting { setting }));
}

/// `aperio_host::calls::about::About`.
#[derive(Deserialize)]
struct About {
    core: String,
    libraries: Vec<Library>,
}

/// `cal_core::licences::LibraryRow`.
#[derive(Deserialize)]
struct Library {
    title: String,
    licence: String,
    source: Option<String>,
}

const ABOUT: &str = "dialogs.settings.about";

fn about(engine: &Engine, words: &Words, screen: &mut Screen) -> Answer<()> {
    let text = |name: &str| words.text(&format!("{ABOUT}.{name}"));
    let about: About = engine.ask("about", &json!({}))?;
    let version = key(format!("{ABOUT}.version"))
        .with("version", env!("CARGO_PKG_VERSION"))
        .with("core", about.core);
    screen.text(words.say(&version.into()));
    screen.text(text("licence"));
    // No browser here that could open them.
    screen.line(text("website"), "aperiocal.app".into(), None);
    screen.line(text("sourceCode"), "github.com/aperio-cal".into(), None);
    screen.heading(text("libraries"), None);
    screen.text(text("librariesHint"));
    for (at, library) in about.libraries.into_iter().enumerate() {
        let setting = Setting::Library { at };
        screen.line(
            library.title,
            library.licence,
            Some(Act::OpenSetting { setting }),
        );
    }
    Ok(())
}

fn library(at: usize, engine: &Engine, words: &Words, screen: &mut Screen) -> Answer<()> {
    let about: About = engine.ask("about", &json!({}))?;
    let licence: Option<String> = engine.ask("library_licence", &json!({ "at": at }))?;
    let Some((library, licence)) = about.libraries.into_iter().nth(at).zip(licence) else {
        return Ok(());
    };
    let of = key(format!("{ABOUT}.licenceOf")).with("title", library.title);
    screen.title = words.say(&of.into());
    screen.text(library.licence);
    screen.text(library.source.unwrap_or_default());
    // Each by itself, so that a page ends between two of them.
    for paragraph in licence.split("\n\n") {
        screen.text(paragraph.trim().to_owned());
    }
    Ok(())
}

/// What there is to choose from for `setting`.
fn options(setting: &Setting, settings: &Settings, words: &Words) -> Vec<Choice> {
    let general = |name: &str| words.text(&format!("dialogs.settings.general.{name}"));
    let counted = |name: &str, count: u32| {
        let text = key(format!("dialogs.settings.general.{name}")).with("count", count);
        words.say(&text.into())
    };
    let choices = setting_choices(settings);
    match setting {
        Setting::Language => {
            let languages = [
                (LanguageChoice::System, "languageSystem"),
                (LanguageChoice::De, "languageGerman"),
                (LanguageChoice::En, "languageEnglish"),
            ];
            let option = |(one, name)| {
                let act = change("language", one);
                Choice::new(general(name), settings.language == one, act)
            };
            languages.map(option).into()
        }
        Setting::WeekStart => {
            let option = |(day, name)| {
                let text = words.text(&format!("dates.weekdays.{name}"));
                let act = change("weekStartsOn", day);
                Choice::new(text, settings.week_starts_on == day, act)
            };
            (0..).zip(DAYS).map(option).collect()
        }
        Setting::TimeStep => {
            let option = |step| {
                let act = change("timeStepMinutes", step);
                let text = counted("timeStepOption", step);
                Choice::new(text, settings.time_step_minutes == step, act)
            };
            choices.time_steps.into_iter().map(option).collect()
        }
        Setting::Refresh => {
            let option = |minutes| {
                let act = change("refreshMinutes", minutes);
                let text = counted("refreshIntervalOption", minutes);
                Choice::new(text, settings.refresh_minutes == minutes, act)
            };
            choices.refresh_minutes.into_iter().map(option).collect()
        }
        Setting::Checkoff => {
            let modes = [
                (CheckoffMode::Toggle, "toggle"),
                (CheckoffMode::Cycle, "cycle"),
            ];
            let option = |(mode, name)| {
                let text = words.text(&format!("dialogs.tasks.checkoffMode.options.{name}"));
                let act = change("checkoffMode", mode);
                Choice::new(text, settings.checkoff_mode == mode, act)
            };
            modes.map(option).into()
        }
        Setting::DayStart
        | Setting::DayEnd
        | Setting::Lists
        | Setting::List { .. }
        | Setting::About
        | Setting::Library { .. } => Vec::new(),
    }
}

/// Where the hours that are shown begin or end.
fn half_hours(edge: &Setting, settings: &Settings, screen: &mut Screen) {
    let (name, now, first) = match edge {
        Setting::DayStart => ("dayStartMin", settings.day_start_min, 0),
        _ => ("dayEndMin", settings.day_end_min, 1),
    };
    let cells = (first..first + HALF_HOURS).map(|half| {
        let at = half * HALF_AN_HOUR;
        Cell {
            text: minute(at),
            act: Some(change(name, at)),
            taken: now == u32::from(at),
            ..Cell::default()
        }
    });
    screen.body.push(Block::Grid {
        label: String::new(),
        columns: BESIDE,
        cells: cells.collect(),
    });
}

fn lists(engine: &Engine, words: &Words, screen: &mut Screen) -> Answer<()> {
    let sources = Sources::read(engine, words)?;
    for section in sources.sections(engine, words)? {
        if !section.is_of_tasks() {
            continue;
        }
        screen.heading(section.account, None);
        for list in section.sources {
            let setting = Setting::List { id: list.id };
            screen.body.push(Block::Row {
                text: list.text,
                act: Act::OpenSetting { setting },
            });
        }
    }
    Ok(())
}

/// What the task list `id` has of its own.
fn one_list(id: &str, settings: &Settings, words: &Words, screen: &mut Screen) {
    let text = |name: &str| words.text(&format!("dialogs.tasks.perList.{name}"));
    let own = settings.list_overrides.get(id).copied();
    let own = own.unwrap_or_default();
    let ways = [(None, "inherit"), (Some(true), "on"), (Some(false), "off")];
    let parts = [
        ("cascade", OfList::Cascade, own.cascade),
        ("autoDate", OfList::AutoDate, own.auto_date),
    ];
    for (label, of, now) in parts {
        let options = ways.map(|(on, name)| {
            let list = id.to_owned();
            let change = Change::OfList { list, of, on };
            Choice::new(text(name), now == on, Act::Change { change })
        });
        screen.choice(text(label), options);
    }
    let shown = settings.finished_in_calendar.contains(id);
    let to = json!({ "listId": id, "shown": !shown });
    screen.body.push(Block::Switch {
        text: words.text("sidebar.menu.showCompletedInCalendar"),
        on: shown,
        act: change("finishedInCalendar", to),
    });
}
