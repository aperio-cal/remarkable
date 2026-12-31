//! The calendar: the days of a view, and what stands on each.

use cal_core::calendar_week::calendar_week;
use cal_core::calendar_window::{CalendarWindow, DayRow, InOrder, TaskRow, WindowDay};
use cal_core::message::{key, Slot};
use cal_core::settings::Settings;
use cal_core::view_days::{other_period, view_days, DatedView};
use cal_core::visibility::SourceKind;
use cal_core::{shown_color, ColorLabel, ColorSources, Event, TaskStatus, WallPolicy, Zone};
use chrono::{DateTime, NaiveDate, NaiveTime, Timelike, Utc};
use serde_json::json;

use crate::engine::{Answer, Engine};
use crate::screen::{Act, Block, Entry, Icon, Screen, Tab, View};
use crate::sources::{Listed, Sources};
use crate::words::Words;

const MINUTES_PER_DAY: u16 = 24 * 60;

/// Some days, as they were read last.
pub(crate) struct Calendar {
    pub view: View,
    /// The day it was asked for; a week shows the other days around it too.
    pub day: NaiveDate,
    days: Vec<NaiveDate>,
    window: CalendarWindow,
    sources: Sources,
    labels: Vec<ColorLabel>,
    settings: Settings,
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
    pub fn read(view: View, day: NaiveDate, engine: &Engine, words: &Words) -> Answer<Self> {
        let settings: Settings = engine.ask("settings", &json!({}))?;
        let shown = view_days(view.dated(), day, settings.week_starts_on);
        let days: Vec<_> = shown
            .first
            .iter_days()
            .take_while(|day| *day <= shown.last)
            .collect();
        let sources = Sources::read(engine, words)?;
        let next = shown.last.succ_opt().unwrap_or(shown.last);
        let window = engine.ask(
            "calendar_window",
            &json!({
                "calendar_ids": sources.shown(SourceKind::Calendars),
                "list_ids": sources.shown(SourceKind::Tasks),
                "start": begins(shown.first, words.clock),
                "end": begins(next, words.clock) - chrono::Duration::milliseconds(1),
                "device": words.clock.name(),
                "language": words.language,
            }),
        )?;
        let labels = engine.ask("list_color_labels", &json!({}))?;
        Ok(Self {
            view,
            day,
            days,
            window,
            sources,
            labels,
            settings,
        })
    }

    /// `is_fetching`: more may come any moment.
    pub fn screen(&self, is_fetching: bool, words: &Words) -> Screen {
        let first = self.days[0];
        let named_date = |day| Slot::NamedDate { named_date: day };
        let (name, title) = match self.view {
            View::Day => ("day", words.slot(named_date(first))),
            View::Week => {
                let week = calendar_week(first, self.settings.week_starts_on);
                let words_of_it = match self.settings.week_numbers {
                    true => &week.sentence,
                    false => &week.range,
                };
                ("week", words.say(words_of_it))
            }
        };
        let mut screen = Screen {
            name: format!("{name}-{first}"),
            title,
            bar: self.bar(words),
            ..Screen::default()
        };
        for day in &self.days {
            let held = self.window.days.iter().find(|held| held.day == *day);
            if self.view == View::Week {
                screen.body.push(Block::Heading {
                    text: words.slot(Slot::Named { named: *day }),
                    act: Some(Act::Show {
                        view: View::Day,
                        day: Some(*day),
                    }),
                });
            }
            if let Some(held) = held {
                self.show_day(held, words, &mut screen);
            }
        }
        let is_empty = !screen
            .body
            .iter()
            .any(|block| matches!(block, Block::Entry(_)));
        if is_empty {
            let text = words.text(match (is_fetching, self.view) {
                (true, _) => "views.loading",
                (false, View::Day) => "views.day.empty",
                (false, View::Week) => "views.week.empty",
            });
            screen.body.insert(0, Block::Text { text });
        }
        screen
    }

    fn bar(&self, words: &Words) -> Vec<Tab> {
        let to = |back| Act::Show {
            view: self.view,
            day: Some(other_period(self.view.dated(), self.day, back)),
        };
        let view = |view, name: &str| Tab {
            text: words.text(&format!("toolbar.views.{name}")),
            act: Act::Show {
                view,
                day: Some(self.day),
            },
            taken: self.view == view,
            icon: None,
        };
        let plain = |text, act| Tab {
            text,
            act,
            taken: false,
            icon: None,
        };
        vec![
            Tab {
                icon: Some(Icon::Back),
                ..plain(words.text("toolbar.prev"), to(true))
            },
            plain(
                words.own("calendar.today"),
                Act::Show {
                    view: self.view,
                    day: None,
                },
            ),
            Tab {
                icon: Some(Icon::Next),
                ..plain(words.text("toolbar.next"), to(false))
            },
            view(View::Day, "day"),
            view(View::Week, "week"),
            plain(words.own("home.open"), Act::OpenMenu),
        ]
    }

    /// The appointments and the tasks with a time as the clock goes, then the other tasks.
    fn show_day(&self, day: &WindowDay, words: &Words, screen: &mut Screen) {
        for one in &day.in_order {
            let entry = match one {
                InOrder::Row(at) => self.event(&day.rows[*at], words),
                InOrder::Task(at) => self.task(&day.tasks[*at], words),
            };
            screen.body.push(Block::Entry(entry));
        }
        let untimed = day.tasks.iter().filter(|task| task.time.is_none());
        let untimed: Vec<_> = untimed.map(|task| self.task(task, words)).collect();
        if self.view == View::Day && !untimed.is_empty() {
            screen.body.push(Block::Heading {
                text: words.text("views.day.tasksHeading"),
                act: None,
            });
        }
        screen.body.extend(untimed.into_iter().map(Block::Entry));
    }

    fn event(&self, row: &DayRow, words: &Words) -> Entry {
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
        let calendar = self.sources.calendar(&event.calendar_id);
        // An appointment in several calendars names all of them.
        let mut detail: Vec<String> = match row.calendar_ids.as_slice() {
            [] => calendar.map(|it| it.name.clone()).into_iter().collect(),
            ids => {
                let named = ids.iter().filter_map(|id| self.sources.calendar(id));
                named.map(|it| it.name.clone()).collect()
            }
        };
        detail.extend(
            event
                .location
                .clone()
                .filter(|place| !place.trim().is_empty()),
        );
        if event.cancelled {
            detail.push(words.own("calendar.cancelled"));
        }
        let own = ColorSources {
            label: event.color_label.clone(),
            native: event.color_hex.clone(),
            ..inside(calendar)
        };
        Entry {
            from,
            to,
            title,
            detail: one_line(&detail),
            color: shown_color(&own, &self.labels).hex,
            state: None,
            is_off: event.cancelled,
        }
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

    fn task(&self, row: &TaskRow, words: &Words) -> Entry {
        let shown = &self.window.tasks[row.task];
        let task = &shown.task;
        let list = self.sources.list(&task.list_id);
        let mut detail: Vec<String> = list.map(|it| it.name.clone()).into_iter().collect();
        detail.extend(shown.above.clone());
        if row.is_due {
            detail.push(words.own("calendar.due"));
        } else if let Some(day) = task.deadline_date {
            let by = key("views.week.taskChipDeadlineBadge").with("deadline", Slot::Day { day });
            detail.push(words.say(&by.into()));
        }
        let own = ColorSources {
            label: task.color_label.clone(),
            ..inside(list)
        };
        // A turn to come is not done yet, whatever the one is that stands there now.
        let state = match row.to_come {
            true => TaskStatus::Open,
            false => task.status,
        };
        Entry {
            from: row.time.map(time).unwrap_or_default(),
            to: row.end_time.map(time),
            title: task.title.clone(),
            detail: one_line(&detail),
            color: shown_color(&own, &self.labels).hex,
            state: Some(state),
            is_off: matches!(state, TaskStatus::Completed | TaskStatus::Cancelled),
        }
    }
}

fn inside(container: Option<&Listed>) -> ColorSources {
    ColorSources {
        container_label: container.and_then(|it| it.color_label.clone()),
        container_native: container.and_then(|it| it.color.as_ref().map(|it| it.hex.clone())),
        ..ColorSources::default()
    }
}

fn one_line(parts: &[String]) -> String {
    let lines = parts
        .iter()
        .map(|part| part.split_whitespace().collect::<Vec<_>>().join(" "));
    lines.collect::<Vec<_>>().join(" · ")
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
fn minute(at: u16) -> String {
    debug_assert!(at <= MINUTES_PER_DAY);
    format!("{:02}:{:02}", at / 60, at % 60)
}
