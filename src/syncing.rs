//! How this tablet syncs: through which account, whether encrypted, which devices take part, and
//! what two of them changed at once (`host_core::sync_actions`).

use cal_core::message::{key, Message};
use cal_core::sync_failure::sync_failure;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::app::{App, Place};
use crate::engine::{taken, Answer, Engine};
use crate::errand::Errand;
use crate::page::{Led, Page};
use crate::screen::{Act, Block, Input, Screen, Typed};
use crate::words::{own, Words};

const TEXTS: &str = "dialogs.settings.sync";

/// What a tap on these pages asks for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "sync", rename_all = "snake_case")]
pub enum OfSync {
    /// A part of it, which has a screen of its own.
    Open {
        part: Part,
    },
    /// Sync through this account from now on.
    Through {
        account: String,
    },
    /// Trust its server no longer.
    Distrust {
        account: String,
    },
    Disconnect,
    /// Say yes to what the sync waits for, if it still is that.
    Answer {
        about: String,
    },
    Encrypt,
    Decrypt,
    ChangePassphrase,
    /// The others call this device as it was typed.
    Name,
    /// Take a device off the list.
    TakeOff {
        id: String,
        name: String,
    },
    /// Keep what this device has of these fields, or take what the other one has.
    Decide {
        ids: Vec<i64>,
        here: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    Places,
    Encryption,
    Devices,
    Conflicts,
}

#[derive(Default)]
pub(crate) struct Syncing {
    open: Option<Part>,
    typed: Typed,
    /// The account that was chosen last, and whether its dataset asks for a passphrase.
    chosen: String,
    is_locked: bool,
    /// Who takes part, once it was read where the dataset is.
    devices: Option<Devices>,
    is_reading: bool,
    /// What the others call this device.
    device_name: String,
}

// The fields, by their ids.
/// Of the dataset at the account that is chosen.
const OPENS: &str = "opens";
/// What the sync waits for asks for it.
const ITS: &str = "its";
const FIRST: &str = "first";
const OLD: &str = "old";
const NEW: &str = "new";
const DEVICE: &str = "device_name";

/// `host_core::sync_actions::SyncPage`.
#[derive(Deserialize)]
pub(crate) struct Where {
    pub current: Option<String>,
    pub state: Message,
    pub through: Option<Message>,
    /// What lies there and cannot be read.
    unread: Option<Message>,
    status: Message,
    groups: Vec<Group>,
}

#[derive(Deserialize)]
struct Group {
    name: String,
    places: Vec<Spot>,
}

/// An account that can hold the dataset.
#[derive(Deserialize)]
struct Spot {
    account_id: String,
    name: String,
    note: Message,
    choose: Option<Button>,
    fingerprint: Option<Message>,
}

#[derive(Deserialize)]
struct Button {
    label: Message,
    busy_label: Message,
}

/// `aperio_host::calls::sync::SyncStanding`, as much as is said here.
#[derive(Deserialize)]
struct Standing {
    configured: bool,
    conflicts: u32,
    failure: Message,
    outdated: Option<Message>,
    last_synced_at: Option<DateTime<Utc>>,
    e2e_enabled: bool,
    sustained_failure: bool,
    question: Option<Waits>,
}

/// What the sync waits for (`host_core::sync_standing::SyncQuestion`).
#[derive(Deserialize)]
struct Waits {
    about: String,
    title: Message,
    text: Message,
    passphrase: Option<Message>,
    yes: Message,
    busy_label: Message,
}

/// `host_core::sync_actions::SyncDevices`.
#[derive(Deserialize)]
struct Devices {
    status: Message,
    devices: Vec<Device>,
}

#[derive(Deserialize)]
struct Device {
    id: String,
    name: Message,
    is_this_device: bool,
    facts: Message,
    known_as: Message,
}

/// An item two devices changed at once.
#[derive(Deserialize)]
struct Card {
    kind: Message,
    name: Message,
    source: Message,
    fields: Vec<Differs>,
}

#[derive(Deserialize)]
struct Differs {
    id: i64,
    name: Message,
    here: Message,
    there: Message,
}

/// Where this device syncs, and where it could.
pub(crate) fn place(engine: &Engine, words: &Words) -> Answer<Where> {
    engine.ask("sync_page", &json!({ "lang": words.language }))
}

/// One round, that somebody asked for.
pub(crate) fn round(words: &Words) -> Errand {
    let then = |app: &mut App, answer: Answer<Value>| {
        if let Err(failure) = answer {
            app.warn(&sync_failure(failure.code.as_deref(), &failure.message));
        }
    };
    let by_you = json!({ "trigger": "manual" });
    Errand::new("sync_now", by_you, text(words, "syncing"), then)
}

fn text(words: &Words, name: &str) -> String {
    words.text(&format!("{TEXTS}.{name}"))
}

impl Syncing {
    /// The accounts the tablet can sync through.
    pub fn places() -> Self {
        Self {
            open: Some(Part::Places),
            ..Self::default()
        }
    }

    /// It takes as long as the network does, and the name can be changed meanwhile.
    fn read_devices(&mut self) -> Errand {
        self.is_reading = true;
        Errand::new("sync_devices", json!({}), String::new(), devices_read).beside()
    }

    /// What was typed into this field.
    fn typed(&self, id: &str) -> &str {
        self.typed.get(id).map_or("", String::as_str)
    }

    fn through(&self, words: &Words, busy: String) -> Errand {
        // Only what can be seen goes along.
        let passphrase = match self.is_locked {
            true => self.typed(OPENS),
            false => "",
        };
        let chosen = json!({
            "place": { "at": "account", "account_id": self.chosen },
            "passphrase": passphrase,
            "lang": words.language,
        });
        Errand::new("choose_sync_place", chosen, busy, chosen_place).asks()
    }

    fn errand(&mut self, of: &OfSync, engine: &Engine, words: &Words) -> Answer<Errand> {
        let passphrase = |id: &str| json!({ "passphrase": self.typed(id) });
        let text = |name: &str| text(words, name);
        Ok(match of {
            OfSync::Open { .. } => self.read_devices(),
            OfSync::Through { account } => {
                if self.chosen != *account {
                    self.typed.remove(OPENS);
                    self.is_locked = false;
                    self.chosen.clone_from(account);
                }
                let groups = place(engine, words)?.groups;
                let mut spots = groups.into_iter().flat_map(|group| group.places);
                let spot = spots.find(|spot| spot.account_id == *account);
                let busy = spot.and_then(|spot| spot.choose);
                let busy = busy.map(|button| words.say(&button.busy_label));
                self.through(words, busy.unwrap_or_else(|| text("adapterConnecting")))
            }
            OfSync::Distrust { account } => {
                let server = json!({ "account_id": account });
                Errand::new("forget_sync_server", server, words.own("saving"), done).asks()
            }
            OfSync::Disconnect => {
                let busy = words.own("sync.disconnecting");
                Errand::new("disconnect_sync", json!({}), busy, done).asks()
            }
            OfSync::Answer { about } => {
                let standing: Standing = engine.ask("get_sync_status", &json!({}))?;
                // It is over meanwhile, or another: how the sync stands is read again.
                let waits = standing.question.filter(|it| it.about == *about);
                let Some(waits) = waits else {
                    return Ok(round(words));
                };
                let yes = json!({
                    "about": about,
                    "passphrase": self.typed(ITS),
                    "lang": words.language,
                });
                let busy = words.say(&waits.busy_label);
                Errand::new("answer_sync_question", yes, busy, done).asks()
            }
            OfSync::Encrypt => {
                let busy = text("enableE2eRunning");
                Errand::new("enable_sync_encryption", passphrase(FIRST), busy, done).asks()
            }
            OfSync::Decrypt => {
                let busy = text("disableE2eRunning");
                Errand::new("disable_sync_encryption", passphrase(OLD), busy, done).asks()
            }
            OfSync::ChangePassphrase => {
                let both = json!({ "old": self.typed(OLD), "new": self.typed(NEW) });
                let busy = text("passphraseChangeRunning");
                Errand::new("change_sync_passphrase", both, busy, done)
            }
            OfSync::Name => {
                let name = json!({ "name": self.typed(DEVICE) });
                Errand::new("set_sync_device_name", name, words.own("saving"), named)
            }
            OfSync::TakeOff { id, name } => {
                let gone = json!({ "device": { "id": id, "name": name } });
                let busy = key(format!("{TEXTS}.deviceForgetting")).with("name", name.as_str());
                let busy = words.say(&busy.into());
                Errand::new("forget_sync_device", gone, busy, taken_off).asks()
            }
            OfSync::Decide { ids, here } => {
                let choice = if *here { "keep_local" } else { "take_remote" };
                let decided = json!({ "ids": ids, "choice": choice });
                let busy = words.own("saving");
                Errand::new("resolve_sync_conflicts", decided, busy, decided_so)
            }
        })
    }
}

impl Page for Syncing {
    fn take(&mut self, typed: &Typed) {
        self.typed.extend(typed.clone());
    }

    fn is_changed(&self) -> bool {
        self.typed.iter().any(|(id, text)| match id.as_str() {
            DEVICE => text.trim() != self.device_name.trim(),
            _ => !text.is_empty(),
        })
    }

    fn tapped(&mut self, act: &Act, engine: &Engine, words: &Words) -> Answer<Led> {
        let of = match act {
            Act::Syncing { of } => of,
            Act::Back if self.open.is_some() => {
                *self = Self::default();
                return Ok(Led::Done);
            }
            _ => return Ok(Led::Past),
        };
        if let OfSync::Open { part } = of {
            self.open = Some(*part);
            if *part != Part::Devices {
                return Ok(Led::Done);
            }
            let name: Option<String> = engine.ask("sync_device_name", &json!({}))?;
            self.device_name = name.unwrap_or_default();
            self.typed.insert(DEVICE.into(), self.device_name.clone());
        }
        Ok(Led::Runs(Box::new(self.errand(of, engine, words)?)))
    }

    fn screen(&self, engine: &Engine, words: &Words) -> Answer<Screen> {
        let mut screen = Screen {
            name: "settings/sync".into(),
            title: words.own("sync.title"),
            ..Screen::default()
        };
        let Some(part) = self.open else {
            self.show(engine, words, &mut screen)?;
            return Ok(screen);
        };
        let (name, title) = match part {
            Part::Places => ("places", text(words, "targetTitle")),
            Part::Encryption => ("encryption", words.own("sync.encryption")),
            Part::Devices => ("devices", text(words, "devicesTitle")),
            Part::Conflicts => ("conflicts", words.text("dialogs.syncConflicts.title")),
        };
        screen.name = format!("settings/sync/{name}");
        screen.title = title;
        match part {
            Part::Places => self.show_places(engine, words, &mut screen)?,
            Part::Encryption => self.show_encryption(engine, words, &mut screen)?,
            Part::Devices => self.show_devices(words, &mut screen),
            Part::Conflicts => show_conflicts(engine, words, &mut screen)?,
        }
        Ok(screen)
    }
}

fn does(of: OfSync) -> Act {
    Act::Syncing { of }
}

impl Syncing {
    fn secret(&self, id: &str, label: &str, words: &Words, screen: &mut Screen) {
        let value = self.typed(id).to_owned();
        screen.field(id, text(words, label), value, Input::Secret);
    }

    fn show(&self, engine: &Engine, words: &Words, screen: &mut Screen) -> Answer<()> {
        let text = |name: &str| text(words, name);
        let at = place(engine, words)?;
        let standing: Standing = engine.ask("get_sync_status", &json!({}))?;
        screen.text(words.say(&at.state));
        screen.text(words.say(&at.through.clone().unwrap_or_default()));
        screen.text(words.say(&at.unread.clone().unwrap_or_default()));
        if standing.configured {
            screen.text(match standing.last_synced_at {
                Some(moment) => {
                    let last = key(format!("{TEXTS}.stateLastSynced"));
                    let moment = cal_core::message::Slot::Moment { moment };
                    words.say(&last.with("time", moment).into())
                }
                None => text("stateNeverSynced"),
            });
        }
        if let Some(outdated) = &standing.outdated {
            screen.text(words.say(outdated));
        } else if let Some(waits) = &standing.question {
            screen.heading(words.say(&waits.title), None);
            screen.text(words.say(&waits.text));
            if let Some(label) = &waits.passphrase {
                let value = self.typed(ITS).to_owned();
                screen.field(ITS, words.say(label), value, Input::Secret);
            }
            let about = waits.about.clone();
            screen.button(words.say(&waits.yes), does(OfSync::Answer { about }));
        } else if !standing.failure.0.is_empty() {
            let why = words.say(&standing.failure);
            screen.text(format!("{}: {why}", text("errorPrefix")));
            if standing.sustained_failure {
                screen.text(words.text("syncStatus.sustainedFailure"));
            }
        }
        if standing.configured {
            screen.button(text("syncNow"), Act::SyncNow);
        }
        let line = |label: String, value: String, part, screen: &mut Screen| {
            screen.line(label, value, Some(does(OfSync::Open { part })));
        };
        if standing.conflicts > 0 {
            let many = key("syncStatus.conflict").with("count", standing.conflicts);
            let many = words.say(&many.into());
            let conflicts = words.text("dialogs.syncConflicts.title");
            line(conflicts, many, Part::Conflicts, screen);
        }
        let mut spots = at.groups.iter().flat_map(|group| &group.places);
        let now = spots.find(|spot| Some(&spot.account_id) == at.current.as_ref());
        let now = now.map_or(String::new(), |spot| spot.name.clone());
        line(text("targetTitle"), now, Part::Places, screen);
        if standing.configured {
            let on = words.own(match standing.e2e_enabled {
                true => "sync.on",
                false => "sync.off",
            });
            // It waits for an answer first.
            if standing.question.is_none() {
                line(words.own("sync.encryption"), on, Part::Encryption, screen);
            }
            let devices = text("devicesTitle");
            line(devices, String::new(), Part::Devices, screen);
        }
        match at.through {
            Some(_) => screen.button(text("adapterDisconnect"), does(OfSync::Disconnect)),
            None => screen.button(words.own("join.title"), Act::OpenJoin),
        }
        Ok(())
    }

    fn show_places(&self, engine: &Engine, words: &Words, screen: &mut Screen) -> Answer<()> {
        let at = place(engine, words)?;
        screen.text(words.say(&at.status));
        screen.text(words.own(match at.groups.is_empty() {
            true => "sync.noPlace",
            false => "sync.places",
        }));
        for group in at.groups {
            for spot in group.places {
                let named = own("sync.place").with("name", spot.name.as_str());
                let named = named.with("kind", group.name.as_str());
                screen.heading(words.say(&named.into()), None);
                screen.text(words.say(&spot.note));
                let account = spot.account_id;
                let is_locked = self.is_locked && self.chosen == account;
                if is_locked {
                    self.secret(OPENS, "targetKeyPassphraseLabel", words, screen);
                }
                if let Some(choose) = spot.choose {
                    let account = account.clone();
                    let label = words.say(&choose.label);
                    screen.button(label, does(OfSync::Through { account }));
                }
                if let Some(fingerprint) = spot.fingerprint {
                    screen.text(words.say(&fingerprint));
                    let label = text(words, "sftpForgetPin");
                    screen.button(label, does(OfSync::Distrust { account }));
                }
            }
        }
        screen.button(words.own("accounts.title"), Act::OpenAccounts);
        Ok(())
    }

    fn show_encryption(&self, engine: &Engine, words: &Words, screen: &mut Screen) -> Answer<()> {
        let text = |name: &str| text(words, name);
        let standing: Standing = engine.ask("get_sync_status", &json!({}))?;
        if !standing.e2e_enabled {
            screen.text(words.own("sync.credentialsHere"));
            screen.heading(text("enableE2eTitle"), None);
            screen.text(text("enableE2eHint"));
            screen.text(text("enableE2eMultiDeviceWarning"));
            self.secret(FIRST, "enableE2ePassphraseLabel", words, screen);
            screen.button(text("enableE2eAction"), does(OfSync::Encrypt));
            return Ok(());
        }
        screen.text(text("credentialsSyncedNote"));
        screen.text(text("passphraseChangeHint"));
        self.secret(OLD, "passphraseChangeOld", words, screen);
        self.secret(NEW, "passphraseChangeNew", words, screen);
        let change = text("passphraseChangeAction");
        screen.button(change, does(OfSync::ChangePassphrase));
        screen.heading(text("disableE2eAction"), None);
        screen.text(text("disableE2eHint"));
        screen.button(text("disableE2eAction"), does(OfSync::Decrypt));
        Ok(())
    }

    fn show_devices(&self, words: &Words, screen: &mut Screen) {
        let text = |name: &str| text(words, name);
        screen.body.push(Block::Field {
            id: DEVICE.into(),
            label: text("deviceName"),
            hint: Some(text("deviceNameHint")),
            value: self.typed(DEVICE).to_owned(),
            input: Input::Text,
            act: None,
            button: None,
        });
        screen.button(text("deviceNameSave"), does(OfSync::Name));
        if self.is_reading {
            screen.text(words.own("sync.devicesRead"));
        }
        let Some(read) = &self.devices else { return };
        screen.text(words.say(&read.status));
        for device in &read.devices {
            let name = words.say(&device.name);
            screen.heading(name.clone(), None);
            screen.text(words.say(&device.facts));
            screen.text(words.say(&device.known_as));
            if !device.is_this_device {
                let label = key(format!("{TEXTS}.deviceForget")).with("name", name.as_str());
                let id = device.id.clone();
                let label = words.say(&label.into());
                screen.button(label, does(OfSync::TakeOff { id, name }));
            }
        }
    }
}

fn show_conflicts(engine: &Engine, words: &Words, screen: &mut Screen) -> Answer<()> {
    let text = |name: &str| words.text(&format!("dialogs.syncConflicts.{name}"));
    let here = json!({ "device": words.clock.name() });
    let cards: Vec<Card> = engine.ask("sync_conflicts", &here)?;
    if cards.is_empty() {
        screen.text(text("empty"));
    }
    for card in cards {
        let it = own("sync.place")
            .with("name", card.name)
            .with("kind", card.kind);
        screen.heading(words.say(&it.into()), None);
        screen.text(words.say(&card.source));
        let several = card.fields.len() > 1;
        let decide = |ids: Vec<i64>, here, label, screen: &mut Screen| {
            screen.button(text(label), does(OfSync::Decide { ids, here }));
        };
        if several {
            let all: Vec<_> = card.fields.iter().map(|field| field.id).collect();
            decide(all.clone(), true, "actionKeepAllLocal", screen);
            decide(all, false, "actionTakeAllRemote", screen);
        }
        for field in card.fields {
            screen.text(words.say(&field.name));
            screen.text(words.say(&field.here));
            screen.text(words.say(&field.there));
            decide(vec![field.id], true, "actionKeepLocal", screen);
            decide(vec![field.id], false, "actionTakeRemote", screen);
        }
    }
    Ok(())
}

/// What became of it (`cal_core::outcome::Outcome`).
#[derive(Deserialize)]
struct Became {
    said: Message,
    stands: String,
    /// The dataset there is encrypted, and what opens it is missing or wrong.
    #[serde(default)]
    asks_passphrase: bool,
}

fn page(app: &mut App) -> Option<&mut Syncing> {
    match &mut app.place {
        Place::Syncing(page) => Some(page),
        _ => None,
    }
}

/// Say what became of it. What was typed for it has gone in with it where it stands.
fn became(app: &mut App, answer: Answer<Value>) -> Option<Became> {
    match answer.and_then(taken::<Became>) {
        Ok(became) => {
            app.tell(&became.said, &became.stands);
            if became.stands != "nothing" {
                if let Some(page) = page(app) {
                    page.typed.retain(|id, _| id == DEVICE);
                }
            }
            Some(became)
        }
        Err(failure) => {
            app.failed_to_write(&failure);
            None
        }
    }
}

fn done(app: &mut App, answer: Answer<Value>) {
    became(app, answer);
}

fn chosen_place(app: &mut App, answer: Answer<Value>) {
    let became = became(app, answer);
    let (Some(it), Some(page)) = (became, page(app)) else {
        return;
    };
    // Anything else, such as a network that is not there, has nothing to do with the passphrase.
    if it.asks_passphrase || it.stands != "nothing" {
        page.is_locked = it.asks_passphrase;
        page.typed.remove(OPENS);
    }
}

fn named(app: &mut App, answer: Answer<Value>) {
    if became(app, answer).is_some_and(|it| it.stands != "nothing") {
        if let Some(page) = page(app) {
            page.device_name = page.typed(DEVICE).to_owned();
        }
        read_again(app);
    }
}

fn taken_off(app: &mut App, answer: Answer<Value>) {
    if became(app, answer).is_some_and(|it| it.stands != "nothing") {
        read_again(app);
    }
}

/// The list has another name in it, or one less.
fn read_again(app: &mut App) {
    if let Some(page) = page(app) {
        page.devices = None;
        let again = page.read_devices();
        app.run(again);
    }
}

fn devices_read(app: &mut App, answer: Answer<Value>) {
    let Some(page) = page(app) else { return };
    page.is_reading = false;
    match answer.and_then(taken::<Devices>) {
        Ok(read) => page.devices = Some(read),
        Err(failure) if page.open == Some(Part::Devices) => app.failed_to_read(&failure),
        Err(_) => {}
    }
}

fn decided_so(app: &mut App, answer: Answer<Value>) {
    match answer.and_then(taken::<Message>) {
        Ok(said) => app.say(&said),
        Err(failure) => app.failed_to_write(&failure),
    }
}
