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
use serde_json::json;

use crate::engine::{Answer, Engine};
use crate::screen::{Act, Entry};
use crate::sources::{Listed, Sources};
use crate::words::Words;

/// How long the sections of lists that were never read may keep a screen waiting. They go on
/// being fetched, and the next look has them.
const SECTIONS_WITHIN: Duration = Duration::from_secs(2);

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

    /// What a task list keeps of its tasks.
    pub fn takes(&self, list: &str) -> Option<TaskListTakes> {
        self.sources.list(list)?.takes.clone()
    }

    pub fn label(&self, id: &ColorLabelId) -> Option<&ColorLabel> {
        self.labels.iter().find(|label| label.id == *id)
    }

    /// Those with a name, and `current`, which may be a colour alone.
    pub fn labels_offered<'a>(
        &'a self,
        current: Option<&'a ColorLabelId>,
    ) -> impl Iterator<Item = &'a ColorLabel> {
        let labels = self.labels.iter();
        labels.filter(move |label| !label.ad_hoc || Some(&label.id) == current)
    }

    pub fn color(&self, own: &ColorSources) -> Option<String> {
        let ShownColor { hex, .. } = shown_color(own, &self.labels);
        hex
    }

    /// A row of `task`, without its times and what else there is to say of it.
    pub fn task(&self, task: &Task, facts: TaskRowFacts, words: &Words) -> Entry {
        let list = self.sources.list(&task.list_id);
        let section = self.sections.get(&task.list_id).and_then(|sections| {
            let is_in = |one: &&Section| Some(&one.id) == task.section_id.as_ref();
            sections.iter().find(is_in)
        });
        let own = ColorSources {
            label: task.color_label.clone(),
            section: section.and_then(|one| self.section_color(one)),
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
        detail.extend(words.waits(task.pending));
        Entry {
            title: task.title.clone(),
            detail,
            color: self.color(&own),
            state: Some(state),
            act: does(TaskOffer::Edit, Act::OpenTask { task: id() }),
            press: does(TaskOffer::Toggle, Act::Press { task: id() }),
            is_off: matches!(state, TaskStatus::Completed | TaskStatus::Cancelled),
            ..Entry::default()
        }
    }

    fn section_color(&self, section: &Section) -> Option<String> {
        self.color(&ColorSources {
            label: section.color_label.clone(),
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
