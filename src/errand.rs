//! Something that goes over the network. It takes a while, and may have to ask before it goes on
//! (`cal_core::question`).

use cal_core::message::Message;
use cal_core::question::{Answers, Said};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::app::App;
use crate::engine::{taken, Answer};
use crate::screen::{Act, Screen};
use crate::words::{own, Words};

type Through = fn(&mut App, Answer<Value>);

const KEEP_SECRETS: &str = "keep_secrets";

pub(crate) struct Errand {
    pub call: &'static str,
    arguments: Value,
    /// What is shown while it runs.
    pub busy: String,
    /// What to do with its answer.
    through: Through,
    asks: Option<Asks>,
    /// Everything else goes on meanwhile.
    pub is_beside: bool,
    /// What it wants to know now. Without a question it runs.
    pub question: Option<Question>,
}

/// It may have to ask.
#[derive(Default)]
struct Asks {
    said: Said,
    /// The argument the answers are a part of; without one they are an argument themselves.
    within: Option<&'static str>,
    /// It goes on as well where its question is left without an answer.
    goes_on: bool,
}

/// How far something has come (`cal_core::question::Step`).
#[derive(Deserialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub(crate) enum Step {
    Ask(Question),
    Ready,
    Refused { why: Message },
    Done(Value),
}

/// A question, as much as is shown of it.
#[derive(Deserialize)]
pub(crate) struct Question {
    pub id: String,
    title: Message,
    text: Message,
    choices: Vec<Choice>,
    leave: Option<Message>,
    /// What is said once it was left without an answer.
    pub left: Option<Message>,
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
    /// Somebody left its question without an answer.
    Left(Message),
    /// It stopped before it did anything, for this reason.
    Refused(Message),
    Through(Through, Answer<Value>),
}

impl Errand {
    pub fn new(call: &'static str, arguments: Value, busy: String, through: Through) -> Self {
        Self {
            call,
            arguments,
            busy,
            through,
            asks: None,
            is_beside: false,
            question: None,
        }
    }

    /// Whether a password comes here with it, or what an account of another device is used with.
    pub fn brings_secrets(&self) -> bool {
        matches!(
            self.call,
            "choose_sync_place"
                | "save_account"
                | "set_account_secret"
                | "enable_sync_encryption"
                | "answer_sync_question"
        )
    }

    /// Something that is only read, and that nobody has to wait for.
    pub fn beside(self) -> Self {
        Self {
            is_beside: true,
            ..self
        }
    }

    /// It may have to ask before it goes on.
    pub fn asks(self) -> Self {
        let asks = Some(Asks::default());
        Self { asks, ..self }
    }

    /// The same, where the answers are a part of the argument `within`.
    pub fn asks_in(self, within: &'static str) -> Self {
        let asks = Asks {
            within: Some(within),
            ..Asks::default()
        };
        Self {
            asks: Some(asks),
            ..self
        }
    }

    /// It begins with this question. `goes_on`: also where that is left without an answer.
    pub fn begins_with(self, question: Question, goes_on: bool) -> Self {
        let asks = Asks {
            goes_on,
            ..self.asks.unwrap_or_default()
        };
        Self {
            asks: Some(asks),
            question: Some(question),
            ..self
        }
    }

    pub fn arguments(&self) -> Value {
        let mut arguments = self.arguments.clone();
        if let Some(Asks { said, within, .. }) = &self.asks {
            let Said { answers, go } = said;
            let at = match within {
                Some(within) => &mut arguments[*within],
                None => &mut arguments["said"],
            };
            at["answers"] = json!(answers);
            at["go"] = json!(go);
        }
        arguments
    }

    /// Its call answered.
    pub fn came(mut self, answer: Answer<Value>) -> Come {
        let Some(asks) = &mut self.asks else {
            return Come::Through(self.through, answer);
        };
        match answer.and_then(taken) {
            Ok(Step::Ask(question)) => {
                self.question = Some(question);
                Come::On(self)
            }
            Ok(Step::Ready) => {
                asks.said.go = true;
                Come::On(self)
            }
            Ok(Step::Refused { why }) => Come::Refused(why),
            Ok(Step::Done(done)) => Come::Through(self.through, Ok(done)),
            Err(failure) => Come::Through(self.through, Err(failure)),
        }
    }

    /// The open question is answered with `choice`, or left with `None`.
    pub fn answered(mut self, choice: Option<String>) -> Come {
        let (Some(question), Some(asks)) = (self.question.take(), &mut self.asks) else {
            return Come::On(self);
        };
        let goes_on = std::mem::take(&mut asks.goes_on);
        match choice {
            Some(choice) => {
                asks.said.answers.insert(question.id, choice);
                Come::On(self)
            }
            None if goes_on => Come::On(self),
            None => Come::Left(question.left.unwrap_or_default()),
        }
    }
}

impl Question {
    pub fn of(question: &cal_core::question::Question) -> Self {
        serde_json::from_value(json!(question)).expect("the core's questions are read so")
    }

    /// Whether passwords may be kept on a tablet that does not encrypt them.
    pub fn to_keep_secrets() -> Self {
        let said = |name: &str| own(&format!("keepSecrets.{name}")).into();
        Self {
            id: KEEP_SECRETS.to_owned(),
            title: said("title"),
            text: said("why"),
            choices: vec![Choice {
                id: "yes".to_owned(),
                label: said("yes"),
            }],
            leave: None,
            left: None,
        }
    }

    /// Whether what was typed may go.
    pub fn to_discard() -> Self {
        Self::of(&cal_core::question::Sure::to_discard())
    }

    /// Whether `act` answers this one, and not another that was open before it.
    pub fn is_answered_by(&self, act: &Act) -> bool {
        matches!(act, Act::Answer { question, .. } if *question == self.id)
    }

    /// Asked on the screen `from`.
    pub fn screen(&self, from: &str, words: &Words) -> Screen {
        let mut screen = Screen {
            name: format!("{from}/question"),
            title: words.say(&self.title),
            ..Screen::default()
        };
        screen.text(words.say(&self.text));
        let answer = |choice| Act::Answer {
            question: self.id.clone(),
            choice,
        };
        for choice in &self.choices {
            let act = answer(Some(choice.id.clone()));
            screen.button(words.say(&choice.label), act);
        }
        let leave = match &self.leave {
            Some(leave) => words.say(leave),
            None => words.text("dialogs.cancel"),
        };
        screen.button(leave, answer(None));
        screen
    }
}

/// Whether somebody said that passwords may be kept here.
pub(crate) fn may_keep_secrets(answers: &Answers) -> bool {
    answers.contains_key(KEEP_SECRETS)
}

/// Whether somebody is sure that what was typed may go.
pub(crate) fn is_sure(answers: &Answers) -> bool {
    use cal_core::question::{Choices, Sure};
    Sure::answered(answers).is_some()
}
