//! What is on the screen, and what a tap on it does. The app describes it whole; the interface on
//! the tablet (`ui/`) and the text on a computer (`src/text.rs`) only draw it.

use std::collections::BTreeMap;

use cal_core::task_grouping::TaskGroupBy;
use cal_core::visibility::SourceKind;
use cal_core::TaskStatus;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Everything that is to be seen.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Screen {
    /// Which one it is. What was typed and the page stay while it is the same.
    pub name: String,
    pub title: String,
    /// The way back, on a screen that has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub back: Option<Back>,
    /// What is always in sight, beside each other, with a line between one group and the next.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bar: Vec<Vec<Tab>>,
    pub body: Vec<Block>,
    /// What is going on or went wrong, in sight on every page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notice: Option<String>,
    /// Where the interface puts a picture of it, for whoever cannot look at the tablet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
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
    },
    /// One of several.
    Choice {
        label: String,
        options: Vec<Choice>,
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
    pub taken: bool,
    pub act: Act,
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
    /// What is not looked at every day.
    OpenMenu,
    /// What of the calendars and lists is shown.
    OpenSources,
    /// Show it from now on, or hide it.
    ShowSource {
        kind: SourceKind,
        id: String,
        shown: bool,
    },
    /// Look for time zones by what is typed.
    FindZone,
    /// The tablet is in this time zone.
    TakeZone { zone: String },
    /// Choose another one.
    ChangeZone,
    /// To the form that joins the sync.
    OpenJoin,
    /// The dataset is at a place of this kind.
    JoinKind { kind: String },
    /// The field of the open form holds this.
    Set { field: String, value: Value },
    /// Join it, as the form says.
    Join,
    /// Get and send what is new now.
    SyncNow,
    /// Answer the open question so; `None` leaves everything as it is.
    Answer { choice: Option<String> },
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

impl Screen {
    /// Names what comes next.
    pub fn heading(&mut self, text: String, act: Option<Act>) {
        self.body.push(Block::Heading {
            text,
            act,
            folded: None,
            depth: 0,
        });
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
