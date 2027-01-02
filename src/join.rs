//! Joining the sync: the tablet gets its calendars, tasks and accounts from there. Only the place
//! of the dataset and its passphrase are typed here.

use cal_core::message::{words as spoken, Message};
use serde::Deserialize;
use serde_json::{json, Map, Value};

use crate::app::App;
use crate::engine::{taken, Answer, Engine};
use crate::errand::Errand;
use crate::form::Form;
use crate::page::{Led, Page};
use crate::screen::{Act, Block, Choice, Input, Screen, Typed};
use crate::words::{own, Words};

/// What the others call this device, until somebody types something else.
const DEVICE: &str = "reMarkable";

pub(crate) struct Join {
    places: Places,
    /// The kind of place the form is for.
    kind: String,
    form: Form,
    /// What it held as it was opened.
    began: Map<String, Value>,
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
            began: Map::new(),
            device_name: DEVICE.to_owned(),
            passphrase: String::new(),
        };
        if let Some(first) = join.places.kinds.first() {
            join.take_kind(&first.adapter_kind.clone(), engine, words)?;
        }
        Ok(join)
    }

    /// The form of another kind of place. What was typed into the other is gone.
    fn take_kind(&mut self, kind: &str, engine: &Engine, words: &Words) -> Answer<()> {
        if kind == self.kind {
            return Ok(());
        }
        let form = json!({ "opens": "new", "adapter_kind": kind });
        self.form = Form::open(&form, engine, words)?.unwrap_or_default();
        self.began = self.form.values();
        self.kind = kind.to_owned();
        Ok(())
    }

    fn errand(&self, words: &Words) -> Errand {
        let place = json!({
            "at": "new",
            "adapter_kind": self.kind,
            "values": self.form.values(),
            "device_name": self.device_name,
        });
        let chosen = json!({
            "place": place, "passphrase": self.passphrase, "lang": words.language,
        });
        let busy = words.text("dialogs.settings.sync.adapterConnecting");
        Errand::new("choose_sync_place", chosen, busy, joined).asks()
    }
}

impl Page for Join {
    fn take(&mut self, typed: &Typed) {
        if let Some(name) = typed.get("device_name") {
            self.device_name.clone_from(name);
        }
        if let Some(passphrase) = typed.get("passphrase") {
            self.passphrase.clone_from(passphrase);
        }
        self.form.take(typed);
    }

    fn is_changed(&self) -> bool {
        let is_named = self.device_name != DEVICE;
        is_named || !self.passphrase.is_empty() || self.form.values() != self.began
    }

    fn tapped(&mut self, act: &Act, engine: &Engine, words: &Words) -> Answer<Led> {
        match act {
            Act::TakeKind { kind } => self.take_kind(kind, engine, words)?,
            Act::Set { field, value } => self.form.set(field, value.clone()),
            Act::Join => return Ok(Led::Runs(Box::new(self.errand(words)))),
            _ => return Ok(Led::Past),
        }
        Ok(Led::Done)
    }

    fn screen(&self, _: &Engine, words: &Words) -> Answer<Screen> {
        let text = |name: &str| words.text(&format!("dialogs.settings.sync.{name}"));
        let mut screen = Screen {
            name: "join".into(),
            title: words.own("join.title"),
            ..Screen::default()
        };
        screen.text(words.own("join.why"));
        let kinds = self.places.kinds.iter().map(|kind| {
            let act = Act::TakeKind {
                kind: kind.adapter_kind.clone(),
            };
            Choice::new(kind.name.clone(), kind.adapter_kind == self.kind, act)
        });
        screen.choice(words.own("join.where"), kinds);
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
            button: None,
        });
        screen.body.push(Block::Field {
            id: "device_name".into(),
            label: text("deviceName"),
            hint: None,
            value: self.device_name.clone(),
            input: Input::Text,
            act: None,
            button: None,
        });
        screen.button(text("targetConnect"), Act::Join);
        Ok(screen)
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
            match chosen.signed_out.is_empty() {
                true => app.tell(&said, &chosen.stands),
                false => app.warn(&said),
            }
        }
        Err(failure) => app.failed_to_write(&failure),
    }
}
