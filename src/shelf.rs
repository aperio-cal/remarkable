//! What a row is read with: where it is kept, which colours there are, and what you set.

use std::collections::{BTreeSet, HashMap};
use std::time::Duration;

use cal_core::color::ShownColor;
use cal_core::row_offers::{task_offers, TaskOffer, TaskRowFacts};
use cal_core::settings::Settings;
use cal_core::task_form::TaskListTakes;
use cal_core::task_status::priority_i18n_key;
use cal_core::{shown_color, ColorLabel, ColorLabelId, ColorSources, Section, Task, TaskStatus};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::engine::{Answer, Engine};
use crate::pick::Around;
use crate::screen::{Act, Choice, Entry, Screen};
use crate::sources::{Listed, Sources};
use crate::words::{own, Words};

/// How long the sections of lists that were never read may keep a screen waiting. They go on
/// being fetched, and the next look has them.
const SECTIONS_WITHIN: Duration = Duration::from_secs(2);

const NO_COLOR: &str = "dialogs.task.noColorLabel";

pub(crate) struct Shelf {
    pub sources: Sources,
    pub settings: Settings,
    labels: Vec<ColorLabel>,
    /// By their lists, as far as they were read.
    pub sections: HashMap<String, Vec<Section>>,
}

impl Shelf {
    pub fn read(engine: &Engine, words: &Words) -> Answer<Self> {
        Ok(Self {
            sources: Sources::read(engine, words)?,
            settings: engine.ask("settings", &json!({}))?,
            labels: engine.ask("list_color_labels", &json!({}))?,
            sections: HashMap::new(),
        })
    }

    /// Read the sections of these lists.
    pub fn read_sections(&mut self, lists: BTreeSet<String>, engine: &Engine, words: &Words) {
        #[derive(Deserialize)]
        struct Read {
            sections: Vec<Section>,
        }
        let asked = lists
            .iter()
            .map(|list| json!({ "list_id": list, "language": words.language }));
        let read: Vec<Option<Read>> = engine.ask_each("list_sections", asked, SECTIONS_WITHIN);
        let read = lists.into_iter().zip(read);
        let read = read.filter_map(|(list, read)| Some((list, read?.sections)));
        self.sections.extend(read);
    }

    /// How the calendar stands here.
    pub fn around(&self, words: &Words) -> Around {
        Around {
            today: words.today(),
            week_starts_on: self.settings.week_starts_on,
            time_step: self.settings.time_step_minutes,
        }
    }

    /// What a task list keeps of its tasks.
    pub fn takes(&self, list: &str) -> Option<TaskListTakes> {
        self.sources.list(list)?.takes.clone()
    }

    /// What the colour `id` is called, or that there is none.
    pub fn color_name(&self, id: Option<&ColorLabelId>, words: &Words) -> String {
        let mut labels = self.labels.iter();
        let label = labels.find(|label| Some(&label.id) == id);
        label.map_or_else(|| words.text(NO_COLOR), |label| label.name.clone())
    }

    /// The colours for `field`, which holds `current`: those with a name, and that one, which may
    /// be a colour alone.
    pub fn colors(
        &self,
        field: &str,
        current: Option<&ColorLabelId>,
        words: &Words,
        screen: &mut Screen,
    ) {
        let take = |value| Act::Take {
            field: field.to_owned(),
            value,
        };
        let none = Choice::new(words.text(NO_COLOR), current.is_none(), take(Value::Null));
        let labels = self.labels.iter();
        let labels = labels.filter(|label| !label.ad_hoc || Some(&label.id) == current);
        let labels = labels.map(|label| Choice {
            text: label.name.clone(),
            color: Some(label.hex.clone()),
            taken: current == Some(&label.id),
            act: take(json!(label.id)),
        });
        screen.choice(String::new(), std::iter::once(none).chain(labels));
    }

    fn color(&self, of: &ColorSources) -> Option<String> {
        shown_color(of, &self.labels).hex
    }

    /// The colour to draw something in, and what it is called where it is its own: not every
    /// tablet shows colours.
    pub fn painted(&self, of: &ColorSources, words: &Words) -> (Option<String>, Option<String>) {
        let ShownColor { hex, label_name } = shown_color(of, &self.labels);
        let said = label_name.map(|name| words.say(&own("color").with("name", name).into()));
        (hex, said)
    }

    /// All calendars and lists to switch on and off.
    pub fn show_sources(&self, engine: &Engine, words: &Words, screen: &mut Screen) -> Answer<()> {
        let color = |one: &Listed| self.color(&inside(Some(one)));
        self.sources.show(color, engine, words, screen)
    }

    /// A row of `task`, without its times and what else there is to say of it.
    pub fn task(&self, task: &Task, facts: TaskRowFacts, words: &Words) -> Entry {
        let list = self.sources.list(&task.list_id);
        let section = self.sections.get(&task.list_id).and_then(|sections| {
            let is_in = |one: &&Section| Some(&one.id) == task.section_id.as_ref();
            sections.iter().find(is_in)
        });
        let colors = ColorSources {
            label: task.color_label.clone(),
            section: section.and_then(|one| self.color_of(one.color_label.as_ref())),
            ..inside(list)
        };
        // A turn to come is not done yet, whatever the one is that stands there now.
        let state = match facts.is_to_come {
            true => TaskStatus::Open,
            false => task.status,
        };
        let facts = TaskRowFacts {
            is_only_to_read: list.is_some_and(|list| list.read_only),
            ..facts
        };
        let id = || task.id.clone();
        let offers = task_offers(facts);
        let does = |offer, act| offers.contains(&offer).then_some(act);
        let priority = priority_i18n_key(task.priority, self.settings.priority_scale);
        let mut detail: Vec<_> = priority.map(|name| words.text(name)).into_iter().collect();
        let (color, its_name) = self.painted(&colors, words);
        detail.extend(its_name);
        detail.extend(words.waits(task.pending));
        Entry {
            title: task.title.clone(),
            detail,
            color,
            state: Some(state),
            act: does(TaskOffer::Edit, Act::OpenTask { task: id() }),
            press: does(TaskOffer::Toggle, Act::Press { task: id() }),
            is_off: matches!(state, TaskStatus::Completed | TaskStatus::Cancelled),
            ..Entry::default()
        }
    }

    /// What the colour `id` looks like.
    pub fn color_of(&self, id: Option<&ColorLabelId>) -> Option<String> {
        self.color(&ColorSources {
            label: id.cloned(),
            ..ColorSources::default()
        })
    }
}

/// The lists of these tasks that are in a section.
pub(crate) fn with_sections<'a>(tasks: impl Iterator<Item = &'a Task>) -> BTreeSet<String> {
    let tasks = tasks.filter(|task| task.section_id.is_some());
    tasks.map(|task| task.list_id.clone()).collect()
}

/// What a calendar or a list gives to all that is in it.
pub(crate) fn inside(container: Option<&Listed>) -> ColorSources {
    ColorSources {
        container_label: container.and_then(|it| it.color_label.clone()),
        container_native: container.and_then(|it| it.color.as_ref().map(|it| it.hex.clone())),
        ..ColorSources::default()
    }
}
