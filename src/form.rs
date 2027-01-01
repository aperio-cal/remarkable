//! The form of an account, as its adapter declares it (`host_core::account_form`).

use cal_core::message::Message;
use serde::Deserialize;
use serde_json::{json, Map, Value};

use crate::engine::{Answer, Engine};
use crate::screen::{Act, Block, Choice, Input, Screen, Typed};
use crate::words::Words;

#[derive(Default, Deserialize)]
pub(crate) struct Form {
    /// Before the keys of its fields in their ids, so that what was typed into the form of one
    /// kind of account never turns up in the one of another.
    #[serde(skip)]
    within: String,
    notes: Vec<Message>,
    fields: Vec<Field>,
    /// The buttons its adapter offers besides the ones to test and to save.
    pub actions: Vec<Action>,
    /// Whether what it holds can be tried first.
    pub can_test: bool,
}

#[derive(Deserialize)]
pub(crate) struct Action {
    pub key: String,
    pub label: String,
    /// What it is called while it runs.
    busy_label: Option<String>,
    pub hint: Option<String>,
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

impl Form {
    /// The one `asked` names (`host_core::account_form::FormToOpen`), where there is one.
    pub fn open(asked: &Value, engine: &Engine, words: &Words) -> Answer<Option<Self>> {
        let whole = json!({ "form": asked, "lang": words.language });
        let form: Option<Self> = engine.ask("account_form", &whole)?;
        let kind = asked["adapter_kind"].as_str().unwrap_or_default();
        let within = format!("form.{kind}.");
        Ok(form.map(|form| Self { within, ..form }))
    }

    /// Keep what was typed.
    pub fn take(&mut self, typed: &Typed) {
        for (id, text) in typed {
            self.set(id, text.as_str().into());
        }
    }

    /// The field with this id holds `value`.
    pub fn set(&mut self, id: &str, value: Value) {
        let key = id.strip_prefix(&*self.within);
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

    /// The fields with these keys hold these values.
    pub fn fill(&mut self, values: Map<String, Value>) {
        for (key, value) in values {
            self.set(&format!("{}{key}", self.within), value);
        }
    }

    /// What the button `action` is called while it runs.
    pub fn busy_with(&self, action: &str) -> Option<String> {
        let action = self.actions.iter().find(|it| it.key == action)?;
        action.busy_label.clone()
    }

    pub fn show(&self, words: &Words, screen: &mut Screen) {
        for note in &self.notes {
            screen.text(words.say(note));
        }
        let fields = self.fields.iter();
        screen
            .body
            .extend(fields.map(|field| field.block(&self.within)));
    }
}

impl Field {
    fn block(&self, within: &str) -> Block {
        let id = format!("{within}{}", self.key);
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
