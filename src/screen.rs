//! What is on the screen, and what a tap on it does. The app describes it whole; the interface on
//! the tablet (`ui/`) and the text on a computer (`src/text.rs`) only draw it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Everything that is to be seen.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Screen {
    /// Which one it is. What was typed and the page stay while it is the same.
    pub name: &'static str,
    pub title: String,
    /// The way back, on a screen that has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub back: Option<Back>,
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

/// One below the other.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Block {
    Text {
        text: String,
    },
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

impl Screen {
    pub fn button(&mut self, text: String, act: Act) {
        self.body.push(Block::Button { text, act });
    }

    pub fn text(&mut self, text: String) {
        if !text.is_empty() {
            self.body.push(Block::Text { text });
        }
    }
}
