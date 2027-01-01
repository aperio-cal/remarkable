//! The calendars and the task lists there are, and which of them this device shows.

use std::collections::HashMap;

use cal_core::color::ContainerColor;
use cal_core::home::Home;
use cal_core::message::key;
use cal_core::sources::{source_tree, AccountOfSources, Source, SourceRow, SourceRows};
use cal_core::task_form::TaskListTakes;
use cal_core::visibility::{SourceKind, Visibility};
use cal_core::ColorLabelId;
use serde::Deserialize;
use serde_json::json;

use crate::engine::{Answer, Engine};
use crate::screen::{Act, Block, Choice, Screen};
use crate::words::{own, Words};

/// The calendars or the task lists of an account.
pub(crate) struct Section {
    pub account: String,
    kind: SourceKind,
    pub sources: Vec<Named>,
}

impl Section {
    pub fn is_of_tasks(&self) -> bool {
        self.kind == SourceKind::Tasks
    }
}

pub(crate) struct Named {
    pub id: String,
    /// What it is called, after those it is below.
    pub text: String,
    is_shown: bool,
}

pub(crate) struct Sources {
    calendars: Vec<Listed>,
    lists: Vec<Listed>,
    visibility: Visibility,
}

/// What is read of a calendar or a list (`host_core::wire`).
#[derive(Deserialize)]
pub(crate) struct Listed {
    pub id: String,
    pub account_id: String,
    pub name: String,
    pub color: Option<ContainerColor>,
    #[serde(default)]
    pub color_label: Option<ColorLabelId>,
    #[serde(default)]
    parent_id: Option<String>,
    #[serde(default)]
    pub read_only: bool,
    #[serde(default)]
    birthdays: Option<Birthdays>,
    /// What a task list keeps of its tasks.
    #[serde(default, rename = "task_capabilities")]
    pub takes: Option<TaskListTakes>,
}

/// It is made of the birthdays of an address book.
#[derive(Deserialize)]
struct Birthdays {
    list_name: String,
}

impl Listed {
    /// It is made of the birthdays of an address book.
    pub fn is_birthdays(&self) -> bool {
        self.birthdays.is_some()
    }
}

impl Sources {
    pub fn read(engine: &Engine, words: &Words) -> Answer<Self> {
        let lang = json!({ "lang": words.language });
        let mut calendars: Vec<Listed> = engine.ask("list_calendars", &lang)?;
        for calendar in &mut calendars {
            if let Some(Birthdays { list_name }) = &calendar.birthdays {
                let name = key("birthdays.calendarName").with("list", list_name.clone());
                calendar.name = words.say(&name.into());
            }
        }
        Ok(Self {
            calendars,
            lists: engine.ask("list_task_lists", &json!({}))?,
            visibility: engine.ask("visibility", &json!({}))?,
        })
    }

    pub fn calendar(&self, id: &str) -> Option<&Listed> {
        self.calendars.iter().find(|one| one.id == id)
    }

    pub fn list(&self, id: &str) -> Option<&Listed> {
        self.lists.iter().find(|one| one.id == id)
    }

    /// What each task list is called, by its id.
    pub fn list_names(&self) -> HashMap<String, String> {
        let names = self.lists.iter();
        names
            .map(|one| (one.id.clone(), one.name.clone()))
            .collect()
    }

    /// The ids of those that are shown.
    pub fn shown(&self, kind: SourceKind) -> Vec<&str> {
        let shown = self.of(kind).iter().filter(|one| self.shows(kind, one));
        shown.map(|one| one.id.as_str()).collect()
    }

    /// Where something new may go.
    pub fn homes(&self, kind: SourceKind) -> Vec<Home> {
        let homes = self.of(kind).iter().map(|one| Home {
            id: one.id.clone(),
            read_only: one.read_only,
            shown: self.shows(kind, one),
        });
        homes.collect()
    }

    fn of(&self, kind: SourceKind) -> &[Listed] {
        match kind {
            SourceKind::Calendars => &self.calendars,
            SourceKind::Tasks => &self.lists,
            SourceKind::Contacts => &[],
        }
    }

    fn shows(&self, kind: SourceKind, one: &Listed) -> bool {
        self.visibility.shows(kind, &one.id, one.read_only)
    }

    /// All of them, by their accounts.
    pub fn sections(&self, engine: &Engine, words: &Words) -> Answer<Vec<Section>> {
        let accounts: Vec<AccountOfSources> =
            engine.ask("list_accounts", &json!({ "lang": words.language }))?;
        let rows = |kind| {
            let rows = self.of(kind).iter().map(|one| SourceRow {
                id: one.id.clone(),
                account_id: one.account_id.clone(),
                name: one.name.clone(),
                parent_id: one.parent_id.clone(),
                shown: self.shows(kind, one),
            });
            rows.collect()
        };
        let tree = source_tree(&SourceRows {
            accounts: accounts.clone(),
            calendars: rows(SourceKind::Calendars),
            task_lists: rows(SourceKind::Tasks),
            contact_lists: Vec::new(),
            language: words.language.to_owned(),
        });
        let sections = tree.into_iter().flat_map(|account| {
            let named = accounts.iter().find(|one| one.id == account.id);
            let named = named.map_or(String::new(), |one| one.display_name.clone());
            account.sections.into_iter().map(move |section| {
                let mut sources = Vec::new();
                self.add(section.kind, &section.sources, "", &mut sources);
                Section {
                    account: named.clone(),
                    kind: section.kind,
                    sources,
                }
            })
        });
        Ok(sections.collect())
    }

    /// A list below another one is named with it.
    fn add(&self, kind: SourceKind, sources: &[Source], above: &str, all: &mut Vec<Named>) {
        for source in sources {
            let one = self.of(kind).iter().find(|one| one.id == source.id);
            let text = format!("{above}{}", one.map_or("", |one| &one.name));
            let below = format!("{text} / ");
            all.push(Named {
                id: source.id.clone(),
                text,
                is_shown: source.shown,
            });
            self.add(kind, &source.sources, &below, all);
        }
    }

    /// All of them to switch on and off, each with its `color`.
    pub fn show(
        &self,
        color: impl Fn(&Listed) -> Option<String>,
        engine: &Engine,
        words: &Words,
        screen: &mut Screen,
    ) -> Answer<()> {
        screen.heading(words.own("look.sources"), None);
        screen.text(words.own("look.sourcesWhy"));
        for section in self.sections(engine, words)? {
            let kind = match section.kind {
                SourceKind::Calendars => words.text("dialogs.search.calendarsLabel"),
                _ => words.text("dialogs.search.listsLabel"),
            };
            let label = own("look.of")
                .with("account", section.account)
                .with("kind", kind);
            let options = section.sources.into_iter().map(|one| {
                let mut all = self.of(section.kind).iter();
                let color = all.find(|it| it.id == one.id).and_then(&color);
                let act = Act::ShowSource {
                    kind: section.kind,
                    id: one.id,
                    shown: !one.is_shown,
                };
                Choice {
                    color,
                    ..Choice::new(one.text, one.is_shown, act)
                }
            });
            screen.body.push(Block::Choice {
                label: words.say(&label.into()),
                several: true,
                options: options.collect(),
            });
        }
        Ok(())
    }
}
