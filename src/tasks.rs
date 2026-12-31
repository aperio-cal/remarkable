//! The task list: by how far the tasks are, or by their lists.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use cal_core::message::{key, Message};
use cal_core::row_offers::TaskRowFacts;
use cal_core::task_grouping::{
    GroupKind, GroupableTask, GroupingInput, GroupingRow, TaskGroupBy, CANCELLED_GROUP_ID,
    DEFERRED_GROUP_ID, DONE_GROUP_ID,
};
use cal_core::task_words::{task_day_words, DatedTask};
use cal_core::visibility::SourceKind;
use cal_core::{group_tasks, Task, TaskUser};
use chrono::NaiveDate;
use serde_json::json;

use crate::engine::{Answer, Engine};
use crate::screen::{Act, Block, Entry, Screen, Tab};
use crate::shelf::{with_sections, Shelf};
use crate::words::{own, Words};

/// Holds how the tasks are grouped on this tablet.
const FILE: &str = "tasks.json";

/// The tasks of all lists that are shown, as they were read last.
pub(crate) struct Tasks {
    by: TaskGroupBy,
    today: NaiveDate,
    tasks: Vec<Task>,
    rows: Vec<GroupingRow>,
    shelf: Shelf,
}

/// The groups that are folded before anybody opens one: what is over, and what is to come.
pub(crate) fn folded_at_first() -> HashSet<String> {
    [DONE_GROUP_ID, CANCELLED_GROUP_ID, DEFERRED_GROUP_ID]
        .map(str::to_owned)
        .into()
}

/// How they were grouped last.
pub(crate) fn kept(dir: &Path) -> TaskGroupBy {
    let kept = std::fs::read_to_string(dir.join(FILE)).unwrap_or_default();
    serde_json::from_str(&kept).unwrap_or_default()
}

pub(crate) fn keep(dir: &Path, by: TaskGroupBy) -> std::io::Result<()> {
    std::fs::write(dir.join(FILE), json!(by).to_string())
}

impl Tasks {
    pub fn read(
        by: TaskGroupBy,
        folded: &HashSet<String>,
        today: NaiveDate,
        engine: &Engine,
        words: &Words,
    ) -> Answer<Self> {
        let mut shelf = Shelf::read(engine, words)?;
        let mut tasks: Vec<Task> = Vec::new();
        for list in shelf.sources.shown(SourceKind::Tasks) {
            let held: Vec<Task> = engine.ask("get_tasks", &json!({ "list_id": list }))?;
            tasks.extend(held);
        }
        shelf.read_sections(with_sections(tasks.iter()), engine, words);
        let own_people: HashMap<String, Option<TaskUser>> = engine.ask("own_people", &json!({}))?;
        let rows = group_tasks(&GroupingInput {
            tasks: tasks.iter().map(groupable).collect(),
            lists: shelf.sources.list_names(),
            sections: shelf.sections.clone(),
            today,
            current_user_by_list: own_people,
            group_by: by,
            scale: shelf.settings.priority_scale,
            collapsed: folded.clone(),
            language: words.language.to_owned(),
        });
        Ok(Self {
            by,
            today,
            tasks,
            rows,
            shelf,
        })
    }

    pub fn task(&self, id: &str) -> Option<&Task> {
        self.tasks.iter().find(|task| task.id == id)
    }

    /// `is_fetching`: more may come any moment.
    pub fn screen(&self, is_fetching: bool, folded: &HashSet<String>, words: &Words) -> Screen {
        let mut screen = Screen {
            name: "tasks".into(),
            title: words.text("views.tasks.title"),
            ..Screen::default()
        };
        // The groups one is in, by their depth.
        let mut inside: Vec<GroupKind> = Vec::new();
        for row in &self.rows {
            if let Some(head) = &row.group {
                inside.truncate(row.depth);
                inside.push(head.kind);
                if !row.hidden {
                    screen.body.push(Block::Heading {
                        text: words.say(&head.title),
                        act: Some(Act::Fold {
                            group: row.id.clone(),
                        }),
                        folded: Some(folded.contains(&row.id)),
                        depth: row.depth,
                    });
                }
            } else if let (false, Some(task)) = (row.hidden, self.task(&row.id)) {
                let mut entry = self.entry(task, inside.contains(&GroupKind::List), words);
                // One below a group is as far in as that group.
                entry.depth = row.depth.saturating_sub(1);
                screen.body.push(Block::Entry(entry));
            }
        }
        if screen.body.is_empty() {
            screen.text(words.text(match is_fetching {
                true => "views.loading",
                false => "views.tasks.empty",
            }));
        }
        screen
    }

    /// How else they can be grouped.
    pub fn tabs(&self, words: &Words) -> Vec<Tab> {
        let by = [(TaskGroupBy::State, "state"), (TaskGroupBy::List, "list")];
        let tabs = by.map(|(by, name)| {
            let text = words.text(&format!("views.tasks.groupBy.{name}"));
            Tab::new(text, Act::GroupTasks { by }).taken(self.by == by)
        });
        tabs.into()
    }

    /// `is_named`: a heading above says which list it is in.
    fn entry(&self, task: &Task, is_named: bool, words: &Words) -> Entry {
        let facts = TaskRowFacts {
            is_subtask: task.parent_id.is_some(),
            ..TaskRowFacts::default()
        };
        let mut entry = self.shelf.task(task, facts, words);
        let mut detail = Vec::new();
        if !is_named {
            let list = self.shelf.sources.list(&task.list_id);
            detail.extend(list.map(|list| list.name.clone()));
        }
        let dated = DatedTask {
            status: task.status,
            completed_at: task.completed_at,
            resurface_date: task.resurface_date,
            scheduled_date: task.scheduled_date,
            deadline_date: task.deadline_date,
        };
        let day = task_day_words(&dated, self.today);
        // Without a day there is nothing to say of it.
        if day != Message::from(key("views.tasks.dueNone")) {
            detail.push(words.say(&day));
        }
        if !task.assignees.is_empty() {
            let names: Vec<_> = task.assignees.iter().map(|one| one.name.as_str()).collect();
            let of = own("tasks.for").with("names", names.join(", "));
            detail.push(words.say(&of.into()));
        }
        detail.append(&mut entry.detail);
        entry.detail = detail;
        entry
    }
}

fn groupable(task: &Task) -> GroupableTask {
    GroupableTask {
        id: task.id.clone(),
        list_id: task.list_id.clone(),
        title: task.title.clone(),
        status: task.status,
        priority: task.priority,
        scheduled_date: task.scheduled_date,
        resurface_date: task.resurface_date,
        parent_id: task.parent_id.clone(),
        section_id: task.section_id.clone(),
        assignees: task.assignees.clone(),
        updated_at: task.updated_at,
        completed_at: task.completed_at,
    }
}
