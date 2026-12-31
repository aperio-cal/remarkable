//! A day, or a time of day. Both are tapped, as typing is slow on this display.

use cal_core::message::{key, Slot};
use cal_core::view_days::{day_offers, other_period, view_days, DatedView};
use chrono::{Datelike, NaiveDate, NaiveTime, Timelike};
use serde_json::{json, Value};

use crate::screen::{Act, Block, Cell, Icon, Screen, Tab};
use crate::words::{own, Words};

const HOURS_BESIDE: usize = 6;
const DAYS_BESIDE: usize = 7;

/// How the calendar stands on this tablet.
#[derive(Clone, Copy)]
pub(crate) struct Around {
    pub today: NaiveDate,
    /// 0 = Sunday … 6 = Saturday.
    pub week_starts_on: u32,
    /// By how many minutes a time moves.
    pub time_step: u32,
}

/// What takes `value` for `field`, and is done with it.
fn take(field: &str, value: Value) -> Act {
    Act::Take {
        field: field.to_owned(),
        value,
    }
}

impl Around {
    /// The month `shown` is in, to take one of its days for `field`, which holds `taken`.
    pub fn day(
        &self,
        field: &str,
        shown: NaiveDate,
        taken: Option<NaiveDate>,
        words: &Words,
        screen: &mut Screen,
    ) {
        let turn = |back| Act::Turn {
            to: other_period(DatedView::Month, shown, back),
        };
        let month = own("pick.month")
            .with("month", key(format!("dates.months.{}", shown.month())))
            .with("year", shown.year().to_string());
        let there = Act::Turn {
            to: taken.unwrap_or(self.today),
        };
        screen.bar.push(vec![
            Tab::new(words.text("toolbar.prev"), turn(true)).icon(Icon::Back),
            Tab::new(words.say(&month.into()), there),
            Tab::new(words.text("toolbar.next"), turn(false)).icon(Icon::Next),
        ]);
        let grid = view_days(DatedView::MonthGrid, shown, self.week_starts_on);
        let days = || grid.first.iter_days().take_while(|day| *day <= grid.last);
        let names = days().take(DAYS_BESIDE).map(|day| {
            let day = day.weekday().to_string().to_lowercase();
            Cell {
                text: words.text(&format!("dialogs.task.recurrence.short.{day}")),
                ..Cell::default()
            }
        });
        let days = days().map(|day| Cell {
            text: day.day().to_string(),
            act: Some(take(field, json!(day))),
            taken: taken == Some(day),
            is_today: self.today == day,
            is_faint: day.month() != shown.month(),
        });
        screen.body.push(Block::Grid {
            label: String::new(),
            columns: DAYS_BESIDE,
            cells: names.chain(days).collect(),
        });
        for offer in day_offers(self.today, self.week_starts_on) {
            let name = json!(offer.name);
            let name = name.as_str().unwrap_or_default();
            let named = key(format!("dialogs.quickDate.{name}"))
                .with("date", Slot::Named { named: offer.day });
            screen.body.push(Block::Row {
                text: words.say(&named.into()),
                act: take(field, json!(offer.day)),
            });
        }
    }

    /// The hours and the minutes, for `field`, which holds `taken`. It is chosen with the
    /// minute.
    pub fn time(&self, field: &str, taken: Option<NaiveTime>, words: &Words, screen: &mut Screen) {
        let hour = taken.map(|time| time.hour());
        let minute = taken.map(|time| time.minute());
        let time = |hour, minute| json!(NaiveTime::from_hms_opt(hour, minute, 0));
        let hours = (0..24).map(|one| Cell {
            text: format!("{one:02}"),
            act: Some(Act::Set {
                field: field.to_owned(),
                value: time(one, minute.unwrap_or(0)),
            }),
            taken: hour == Some(one),
            ..Cell::default()
        });
        screen.body.push(Block::Grid {
            label: words.own("pick.hour"),
            columns: HOURS_BESIDE,
            cells: hours.collect(),
        });
        let mut minutes: Vec<u32> = (0..60).step_by(self.time_step as usize).collect();
        // One that lies between is there as well.
        minutes.extend(minute);
        minutes.sort_unstable();
        minutes.dedup();
        let columns = if minutes.len() > 13 { 10 } else { HOURS_BESIDE };
        let minutes = minutes.into_iter().map(|one| Cell {
            text: format!("{one:02}"),
            act: hour.map(|hour| take(field, time(hour, one))),
            taken: minute == Some(one),
            is_faint: hour.is_none(),
            ..Cell::default()
        });
        screen.body.push(Block::Grid {
            label: words.own("pick.minute"),
            columns,
            cells: minutes.collect(),
        });
    }
}

/// Empties `field`.
pub(crate) fn none(field: &str, text: String, screen: &mut Screen) {
    screen.button(text, take(field, Value::Null));
}
