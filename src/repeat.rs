//! The fields a repeat has wherever it is, of a task or of an appointment.

use cal_core::message::{key, Slot};
use cal_core::task_repeat::{EndOffered, FrequencyOffered, RepeatEnds};
use cal_core::{RecurrenceFrequency, Weekday};
use chrono::NaiveDate;
use serde_json::{json, Value};

use crate::editor::{choose, set};
use crate::screen::{Block, Choice, Input, Screen};
use crate::words::Words;

/// So many turns can be asked for.
pub(crate) const MOST_TURNS: u32 = 9999;
const WEEKDAYS: [Weekday; 7] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
    Weekday::Saturday,
    Weekday::Sunday,
];

pub(crate) struct RepeatFields<'a> {
    /// The texts are below it.
    pub of: &'static str,
    pub words: &'a Words,
}

/// When it ends.
pub(crate) struct Ends<'a> {
    pub offered: &'a [EndOffered],
    pub taken: RepeatEnds,
    pub count: u32,
    pub until: Option<NaiveDate>,
    pub until_label: String,
}

impl RepeatFields<'_> {
    fn text(&self, name: &str) -> String {
        self.words.text(&format!("{}.recurrence.{name}", self.of))
    }

    /// What is not kept there cannot be chosen; what it has stays to be read.
    pub fn frequencies(
        &self,
        offered: &[FrequencyOffered],
        taken: Option<RecurrenceFrequency>,
        screen: &mut Screen,
    ) {
        let none = set("repeat.frequency", Value::Null);
        let none = Choice::new(self.text("none"), taken.is_none(), none);
        let offered = offered.iter();
        let offered = offered
            .filter(|one| one.kept || taken == Some(one.frequency))
            .map(|one| {
                let act = set("repeat.frequency", json!(one.frequency));
                let is_it = taken == Some(one.frequency);
                Choice::new(self.text(frequency_word(one.frequency)), is_it, act)
            });
        screen.choice(String::new(), std::iter::once(none).chain(offered));
    }

    /// Every how many of its days, weeks and so on. `kept`: it can be another.
    pub fn interval(
        &self,
        of: RecurrenceFrequency,
        value: u32,
        kept: bool,
        hint: Option<String>,
        screen: &mut Screen,
    ) {
        let unit = json!(of);
        let unit = unit.as_str().unwrap_or_default().to_uppercase();
        let unit = key(format!("{}.recurrence.unit.{unit}", self.of));
        let label = key(format!("{}.recurrence.intervalLabel", self.of)).with("unit", unit);
        let label = self.words.say(&label.into());
        let value = value.to_string();
        screen.body.push(match kept {
            true => Block::Field {
                id: "repeat.interval".into(),
                label,
                hint,
                value,
                input: Input::Number,
                act: None,
                button: None,
            },
            false => Block::Line {
                label,
                value,
                hint,
                act: None,
            },
        });
    }

    pub fn weekdays(&self, taken: &[Weekday], screen: &mut Screen) {
        let days = WEEKDAYS.map(|day| {
            let is_on = taken.contains(&day);
            let mut then = taken.to_vec();
            match is_on {
                true => then.retain(|one| *one != day),
                false => then.push(day),
            }
            let name = self.text(&format!("short.{}", &day.word()[..3]));
            Choice::new(name, is_on, set("repeat.weekdays", json!(then)))
        });
        screen.body.push(Block::Choice {
            label: self.text("weekdays"),
            several: true,
            options: days.into(),
        });
    }

    pub fn ends(&self, ends: &Ends<'_>, screen: &mut Screen) {
        let offered = ends.offered.iter();
        let offered = offered
            .filter(|one| one.kept || one.ends == ends.taken)
            .map(|one| {
                let name = self.text(match one.ends {
                    RepeatEnds::Never => "end.never",
                    RepeatEnds::After => "end.count",
                    RepeatEnds::OnDate => "end.until",
                });
                let act = set("repeat.ends", json!(one.ends));
                Choice::new(name, one.ends == ends.taken, act)
            });
        screen.choice(self.text("endLabel"), offered);
        let mut kept = ends.offered.iter().filter(|one| one.kept);
        let is_kept = kept.any(|one| one.ends == ends.taken);
        let count = ends.count.to_string();
        match (ends.taken, is_kept) {
            (RepeatEnds::Never, _) => {}
            (RepeatEnds::After, true) => {
                screen.field(
                    "repeat.count",
                    self.text("countLabel"),
                    count,
                    Input::Number,
                );
            }
            (RepeatEnds::After, false) => screen.line(self.text("countLabel"), count, None),
            (RepeatEnds::OnDate, kept) => {
                let day = ends.until.map(|day| Slot::NamedDate { named_date: day });
                let day = day.map_or(String::new(), |day| self.words.slot(day));
                let act = choose("repeat.until").filter(|_| kept);
                screen.line(ends.until_label.clone(), day, act);
            }
        }
    }
}

pub(crate) fn frequency_word(frequency: RecurrenceFrequency) -> &'static str {
    match frequency {
        RecurrenceFrequency::Daily => "daily",
        RecurrenceFrequency::Weekly => "weekly",
        RecurrenceFrequency::Monthly => "monthly",
        RecurrenceFrequency::Yearly => "yearly",
    }
}
