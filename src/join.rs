//! Joining the sync: the tablet gets its calendars, tasks and accounts from there. Only the place
//! of the dataset and its passphrase are typed here.

use cal_core::message::{words as spoken, Message};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::app::App;
use crate::engine::{taken, Answer, Engine};
use crate::errand::Errand;
use crate::form::Form;
use crate::screen::{Act, Block, Choice, Input, Screen, Typed};
use crate::words::{own, Words};

/// What the others call this device, until somebody types something else.
const DEVICE: &str = "reMarkable";

pub(crate) struct Join {
    places: Places,
    /// The kind of place the form is for.
    kind: String,
    form: Form,
    device_name: String,
    passphrase: String,
}

/// Where the dataset can be (`host_core::sync_actions::NewSyncPlaces`).
#[derive(Default, Deserialize)]
struct Places {
    kinds: Vec<Kind>,
    /// Those that need an account signed in to, which cannot be done here yet.
    by_account: Vec<String>,
}

#[derive(Deserialize)]
struct Kind {
    adapter_kind: String,
    name: String,
}

/// What became of it (`host_core::sync_actions::SyncPlaceChosen`).
#[derive(Deserialize)]
struct Chosen {
    said: Message,
    stands: String,
    signed_out: Vec<Account>,
}

#[derive(Deserialize)]
struct Account {
    display_name: String,
}

impl Join {
    pub fn open(engine: &Engine, words: &Words) -> Answer<Self> {
        let lang = json!({ "lang": words.language });
        let mut join = Self {
            places: engine.ask("new_sync_places", &lang)?,
            kind: String::new(),
            form: Form::default(),
            device_name: DEVICE.to_owned(),
            passphrase: String::new(),
        };
        if let Some(first) = join.places.kinds.first() {
            join.take_kind(&first.adapter_kind.clone(), engine, words)?;
        }
        Ok(join)
    }

    /// The form of another kind of place. What was typed into the other is gone.
    pub fn take_kind(&mut self, kind: &str, engine: &Engine, words: &Words) -> Answer<()> {
        let form = json!({ "opens": "new", "adapter_kind": kind });
        let asked = json!({ "form": form, "lang": words.language });
        self.form = engine
            .ask::<Option<Form>>("account_form", &asked)?
            .unwrap_or_default();
        self.kind = kind.to_owned();
        Ok(())
    }

    /// Keep what was typed.
    pub fn take(&mut self, typed: &Typed) {
        if let Some(name) = typed.get("device_name") {
            self.device_name.clone_from(name);
        }
        if let Some(passphrase) = typed.get("passphrase") {
            self.passphrase.clone_from(passphrase);
        }
        self.form.take(typed);
    }

    pub fn set(&mut self, field: &str, value: Value) {
        self.form.set(field, value);
    }

    pub fn errand(&self, words: &Words) -> Errand {
        let place = json!({
            "at": "new",
            "adapter_kind": self.kind,
            "values": self.form.values(),
            "device_name": self.device_name,
        });
        Errand {
            call: "choose_sync_place",
            arguments: json!({
                "place": place, "passphrase": self.passphrase, "lang": words.language,
            }),
            busy: words.text("dialogs.settings.sync.adapterConnecting"),
            through: joined,
            said: Some(Default::default()),
            question: None,
        }
    }

    pub fn screen(&self, words: &Words) -> Screen {
        let text = |name: &str| words.text(&format!("dialogs.settings.sync.{name}"));
        let mut screen = Screen {
            name: "join".into(),
            title: words.own("join.title"),
            ..Screen::default()
        };
        screen.text(words.own("join.why"));
        let kinds = self.places.kinds.iter().map(|kind| Choice {
            text: kind.name.clone(),
            taken: kind.adapter_kind == self.kind,
            act: Act::JoinKind {
                kind: kind.adapter_kind.clone(),
            },
        });
        screen.body.push(Block::Choice {
            label: words.own("join.where"),
            options: kinds.collect(),
        });
        if !self.places.by_account.is_empty() {
            let names = self.places.by_account.join(", ");
            let not_yet = own("join.byAccount").with("names", names);
            screen.text(words.say(&not_yet.into()));
        }
        self.form.show(words, &mut screen);
        screen.body.push(Block::Field {
            id: "passphrase".into(),
            label: text("adoptRemoteE2ePassphraseLabel"),
            hint: Some(text("placePassphraseHint")),
            value: self.passphrase.clone(),
            input: Input::Secret,
            act: None,
        });
        screen.body.push(Block::Field {
            id: "device_name".into(),
            label: text("deviceName"),
            hint: None,
            value: self.device_name.clone(),
            input: Input::Text,
            act: None,
        });
        screen.button(text("targetConnect"), Act::Join);
        screen
    }
}

fn joined(app: &mut App, answer: Answer<Value>) {
    match answer.and_then(taken::<Chosen>) {
        Ok(chosen) => {
            let mut said = chosen.said;
            if chosen.stands != "nothing" {
                app.go_in();
                if !chosen.signed_out.is_empty() {
                    let names = chosen.signed_out.iter().map(|it| it.display_name.as_str());
                    let names = names.collect::<Vec<_>>().join(", ");
                    let signed_out = own("join.signedOut").with("names", names);
                    let signed_out = app.words.say(&signed_out.into());
                    said.0.push(spoken(signed_out));
                }
            }
            app.notice = Some(app.words.say(&said));
        }
        Err(failure) => app.failed_to_write(&failure),
    }
}
