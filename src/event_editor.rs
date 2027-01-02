//! An appointment while it is written: the form of the core (`cal_core::event_form`), and the
//! screens its values are chosen on.

use cal_core::event_form::{
    event_form_changed, event_form_shown, event_form_with, EdgeShown, EventForm, EventFormChange,
    EventFormGiven, EventFormOn, EventFormShown, RepeatFieldShown,
};
use cal_core::event_repeat::EventRepeatChange;
use cal_core::event_zone_form::ZoneEdge;
use cal_core::guests::{enter_guest, GuestEntered, GuestOffer};
use cal_core::message::{key, Message, Slot};
use cal_core::question::{Said, Step};
use cal_core::task_repeat::number_typed;
use cal_core::typed_times::{TimePart, TypedTime};
use cal_core::zone_picker::ZonesAsked;
use cal_core::{series_master_id, Event};
use chrono::{NaiveDate, NaiveTime};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::app::{App, Place};
use crate::editor::{choose, set, what_is_new, Editor, Turned};
use crate::engine::{taken, Answer, Engine};
use crate::errand::{Errand, Question};
use crate::pick::{self, Around, Choosing, Chosen, CITY};
use crate::repeat::{Ends, RepeatFields, MOST_TURNS};
use crate::screen::{Act, Back, Block, Choice, Input, Screen, Tab, Typed};
use crate::shelf::Shelf;
use crate::words::{own, Words};

pub(crate) struct EventEditor {
    /// The screen one came from.
    from: String,
    form: EventForm,
    /// The form as it was opened.
    opened: EventForm,
    given: EventFormGiven,
    /// What stands in the field for one more guest.
    guest: String,
    /// How many were added from it.
    added: usize,
    /// Whom the address books have for what stands there.
    found: Vec<GuestOffer>,
    /// What a time zone is looked for by.
    city: String,
    choosing: Choosing,
    shelf: Shelf,
    around: Around,
}

/// A birthday. Nobody keeps an appointment for it, so it is only shown.
pub(crate) struct Birthday {
    from: String,
    event: Event,
}

/// What an appointment opens with (`aperio_host::calls::event_editor::EventEditor`).
#[derive(Deserialize)]
#[serde(tag = "is", rename_all = "snake_case")]
enum Opened {
    Form {
        form: Box<EventForm>,
        given: Box<EventFormGiven>,
    },
    Birthday {
        event: Box<Event>,
    },
}

/// The place for what `open_event` answered.
pub(crate) fn opened(answer: Value, from: String, engine: &Engine, words: &Words) -> Answer<Place> {
    let (form, given) = match taken(answer)? {
        Opened::Form { form, given } => (*form, *given),
        Opened::Birthday { event } => {
            let event = *event;
            return Ok(Place::Birthday(Box::new(Birthday { from, event })));
        }
    };
    let shelf = Shelf::read(engine, words)?;
    let mut opened = form.clone();
    if matches!(given.on, EventFormOn::New) {
        // It is not saved anywhere yet.
        opened.title.clear();
    }
    Ok(Place::Event(Box::new(EventEditor {
        from,
        form,
        opened,
        given,
        guest: String::new(),
        added: 0,
        found: Vec::new(),
        city: String::new(),
        choosing: Choosing::default(),
        around: shelf.around(words),
        shelf,
    })))
}

impl EventEditor {
    fn shown(&self) -> EventFormShown {
        event_form_shown(&self.form, &self.given)
    }

    /// The event as it is stored; none for a new one.
    fn stored(&self) -> Option<&Event> {
        match &self.given.on {
            EventFormOn::Stored { shown, .. } => Some(shown),
            _ => None,
        }
    }

    /// The fields of the edge that `field` belongs to.
    fn edge(&self, field: &str) -> Option<(ZoneEdge, &TypedTime)> {
        let times = &self.form.times;
        match field.split_once('.')? {
            ("start", _) => Some((ZoneEdge::Start, &times.start)),
            ("end", _) => Some((ZoneEdge::End, &times.end)),
            _ => None,
        }
    }

    fn change(&mut self, change: EventFormChange, said: &Said) -> Turned {
        match event_form_with(&self.form, change.clone(), &self.given, said) {
            Step::Done(turn) => {
                self.form = turn.form;
                Turned::Done(turn.said)
            }
            Step::Ask(question) => Turned::Asks(Question::of(&question)),
            Step::Refused { why } => Turned::Stays(why),
            Step::Ready(_) if said.go => Turned::default(),
            Step::Ready(_) => {
                let answers = said.answers.clone();
                self.change(change, &Said { answers, go: true })
            }
        }
    }

    fn repeat(&mut self, change: EventRepeatChange, said: &Said) -> Turned {
        self.change(EventFormChange::Repeat { change }, said)
    }

    /// The guests with `entry` among them.
    fn with_guest(&self, entry: &str) -> GuestEntered {
        let organizer = self.shown().organizer;
        enter_guest(self.form.attendees.clone(), entry, organizer.as_deref())
    }

    fn take_guests(&mut self, entered: GuestEntered, said: &Said) -> Turned {
        self.guest.clear();
        self.added += 1;
        self.found.clear();
        let to = entered.guests;
        match self.change(EventFormChange::Guests { to }, said) {
            Turned::Done(more) => Turned::Done(entered.said.then(more)),
            other => other,
        }
    }

    /// Take what stands in the field for a guest, and look in the address books for it where
    /// that is no address.
    fn add_guest(&mut self, said: &Said, words: &Words) -> Turned {
        let entered = self.with_guest(&self.guest);
        if !entered.is_refused {
            return self.take_guests(entered, said);
        }
        if self.guest.trim().is_empty() || self.guest.contains('@') {
            return Turned::Stays(entered.said);
        }
        let asked = json!({ "typed": self.guest, "guests": self.form.attendees });
        let busy = words.text("dialogs.search.searching");
        Turned::Fetches(Errand::new("guest_offers", asked, busy, found))
    }

    fn whole(&self, words: &Words, screen: &mut Screen) {
        let form = &self.form;
        let shown = self.shown();
        let text = |name: &str| words.text(&format!("dialogs.event.{name}"));
        let can = |act: Option<Act>| act.filter(|_| !shown.is_to_read);
        screen.title = words.say(&shown.title.clone().into());
        if !shown.is_to_read || shown.has_color {
            let save = words.text("dialogs.task.section.save");
            screen.action = Some(Tab::new(save, Act::Save));
        }
        let waits = self.stored().and_then(|event| words.waits(event.pending));
        screen.text(waits.unwrap_or_default());
        if let Some(hint) = shown.hint.clone() {
            screen.text(words.say(&hint.into()));
        }
        if matches!(self.given.on, EventFormOn::New) {
            let day = day_of(&form.times.start);
            screen.body.push(what_is_new(true, day, words));
        }
        let typed = |id: &str, value: &str, input, screen: &mut Screen| {
            let label = text(&format!("fields.{id}"));
            match shown.is_to_read {
                false => screen.field(id, label, value.to_owned(), input),
                true if value.is_empty() => {}
                true => screen.line(label, value.to_owned(), None),
            }
        };
        typed("title", &form.title, Input::Text, screen);
        let mut calendars = shown.calendars.iter();
        let calendar = calendars.find(|one| one.id == form.calendar_id);
        let calendar = calendar.map_or_else(|| text("pickCalendar"), |one| one.name.clone());
        let act = choose("calendar").filter(|_| !shown.is_calendar_to_read);
        screen.line(text("fields.calendar"), calendar, act);

        match shown.is_to_read {
            false => screen.body.push(Block::Switch {
                text: text("fields.allDay"),
                on: form.all_day,
                act: set("all_day", json!(!form.all_day)),
            }),
            true if form.all_day => screen.text(text("fields.allDay")),
            true => {}
        }
        let edges = [
            ("start", &shown.start, &form.times.start),
            ("end", &shown.end, &form.times.end),
        ];
        for (name, edge, typed) in edges {
            let choose = |what: &str| can(choose(format!("{name}.{what}")));
            let label = |label: &cal_core::message::Sentence| words.say(&label.clone().into());
            let day = day_of(typed).map(|day| words.slot(Slot::NamedDate { named_date: day }));
            let day = day.unwrap_or_else(|| typed.date.clone());
            screen.line(label(&edge.date_label), day, choose("day"));
            if !form.all_day {
                screen.body.push(Block::Line {
                    label: label(&edge.time_label),
                    value: typed.time.clone(),
                    hint: edge.gap.as_ref().map(|gap| words.say(gap)),
                    act: choose("time"),
                });
            }
            if let Some(zone) = &edge.zone {
                let is_open = zone.list.is_some() && zone.waits.is_none();
                screen.body.push(Block::Line {
                    label: label(&zone.label),
                    value: label(&zone.zone),
                    hint: zone.waits.as_ref().map(label),
                    act: choose("zone").filter(|_| is_open),
                });
            }
        }
        for note in &shown.times_notes {
            let label = words.say(&note.label.clone().into());
            screen.line(label, words.say(&note.text), None);
        }
        typed("location", &form.location, Input::Text, screen);
        if let Some(note) = shown.scope.note.clone() {
            screen.text(words.say(&note.into()));
        }
        let repeat = match &shown.repeat {
            RepeatFieldShown::Unsaid => None,
            RepeatFieldShown::ToRead { text } => Some((text, None, None)),
            RepeatFieldShown::Fields { text, note, .. } => {
                let note = note.clone().map(|note| words.say(&note.into()));
                Some((text, note, choose("repeat")))
            }
        };
        if let Some((value, hint, act)) = repeat {
            screen.body.push(Block::Line {
                label: text("recurrence.label"),
                value: words.say(value),
                hint,
                act: can(act),
            });
        }
        self.guests_line(&shown, words, screen);
        let color = self.shelf.color_name(form.color_label.as_ref(), words);
        if shown.has_color {
            screen.line(text("fields.colorLabel"), color, choose("color"));
        }
        typed("description", &form.description, Input::Long, screen);
        if self.stored().is_some() && !shown.is_view_only {
            screen.button(text("delete"), Act::Delete);
        }
    }

    /// Who comes, who invites them, and whether they hear of a change.
    fn guests_line(&self, shown: &EventFormShown, words: &Words, screen: &mut Screen) {
        let form = &self.form;
        let label = words.text("dialogs.event.fields.attendees");
        let guests = form.attendees.join(", ");
        match (shown.is_to_read, guests.is_empty()) {
            (true, true) => {}
            (true, false) => screen.line(label, guests, None),
            (false, true) => {
                let nobody = words.text("dialogs.task.assignees.nobody");
                screen.line(label, nobody, choose("guests"));
            }
            (false, false) => screen.line(label, guests, choose("guests")),
        }
        if !shown.ways.is_empty() {
            let ways = shown.ways.iter().map(|one| {
                let label = words.say(&one.label.clone().into());
                Choice::new(label, one.is_chosen, set("way", json!(one.way)))
            });
            screen.choice(words.text("dialogs.event.invitationWay.legend"), ways);
        }
        if shown.asks_to_notify {
            screen.body.push(Block::Switch {
                text: words.text("dialogs.event.fields.notifyAttendees"),
                on: form.notify,
                act: set("notify", json!(!form.notify)),
            });
        }
        if let Some(notice) = &shown.notice {
            screen.text(words.say(notice));
        }
    }

    /// What can be chosen for `chosen`.
    fn choices(&self, chosen: &Chosen, words: &Words, screen: &mut Screen) {
        let field = chosen.field.as_str();
        let form = &self.form;
        let shown = self.shown();
        let text = |name: &str| words.text(&format!("dialogs.event.{name}"));
        let take = |value: Value| Act::Take {
            field: field.to_owned(),
            value,
        };
        match field {
            "calendar" => {
                screen.title = text("fields.calendar");
                let calendars = shown.calendars.iter().map(|one| {
                    let is_it = one.id == form.calendar_id;
                    Choice::new(one.name.clone(), is_it, take(json!(one.id)))
                });
                screen.choice(String::new(), calendars);
            }
            "color" => {
                screen.title = text("fields.colorLabel");
                let current = form.color_label.as_ref();
                self.shelf.colors(field, current, words, screen);
            }
            "guests" => self.guests(words, screen),
            "repeat" => self.repeat_page(&shown, words, screen),
            "repeat.until" => {
                let RepeatFieldShown::Fields {
                    repeat,
                    until_label,
                    ..
                } = shown.repeat
                else {
                    return;
                };
                screen.title = words.say(&until_label.into());
                let around = &self.around;
                around.day(field, chosen.month, repeat.until, words, screen);
            }
            _ => {
                let Some((edge, typed)) = self.edge(field) else {
                    return;
                };
                let named = match edge {
                    ZoneEdge::Start => shown.start,
                    ZoneEdge::End => shown.end,
                };
                self.when(chosen, &named, typed, words, screen);
            }
        }
    }

    /// The day, the time or the zone of an edge.
    fn when(
        &self,
        chosen: &Chosen,
        edge: &EdgeShown,
        typed: &TypedTime,
        words: &Words,
        screen: &mut Screen,
    ) {
        let field = chosen.field.as_str();
        let say = |label: &cal_core::message::Sentence| words.say(&label.clone().into());
        match field.rsplit_once('.').map(|(_, what)| what) {
            Some("day") => {
                screen.title = say(&edge.date_label);
                let taken = day_of(typed);
                self.around.day(field, chosen.month, taken, words, screen);
            }
            Some("time") => {
                screen.title = say(&edge.time_label);
                self.around.time(field, time_of(typed), words, screen);
            }
            _ => {
                let Some(zone) = &edge.zone else { return };
                screen.title = say(&zone.label);
                screen.text(say(&zone.zone));
                if let Some(list) = &zone.list {
                    self.zones(field, list, words, screen);
                }
            }
        }
    }

    fn zones(&self, field: &str, list: &ZonesAsked, words: &Words, screen: &mut Screen) {
        let take = |pick| {
            Some(Act::Take {
                field: field.to_owned(),
                value: json!(pick),
            })
        };
        pick::zones(list, &self.city, take, words, screen);
    }

    fn guests(&self, words: &Words, screen: &mut Screen) {
        let text = |name: &str| words.text(&format!("dialogs.event.attendees.{name}"));
        screen.title = words.text("dialogs.event.fields.attendees");
        let guests = &self.form.attendees;
        for (at, guest) in guests.iter().enumerate() {
            let mut others = guests.clone();
            others.remove(at);
            let remove = key("dialogs.event.attendees.removeLabel").with("name", guest.as_str());
            screen.body.push(Block::Row {
                text: words.say(&remove.into()),
                act: set("guests", json!(others)),
            });
        }
        screen.body.push(Block::Field {
            // One of its own for each, so that the next one begins empty.
            id: format!("guest.{}", self.added),
            label: text("inputLabel"),
            hint: None,
            value: self.guest.clone(),
            input: Input::Code,
            act: Some(set("guest", Value::Null)),
            button: Some(words.own("add")),
        });
        if self.found.is_empty() {
            return;
        }
        screen.heading(text("popupLabel"), None);
        for offer in &self.found {
            let named = key("dialogs.event.attendees.suggestionLabel")
                .with("name", offer.name.as_str())
                .with("email", offer.address.as_str());
            screen.body.push(Block::Row {
                text: words.say(&named.into()),
                act: set("guest.found", json!(offer.entry)),
            });
        }
    }

    fn repeat_page(&self, shown: &EventFormShown, words: &Words, screen: &mut Screen) {
        let text = |name: &str| words.text(&format!("dialogs.event.recurrence.{name}"));
        let say = |sentence: &cal_core::message::Sentence| words.say(&sentence.clone().into());
        screen.title = text("label");
        let RepeatFieldShown::Fields {
            beyond,
            note,
            repeat,
            fields,
            until_label,
            ..
        } = &shown.repeat
        else {
            return;
        };
        if let Some(beyond) = beyond {
            screen.line(say(&beyond.label), words.say(&beyond.text), None);
        }
        screen.text(note.as_ref().map(say).unwrap_or_default());
        let page = RepeatFields {
            of: "dialogs.event",
            words,
        };
        page.frequencies(&fields.frequencies, repeat.frequency, screen);
        let Some(frequency) = repeat.frequency else {
            return;
        };
        if let Some(interval) = &fields.interval {
            let hint = interval.note.as_ref().map(say);
            page.interval(frequency, repeat.interval, interval.is_open, hint, screen);
        }
        if fields.weekdays.is_some_and(|it| it.kept) {
            page.weekdays(&repeat.weekdays, screen);
        }
        let days = fields.days.iter().filter(|one| one.kept || one.is_chosen);
        let days: Vec<_> = days
            .map(|one| {
                let act = set("repeat.day", json!(one.day));
                Choice::new(words.say(&one.words), one.is_chosen, act)
            })
            .collect();
        if !days.is_empty() {
            screen.choice(text("by.label"), days);
        }
        screen.text(fields.days_note.as_ref().map(say).unwrap_or_default());
        let ends = Ends {
            offered: &fields.ends,
            taken: repeat.ends,
            count: repeat.count,
            until: repeat.until,
            until_label: say(until_label),
        };
        page.ends(&ends, screen);
    }
}

impl Editor for EventEditor {
    fn from(&self) -> &str {
        &self.from
    }

    fn title(&self) -> &str {
        &self.form.title
    }

    fn is_changed(&self, but_title: bool) -> bool {
        let mut form = self.form.clone();
        if but_title {
            form.title.clone_from(&self.opened.title);
        }
        let is_guest_typed = !self.guest.trim().is_empty();
        event_form_changed(&form, &self.opened, &self.given, is_guest_typed).is_changed
    }

    fn take(&mut self, typed: &Typed, words: &Words) {
        let screen = self.screen(words);
        let most = match self.shown().repeat {
            RepeatFieldShown::Fields { fields, .. } => fields.interval.map_or(1, |it| it.most),
            _ => 1,
        };
        let most = most.max(self.form.repeat.interval);
        for (id, text) in typed.iter().filter(|(id, _)| screen.has_field(id)) {
            let repeat = &self.form.repeat;
            match id.as_str() {
                "title" => self.form.title.clone_from(text),
                "location" => self.form.location.clone_from(text),
                "description" => self.form.description.clone_from(text),
                CITY => self.city.clone_from(text),
                "repeat.interval" => {
                    let typed = number_typed(text, 1, most);
                    if let Some(every) = typed.filter(|every| *every != repeat.interval) {
                        self.repeat(EventRepeatChange::Interval(every), &Said::default());
                    }
                }
                "repeat.count" => {
                    let typed = number_typed(text, 1, MOST_TURNS);
                    if let Some(count) = typed.filter(|count| *count != repeat.count) {
                        self.repeat(EventRepeatChange::Count(count), &Said::default());
                    }
                }
                _ if *text != self.guest => {
                    self.guest.clone_from(text);
                    self.found.clear();
                }
                _ => {}
            }
        }
    }

    fn choosing(&mut self) -> &mut Choosing {
        &mut self.choosing
    }

    fn choose(&mut self, field: String) {
        let edge = self.edge(&field).map(|(_, typed)| typed);
        let day = match edge {
            Some(typed) => day_of(typed),
            None => self.form.repeat.until,
        };
        let day = day.or_else(|| day_of(&self.form.times.start));
        self.city.clear();
        self.choosing.open(field, day.unwrap_or(self.around.today));
    }

    fn set(
        &mut self,
        field: &str,
        value: Value,
        said: &Said,
        _: &Engine,
        words: &Words,
    ) -> Answer<Turned> {
        use EventFormChange as C;
        use EventRepeatChange as R;
        let edge = self.edge(field).map(|(edge, _)| edge);
        let what = field.split_once('.').map(|(_, what)| what);
        let change = match (field, edge, what) {
            ("color", ..) => {
                self.form.color_label = taken(value)?;
                return Ok(Turned::default());
            }
            ("notify", ..) => {
                self.form.notify = taken(value)?;
                return Ok(Turned::default());
            }
            ("guest", ..) => return Ok(self.add_guest(said, words)),
            ("guest.found", ..) => {
                let entry: String = taken(value)?;
                let entered = self.with_guest(&entry);
                return Ok(match entered.is_refused {
                    true => Turned::Stays(entered.said),
                    false => self.take_guests(entered, said),
                });
            }
            ("guests", ..) => C::Guests { to: taken(value)? },
            ("calendar", ..) => C::Calendar { to: taken(value)? },
            ("all_day", ..) => C::AllDay { to: taken(value)? },
            ("way", ..) => C::Way { to: taken(value)? },
            (_, Some(edge), Some("day")) => {
                let to = taken::<NaiveDate>(value)?.to_string();
                let part = TimePart::Date;
                C::Time { edge, part, to }
            }
            (_, Some(edge), Some("time")) => {
                let to = taken::<NaiveTime>(value)?.format(CLOCK).to_string();
                let part = TimePart::Time;
                C::Time { edge, part, to }
            }
            (_, Some(edge), _) => {
                let pick = taken(value)?;
                C::Zone { edge, pick }
            }
            _ => {
                let change = match field {
                    "repeat.frequency" => R::Frequency(taken(value)?),
                    "repeat.weekdays" => R::Weekdays(taken(value)?),
                    "repeat.day" => R::Day(taken(value)?),
                    "repeat.ends" => R::Ends(taken(value)?),
                    "repeat.until" => R::Until(taken(value)?),
                    // From a screen that is not there any more.
                    _ => return Ok(Turned::default()),
                };
                C::Repeat { change }
            }
        };
        Ok(self.change(change, said))
    }

    fn save(&mut self, words: &Words) -> Result<Errand, Message> {
        // The guest who is typed goes along.
        if !self.guest.trim().is_empty() {
            let entered = self.with_guest(&self.guest);
            if entered.is_refused {
                if self.choosing.current().is_none() {
                    self.choose("guests".to_owned());
                }
                return Err(entered.said);
            }
            self.take_guests(entered, &Said::default());
        }
        let mut calendars = self.given.calendars.iter();
        let calendar = calendars.find(|one| one.id == self.form.calendar_id);
        let save = json!({
            "form": self.form, "on": self.given.on, "device": self.given.device,
            "invited_last": calendar.and_then(|one| one.invitation_way),
        });
        let save = json!({ "save": save, "language": words.language });
        Ok(Errand::new("save_event", save, words.own("saving"), saved).asks())
    }

    fn delete(&self, words: &Words) -> Errand {
        let (shown, slot) = match &self.given.on {
            EventFormOn::Stored { shown, slot, .. } => (Some(shown), *slot),
            _ => (None, None),
        };
        let removal = json!({
            "event_id": shown.map(|event| series_master_id(&event.id)),
            "calendar_id": shown.map(|event| &event.calendar_id),
            "title": shown.map(|event| &event.title),
            "occurrence": slot,
            "reach": slot.map(|_| self.form.scope),
            "language": words.language,
        });
        let removal = json!({ "removal": removal });
        Errand::new("remove_event", removal, words.own("deleting"), removed).asks_in("removal")
    }

    fn screen(&self, words: &Words) -> Screen {
        let mut screen = Screen {
            name: self.choosing.name(format!("{}/event", self.from)),
            back: Some(Back {
                text: words.own("back"),
                act: Act::Back,
            }),
            ..Screen::default()
        };
        match self.choosing.current() {
            Some(chosen) => self.choices(chosen, words, &mut screen),
            None => self.whole(words, &mut screen),
        }
        screen
    }
}

impl Birthday {
    pub fn screen(&self, words: &Words) -> Screen {
        let text = |name: &str| words.text(&format!("dialogs.event.{name}"));
        let mut screen = Screen {
            name: format!("{}/birthday", self.from),
            title: text("birthdayTitle"),
            ..Screen::default()
        };
        screen.text(self.event.title.clone());
        if let Some(age) = &self.event.description {
            let age = key("dialogs.event.birthdayAge").with("age", age.as_str());
            screen.text(words.say(&age.into()));
        }
        screen.text(text("birthdayHint"));
        screen
    }
}

const CLOCK: &str = "%H:%M";

fn day_of(typed: &TypedTime) -> Option<NaiveDate> {
    typed.date.parse().ok()
}

fn time_of(typed: &TypedTime) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(&typed.time, CLOCK).ok()
}

/// The address books were asked for a guest.
fn found(app: &mut App, answer: Answer<Value>) {
    match answer.and_then(taken::<Vec<GuestOffer>>) {
        Ok(offers) => {
            let Place::Event(editor) = &mut app.place else {
                return;
            };
            if offers.is_empty() {
                let entered = editor.with_guest(&editor.guest);
                app.say(&entered.said);
            } else {
                editor.found = offers;
            }
        }
        Err(failure) => app.failed_to_read(&failure),
    }
}

/// What became of a save (`host_core::event_edit::EventSaved`).
#[derive(Deserialize)]
struct Saved {
    said: Message,
    stands: String,
    written: Option<Written>,
    /// What may go to the other copies of the appointment.
    carry: Option<Value>,
    to_send: Vec<Value>,
}

#[derive(Deserialize)]
struct Written {
    part: String,
}

fn saved(app: &mut App, answer: Answer<Value>) {
    let saved: Saved = match answer.and_then(taken) {
        Ok(saved) => saved,
        Err(failure) => return app.failed_to_write(&failure),
    };
    if saved.stands == "nothing" {
        return app.warn(&saved.said);
    }
    if let (Place::Event(editor), Some(engine)) = (&app.place, app.engine()) {
        if saved.written.is_some_and(|written| written.part == "new") {
            let used = json!({ "kind": "calendars", "id": editor.form.calendar_id });
            // Where it cannot be kept, the next one begins in another calendar.
            let _ = engine.ask::<Value>("used", &used);
        }
    }
    app.go_back();
    say_with_mails(app, saved.said, &saved.stands, &saved.to_send);
    if let Some(change) = saved.carry {
        app.run(carry(&json!(change), &app.words));
    }
}

/// What became of a deletion (`host_core::event_removal::EventRemoved`).
#[derive(Deserialize)]
struct Removed {
    said: Message,
    to_send: Vec<Value>,
}

fn removed(app: &mut App, answer: Answer<Value>) {
    match answer.and_then(taken::<Removed>) {
        Ok(removed) => {
            app.go_back();
            say_with_mails(app, removed.said, "whole", &removed.to_send);
        }
        Err(failure) => app.failed_to_write(&failure),
    }
}

/// Say what became of it, and that the guests are to be told by mail. There is no program for
/// mails here.
fn say_with_mails(app: &mut App, said: Message, stands: &str, to_send: &[Value]) {
    match to_send.is_empty() {
        true => app.tell(&said, stands),
        false => app.warn(&said.then(own("event.toSend"))),
    }
}

/// How `change` goes to the other copies of its appointment.
fn carry(change: &Value, words: &Words) -> Errand {
    let change = json!({ "change": change });
    Errand::new("carry_change", change, words.own("saving"), carried).asks()
}

/// How far that has come (`host_core::event_carry::ChangeCarried`).
#[derive(Deserialize)]
struct Carried {
    said: Message,
    /// To ask, or to have read, next.
    next: Option<Question>,
    /// To go on with after that.
    rest: Option<Value>,
}

fn carried(app: &mut App, answer: Answer<Value>) {
    match answer.and_then(taken::<Carried>) {
        Ok(Carried {
            next: Some(question),
            rest,
            ..
        }) => {
            let goes_on = rest.is_some();
            let errand = carry(&json!(rest), &app.words);
            app.run(errand.begins_with(question, goes_on));
        }
        // Where nothing went along, what was said of the save still stands there.
        Ok(Carried { said, .. }) if said.0.is_empty() => {}
        Ok(Carried { said, .. }) => app.say(&said),
        Err(failure) => app.failed_to_write(&failure),
    }
}
