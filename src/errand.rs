//! Something that goes over the network. It takes a while, and may have to ask before it goes on
//! (`cal_core::question`).

use cal_core::message::Message;
use serde::Deserialize;
use serde_json::{json, Map, Value};

use crate::app::App;
use crate::engine::{taken, Answer};
use crate::screen::{Act, Screen};
use crate::words::Words;

pub(crate) struct Errand {
    pub call: &'static str,
    pub arguments: Value,
    /// What is shown while it runs.
    pub busy: String,
    /// What to do with its answer.
    pub through: fn(&mut App, Answer<Value>),
    /// It asks: what was answered so far, and whether nothing is left to ask.
    pub said: Option<(Map<String, Value>, bool)>,
    /// What it wants to know now. Without a question it runs.
    pub question: Option<Question>,
}

/// How far it has come (`cal_core::question::Step`).
#[derive(Deserialize)]
#[serde(tag = "step", rename_all = "snake_case")]
enum Step {
    Ask(Question),
    Ready,
    Refused { why: Message },
    Done(Value),
}

/// A question, as much as is shown of it.
#[derive(Deserialize)]
pub(crate) struct Question {
    id: String,
    title: Message,
    text: Message,
    choices: Vec<Choice>,
    leave: Option<Message>,
    left: Option<Message>,
}

#[derive(Deserialize)]
struct Choice {
    id: String,
    label: Message,
}

/// What came of an answer of its call.
pub(crate) enum Come {
    /// Shown as it is, or started again.
    On(Errand),
    /// It stopped before it did anything, for this reason.
    Stopped(Message),
    Through(fn(&mut App, Answer<Value>), Answer<Value>),
}

impl Errand {
    pub fn arguments(&self) -> Value {
        let mut arguments = self.arguments.clone();
        if let Some((answers, go)) = &self.said {
            arguments["said"] = json!({ "answers": answers, "go": go });
        }
        arguments
    }

    /// Its call answered.
    pub fn came(mut self, answer: Answer<Value>) -> Come {
        let Some((_, go)) = &mut self.said else {
            return Come::Through(self.through, answer);
        };
        match answer.and_then(taken) {
            Ok(Step::Ask(question)) => {
                self.question = Some(question);
                Come::On(self)
            }
            Ok(Step::Ready) => {
                *go = true;
                Come::On(self)
            }
            Ok(Step::Refused { why }) => Come::Stopped(why),
            Ok(Step::Done(done)) => Come::Through(self.through, Ok(done)),
            Err(failure) => Come::Through(self.through, Err(failure)),
        }
    }

    /// The open question is answered with `choice`, or left with `None`.
    pub fn answered(mut self, choice: Option<String>) -> Come {
        let (Some(question), Some((answers, _))) = (self.question.take(), &mut self.said) else {
            return Come::On(self);
        };
        match choice {
            Some(choice) => {
                answers.insert(question.id, choice.into());
                Come::On(self)
            }
            None => Come::Stopped(question.left.unwrap_or_default()),
        }
    }
}

impl Question {
    /// Whether what was typed may go.
    pub fn to_discard() -> Self {
        let question = json!(cal_core::question::Sure::to_discard());
        serde_json::from_value(question).expect("the core's questions are read so")
    }

    /// Asked on the screen `from`.
    pub fn screen(&self, from: &str, words: &Words) -> Screen {
        let mut screen = Screen {
            name: format!("{from}/question"),
            title: words.say(&self.title),
            ..Screen::default()
        };
        screen.text(words.say(&self.text));
        for choice in &self.choices {
            let act = Act::Answer {
                choice: Some(choice.id.clone()),
            };
            screen.button(words.say(&choice.label), act);
        }
        let leave = match &self.leave {
            Some(leave) => words.say(leave),
            None => words.text("dialogs.cancel"),
        };
        screen.button(leave, Act::Answer { choice: None });
        screen
    }
}
