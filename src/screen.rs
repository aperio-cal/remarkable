//! What is on the screen, and what a tap on it does. The app describes it whole; the interface on
//! the tablet (`ui/`) and the text on a computer (`src/text.rs`) only draw it.

use std::collections::BTreeMap;

use cal_core::task_grouping::TaskGroupBy;
use cal_core::visibility::SourceKind;
use cal_core::TaskStatus;
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use crate::accounts::OfAccounts;
pub use crate::check_in::OfCheckIn;
pub use crate::layout::Layout;
pub use crate::settings::{Change, Setting};
pub use crate::syncing::{OfSync, Part};

/// Everything that is to be seen.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Screen {
    /// Which one it is. What was typed and the page stay while it is the same. One that was
    /// opened from another is named after it ("tasks/task"): back there its page is the same.
    pub name: String,
    pub title: String,
    /// The way back, on a screen that has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub back: Option<Back>,
    /// What one does here most, in sight on every page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<Tab>,
    /// What is always in sight, beside each other, with a line between one group and the next.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bar: Vec<Vec<Tab>>,
    pub body: Vec<Block>,
    /// What is going on or went wrong, in sight on every page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notice: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Back {
    pub text: String,
    pub act: Act,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Tab {
    pub text: String,
    pub act: Act,
    /// It is what is shown.
    pub taken: bool,
    /// Drawn in place of the text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<Icon>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Icon {
    Back,
    Next,
    New,
}

/// One below the other.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Block {
    Text {
        text: String,
    },
    /// Names what is below it, and never stands alone at the end of a page.
    Heading {
        text: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        act: Option<Act>,
        /// Whether what is below it is hidden, for one that can hide it.
        #[serde(skip_serializing_if = "Option::is_none")]
        folded: Option<bool>,
        /// How many it is below.
        depth: usize,
    },
    /// An appointment or a task.
    Entry(Entry),
    /// A line to type in. Its `id` names what is in it when something is tapped.
    Field {
        id: String,
        label: String,
        /// What is said under it.
        #[serde(skip_serializing_if = "Option::is_none")]
        hint: Option<String>,
        value: String,
        input: Input,
        /// What its key for "done" does; without one it only puts the keyboard away.
        #[serde(skip_serializing_if = "Option::is_none")]
        act: Option<Act>,
        /// Stands beside it and does the same, where that is something to press.
        #[serde(skip_serializing_if = "Option::is_none")]
        button: Option<String>,
    },
    /// Something with a value that is chosen on a screen of its own.
    Line {
        label: String,
        value: String,
        /// What is said under it.
        #[serde(skip_serializing_if = "Option::is_none")]
        hint: Option<String>,
        /// Without one it stays what it is.
        #[serde(skip_serializing_if = "Option::is_none")]
        act: Option<Act>,
    },
    /// One of several, or any number of them.
    Choice {
        label: String,
        several: bool,
        options: Vec<Choice>,
    },
    /// What one finds by its place, as a day in its month.
    Grid {
        label: String,
        columns: usize,
        cells: Vec<Cell>,
    },
    /// Days beside each other, with their hours one below the other. The last on its screen: it
    /// takes the room that is left.
    Hours {
        hours: Vec<Hour>,
        days: Vec<DayOfHours>,
    },
    /// On or off.
    Switch {
        text: String,
        on: bool,
        act: Act,
    },
    /// A line of a list that can be tapped.
    Row {
        text: String,
        act: Act,
    },
    Button {
        text: String,
        act: Act,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Choice {
    pub text: String,
    /// `#rrggbb`, shown beside the text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    pub taken: bool,
    pub act: Act,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Cell {
    pub text: String,
    /// Without one it only names what is below it, or cannot be taken now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub act: Option<Act>,
    pub taken: bool,
    pub is_today: bool,
    /// It belongs to what comes before or after.
    pub is_faint: bool,
}

/// An hour that is named beside the days.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Hour {
    pub text: String,
    /// How far down it is, from 0 to 1.
    pub at: f64,
}

/// A day and what stands on it, as it is read.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DayOfHours {
    pub text: String,
    pub is_today: bool,
    /// What a tap on its name does.
    pub act: Act,
    /// What has no hour, and what is over before the first one that is shown.
    pub above: Vec<Entry>,
    pub within: Vec<Placed>,
    /// What begins after the last one.
    pub below: Vec<Entry>,
}

/// Where an entry stands among the hours, in parts of their height.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Placed {
    pub top: f64,
    pub height: f64,
    /// Those at the same time share the width of the day. This is which one it is, from 0.
    pub column: usize,
    pub columns: usize,
    pub entry: Entry,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Entry {
    /// When it begins, or that it takes the whole day; empty for one without a time. `None`
    /// where no times are shown at all.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    pub title: String,
    /// Where it is kept, and what else there is to say, one after the other.
    pub detail: Vec<String>,
    /// `#rrggbb`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// How far a task is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<TaskStatus>,
    /// What a tap on it does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub act: Option<Act>,
    /// What a tap on the box of a task does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub press: Option<Act>,
    /// Its box was tapped, and what comes of it is not known yet.
    pub is_pressed: bool,
    /// It does not take place, or is done: struck through.
    pub is_off: bool,
    /// How many it is below.
    pub depth: usize,
}

/// What is typed into a field.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Input {
    #[default]
    Text,
    /// Any number of lines.
    Long,
    /// An address or a name for a machine: nothing is to be corrected or begun with a capital.
    Code,
    Number,
    /// Nobody who looks on is to read it.
    Secret,
}

/// What a tap asks for. The interface gets it with the screen and sends it back as it is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Act {
    /// The calendar: this view of this day, or of today.
    Show { view: View, day: Option<NaiveDate> },
    /// The task list.
    OpenTasks,
    /// Group it so from now on.
    GroupTasks { by: TaskGroupBy },
    /// Hide what is below this heading of it, or show it again.
    Fold { group: String },
    /// Tick this task off, or whatever else its box does (Settings → Tasks).
    Press { task: String },
    /// Write a new task, for this day.
    NewTask { day: Option<NaiveDate> },
    /// Look at this task, and change it.
    OpenTask { task: String },
    /// Write a new appointment, for this day.
    NewEvent { day: Option<NaiveDate> },
    /// Look at this appointment, and change it.
    OpenEvent {
        id: String,
        calendar: String,
        /// When it takes place, where it is one of a series, or a birthday.
        at: Option<DateTime<Utc>>,
    },
    /// To where the value of this field is chosen.
    Choose { field: String },
    /// Show the month this day is in.
    Turn { to: NaiveDate },
    /// What is not looked at every day.
    OpenMenu,
    /// How the calendar is laid out, and which calendars and lists are shown.
    OpenLook,
    /// Lay it out so from now on.
    LayOut { layout: Layout },
    /// Show this calendar or list from now on, or hide it.
    ShowSource {
        kind: SourceKind,
        id: String,
        shown: bool,
    },
    /// Look for time zones by the city that is typed.
    FindZone,
    /// What is set for all devices alike.
    OpenSettings,
    /// This one of it, which has a screen of its own.
    OpenSetting { setting: Setting },
    /// Set it so from now on.
    Change { change: Change },
    /// The tablet is in this time zone.
    TakeZone { zone: String },
    /// Choose another one.
    ChangeZone,
    /// The accounts.
    OpenAccounts,
    /// Something with one of them.
    Accounts { of: OfAccounts },
    /// How this tablet syncs.
    OpenSyncing,
    /// Something with that.
    Syncing { of: OfSync },
    /// What a day was like, or the points for that.
    CheckIn { of: OfCheckIn },
    /// To the form that joins the sync.
    OpenJoin,
    /// The open form is to be for an account, or a place, of this kind.
    TakeKind { kind: String },
    /// The field of the open form holds this.
    Set { field: String, value: Value },
    /// The same, and it was chosen with that.
    Take { field: String, value: Value },
    /// Keep what the open form says.
    Save,
    /// Delete what the open form is of.
    Delete,
    /// Join it, as the form says.
    Join,
    /// Get and send what is new now.
    SyncNow,
    /// Answer the question of this id so; `None` leaves everything as it is.
    Answer {
        question: String,
        choice: Option<String>,
    },
    /// To where one came from.
    Back,
}

/// How much of the calendar is seen at once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum View {
    #[default]
    Day,
    Week,
}

/// What the interface sends.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sent {
    /// It is there, and the tablet is set to this language ("de_DE").
    Hello { language: String },
    /// Something was tapped, with what is in the fields.
    Tapped {
        act: Act,
        #[serde(default)]
        typed: Typed,
    },
}

/// What is in the fields, by their ids.
pub type Typed = BTreeMap<String, String>;

impl Tab {
    pub fn new(text: String, act: Act) -> Self {
        Self {
            text,
            act,
            taken: false,
            icon: None,
        }
    }

    pub fn taken(self, taken: bool) -> Self {
        Self { taken, ..self }
    }

    pub fn icon(self, icon: Icon) -> Self {
        let icon = Some(icon);
        Self { icon, ..self }
    }
}

impl Choice {
    pub fn new(text: String, taken: bool, act: Act) -> Self {
        Self {
            text,
            color: None,
            taken,
            act,
        }
    }
}

impl DayOfHours {
    /// Everything on it, one after the other.
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        let within = self.within.iter().map(|placed| &placed.entry);
        self.above.iter().chain(within).chain(&self.below)
    }
}

impl Screen {
    /// Everything on it that can be tapped, from the top: the field it is, and what it does.
    pub fn to_tap(&self) -> Vec<(Option<&String>, Option<&Act>)> {
        let mut all: Vec<(Option<&String>, Option<&Act>)> = Vec::new();
        all.extend(self.back.iter().map(|back| (None, Some(&back.act))));
        let bar = self.action.iter().chain(self.bar.iter().flatten());
        all.extend(bar.map(|tab| (None, Some(&tab.act))));
        for block in &self.body {
            match block {
                Block::Text { .. } => {}
                Block::Heading { act, .. } => all.extend(act.iter().map(|act| (None, Some(act)))),
                Block::Entry(entry) => {
                    let acts = entry.press.iter().chain(&entry.act);
                    all.extend(acts.map(|act| (None, Some(act))));
                }
                Block::Hours { days, .. } => {
                    for day in days {
                        let name = (days.len() > 1).then_some(&day.act);
                        let entries = day.entries();
                        let acts = entries.flat_map(|entry| entry.press.iter().chain(&entry.act));
                        all.extend(name.into_iter().chain(acts).map(|act| (None, Some(act))));
                    }
                }
                Block::Line { act, .. } => all.extend(act.iter().map(|act| (None, Some(act)))),
                Block::Grid { cells, .. } => {
                    let acts = cells.iter().filter_map(|cell| cell.act.as_ref());
                    all.extend(acts.map(|act| (None, Some(act))));
                }
                Block::Field { id, act, .. } => all.push((Some(id), act.as_ref())),
                Block::Row { act, .. } | Block::Button { act, .. } | Block::Switch { act, .. } => {
                    all.push((None, Some(act)));
                }
                Block::Choice { options, .. } => {
                    all.extend(options.iter().map(|option| (None, Some(&option.act))));
                }
            }
        }
        all
    }

    /// Whether something on it does `act`.
    pub fn offers(&self, act: &Act) -> bool {
        self.to_tap().iter().any(|(_, one)| *one == Some(act))
    }

    /// Names what comes next.
    pub fn heading(&mut self, text: String, act: Option<Act>) {
        self.body.push(Block::Heading {
            text,
            act,
            folded: None,
            depth: 0,
        });
    }

    pub fn line(&mut self, label: String, value: String, act: Option<Act>) {
        self.body.push(Block::Line {
            label,
            value,
            hint: None,
            act,
        });
    }

    /// Fields for a whole number, or a line of text, that only take what is typed.
    pub fn field(&mut self, id: &str, label: String, value: String, input: Input) {
        self.body.push(Block::Field {
            id: id.to_owned(),
            label,
            hint: None,
            value,
            input,
            act: None,
            button: None,
        });
    }

    /// One of `options`: what it is called, what it is taken as, and whether it is.
    pub fn choice(&mut self, label: String, options: impl IntoIterator<Item = Choice>) {
        self.body.push(Block::Choice {
            label,
            several: false,
            options: options.into_iter().collect(),
        });
    }

    /// Whether what is typed into the field `id` is on it.
    pub fn has_field(&self, id: &str) -> bool {
        let is_it = |block: &Block| matches!(block, Block::Field { id: one, .. } if one == id);
        self.body.iter().any(is_it)
    }

    pub fn button(&mut self, text: String, act: Act) {
        self.body.push(Block::Button { text, act });
    }

    pub fn text(&mut self, text: String) {
        if !text.is_empty() {
            self.body.push(Block::Text { text });
        }
    }
}
