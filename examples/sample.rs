//! Fills a folder with a few calendars, appointments and tasks around today, to look at the app
//! with something in it: `cargo run --example sample -- <folder>`, then
//! `cargo run -- --text <folder> de`.

use std::path::Path;
use std::sync::Arc;

use anyhow::{anyhow, Context};
use aperio_host::{HostEvent, HostObserver};
use aperio_remarkable::engine::Engine;
use cal_core::contact_form::{ContactForm, TypedChannel};
use cal_core::{WallPolicy, Zone};
use chrono::{DateTime, Datelike, Days, NaiveDate, Utc};
use serde_json::{json, Value};

const ZONE: &str = "Europe/Berlin";

fn main() -> anyhow::Result<()> {
    let dir = std::env::args_os().nth(1).context("which folder?")?;
    fill(Path::new(&dir), Utc::now().date_naive())
}

pub struct Deaf;

impl HostObserver for Deaf {
    fn told(&self, _: HostEvent) {}
}

/// Everything that can stand on a day stands on `today`, in Berlin.
pub fn fill(dir: &Path, today: NaiveDate) -> anyhow::Result<()> {
    let engine = Engine::open(dir, Arc::new(Deaf))?;
    let ask = |name: &str, arguments: Value| {
        let answer = engine.ask::<Value>(name, &arguments);
        answer.map_err(|failure| anyhow!("{name}: {failure:?}"))
    };
    let container = |kind: &str, name: &str, hex: &str| {
        let mut new = json!({ "kind": kind, "name": name });
        if kind != "calendars" {
            new["account_id"] = json!("local");
        }
        let made = ask("create_container", json!({ "new": new }))?;
        let label = ask("get_or_create_ad_hoc_color_label", json!({ "hex": hex }))?;
        let at = json!({ "kind": kind, "id": made["id"], "name": name });
        let colour = json!({ "container": at, "colour": label["id"] });
        ask("colour_container", colour)?;
        anyhow::Ok(made["id"].clone())
    };
    let work = container("calendars", "Arbeit", "#1f5fbf")?;
    let family = container("calendars", "Familie", "#c0392b")?;
    let home = container("tasks", "Zuhause", "#2e7d32")?;
    let friends = container("contacts", "Freunde", "#6a1b9a")?;

    let berlin = Zone::named(ZONE).context("Berlin")?;
    let at = |day: i32, hour: u32, minute: u32| -> anyhow::Result<DateTime<Utc>> {
        let away = Days::new(day.unsigned_abs().into());
        let day = if day < 0 { today - away } else { today + away };
        let wall = day.and_hms_opt(hour, minute, 0).context("a time")?;
        berlin.to_utc(wall, WallPolicy::Rfc5545).context("a moment")
    };
    let event = |calendar: &Value, title: &str, start, end, more: Value| {
        let mut event = json!({
            "calendar_id": calendar, "title": title, "description": null, "location": null,
            "start": start, "end": end, "all_day": false, "recurrence": null,
            "color_label": null, "reminders": [], "sound": null, "attendees": [], "tzid": ZONE,
            "end_tzid": ZONE,
        });
        for (name, value) in more.as_object().into_iter().flatten() {
            event[name] = value.clone();
        }
        ask("create_event", json!({ "request": event }))
    };
    let daily = json!({ "recurrence": { "rrule": "FREQ=DAILY;COUNT=10", "exceptions": [] } });
    event(&work, "Standup", at(-2, 9, 0)?, at(-2, 9, 15)?, daily)?;
    let planning = "Planung des nächsten Quartals mit allen Abteilungen und Gästen";
    let place = json!({ "location": "Besprechungsraum 3" });
    event(&work, planning, at(0, 10, 0)?, at(0, 11, 30)?, place)?;
    // The same appointment in both calendars.
    let dentist = |calendar: &Value| {
        let start = at(0, 14, 30)?;
        let made = event(calendar, "Zahnarzt", start, at(0, 15, 0)?, json!({}))?;
        anyhow::Ok(json!({
            "calendar_id": calendar, "event_id": made["id"], "title": "Zahnarzt", "start": start,
        }))
    };
    let both = json!({ "event": dentist(&family)?, "other": dentist(&work)? });
    ask("group_with", both)?;
    event(&family, "Konzert", at(0, 22, 0)?, at(1, 1, 0)?, json!({}))?;
    let whole_days = json!({ "all_day": true, "tzid": null, "end_tzid": null });
    event(
        &family,
        "Besuch von Oma",
        at(-1, 0, 0)?,
        at(2, 0, 0)?,
        whole_days,
    )?;

    // A leap year, so that any day is in it.
    let born = today.with_year(1992).context("a day of 1992")?;
    let ada = ContactForm {
        list_id: friends.as_str().context("an id")?.to_owned(),
        display_name: "Ada Lovelace".into(),
        emails: vec![TypedChannel {
            value: "ada@example.com".into(),
            ..TypedChannel::default()
        }],
        birthday: Some(born),
        ..ContactForm::default()
    };
    let ada = json!({ "form": ada, "contact": null, "photo": null });
    let sure = json!({ "answers": {}, "go": true });
    ask(
        "save_contact",
        json!({ "save": ada, "said": sure, "lang": "de" }),
    )?;

    let task = |title: &str, more: Value| {
        let mut task = json!({
            "title": title, "description": null, "status": "open", "priority": "medium",
            "scheduled_date": null, "scheduled_time": null, "deadline_date": null,
            "deadline_time": null, "recurrence": null, "parent_id": null, "color_label": null,
            "reminders": [], "sound": null,
        });
        for (name, value) in more.as_object().into_iter().flatten() {
            task[name] = value.clone();
        }
        let asked = json!({ "list_id": home, "task": task, "asked": { "by": "you" } });
        ask("create_task", asked)
    };
    let from_five = json!({
        "scheduled_date": today, "scheduled_time": "17:00:00", "scheduled_end_time": "18:00:00",
    });
    task("Einkaufen", from_five)?;
    task("Steuererklärung", json!({ "deadline_date": today }))?;
    let until = json!({
        "scheduled_date": today, "deadline_date": today + Days::new(3), "status": "in_progress",
    });
    let gift = task("Geschenk besorgen", until)?;
    task("Karte schreiben", json!({ "parent_id": gift["id"] }))?;
    task("Fenster putzen", json!({ "priority": "high" }))?;
    task("Altglas wegbringen", json!({ "status": "completed" }))?;
    Ok(())
}
