//! A task while it is written: the form of the core (`cal_core::task_form`), and the screens
//! its values are chosen on.

use std::collections::HashMap;

use cal_core::home::{home_for_new, homes_offered, Home};
use cal_core::message::{key, Slot};
use cal_core::recurrence_summary::task_repeat_words;
use cal_core::row_offers::TaskRowFacts;
use cal_core::task_form::{
    task_form, StoredTask, TaskForm, TaskFormChange, TaskFormGiven, TaskFormOn, TaskFormShown,
    TaskListTakes, TypedDay,
};
use cal_core::task_repeat::{number_typed, RepeatEnds, RepeatShown};
use cal_core::visibility::{LastUsed, SourceKind};
use cal_core::{
    MonthDay, PriorityScale, RecurrenceAnchor, RecurrenceFrequency, RecurrencePlacement, Task,
    TaskAssignment, TaskEffort, TaskPriority, TaskStatus, TaskUser, Weekday,
};
use chrono::{Datelike, NaiveDate, NaiveTime};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::app::{App, Place};
use crate::engine::{taken, Answer, Engine};
use crate::errand::Errand;
use crate::pick::{self, Around};
use crate::screen::{Act, Back, Block, Choice, Entry, Input, Screen, Tab, Typed};
use crate::shelf::Shelf;
use crate::words::Words;

/// So many turns can be asked for.
const MOST_TURNS: u32 = 9999;
const WEEKDAYS: [Weekday; 7] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
    Weekday::Saturday,
    Weekday::Sunday,
];

pub(crate) struct TaskEditor {
    /// The screen one came from.
    from: String,
    /// The task as it was opened; none for a new one.
    task: Option<Task>,
    form: TaskForm,
    /// The form as it was opened.
    opened: TaskForm,
    /// The titles of the subtasks that are created with it.
    subtasks: Vec<String>,
    /// What stands in the field for one more.
    subtask: String,
    /// How many were added from it.
    added: usize,
    /// The subtasks it has already.
    below: Vec<Task>,
    /// What is chosen on a screen of its own, the innermost last.
    choosing: Vec<Choosing>,
    shelf: Shelf,
    around: Around,
    /// With whom each list is shared, as far as somebody asked.
    people: HashMap<String, Vec<TaskUser>>,
    /// Who one is oneself in each list.
    own_people: HashMap<String, TaskUser>,
}

struct Choosing {
    field: String,
    /// The month that is looked at, where it is a day.
    month: NaiveDate,
}

/// What became of a task that was saved or deleted (`host_core::task_actions::TaskDone`).
#[derive(Deserialize)]
struct Done {
    said: cal_core::message::Message,
    stands: String,
    task: Option<Task>,
    to_create: Vec<String>,
}

impl TaskEditor {
    /// A task that is there.
    pub fn of(task: Task, from: String, engine: &Engine, words: &Words) -> Answer<Self> {
        let shelf = Shelf::read(engine, words)?;
        let mut held: Vec<Task> = engine.ask("get_tasks", &json!({ "list_id": task.list_id }))?;
        held.retain(|one| one.parent_id.as_ref() == Some(&task.id));
        let on = TaskFormOn::Task { task: task.clone() };
        let editor = Self::on(on, from, shelf, engine, words)?;
        Ok(Self {
            task: Some(task),
            below: held,
            ..editor
        })
    }

    /// A new one, planned for `day`.
    pub fn new(
        day: Option<NaiveDate>,
        from: String,
        engine: &Engine,
        words: &Words,
    ) -> Answer<Self> {
        let shelf = Shelf::read(engine, words)?;
        let used: LastUsed = engine.ask("last_used", &json!({}))?;
        let used = used.0.get(&SourceKind::Tasks).map(String::as_str);
        let list = home_for_new(&homes(&shelf), hidden_too(&shelf), None, used);
        let on = TaskFormOn::New {
            list_id: list.unwrap_or_default(),
            parent_id: None,
            title: String::new(),
            day,
        };
        Self::on(on, from, shelf, engine, words)
    }

    fn on(
        on: TaskFormOn,
        from: String,
        shelf: Shelf,
        engine: &Engine,
        words: &Words,
    ) -> Answer<Self> {
        let form = task_form(on);
        let settings = &shelf.settings;
        let around = Around {
            today: words.today(),
            week_starts_on: settings.week_starts_on,
            time_step: settings.time_step_minutes,
        };
        let mut editor = Self {
            from,
            task: None,
            opened: form.clone(),
            form,
            subtasks: Vec::new(),
            subtask: String::new(),
            added: 0,
            below: Vec::new(),
            choosing: Vec::new(),
            shelf,
            around,
            people: HashMap::new(),
            own_people: engine.ask("own_people", &json!({}))?,
        };
        editor.read_sections(engine, words);
        Ok(editor)
    }

    fn read_sections(&mut self, engine: &Engine, words: &Words) {
        let list = &self.form.list_id;
        if self.takes().sections && !self.shelf.sections.contains_key(list) {
            let list = list.clone();
            self.shelf.read_sections([list].into(), engine, words);
        }
    }

    /// What the list it is meant for keeps.
    fn takes(&self) -> TaskListTakes {
        self.shelf.takes(&self.form.list_id).unwrap_or_default()
    }

    fn shown(&self) -> TaskFormShown {
        let stored = self.task.as_ref().map(|task| StoredTask {
            completed_at: task.completed_at,
            takes: self.shelf.takes(&task.list_id),
        });
        self.form.shown(TaskFormGiven {
            takes: self.shelf.takes(&self.form.list_id),
            stored,
        })
    }

    /// Those to create, also the one that is typed and was not added.
    fn new_subtasks(&self) -> Vec<String> {
        let typed = Some(self.subtask.trim()).filter(|typed| !typed.is_empty());
        let mut all = self.subtasks.clone();
        all.extend(typed.map(str::to_owned));
        all
    }

    /// Whether something would be lost with it.
    pub fn is_changed(&self) -> bool {
        self.form.is_changed(&self.opened, &self.new_subtasks())
    }

    /// Keep what was typed into the fields that are to be seen.
    pub fn take(&mut self, typed: &Typed, words: &Words) {
        let screen = self.screen(words);
        for (id, text) in typed.iter().filter(|(id, _)| screen.has_field(id)) {
            let repeat = &mut self.form.repeat;
            match id.as_str() {
                "title" => self.form.title.clone_from(text),
                "description" => self.form.description.clone_from(text),
                "repeat.interval" => {
                    let least = u32::from(repeat.placement == RecurrencePlacement::Schedule);
                    let typed = number_typed(text, least, u32::MAX);
                    repeat.interval = typed.unwrap_or(repeat.interval);
                }
                "repeat.count" => {
                    let typed = number_typed(text, 1, MOST_TURNS);
                    repeat.count = typed.unwrap_or(repeat.count);
                }
                "repeat.day_of_month" => {
                    let typed = number_typed(text, 1, 31).and_then(|day| day.try_into().ok());
                    if typed.is_some() || text.trim().is_empty() {
                        repeat.day_of_month = typed;
                    }
                }
                _ => self.subtask.clone_from(text),
            }
        }
    }

    /// Go to where the value of `field` is chosen.
    pub fn choose(&mut self, field: String) {
        let day = self.day(&field).or(self.form.planned.day);
        let month = day.unwrap_or(self.around.today);
        self.choosing.push(Choosing { field, month });
    }

    /// Whether something was being chosen, which it is not any more.
    pub fn is_chosen(&mut self) -> bool {
        self.choosing.pop().is_some()
    }

    pub fn turn(&mut self, to: NaiveDate) {
        if let Some(choosing) = self.choosing.last_mut() {
            choosing.month = to;
        }
    }

    /// What has to be fetched before `field` can be chosen.
    pub fn missing(&self, field: &str, words: &Words) -> Option<Errand> {
        let list = &self.form.list_id;
        let is_known = field != "assignees" || self.people.contains_key(list);
        (!is_known).then(|| Errand {
            call: "task_list_members",
            arguments: json!({ "list_id": list }),
            busy: words.text("dialogs.task.assignees.loading"),
            through: people_came,
            said: None,
            question: None,
        })
    }

    /// `field` holds `value` now.
    pub fn set(&mut self, field: &str, value: Value, engine: &Engine, words: &Words) -> Answer<()> {
        let form = &mut self.form;
        match field {
            "section" => form.section_id = taken(value)?,
            "color" => form.color_label = taken(value)?,
            "effort" => form.effort = taken(value)?,
            "reminder_days" => form.deadline_reminder_days = taken(value)?,
            "assignees" => form.assignees = taken(value)?,
            "planned.until" => form.planned.until = taken(value)?,
            "deadline.time" => form.deadline.time = taken(value)?,
            "planned.day" if !value.is_null() => form.planned.day = taken(value)?,
            "deadline.day" if !value.is_null() => form.deadline.day = taken(value)?,
            "repeat.placement" => form.repeat.placement = taken(value)?,
            "repeat.anchor" => form.repeat.anchor = taken(value)?,
            "repeat.until" => form.repeat.until = taken(value)?,
            "subtasks" => self.subtasks = taken(value)?,
            "subtask" => {
                self.subtasks = self.new_subtasks();
                self.subtask.clear();
                self.added += 1;
            }
            _ => match fixed_date(field) {
                Some(at) => self.set_fixed_date(at, taken(value)?),
                None => self.change(field, value)?,
            },
        }
        if field == "list" {
            self.read_sections(engine, words);
        }
        Ok(())
    }

    /// Set a field that takes others along.
    fn change(&mut self, field: &str, value: Value) -> Answer<()> {
        use TaskFormChange as C;
        let change = match field {
            "list" => C::List { to: taken(value)? },
            "status" => C::Status { to: taken(value)? },
            "priority" => C::Priority { to: taken(value)? },
            "important" => C::Important { to: taken(value)? },
            "planned.day" => C::NotPlanned,
            "planned.time" => C::Time { to: taken(value)? },
            "deadline.day" => C::NoDeadline,
            "repeat.frequency" => C::Frequency {
                to: taken(value)?,
                takes: Some(self.takes()),
            },
            "repeat.weekdays" => C::Weekdays { to: taken(value)? },
            "repeat.ends" => C::Ends {
                to: taken(value)?,
                today: self.around.today,
            },
            // From a screen that is not there any more.
            _ => return Ok(()),
        };
        self.form = self.form.clone().with(change);
        Ok(())
    }

    /// The day of the year at this place is this one; without one there is none.
    fn set_fixed_date(&mut self, at: usize, day: Option<NaiveDate>) {
        let dates = &mut self.form.repeat.fixed_dates;
        let of = |day: NaiveDate| MonthDay {
            month: day.month() as u8,
            day: day.day() as u8,
        };
        match (day.map(of), dates.get_mut(at)) {
            (Some(day), Some(date)) => *date = day,
            (Some(day), None) => dates.push(day),
            (None, Some(_)) => {
                dates.remove(at);
            }
            (None, None) => {}
        }
    }

    /// The day a field holds.
    fn day(&self, field: &str) -> Option<NaiveDate> {
        match field {
            "planned.day" => self.form.planned.day,
            "deadline.day" => self.form.deadline.day,
            "repeat.until" => self.form.repeat.until,
            _ => {
                let dates = &self.form.repeat.fixed_dates;
                let date = fixed_date(field).and_then(|at| dates.get(at))?;
                comes_next(*date, self.around.today)
            }
        }
    }

    pub fn save(&mut self, words: &Words) -> Errand {
        // The typed one goes along, and must not be added once more meanwhile.
        self.subtasks = self.new_subtasks();
        self.subtask.clear();
        let save = json!({
            "form": self.form, "task": self.task, "subtasks": self.subtasks,
            "today": words.today(),
        });
        Errand {
            call: "save_task",
            arguments: json!({ "save": save }),
            busy: words.own("saving"),
            through: |app, answer| through(app, answer, false),
            said: Some(Default::default()),
            question: None,
        }
    }

    pub fn delete(&self, words: &Words) -> Errand {
        let deletion = json!({ "task": self.task, "today": words.today() });
        Errand {
            call: "delete_task",
            arguments: json!({ "deletion": deletion }),
            busy: words.own("deleting"),
            through: |app, answer| through(app, answer, true),
            said: Some(Default::default()),
            question: None,
        }
    }

    /// It goes on as the editor of what was created, where a part is still to be.
    fn goes_on(&mut self, task: Task, to_create: Vec<String>) {
        let left_on = std::mem::take(&mut self.form.left_on);
        self.opened = task_form(TaskFormOn::Task { task: task.clone() });
        self.form = TaskForm {
            left_on,
            ..self.opened.clone()
        };
        self.task = Some(task);
        self.subtasks = to_create;
    }

    pub fn screen(&self, words: &Words) -> Screen {
        let mut screen = Screen {
            name: format!("{}/task", self.from),
            back: Some(Back {
                text: words.own("back"),
                act: Act::Back,
            }),
            ..Screen::default()
        };
        for choosing in &self.choosing {
            screen.name = format!("{}/{}", screen.name, choosing.field);
        }
        match self.choosing.last() {
            Some(choosing) => self.choices(choosing, words, &mut screen),
            None => self.whole(words, &mut screen),
        }
        screen
    }

    fn whole(&self, words: &Words, screen: &mut Screen) {
        let form = &self.form;
        let shown = self.shown();
        let text = |name: &str| words.text(&format!("dialogs.task.{name}"));
        let set = |field: &str, value: Value| Act::Set {
            field: field.to_owned(),
            value,
        };
        let choose = |field: &str| {
            Some(Act::Choose {
                field: field.to_owned(),
            })
        };
        screen.title = text(match self.task {
            Some(_) => "editTitle",
            None => "newTitle",
        });
        screen.action = Some(Tab::new(text("section.save"), Act::Save));
        let waits = self
            .task
            .as_ref()
            .and_then(|task| words.waits(task.pending));
        screen.text(waits.unwrap_or_default());
        screen.field(
            "title",
            text("fields.title"),
            form.title.clone(),
            Input::Text,
        );

        let list = self.shelf.sources.list(&form.list_id);
        let list = list.map_or_else(|| text("pickList"), |list| list.name.clone());
        let locked = shown.list_locked.as_ref().map(|why| words.say(why));
        screen.body.push(Block::Line {
            label: text("fields.list"),
            value: list,
            act: choose("list").filter(|_| locked.is_none()),
            hint: locked,
        });
        if shown.sections {
            let section = self.section_name(words);
            screen.line(text("fields.section"), section, choose("section"));
        }

        self.when("planned", "scheduled", &form.planned, &shown, words, screen);
        if shown.until {
            let until = form.planned.until.map(clock);
            let until = until.unwrap_or_else(|| words.own("task.untilAdd"));
            let label = text("fields.scheduled.endTime");
            screen.line(label, until, choose("planned.until"));
        }
        self.when(
            "deadline",
            "deadline",
            &form.deadline,
            &shown,
            words,
            screen,
        );
        if !shown.reminder_days.is_empty() {
            let label = text("fields.deadlineReminder.label");
            let mut days = shown.reminder_days.iter();
            let days = days.find(|days| days.days == form.deadline_reminder_days);
            let days = days.map_or(String::new(), |days| words.say(&days.label));
            screen.line(label, days, choose("reminder_days"));
        }
        if shown.repeat.is_some() {
            let repeat = self.repeat_name(words);
            screen.line(text("recurrence.label"), repeat, choose("repeat"));
        }

        if self.shelf.settings.priority_scale == PriorityScale::Two {
            let is_important = form.priority.is_important();
            screen.body.push(Block::Switch {
                text: text("fields.important"),
                on: is_important,
                act: set("important", json!(!is_important)),
            });
        } else {
            let of = |to, name: &str| {
                let act = set("priority", json!(to));
                Choice::new(text(&format!("priority.{name}")), form.priority == to, act)
            };
            let all = [
                of(TaskPriority::Low, "low"),
                of(TaskPriority::Medium, "medium"),
                of(TaskPriority::High, "high"),
            ];
            screen.choice(text("fields.priority"), all);
        }
        let of = |to, name: &str| {
            let act = set("effort", json!(to));
            Choice::new(text(&format!("effort.{name}")), form.effort == to, act)
        };
        let all = [
            of(TaskEffort::Small, "small"),
            of(TaskEffort::Medium, "medium"),
            of(TaskEffort::Large, "large"),
        ];
        screen.choice(text("fields.effort"), all);
        let of = |to, name: &str| {
            let act = set("status", json!(to));
            Choice::new(text(&format!("status.{name}")), form.status == to, act)
        };
        let all = [
            of(TaskStatus::Open, "open"),
            of(TaskStatus::InProgress, "inProgress"),
            of(TaskStatus::Completed, "completed"),
            of(TaskStatus::Cancelled, "cancelled"),
        ];
        screen.choice(text("fields.status"), all);
        screen.text(
            shown
                .completed
                .map_or(String::new(), |done| words.say(&done)),
        );

        if shown.assignment != TaskAssignment::None {
            let names = shown.assignees.iter().map(|one| self.person(one, words));
            let mut names = names.collect::<Vec<_>>().join(", ");
            if names.is_empty() {
                names = text("assignees.nobody");
            }
            screen.line(text("fields.assignees"), names, choose("assignees"));
        }
        let color = form.color_label.as_ref();
        let color = color.and_then(|id| self.shelf.label(id));
        let color = color.map_or_else(|| text("noColorLabel"), |label| label.name.clone());
        screen.line(text("fields.colorLabel"), color, choose("color"));
        let description = text("fields.description");
        screen.field(
            "description",
            description,
            form.description.clone(),
            Input::Long,
        );

        if shown.subtasks || !self.subtasks.is_empty() {
            self.subtasks(shown.subtasks, words, screen);
        }
        if self.task.is_some() {
            screen.button(text("delete"), Act::Delete);
        }
    }

    /// A day and its time. `named` as the texts call it.
    fn when(
        &self,
        field: &str,
        named: &str,
        typed: &TypedDay,
        shown: &TaskFormShown,
        words: &Words,
        screen: &mut Screen,
    ) {
        let text = |name: &str| words.text(&format!("dialogs.task.fields.{named}.{name}"));
        let choose = |what: &str| {
            Some(Act::Choose {
                field: format!("{field}.{what}"),
            })
        };
        let day = typed
            .day
            .map(|day| words.slot(Slot::NamedDate { named_date: day }));
        let day = day.unwrap_or_else(|| text("addDate"));
        screen.line(text("legend"), day, choose("day"));
        if shown.times && typed.day.is_some() {
            let time = typed.time.map_or_else(|| text("addTime"), clock);
            let label = format!("{} – {}", text("legend"), text("time"));
            screen.line(label, time, choose("time"));
        }
    }

    /// `more`: the list keeps some.
    fn subtasks(&self, more: bool, words: &Words, screen: &mut Screen) {
        let text = |name: &str| words.text(&format!("dialogs.task.subtasks.{name}"));
        screen.heading(text("heading"), None);
        for task in &self.below {
            let facts = TaskRowFacts {
                is_subtask: true,
                ..TaskRowFacts::default()
            };
            // Only to be read here: it is ticked off and opened in the list.
            screen.body.push(Block::Entry(Entry {
                act: None,
                press: None,
                ..self.shelf.task(task, facts, words)
            }));
        }
        for (at, title) in self.subtasks.iter().enumerate() {
            let mut others = self.subtasks.clone();
            others.remove(at);
            let remove = key("dialogs.task.subtasks.removeAria").with("title", title.as_str());
            screen.body.push(Block::Row {
                text: words.say(&remove.into()),
                act: Act::Set {
                    field: "subtasks".into(),
                    value: json!(others),
                },
            });
        }
        if !more {
            screen.text(text("listNoSubtasks"));
            return;
        }
        // One of its own for each, so that the next one begins empty.
        let id = format!("subtask.{}", self.added);
        screen.field(&id, text("newAria"), self.subtask.clone(), Input::Text);
        let add = Act::Set {
            field: "subtask".into(),
            value: Value::Null,
        };
        screen.button(text("addButton"), add);
    }

    /// What `choosing` can be.
    fn choices(&self, choosing: &Choosing, words: &Words, screen: &mut Screen) {
        let field = choosing.field.as_str();
        let form = &self.form;
        let text = |name: &str| words.text(&format!("dialogs.task.{name}"));
        let take = |value: Value| Act::Take {
            field: field.to_owned(),
            value,
        };
        let days = |title: String, clear: Option<String>, screen: &mut Screen| {
            screen.title = title;
            let taken = self.day(field);
            let clear = clear.filter(|_| taken.is_some());
            self.around.day(field, choosing.month, taken, words, screen);
            if let Some(clear) = clear {
                pick::none(field, clear, screen);
            }
        };
        let time = |title: String, time: Option<NaiveTime>, clear: String, screen: &mut Screen| {
            screen.title = title;
            self.around.time(field, time, words, screen);
            if time.is_some() {
                pick::none(field, clear, screen);
            }
        };
        match field {
            "list" => {
                screen.title = text("fields.list");
                let current = Some(form.list_id.as_str()).filter(|id| !id.is_empty());
                let offered = homes_offered(&homes(&self.shelf), hidden_too(&self.shelf), current);
                let lists = offered.iter().filter_map(|id| self.shelf.sources.list(id));
                let lists = lists.map(|list| {
                    let is_it = list.id == form.list_id;
                    Choice::new(list.name.clone(), is_it, take(json!(list.id)))
                });
                screen.choice(String::new(), lists);
            }
            "section" => {
                screen.title = text("fields.section");
                let current = form.section_id.as_ref();
                let none = Choice::new(text("noSection"), current.is_none(), take(Value::Null));
                let sections = self.shelf.sections.get(&form.list_id);
                let mut all = vec![none];
                all.extend(sections.into_iter().flatten().map(|section| {
                    let is_it = current == Some(&section.id);
                    Choice::new(section.name.clone(), is_it, take(json!(section.id)))
                }));
                if let (Some(id), false) = (current, all.iter().any(|one| one.taken)) {
                    let unread = text("section.unreadCurrent");
                    all.push(Choice::new(unread, true, take(json!(id))));
                }
                screen.choice(String::new(), all);
            }
            "color" => {
                screen.title = text("fields.colorLabel");
                let labels = self.shelf.labels_offered(form.color_label.as_ref());
                let none = form.color_label.is_none();
                let none = Choice::new(text("noColorLabel"), none, take(Value::Null));
                let labels = labels.map(|label| Choice {
                    text: label.name.clone(),
                    color: Some(label.hex.clone()),
                    taken: form.color_label.as_ref() == Some(&label.id),
                    act: take(json!(label.id)),
                });
                screen.choice(String::new(), std::iter::once(none).chain(labels));
            }
            "reminder_days" => {
                screen.title = text("fields.deadlineReminder.label");
                screen.text(text("fields.deadlineReminder.hint"));
                let days = self.shown().reminder_days;
                let days = days.into_iter().map(|one| {
                    let is_it = one.days == form.deadline_reminder_days;
                    Choice::new(words.say(&one.label), is_it, take(json!(one.days)))
                });
                screen.choice(String::new(), days);
            }
            "planned.day" => {
                let clear = text("fields.scheduled.clear");
                days(text("fields.scheduled.legend"), Some(clear), screen);
            }
            "deadline.day" => {
                let clear = text("fields.deadline.clear");
                days(text("fields.deadline.legend"), Some(clear), screen);
            }
            "repeat.until" => days(text("recurrence.untilLabel"), None, screen),
            "planned.time" => {
                let title = text("fields.scheduled.legend");
                let clear = text("fields.scheduled.clearTime");
                time(title, form.planned.time, clear, screen);
            }
            "planned.until" => {
                let title = text("fields.scheduled.endTime");
                let clear = words.own("task.untilClear");
                time(title, form.planned.until, clear, screen);
            }
            "deadline.time" => {
                let title = text("fields.deadline.legend");
                let clear = text("fields.deadline.clearTime");
                time(title, form.deadline.time, clear, screen);
            }
            "assignees" => self.people(words, screen),
            "repeat" => {
                screen.title = text("recurrence.label");
                if let Some(shown) = self.shown().repeat {
                    self.repeat(&shown, words, screen);
                }
            }
            _ => {
                let clear = text("recurrence.fixedDateRemove");
                days(text("recurrence.fixedDatesLabel"), Some(clear), screen);
            }
        }
    }

    fn people(&self, words: &Words, screen: &mut Screen) {
        let text = |name: &str| words.text(&format!("dialogs.task.{name}"));
        screen.title = text("fields.assignees");
        let shown = self.shown();
        let (assigned, several) = (
            &shown.assignees,
            shown.assignment == TaskAssignment::Multiple,
        );
        let set = |value: Value| {
            let field = "assignees".to_owned();
            match several {
                true => Act::Set { field, value },
                false => Act::Take { field, value },
            }
        };
        // Whoever has it is there, also where the list is not shared with them any more.
        let mut all: Vec<&TaskUser> = assigned.iter().collect();
        let members = self.people.get(&self.form.list_id);
        for member in members.into_iter().flatten() {
            if !all.iter().any(|one| one.id == member.id) {
                all.push(member);
            }
        }
        let mut options = Vec::new();
        if !several {
            let nobody = text("assignees.nobody");
            options.push(Choice::new(nobody, assigned.is_empty(), set(json!([]))));
        }
        options.extend(all.into_iter().map(|one| {
            let has_it = assigned.iter().any(|it| it.id == one.id);
            let mut then = match several {
                true => assigned.clone(),
                false => Vec::new(),
            };
            match has_it && several {
                true => then.retain(|it| it.id != one.id),
                false => then.push(one.clone()),
            }
            Choice::new(self.person(one, words), has_it, set(json!(then)))
        }));
        if members.is_some_and(Vec::is_empty) {
            screen.text(text("assignees.empty"));
        }
        screen.body.push(Block::Choice {
            label: String::new(),
            several,
            options,
        });
    }

    fn repeat(&self, shown: &RepeatShown, words: &Words, screen: &mut Screen) {
        let repeat = &self.form.repeat;
        let text = |name: &str| words.text(&format!("dialogs.task.recurrence.{name}"));
        let set = |field: &str, value: Value| Act::Set {
            field: format!("repeat.{field}"),
            value,
        };
        let choose = |field: String| {
            Some(Act::Choose {
                field: format!("repeat.{field}"),
            })
        };
        let none = repeat.frequency.is_none();
        let none = Choice::new(text("none"), none, set("frequency", Value::Null));
        let frequencies = shown.frequencies.iter();
        // What the list does not keep cannot be chosen; what the task has stays to be read.
        let frequencies = frequencies
            .filter(|one| one.kept || repeat.frequency == Some(one.frequency))
            .map(|one| {
                let is_it = repeat.frequency == Some(one.frequency);
                let name = text(frequency_word(one.frequency));
                Choice::new(name, is_it, set("frequency", json!(one.frequency)))
            });
        screen.choice(String::new(), std::iter::once(none).chain(frequencies));
        let Some(frequency) = repeat.frequency else {
            return;
        };

        if let Some(interval) = shown.interval {
            let unit = json!(frequency);
            let unit = unit.as_str().unwrap_or_default().to_uppercase();
            let unit = key(format!("dialogs.task.recurrence.unit.{unit}"));
            let label = key("dialogs.task.recurrence.intervalLabel").with("unit", unit);
            let label = words.say(&label.into());
            let value = interval.value.to_string();
            match interval.kept {
                true => screen.field("repeat.interval", label, value, Input::Number),
                false => screen.line(label, value, None),
            }
            if interval.least == 0 {
                screen.text(text("backlogIntervalHint"));
            }
        }
        if shown.weekdays.is_some_and(|it| it.kept) {
            let days = WEEKDAYS.map(|day| {
                let mut then = repeat.weekdays.clone();
                let is_on = then.contains(&day);
                match is_on {
                    true => then.retain(|one| *one != day),
                    false => then.push(day),
                }
                let name = text(&format!("short.{}", &day.word()[..3]));
                Choice::new(name, is_on, set("weekdays", json!(then)))
            });
            screen.body.push(Block::Choice {
                label: text("weekdays"),
                several: true,
                options: days.into(),
            });
        }
        if shown.day_of_month.is_some_and(|it| it.kept) {
            let day = repeat.day_of_month.map(|day| day.to_string());
            screen.body.push(Block::Field {
                id: "repeat.day_of_month".into(),
                label: text("dayOfMonthLabel"),
                hint: Some(text("dayOfMonthHint")),
                value: day.unwrap_or_default(),
                input: Input::Number,
                act: None,
            });
        }

        let ends = shown.ends.iter();
        let ends = ends
            .filter(|one| one.kept || one.ends == repeat.ends)
            .map(|one| {
                let name = text(match one.ends {
                    RepeatEnds::Never => "end.never",
                    RepeatEnds::After => "end.count",
                    RepeatEnds::OnDate => "end.until",
                });
                Choice::new(name, one.ends == repeat.ends, set("ends", json!(one.ends)))
            });
        screen.choice(text("endLabel"), ends);
        let mut kept = shown.ends.iter().filter(|one| one.kept);
        let is_kept = kept.any(|one| one.ends == repeat.ends);
        match (repeat.ends, is_kept) {
            (RepeatEnds::Never, _) => {}
            (RepeatEnds::After, true) => {
                let count = repeat.count.to_string();
                screen.field("repeat.count", text("countLabel"), count, Input::Number);
            }
            (RepeatEnds::After, false) => {
                screen.line(text("countLabel"), repeat.count.to_string(), None);
            }
            (RepeatEnds::OnDate, kept) => {
                let day = repeat.until.map(|day| Slot::NamedDate { named_date: day });
                let day = day.map_or(String::new(), |day| words.slot(day));
                let act = choose("until".into()).filter(|_| kept);
                screen.line(text("untilLabel"), day, act);
            }
        }

        let of = |to, name: &str| {
            let is_it = repeat.placement == to;
            Choice::new(
                text(&format!("placement.{name}")),
                is_it,
                set("placement", json!(to)),
            )
        };
        let placements = [
            of(RecurrencePlacement::Schedule, "schedule"),
            of(RecurrencePlacement::Backlog, "backlog"),
        ];
        screen.choice(text("placementLabel"), placements);
        let of = |to, name: &str| {
            let is_it = repeat.anchor == to;
            Choice::new(
                text(&format!("anchor.{name}")),
                is_it,
                set("anchor", json!(to)),
            )
        };
        let anchors = [
            of(RecurrenceAnchor::FromDate, "fromDate"),
            of(RecurrenceAnchor::FromCompletion, "fromCompletion"),
        ];
        screen.choice(text("anchorLabel"), anchors);

        screen.heading(text("fixedDatesLabel"), None);
        screen.text(text("fixedDatesHint"));
        for (at, date) in repeat.fixed_dates.iter().enumerate() {
            let act = Act::Choose {
                field: format!("{FIXED_DATE}{at}"),
            };
            let day = comes_next(*date, self.around.today);
            let text = day.map_or(String::new(), |day| words.slot(Slot::Day { day }));
            screen.body.push(Block::Row { text, act });
        }
        let next = Act::Choose {
            field: format!("{FIXED_DATE}{}", repeat.fixed_dates.len()),
        };
        screen.button(text("fixedDateAdd"), next);
    }

    fn section_name(&self, words: &Words) -> String {
        let Some(id) = &self.form.section_id else {
            return words.text("dialogs.task.noSection");
        };
        let sections = self.shelf.sections.get(&self.form.list_id);
        let named = sections.and_then(|all| all.iter().find(|one| one.id == *id));
        named.map_or_else(
            || words.text("dialogs.task.section.unreadCurrent"),
            |section| section.name.clone(),
        )
    }

    fn repeat_name(&self, words: &Words) -> String {
        let text = |name: &str| words.text(&format!("dialogs.task.recurrence.{name}"));
        let repeat = &self.form.repeat;
        let Some((frequency, rule)) = repeat.frequency.zip(repeat.rule()) else {
            return text("none");
        };
        if !repeat.fixed_dates.is_empty() {
            return text("fixedDatesLabel");
        }
        let said = task_repeat_words(&rule).map(|said| words.say(&said));
        said.unwrap_or_else(|| text(frequency_word(frequency)))
    }

    fn person(&self, person: &TaskUser, words: &Words) -> String {
        let own = self.own_people.get(&self.form.list_id);
        if own.is_some_and(|own| own.id == person.id) {
            let you = key("dialogs.task.assignees.you").with("name", person.name.as_str());
            return words.say(&you.into());
        }
        person.name.clone()
    }
}

/// Before the place of one of the days a year on which it comes back.
const FIXED_DATE: &str = "repeat.fixed_dates.";

fn fixed_date(field: &str) -> Option<usize> {
    field.strip_prefix(FIXED_DATE)?.parse().ok()
}

/// The next such day of a year.
fn comes_next(date: MonthDay, today: NaiveDate) -> Option<NaiveDate> {
    let (month, day) = (date.month.into(), date.day.into());
    // The 29th of February may be up to eight years away.
    let mut years = (0..=8).map(|more| today.year() + more);
    years.find_map(|year| NaiveDate::from_ymd_opt(year, month, day).filter(|day| *day >= today))
}

fn clock(time: NaiveTime) -> String {
    time.format("%H:%M").to_string()
}

fn frequency_word(frequency: RecurrenceFrequency) -> &'static str {
    match frequency {
        RecurrenceFrequency::Daily => "daily",
        RecurrenceFrequency::Weekly => "weekly",
        RecurrenceFrequency::Monthly => "monthly",
        RecurrenceFrequency::Yearly => "yearly",
    }
}

fn homes(shelf: &Shelf) -> Vec<Home> {
    shelf.sources.homes(SourceKind::Tasks)
}

fn hidden_too(shelf: &Shelf) -> bool {
    shelf.settings.show_hidden_task_list_targets
}

fn people_came(app: &mut App, answer: Answer<Value>) {
    match answer.and_then(taken::<Vec<TaskUser>>) {
        Ok(members) => {
            if let Place::Task(editor) = &mut app.place {
                let list = editor.form.list_id.clone();
                editor.people.insert(list, members);
                editor.choose("assignees".into());
            }
        }
        Err(failure) => app.failed_to_read(&failure),
    }
}

fn through(app: &mut App, answer: Answer<Value>, is_deleted: bool) {
    let done: Done = match answer.and_then(taken) {
        Ok(done) => done,
        Err(failure) => return app.failed_to_write(&failure),
    };
    let said = app.words.say(&done.said);
    match (&mut app.place, done.task) {
        (Place::Task(editor), Some(task)) if !is_deleted && !done.to_create.is_empty() => {
            editor.goes_on(task, done.to_create);
        }
        _ if done.stands == "nothing" => {}
        _ => app.go_back(),
    }
    app.notice = Some(said).filter(|said| !said.is_empty());
}
