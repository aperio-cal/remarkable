//! What a row is read with: where it is kept, which colours there are, and what you set.

use std::collections::{BTreeSet, HashMap};
use std::time::Duration;

use cal_core::color::ShownColor;
use cal_core::row_offers::{task_offers, TaskOffer, TaskRowFacts};
use cal_core::settings::Settings;
use cal_core::task_status::priority_i18n_key;
use cal_core::{shown_color, ColorLabel, ColorSources, Section, Task, TaskStatus};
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
    /// By their lists. Only of lists that have a task in one.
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

    /// Read the sections these tasks are in.
    pub fn read_sections<'a>(
        &mut self,
        tasks: impl Iterator<Item = &'a Task>,
        engine: &Engine,
        words: &Words,
    ) {
        #[derive(Deserialize)]
        struct Read {
            sections: Vec<Section>,
        }
        let lists: BTreeSet<_> = tasks
            .filter(|task| task.section_id.is_some())
            .map(|task| task.list_id.clone())
            .collect();
        let asked = lists
            .iter()
            .map(|list| json!({ "list_id": list, "language": words.language }));
        let read: Vec<Option<Read>> = engine.ask_each("list_sections", asked, SECTIONS_WITHIN);
        let read = lists.into_iter().zip(read);
        self.sections = read
            .filter_map(|(list, read)| Some((list, read?.sections)))
            .collect();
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
        let press = || Act::Press {
            task: task.id.clone(),
        };
        let priority = priority_i18n_key(task.priority, self.settings.priority_scale);
        let mut detail: Vec<_> = priority.map(|name| words.text(name)).into_iter().collect();
        detail.extend(words.waits(task.pending));
        Entry {
            title: task.title.clone(),
            detail,
            color: self.color(&own),
            state: Some(state),
            press: task_offers(facts).contains(&TaskOffer::Toggle).then(press),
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

/// What a calendar or a list gives to all that is in it.
pub(crate) fn inside(container: Option<&Listed>) -> ColorSources {
    ColorSources {
        container_label: container.and_then(|it| it.color_label.clone()),
        container_native: container.and_then(|it| it.color.as_ref().map(|it| it.hex.clone())),
        ..ColorSources::default()
    }
}
