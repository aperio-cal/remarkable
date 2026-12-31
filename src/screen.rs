//! What is on the screen, and what a tap on it does. The app describes it whole; the interface on
//! the tablet (`ui/`) and the text on a computer (`src/text.rs`) only draw it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Everything that is to be seen.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Screen {
    /// Which one it is. What was typed and the page stay while it is the same.
    pub name: &'static str,
    pub title: String,
    pub body: Vec<Block>,
    /// Where the interface puts a picture of it, for whoever cannot look at the tablet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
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
        id: &'static str,
        label: String,
        value: String,
        /// What its key for "done" does.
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
