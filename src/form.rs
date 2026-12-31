//! The form of an account, as its adapter declares it (`host_core::account_form`).

use cal_core::message::Message;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::screen::{Act, Block, Choice, Input, Screen, Typed};
use crate::words::Words;

#[derive(Default, Deserialize)]
pub(crate) struct Form {
    notes: Vec<Message>,
    fields: Vec<Field>,
}

#[derive(Deserialize)]
struct Field {
    key: String,
    kind: String,
    label: String,
    hint: Option<String>,
    options: Vec<FieldOption>,
    /// What it holds.
    value: Value,
}

#[derive(Deserialize)]
struct FieldOption {
    value: String,
    label: String,
}

/// Before the ids of its fields, which are its adapter's own.
const ID: &str = "form.";

impl Form {
    /// Keep what was typed.
    pub fn take(&mut self, typed: &Typed) {
        for (id, text) in typed {
            self.set(id, text.as_str().into());
        }
    }

    /// The field with this id holds `value`.
    pub fn set(&mut self, id: &str, value: Value) {
        let key = id.strip_prefix(ID);
        let mut fields = self.fields.iter_mut();
        if let Some(field) = fields.find(|field| Some(field.key.as_str()) == key) {
            field.value = value;
        }
    }

    /// What it holds, by the keys of its fields.
    pub fn values(&self) -> Map<String, Value> {
        let values = self.fields.iter();
        values
            .map(|field| (field.key.clone(), field.value.clone()))
            .collect()
    }

    pub fn show(&self, words: &Words, screen: &mut Screen) {
        for note in &self.notes {
            screen.text(words.say(note));
        }
        screen.body.extend(self.fields.iter().map(Field::block));
    }
}

impl Field {
    fn block(&self) -> Block {
        let id = format!("{ID}{}", self.key);
        let set = |value: Value| Act::Set {
            field: id.clone(),
            value,
        };
        let input = match self.kind.as_str() {
            "bool" => {
                let on = self.value == Value::Bool(true);
                return Block::Switch {
                    text: self.label.clone(),
                    on,
                    act: set((!on).into()),
                };
            }
            "choice" => {
                let options = self.options.iter().map(|option| {
                    let taken = self.value == option.value.as_str();
                    let act = set(option.value.as_str().into());
                    Choice::new(option.label.clone(), taken, act)
                });
                return Block::Choice {
                    label: self.label.clone(),
                    several: false,
                    options: options.collect(),
                };
            }
            "secret" => Input::Secret,
            "number" => Input::Number,
            _ => Input::Code,
        };
        let value = match &self.value {
            Value::String(text) => text.clone(),
            Value::Null => String::new(),
            other => other.to_string(),
        };
        Block::Field {
            id,
            label: self.label.clone(),
            hint: self.hint.clone(),
            value,
            input,
            act: None,
            button: None,
        }
    }
}
