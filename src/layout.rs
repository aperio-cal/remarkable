//! How the days of the calendar are laid out on this tablet: as a list or on a grid of hours.

use cal_core::calendar_window::{InOrder, WindowDay};
use cal_core::day_grid::{day_grid, DayWindow, GridItem, GridPlacement};
use cal_core::message::key;
use cal_core::settings::{DayViewMode, Settings};
use chrono::{Datelike, NaiveTime, Timelike};
use serde::{Deserialize, Serialize};

use crate::calendar::{minute, Calendar};
use crate::screen::{Act, Block, Choice, DayOfHours, Entry, Hour, Placed, Screen, View};
use crate::words::Words;

/// Holds how they were laid out last.
pub(crate) const FILE: &str = "layout.json";

/// Shown where you did not choose any hours: the whole day has no room on a page. What lies
/// outside stands above and below.
const HOURS: DayWindow = DayWindow {
    start_min: 7 * 60,
    end_min: 22 * 60,
};
const WHOLE_DAY: (u32, u32) = (0, 24 * 60);

/// Nothing on the grid is lower than this part of it, or it could not be read.
const LINES: i32 = 25;

/// So many of a week stand above and below its hours on each day.
const MOST: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    day: DayViewMode,
    week: DayViewMode,
    /// The tablet is held sideways for the hours of a week.
    is_turned: bool,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            day: DayViewMode::List,
            week: DayViewMode::Grid,
            is_turned: false,
        }
    }
}

impl Layout {
    pub fn is_grid(self, view: View) -> bool {
        let mode = match view {
            View::Day => self.day,
            View::Week => self.week,
        };
        mode == DayViewMode::Grid
    }

    pub fn is_turned(self, view: View) -> bool {
        view == View::Week && self.is_grid(view) && self.is_turned
    }

    /// To choose another one.
    pub fn show(self, words: &Words, screen: &mut Screen) {
        let to = |text, layout| Choice::new(text, layout == self, Act::LayOut { layout });
        let modes = [(DayViewMode::List, "list"), (DayViewMode::Grid, "grid")];
        let of = |with: fn(Self, DayViewMode) -> Self| {
            modes.map(|(mode, name)| {
                let text = words.text(&format!("toolbar.dayViewMode.{name}"));
                to(text, with(self, mode))
            })
        };
        let day = of(|layout, day| Self { day, ..layout });
        screen.choice(words.text("toolbar.views.day"), day);
        let week = of(|layout, week| Self { week, ..layout });
        screen.choice(words.text("toolbar.views.week"), week);
        if self.is_grid(View::Week) {
            let ways = [(false, "look.upright"), (true, "look.sideways")];
            let ways = ways.map(|(is_turned, name)| {
                let layout = Self { is_turned, ..self };
                to(words.own(name), layout)
            });
            screen.choice(words.own("look.weekGrid"), ways);
        }
    }
}

/// The hours that are shown.
fn hours(settings: &Settings) -> DayWindow {
    match (settings.day_start_min, settings.day_end_min) {
        WHOLE_DAY => HOURS,
        (start, end) => DayWindow {
            start_min: start as i32,
            end_min: end as i32,
        },
    }
}

impl Calendar {
    /// The days beside each other, with their hours one below the other.
    pub(crate) fn hours(&self, words: &Words) -> Block {
        let window = hours(&self.shelf.settings);
        let (first, last) = (window.start_min, window.end_min);
        let full = (first..=last).filter(|minute| minute % 60 == 0);
        let hours = full.map(|at| Hour {
            text: minute(at as u16),
            at: f64::from(at - first) / f64::from(last - first),
        });
        let days = self.days.iter().map(|day| {
            let name = day.weekday().to_string().to_lowercase();
            let name = words.text(&format!("dialogs.task.recurrence.short.{name}"));
            let act = Act::Show {
                view: View::Day,
                day: Some(*day),
            };
            let mut shown = DayOfHours {
                text: format!("{name} {}", day.day()),
                is_today: *day == words.today(),
                act: act.clone(),
                above: Vec::new(),
                within: Vec::new(),
                below: Vec::new(),
            };
            if let Some(held) = self.window.days.iter().find(|held| held.day == *day) {
                self.place(held, window, words, &mut shown);
            }
            // The day itself has all of them.
            if self.view == View::Week {
                cut(&mut shown.above, &act, words);
                cut(&mut shown.below, &act, words);
            }
            shown
        });
        Block::Hours {
            hours: hours.collect(),
            days: days.collect(),
        }
    }

    /// Put what stands on `day` where it belongs.
    fn place(&self, day: &WindowDay, window: DayWindow, words: &Words, shown: &mut DayOfHours) {
        let mut timed = Vec::new();
        for one in &day.in_order {
            match one {
                InOrder::Row(at) => {
                    let row = &day.rows[*at];
                    let entry = self.event(row, words);
                    if self.is_all_day(row) {
                        shown.above.push(whole_day(entry));
                    } else {
                        timed.push((row.from_minute.into(), row.to_minute.into(), entry));
                    }
                }
                InOrder::Task(at) => {
                    let row = &day.tasks[*at];
                    let from = row.time.map_or(0, minutes);
                    let to = row.end_time.map_or(from, minutes);
                    timed.push((from, to, self.entry(row, words)));
                }
            }
        }
        let spans = timed.iter().map(|(from, to, _)| GridItem::Span {
            start_min: *from,
            end_min: *to,
        });
        let slots = day_grid(&spans.collect::<Vec<_>>(), window);
        let mut within = Vec::new();
        for ((from, to, entry), slot) in timed.into_iter().zip(slots) {
            // The box is ticked off on the list: there is no room for a finger here.
            let press = None;
            let entry = Entry { press, ..entry };
            match slot.placement {
                GridPlacement::Before => shown.above.push(entry),
                GridPlacement::After => shown.below.push(entry),
                GridPlacement::In => within.push((from, to, entry)),
            }
        }
        let untimed = day.tasks.iter().filter(|task| task.time.is_none());
        let untimed = untimed.map(|task| whole_day(self.entry(task, words)));
        shown.above.extend(untimed);

        // Beside each other also where only what they say needs the room.
        let (first, last) = (window.start_min, window.end_min);
        let spans = within.iter().map(|(from, to, _)| {
            let from = *from.max(&first);
            let to = (*to.min(&last)).max(from + (last - first) / LINES);
            let over = (to - last).max(0);
            GridItem::Span {
                start_min: from - over,
                end_min: to - over,
            }
        });
        let slots = day_grid(&spans.collect::<Vec<_>>(), window);
        let placed = within.into_iter().zip(slots);
        shown
            .within
            .extend(placed.map(|((.., entry), slot)| Placed {
                top: slot.top_fraction,
                height: slot.height_fraction,
                column: slot.column_index,
                columns: slot.column_count,
                entry,
            }));
    }
}

/// It stands above the hours, which says that it has none.
fn whole_day(entry: Entry) -> Entry {
    Entry {
        from: None,
        press: None,
        ..entry
    }
}

/// Leave no more than there is room for, and say how many more there are.
fn cut(entries: &mut Vec<Entry>, act: &Act, words: &Words) {
    if entries.len() <= MOST {
        return;
    }
    let more = entries.len() - (MOST - 1);
    entries.truncate(MOST - 1);
    let more = key("views.month.moreEvents").with("count", more as u32);
    entries.push(Entry {
        title: words.say(&more.into()),
        act: Some(act.clone()),
        ..Entry::default()
    });
}

fn minutes(at: NaiveTime) -> i32 {
    (at.hour() * 60 + at.minute()) as i32
}
