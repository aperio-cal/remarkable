//! A form that is written: of a task or of an appointment. [`crate::app`] knows what every one of
//! them does, and the forms what is in them.

use cal_core::message::Message;
use cal_core::question::Said;
use chrono::NaiveDate;
use serde_json::Value;

use crate::engine::{Answer, Engine};
use crate::errand::{Errand, Question};
use crate::pick::Choosing;
use crate::screen::{Act, Block, Choice, Screen, Typed};
use crate::words::Words;

pub(crate) trait Editor {
    /// The screen one came from.
    fn from(&self) -> &str;
    fn title(&self) -> &str;
    /// Whether something would be lost with it. `but_title`: its title is not.
    fn is_changed(&self, but_title: bool) -> bool;
    /// Keep what was typed into the fields that are to be seen.
    fn take(&mut self, typed: &Typed, words: &Words);
    fn choosing(&mut self) -> &mut Choosing;
    /// Go to where the value of `field` is chosen.
    fn choose(&mut self, field: String);
    /// What has to be fetched before `field` can be chosen.
    fn missing(&self, _field: &str, _words: &Words) -> Option<Errand> {
        None
    }
    /// `field` is to hold `value`. `said`: what was answered to its questions.
    fn set(
        &mut self,
        field: &str,
        value: Value,
        said: &Said,
        engine: &Engine,
        words: &Words,
    ) -> Answer<Turned>;
    /// How it is saved, or why it cannot be.
    fn save(&mut self, words: &Words) -> Result<Errand, Message>;
    /// How what it is of is deleted.
    fn delete(&self, words: &Words) -> Errand;
    fn screen(&self, words: &Words) -> Screen;
}

/// What came of a change.
pub(crate) enum Turned {
    /// It is so now. With what nobody would notice otherwise.
    Done(Message),
    /// It stays as it was, for this reason.
    Stays(Message),
    /// It has to know this first.
    Asks(Question),
    /// It has to be looked up first.
    Fetches(Errand),
}

impl Default for Turned {
    fn default() -> Self {
        Self::Done(Message::default())
    }
}

/// What something new is, for the day it is on so far.
pub(crate) fn what_is_new(is_event: bool, day: Option<NaiveDate>, words: &Words) -> Block {
    let event = words.text("dialogs.search.kindEvent");
    let task = words.text("dialogs.search.kindTask");
    Block::Choice {
        label: String::new(),
        several: false,
        options: vec![
            Choice::new(event, is_event, Act::NewEvent { day }),
            Choice::new(task, !is_event, Act::NewTask { day }),
        ],
    }
}

pub(crate) fn set(field: &str, value: Value) -> Act {
    Act::Set {
        field: field.to_owned(),
        value,
    }
}

pub(crate) fn choose(field: impl Into<String>) -> Option<Act> {
    Some(Act::Choose {
        field: field.into(),
    })
}
