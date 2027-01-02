//! The calendar: the days of a view, and what stands on each.

use cal_core::calendar_week::calendar_week;
use cal_core::calendar_window::{CalendarWindow, DayRow, InOrder, TaskRow, WindowDay};
use cal_core::message::{key, Message, Slot};
use cal_core::row_offers::{EventOffer, TaskRowFacts};
use cal_core::view_days::{other_period, view_days, DatedView};
use cal_core::visibility::SourceKind;
use cal_core::{ColorSources, Event, Task, WallPolicy, Zone};
use chrono::{DateTime, NaiveDate, NaiveTime, Timelike, Utc};
use serde::Deserialize;
use serde_json::json;

use crate::check_in::{points, OfCheckIn};
use crate::engine::{Answer, Engine};
use crate::screen::{Act, Block, Entry, Icon, Layout, Screen, Tab, View};
use crate::shelf::{inside, with_sections, Shelf};
use crate::sources::Listed;
use crate::words::Words;

const MINUTES_PER_DAY: u16 = 24 * 60;

/// What a day was marked with (`cal_core::day_marker::DayNote`).
#[derive(Deserialize)]
struct Note {
    day: NaiveDate,
    spoken: Message,
}

/// Some days, as they were read last.
pub(crate) struct Calendar {
    pub view: View,
    /// The day it was asked for; a week shows the other days around it too.
    pub day: NaiveDate,
    layout: Layout,
    pub(crate) days: Vec<NaiveDate>,
    pub(crate) window: CalendarWindow,
    pub(crate) shelf: Shelf,
    notes: Vec<Note>,
    /// There is something to check in with.
    has_points: bool,
}

impl View {
    fn dated(self) -> DatedView {
        match self {
            Self::Day => DatedView::Day,
            Self::Week => DatedView::Week,
        }
    }
}

impl Calendar {
    /// Read the days `view` shows around `day`.
    pub fn read(
        view: View,
        day: NaiveDate,
        layout: Layout,
        engine: &Engine,
        words: &Words,
    ) -> Answer<Self> {
        let mut shelf = Shelf::read(engine, words)?;
        let shown = view_days(view.dated(), day, shelf.settings.week_starts_on);
        let days: Vec<_> = shown
            .first
            .iter_days()
            .take_while(|day| *day <= shown.last)
            .collect();
        let next = shown.last.succ_opt().unwrap_or(shown.last);
        let window: CalendarWindow = engine.ask(
            "calendar_window",
            &json!({
                "calendar_ids": shelf.sources.shown(SourceKind::Calendars),
                "list_ids": shelf.sources.shown(SourceKind::Tasks),
                "start": begins(shown.first, words.clock),
                "end": begins(next, words.clock) - chrono::Duration::milliseconds(1),
                "device": words.clock.name(),
                "language": words.language,
            }),
        )?;
        let tasks = window.tasks.iter().map(|shown| &shown.task);
        shelf.read_sections(with_sections(tasks), engine, words);
        // The calendar is there without them as well.
        let around = json!({ "from": shown.first, "to": shown.last });
        let notes = engine.ask("day_notes", &around).unwrap_or_default();
        let has_points = points(engine).is_ok_and(|points| !points.is_empty());
        Ok(Self {
            view,
            day,
            layout,
            days,
            window,
            shelf,
            notes,
            has_points,
        })
    }

    pub fn task(&self, id: &str) -> Option<&Task> {
        let shown = self.window.tasks.iter().find(|shown| shown.task.id == id);
        shown.map(|shown| &shown.task)
    }

    /// The day something new is for: the one that is shown, and of a week today or its first.
    pub fn new_on(&self, today: NaiveDate) -> Option<NaiveDate> {
        let is_shown = self.days.contains(&today);
        Some(if is_shown { today } else { self.days[0] })
    }

    /// `is_fetching`: more may come any moment.
    pub fn screen(&self, is_fetching: bool, words: &Words) -> Screen {
        let first = self.days[0];
        let named_date = |day| Slot::NamedDate { named_date: day };
        let (name, title) = match self.view {
            View::Day => ("day", words.slot(named_date(first))),
            View::Week => {
                let settings = &self.shelf.settings;
                let week = calendar_week(first, settings.week_starts_on);
                let mut title = words.say(&week.range);
                if settings.week_numbers {
                    title = format!("{}, {title}", words.say(&week.label));
                }
                ("week", title)
            }
        };
        let mut screen = Screen {
            name: format!("{name}-{first}"),
            title,
            ..Screen::default()
        };
        if self.layout.is_grid(self.view) {
            screen.body.push(self.hours(words));
        } else {
            self.list(words, &mut screen);
        }
        let is_empty = |day: &WindowDay| day.rows.is_empty() && day.tasks.is_empty();
        let is_empty = self.window.days.iter().all(is_empty);
        let text = match (&self.window.unread, self.view) {
            _ if is_fetching => is_empty.then(|| words.text("views.loading")),
            // What was never read may hold something all the same.
            (Some(unread), _) => Some(words.say(unread)),
            (None, View::Day) => is_empty.then(|| words.text("views.day.empty")),
            (None, View::Week) => is_empty.then(|| words.text("views.week.empty")),
        };
        if let Some(text) = text {
            screen.body.insert(0, Block::Text { text });
        }
        if self.view == View::Day && self.has_points {
            let text = self.check_in(first, words);
            let text = text.unwrap_or_else(|| words.text("dialogs.dayLog.openButton"));
            let act = open_check_in(first);
            screen.body.insert(0, Block::Row { text, act });
        }
        screen
    }

    /// What `day` was marked with.
    pub(crate) fn check_in(&self, day: NaiveDate, words: &Words) -> Option<String> {
        let note = self.notes.iter().find(|note| note.day == day)?;
        Some(words.say(&note.spoken))
    }

    /// The days one below the other.
    fn list(&self, words: &Words, screen: &mut Screen) {
        for day in &self.days {
            let held = self.window.days.iter().find(|held| held.day == *day);
            if self.view == View::Week {
                let open = Act::Show {
                    view: View::Day,
                    day: Some(*day),
                };
                screen.heading(words.slot(Slot::Named { named: *day }), Some(open));
                if let Some(text) = self.check_in(*day, words) {
                    let act = open_check_in(*day);
                    screen.body.push(Block::Row { text, act });
                }
            }
            if let Some(held) = held {
                self.show_day(held, words, screen);
            }
        }
    }

    /// The way to the days before and after.
    pub fn tabs(&self, words: &Words) -> Vec<Tab> {
        let to = |day| Act::Show {
            view: self.view,
            day,
        };
        let away = |back| Some(other_period(self.view.dated(), self.day, back));
        vec![
            Tab::new(words.text("toolbar.prev"), to(away(true))).icon(Icon::Back),
            Tab::new(words.own("calendar.today"), to(None)),
            Tab::new(words.text("toolbar.next"), to(away(false))).icon(Icon::Next),
        ]
    }

    /// The appointments and the tasks with a time as the clock goes, then the other tasks.
    fn show_day(&self, day: &WindowDay, words: &Words, screen: &mut Screen) {
        for one in &day.in_order {
            let entry = match one {
                InOrder::Row(at) => self.event(&day.rows[*at], words),
                InOrder::Task(at) => self.entry(&day.tasks[*at], words),
            };
            screen.body.push(Block::Entry(entry));
        }
        let untimed = day.tasks.iter().filter(|task| task.time.is_none());
        let untimed: Vec<_> = untimed.map(|task| self.entry(task, words)).collect();
        if self.view == View::Day && !untimed.is_empty() {
            screen.heading(words.text("views.day.tasksHeading"), None);
        }
        screen.body.extend(untimed.into_iter().map(Block::Entry));
    }

    pub(crate) fn is_all_day(&self, row: &DayRow) -> bool {
        self.window.events[self.window.shown[row.shown].event].all_day
    }

    pub(crate) fn event(&self, row: &DayRow, words: &Words) -> Entry {
        let shown = &self.window.shown[row.shown];
        let event = &self.window.events[shown.event];
        let (from, to) = match event.all_day {
            true => (words.text("views.allDay"), None),
            false => {
                let (from, to) = self.times(row, event, words.clock);
                (from, (row.from_minute != row.to_minute).then_some(to))
            }
        };
        let mut title = event.title.clone();
        if let Some(day) = row.day_of_event {
            let of = key("views.multiDayCompact")
                .with("day", day.day.to_string())
                .with("total", day.of.to_string());
            title = format!("{title} {}", words.say(&of.into()));
        }
        let sources = &self.shelf.sources;
        let calendar = sources.calendar(&event.calendar_id);
        // An appointment in several calendars names all of them.
        let mut detail: Vec<String> = match row.calendar_ids.as_slice() {
            [] => calendar.map(|it| it.name.clone()).into_iter().collect(),
            ids => {
                let named = ids.iter().filter_map(|id| sources.calendar(id));
                named.map(|it| it.name.clone()).collect()
            }
        };
        let place = event.location.as_deref().unwrap_or_default();
        let place: Vec<_> = place.split_whitespace().collect();
        if !place.is_empty() {
            detail.push(place.join(" "));
        }
        if event.cancelled {
            detail.push(words.own("calendar.cancelled"));
        }
        let colors = ColorSources {
            label: event.color_label.clone(),
            native: event.color_hex.clone(),
            ..inside(calendar)
        };
        let (color, its_name) = self.shelf.painted(&colors, words);
        detail.extend(its_name);
        detail.extend(words.waits(event.pending));
        Entry {
            from: Some(from),
            to,
            title,
            detail,
            color,
            act: self.opens(row),
            is_off: event.cancelled,
            ..Entry::default()
        }
    }

    /// What opens an appointment, where it can be opened.
    fn opens(&self, row: &DayRow) -> Option<Act> {
        let shown = &self.window.shown[row.shown];
        let can = &self.window.offers.get(shown.event)?.can;
        let opens = |offer| matches!(offer, &EventOffer::Edit | &EventOffer::View);
        let event = &self.window.events[shown.event];
        let calendar = self.shelf.sources.calendar(&event.calendar_id);
        let is_birthday = calendar.is_some_and(Listed::is_birthdays);
        let at = shown.occurrence.as_ref().map(|one| one.start);
        (is_birthday || can.iter().any(opens)).then(|| Act::OpenEvent {
            id: event.id.clone(),
            calendar: event.calendar_id.clone(),
            at: at.or(is_birthday.then_some(event.start)),
        })
    }

    /// From when to when it runs on this day. One that runs past midnight says the part that
    /// falls on it.
    fn times(&self, row: &DayRow, event: &Event, clock: Zone) -> (String, String) {
        if row.day_of_event.is_some() {
            return (minute(row.from_minute), minute(row.to_minute));
        }
        let occurrence = &self.window.shown[row.shown].occurrence;
        let (start, end) = match occurrence {
            Some(one) => (one.start, one.end),
            None => (event.start, event.end),
        };
        let at = |at: DateTime<Utc>| time(clock.wall(at).time());
        (at(start), at(end))
    }

    pub(crate) fn entry(&self, row: &TaskRow, words: &Words) -> Entry {
        let shown = &self.window.tasks[row.task];
        let task = &shown.task;
        let facts = TaskRowFacts {
            is_subtask: task.parent_id.is_some(),
            is_to_come: row.to_come,
            ..TaskRowFacts::default()
        };
        let entry = self.shelf.task(task, facts, words);
        let list = self.shelf.sources.list(&task.list_id);
        let mut detail: Vec<String> = list.map(|it| it.name.clone()).into_iter().collect();
        detail.extend(shown.above.clone());
        if row.is_due {
            detail.push(words.own("calendar.due"));
        } else if let Some(day) = task.deadline_date {
            let by = key("views.week.taskChipDeadlineBadge").with("deadline", Slot::Day { day });
            detail.push(words.say(&by.into()));
        }
        detail.extend(entry.detail);
        Entry {
            from: Some(row.time.map(time).unwrap_or_default()),
            to: row.end_time.map(time),
            detail,
            ..entry
        }
    }
}

pub(crate) fn open_check_in(day: NaiveDate) -> Act {
    Act::CheckIn {
        of: OfCheckIn::Day { day },
    }
}

/// The first moment of `day` here.
fn begins(day: NaiveDate, clock: Zone) -> DateTime<Utc> {
    let midnight = day.and_time(NaiveTime::MIN);
    let at = clock.to_utc(midnight, WallPolicy::Rfc5545);
    at.unwrap_or_else(|| midnight.and_utc())
}

fn time(at: NaiveTime) -> String {
    minute((at.hour() * 60 + at.minute()) as u16)
}

/// `at` in minutes of the day, 24:00 included.
pub(crate) fn minute(at: u16) -> String {
    debug_assert!(at <= MINUTES_PER_DAY);
    format!("{:02}:{:02}", at / 60, at % 60)
}
