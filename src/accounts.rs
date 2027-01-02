//! The accounts: what there is, a new one, and the form of each, as its adapter declares it
//! (`host_core::account_actions`).

use cal_core::message::{key, Message, Sentence};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::app::{App, Place};
use crate::engine::{taken, Answer, Engine};
use crate::errand::Errand;
use crate::form::Form;
use crate::page::{Led, Page};
use crate::screen::{Act, Block, Choice, Input, Screen, Typed};
use crate::words::{own, Words};

const TEXTS: &str = "dialogs.accounts";

/// What a tap among the accounts asks for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "account", rename_all = "snake_case")]
pub enum OfAccounts {
    /// The form of this one.
    Open { id: String },
    /// The form of one to be added.
    New,
    /// Try what the form holds, without keeping it.
    Try,
    /// What a button of its adapter offers.
    Run { action: String },
    /// Its password or token is what was typed.
    Enter,
    /// Fetch everything of it anew.
    Resync,
    /// The notice was read.
    CloseNotice,
}

#[derive(Default)]
pub(crate) enum Accounts {
    #[default]
    List,
    Form(Box<Opened>),
    /// To be read before anything else, once.
    Notice(Notice),
}

/// The form of an account.
pub(crate) struct Opened {
    /// None for one to be added.
    account: Option<Account>,
    /// What can be added here.
    kinds: Vec<Kind>,
    kind: String,
    name: String,
    /// Without one only its name can be changed.
    form: Option<Form>,
    /// The password or token of one that has no form.
    secret: String,
    /// What the form held as it was opened.
    began: (String, Map<String, Value>),
}

/// `host_core::account_host::AccountRow`.
#[derive(Deserialize)]
struct Account {
    id: String,
    display_name: String,
    kind_name: String,
    plugin_loaded: bool,
    offers: Vec<Offer>,
    repair: Option<Repair>,
}

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Offer {
    Rename,
    Edit,
    Resync,
    Remove,
}

#[derive(Deserialize)]
#[serde(tag = "how", rename_all = "snake_case")]
enum Repair {
    Enter { label: String },
    SignIn,
}

/// `host_core::registry::AdapterKindInfo`.
#[derive(Deserialize)]
struct Kind {
    kind: String,
    name: String,
    offered: bool,
    declares_account_schema: bool,
    /// Its provider has a page of its own to sign in on, and there is no browser here.
    declares_oauth: bool,
}

/// What cannot be read at the moment (`host_core::refresh_failures::RefreshFailures`).
#[derive(Deserialize)]
struct Failures {
    accounts: Vec<Failure>,
}

#[derive(Deserialize)]
struct Failure {
    account_id: String,
    row: Message,
    note: Message,
    entries: Vec<FailureEntry>,
}

#[derive(Deserialize)]
struct FailureEntry {
    said: Message,
}

/// What Aperio keeps of contacts (`host_core::account_actions::PrivacyNotice`).
#[derive(Deserialize)]
pub(crate) struct Notice {
    title: Message,
    lines: Vec<Message>,
    link: Option<Link>,
    close: Message,
}

#[derive(Deserialize)]
struct Link {
    url: String,
}

impl Accounts {
    fn new_one(engine: &Engine, words: &Words) -> Answer<Self> {
        let lang = json!({ "lang": words.language });
        let mut kinds: Vec<Kind> = engine.ask("list_adapter_kinds", &lang)?;
        kinds.retain(|kind| kind.offered && kind.declares_account_schema);
        let mut opened = Opened {
            account: None,
            kinds,
            kind: String::new(),
            name: String::new(),
            form: None,
            secret: String::new(),
            began: Default::default(),
        };
        let first = opened.kinds.iter().find(|kind| !kind.declares_oauth);
        if let Some(first) = first.map(|kind| kind.kind.clone()) {
            opened.take_kind(first, engine, words)?;
        }
        Ok(Self::Form(Box::new(opened)))
    }

    /// The list, where it is gone by now.
    fn of(id: &str, engine: &Engine, words: &Words) -> Answer<Self> {
        let mut accounts = list(engine, words)?.into_iter();
        let Some(account) = accounts.find(|it| it.id == id) else {
            return Ok(Self::List);
        };
        let form = match account.offers.contains(&Offer::Edit) {
            true => {
                let form = json!({ "opens": "account", "account_id": id });
                Form::open(&form, engine, words)?
            }
            false => None,
        };
        let name = account.display_name.clone();
        let values = form.as_ref().map(Form::values).unwrap_or_default();
        Ok(Self::Form(Box::new(Opened {
            began: (name.clone(), values),
            account: Some(account),
            kinds: Vec::new(),
            kind: String::new(),
            name,
            form,
            secret: String::new(),
        })))
    }
}

fn list(engine: &Engine, words: &Words) -> Answer<Vec<Account>> {
    engine.ask("list_accounts", &json!({ "lang": words.language }))
}

/// Those whose password or token is not on this device.
fn missing(engine: &Engine, words: &Words) -> Answer<Vec<Account>> {
    let lang = json!({ "lang": words.language });
    engine.ask("list_accounts_missing_credentials", &lang)
}

impl Page for Accounts {
    fn take(&mut self, typed: &Typed) {
        let Self::Form(opened) = self else { return };
        if let Some(name) = typed.get("name") {
            opened.name.clone_from(name);
        }
        if let Some(secret) = typed.get("secret") {
            opened.secret.clone_from(secret);
        }
        if let Some(form) = &mut opened.form {
            form.take(typed);
        }
    }

    fn is_changed(&self) -> bool {
        let Self::Form(opened) = self else {
            return false;
        };
        let (name, values) = &opened.began;
        let now = opened.form.as_ref().map(Form::values).unwrap_or_default();
        opened.name != *name || !opened.secret.is_empty() || now != *values
    }

    fn tapped(&mut self, act: &Act, engine: &Engine, words: &Words) -> Answer<Led> {
        match (act, &mut *self) {
            (
                Act::Accounts {
                    of: OfAccounts::New,
                },
                _,
            ) => *self = Self::new_one(engine, words)?,
            (
                Act::Accounts {
                    of: OfAccounts::Open { id },
                },
                _,
            ) => *self = Self::of(id, engine, words)?,
            (Act::Accounts { of }, Self::Notice(_)) => {
                if *of == OfAccounts::CloseNotice {
                    engine.ask::<Value>("close_privacy_notice", &json!({}))?;
                    *self = Self::List;
                }
            }
            (Act::Back, Self::Form(_) | Self::Notice(_)) => *self = Self::List,
            (Act::TakeKind { kind }, Self::Form(opened)) => {
                opened.take_kind(kind.clone(), engine, words)?;
            }
            (Act::Set { field, value }, Self::Form(opened)) => {
                if let Some(form) = &mut opened.form {
                    form.set(field, value.clone());
                }
            }
            (act, Self::Form(opened)) => return Ok(opened.errand(act, words)),
            _ => return Ok(Led::Past),
        }
        Ok(Led::Done)
    }

    fn screen(&self, engine: &Engine, words: &Words) -> Answer<Screen> {
        let mut screen = Screen {
            name: "settings/accounts".into(),
            title: words.own("accounts.title"),
            ..Screen::default()
        };
        match self {
            Self::List => show_list(engine, words, &mut screen)?,
            Self::Form(opened) => opened.show(engine, words, &mut screen)?,
            Self::Notice(notice) => {
                screen.name.push_str("/notice");
                screen.title = words.say(&notice.title);
                let lines = notice.lines.iter().filter(|line| !is_of_another_page(line));
                lines.for_each(|line| screen.text(words.say(line)));
                // No browser here that could open it.
                screen.text(notice.link.as_ref().map_or("", |link| &link.url).to_owned());
                let of = OfAccounts::CloseNotice;
                screen.button(words.say(&notice.close), Act::Accounts { of });
            }
        }
        Ok(screen)
    }
}

/// Whether it sends one to a page of the settings that is not here: the one of the contacts.
fn is_of_another_page(line: &Message) -> bool {
    let hint = format!("{TEXTS}.privacyNotice.cacheHint");
    let names = |it: &Sentence| matches!(it, Sentence::Key { key, .. } if *key == hint);
    line.0.iter().any(names)
}

fn show_list(engine: &Engine, words: &Words, screen: &mut Screen) -> Answer<()> {
    let text = |name: &str| words.text(&format!("{TEXTS}.{name}"));
    let missing = missing(engine, words)?;
    let failures: Failures = engine.ask("refresh_failures", &json!({}))?;
    for account in list(engine, words)? {
        let fails = failures
            .accounts
            .iter()
            .find(|it| it.account_id == account.id);
        let hint = if !account.plugin_loaded {
            Some(text("missingPluginBadge"))
        } else if missing.iter().any(|it| it.id == account.id) {
            Some(text("missingBadge"))
        } else {
            fails.map(|it| words.say(&it.row))
        };
        let of = OfAccounts::Open { id: account.id };
        screen.body.push(Block::Line {
            label: account.display_name,
            value: account.kind_name,
            hint,
            act: Some(Act::Accounts { of }),
        });
    }
    let of = OfAccounts::New;
    screen.button(text("addHeading"), Act::Accounts { of });
    Ok(())
}

impl Opened {
    /// The form of another kind. What was typed into the other is gone, but the name.
    fn take_kind(&mut self, kind: String, engine: &Engine, words: &Words) -> Answer<()> {
        if kind == self.kind {
            return Ok(());
        }
        let form = json!({ "opens": "new", "adapter_kind": kind });
        self.form = Form::open(&form, engine, words)?;
        self.began.1 = self.form.as_ref().map(Form::values).unwrap_or_default();
        self.kind = kind;
        Ok(())
    }

    /// As the core takes it (`host_core::account_actions::AccountToSave`).
    fn to_save(&self) -> Value {
        let form = match &self.account {
            Some(account) => json!({ "opens": "account", "account_id": account.id }),
            None => json!({ "opens": "new", "adapter_kind": self.kind }),
        };
        let values = self.form.as_ref().map(Form::values).unwrap_or_default();
        json!({ "form": form, "name": self.name, "values": values })
    }

    fn errand(&self, act: &Act, words: &Words) -> Led {
        let text = |name: &str| words.text(&format!("{TEXTS}.{name}"));
        let lang = words.language;
        let whole = json!({ "save": self.to_save(), "lang": lang });
        let id = self.account.as_ref().map(|account| &account.id);
        let errand = match act {
            Act::Save if self.form.is_none() => self.rename(words),
            // The other name comes first, and then what was typed.
            Act::Accounts {
                of: OfAccounts::Enter,
            } => match self.name == self.began.0 || self.secret.is_empty() {
                true => self.enter(words),
                false => self.rename(words),
            },
            Act::Save => Errand::new("save_account", whole, words.own("saving"), saved),
            Act::Delete => {
                let gone = json!({ "account_id": id });
                Errand::new("delete_account", gone, words.own("deleting"), saved).asks()
            }
            Act::Accounts { of } => match of {
                OfAccounts::Try => Errand::new("test_account", whole, text("testing"), told),
                OfAccounts::Run { action } => {
                    let form = self.form.as_ref();
                    let busy = form.and_then(|form| form.busy_with(action));
                    let busy = busy.unwrap_or_else(|| text("testing"));
                    let mut run = whole;
                    run["action_key"] = json!(action);
                    Errand::new("run_account_action", run, busy, filled)
                }
                OfAccounts::Resync => {
                    let anew = json!({ "account_id": id });
                    Errand::new("reset_account_sync", anew, text("resyncing"), told)
                }
                _ => return Led::Past,
            },
            _ => return Led::Past,
        };
        Led::Runs(Box::new(errand))
    }

    fn rename(&self, words: &Words) -> Errand {
        let id = self.account.as_ref().map(|account| &account.id);
        let named = json!({ "id": id, "new_name": self.name });
        Errand::new("rename_account", named, words.own("saving"), renamed)
    }

    fn enter(&self, words: &Words) -> Errand {
        let id = self.account.as_ref().map(|account| &account.id);
        let secret = json!({ "account_id": id, "secret": self.secret, "lang": words.language });
        let busy = words.text(&format!("{TEXTS}.testing"));
        Errand::new("set_account_secret", secret, busy, saved)
    }

    fn show(&self, engine: &Engine, words: &Words, screen: &mut Screen) -> Answer<()> {
        let text = |name: &str| words.text(&format!("{TEXTS}.{name}"));
        let does = |of| Act::Accounts { of };
        let by_page = |names: Vec<&str>| {
            let by_page = own("accounts.byPage").with("names", names.join(", "));
            words.say(&by_page.into())
        };
        match &self.account {
            None => {
                screen.name.push_str("/new");
                screen.title = text("addHeading");
                let (by_form, others): (Vec<_>, Vec<_>) =
                    self.kinds.iter().partition(|kind| !kind.declares_oauth);
                let kinds = by_form.into_iter().map(|one| {
                    let kind = one.kind.clone();
                    Choice::new(one.name.clone(), kind == self.kind, Act::TakeKind { kind })
                });
                screen.choice(text("kindLabel"), kinds);
                if !others.is_empty() {
                    let names = others.iter().map(|kind| kind.name.as_str());
                    screen.text(by_page(names.collect()));
                }
            }
            Some(account) => {
                screen.name.push_str(&format!("/{}", account.id));
                screen.title.clone_from(&account.display_name);
                screen.text(account.kind_name.clone());
                if !account.plugin_loaded {
                    screen.text(text("pluginMissing"));
                }
                if missing(engine, words)?.iter().any(|it| it.id == account.id) {
                    screen.text(match account.repair {
                        Some(Repair::SignIn) => words.own("accounts.missingPage"),
                        _ => words.own("accounts.missing"),
                    });
                }
                let failures: Failures = engine.ask("refresh_failures", &json!({}))?;
                let mut failures = failures.accounts.into_iter();
                if let Some(fails) = failures.find(|it| it.account_id == account.id) {
                    screen.text(words.say(&fails.note));
                    for entry in &fails.entries {
                        screen.text(words.say(&entry.said));
                    }
                }
            }
        }
        screen.field("name", text("nameLabel"), self.name.clone(), Input::Text);
        if let Some(form) = &self.form {
            form.show(words, screen);
            for action in &form.actions {
                let of = OfAccounts::Run {
                    action: action.key.clone(),
                };
                screen.text(action.hint.clone().unwrap_or_default());
                screen.button(action.label.clone(), does(of));
            }
            if form.can_test {
                screen.button(text("testConnection"), does(OfAccounts::Try));
            }
        }
        let save = match &self.account {
            Some(_) => words.text("dialogs.task.section.save"),
            None => text("add"),
        };
        screen.button(save, Act::Save);
        let Some(account) = &self.account else {
            return Ok(());
        };
        if let (None, Some(Repair::Enter { label })) = (&self.form, &account.repair) {
            screen.field("secret", label.clone(), self.secret.clone(), Input::Secret);
            screen.button(text("reconnect"), does(OfAccounts::Enter));
        }
        if account.offers.contains(&Offer::Resync) {
            screen.button(text("forceResyncShort"), does(OfAccounts::Resync));
        }
        if account.offers.contains(&Offer::Remove) {
            let gone = key(format!("{TEXTS}.deleteAccount"));
            let gone = gone.with("name", account.display_name.as_str());
            screen.button(words.say(&gone.into()), Act::Delete);
        }
        Ok(())
    }
}

/// What became of it (`host_core::account_actions::AccountDone`, `Outcome`).
#[derive(Deserialize)]
struct Done {
    said: Message,
    stands: String,
    #[serde(default)]
    notice: Option<Notice>,
}

fn page(app: &mut App) -> Option<&mut Accounts> {
    match &mut app.place {
        Place::Accounts { page, .. } => Some(page),
        _ => None,
    }
}

/// Where it stands the form is done with.
fn saved(app: &mut App, answer: Answer<Value>) {
    match answer.and_then(taken::<Done>) {
        Ok(done) => {
            if let (true, Some(page)) = (done.stands != "nothing", page(app)) {
                *page = done.notice.map_or(Accounts::List, Accounts::Notice);
            }
            app.tell(&done.said, &done.stands);
        }
        Err(failure) => app.failed_to_write(&failure),
    }
}

/// The same, where a password or token may have been typed beside the name.
fn renamed(app: &mut App, answer: Answer<Value>) {
    let stands = answer.as_ref().is_ok_and(|it| it["stands"] != "nothing");
    if let (true, Place::Accounts { page, .. }) = (stands, &mut app.place) {
        if let Accounts::Form(opened) = page.as_mut() {
            if !opened.secret.is_empty() {
                opened.began.0.clone_from(&opened.name);
                if let Some(account) = &mut opened.account {
                    account.display_name.clone_from(&opened.name);
                }
                let enter = opened.enter(&app.words);
                return app.run(enter);
            }
        }
    }
    saved(app, answer);
}

/// The form stays as it is.
pub(crate) fn told(app: &mut App, answer: Answer<Value>) {
    match answer.and_then(taken::<Done>) {
        Ok(done) => app.tell(&done.said, &done.stands),
        Err(failure) => app.failed_to_write(&failure),
    }
}

/// The form holds what was found.
fn filled(app: &mut App, answer: Answer<Value>) {
    /// `host_core::account_actions::AccountActionDone`.
    #[derive(Deserialize)]
    struct Found {
        values: Map<String, Value>,
        said: Message,
        stands: String,
    }
    match answer.and_then(taken::<Found>) {
        Ok(Found {
            values,
            said,
            stands,
        }) => {
            if let Some(Accounts::Form(opened)) = page(app) {
                if let Some(form) = &mut opened.form {
                    form.fill(values);
                }
            }
            app.tell(&said, &stands);
        }
        Err(failure) => app.failed_to_write(&failure),
    }
}
