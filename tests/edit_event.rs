//! Appointments as somebody writes them: a new one with everything, one of a series, one in two
//! calendars, and one that is left or deleted again.

mod device;

use aperio_remarkable::screen::{Act, Screen};
use chrono::Days;
use device::{body, does, taken, titles, today, value, Device};
use serde_json::{json, Value};

/// The line of the calendar for `title`.
fn line(screen: &Screen, title: &str) -> String {
    let lines = body(screen);
    let line = lines.iter().find(|line| line.contains(title));
    line.unwrap_or_else(|| panic!("{title}: {lines:?}")).clone()
}

/// Save it with these fields filled.
fn save(device: &mut Device, typed: &[(&str, &str)]) -> Screen {
    device.type_and_tap(typed, Act::Save)
}

#[test]
fn a_new_appointment_has_everything_that_was_chosen() {
    let (mut device, day) = Device::new(today());
    let screen = device.tap(day.action.unwrap().act);
    assert_eq!(screen.title, "Neuer Termin");
    assert_eq!(screen.name, format!("{}/event", day.name));
    assert_eq!(value(&screen, "Kalender"), "Arbeit");
    assert_eq!(value(&screen, "Teilnehmer"), "Niemand");

    // Without a title it stays, and says why.
    let screen = device.tap(Act::Save);
    assert_eq!(screen.name, format!("{}/event", day.name));
    assert!(screen.notice.is_some());

    device.type_and_press(&[("title", "Abflug")], "Kalender");
    let screen = device.press("Familie");
    assert_eq!(value(&screen, "Titel"), "Abflug");
    assert_eq!(value(&screen, "Kalender"), "Familie");

    // The end keeps its distance from the start.
    device.press("Startzeit");
    device.press("08");
    let screen = device.press("45");
    assert_eq!(value(&screen, "Startzeit"), "08:45");
    assert_eq!(value(&screen, "Endzeit"), "09:45");

    // It ends on another clock.
    let screen = device.press("Zeitzone Ende");
    let zones = body(&screen).len();
    let screen = device.type_and_tap(&[("city", "tokyo")], Act::FindZone);
    assert!(body(&screen).len() < zones);
    let tokyo = body(&screen).pop().unwrap();
    let (_, tokyo) = tokyo.split_once(". ").unwrap();
    assert!(tokyo.starts_with("Tokyo"), "{tokyo}");
    let screen = device.press(tokyo);
    assert!(value(&screen, "Zeitzone Ende").starts_with("Tokyo"));

    // Somebody by the address, and somebody by the name.
    device.press("Teilnehmer");
    let add = "Hinzufügen";
    let screen = device.type_and_press(&[("guest.0", "bob@example.com")], add);
    assert!(line(&screen, "bob@example.com").ends_with("entfernen"));
    let screen = device.type_and_press(&[("guest.1", "Nobody")], add);
    assert!(screen.notice.unwrap().contains("E-Mail-Adresse"));
    device.type_and_press(&[("guest.1", "ada")], add);
    let screen = device.press("Ada Lovelace, ada@example.com");
    assert!(screen.has_field("guest.2"));
    let screen = device.tap(Act::Back);
    assert!(value(&screen, "Teilnehmer").contains("ada@example.com"));

    device.press("Wiederholung");
    device.press("Täglich");
    let far = [("repeat.interval", "99999999999")];
    let screen = device.type_and_press(&far, "Nach Anzahl");
    assert_eq!(value(&screen, "Alle wie viele Tage"), "365");
    device.type_and_press(&[("repeat.interval", "1")], "Nach Anzahl");
    let screen = device.type_and_tap(&[("repeat.count", "3")], Act::Back);
    assert_eq!(value(&screen, "Wiederholung"), "jeden Tag, 3 Mal");

    let typed = [("location", "Gate 7"), ("description", "Mit Pass")];
    let screen = save(&mut device, &typed);
    assert_eq!(screen.name, day.name);
    // The tablet has no program for mails.
    let said = screen.notice.clone().unwrap();
    assert!(
        said.contains("Abflug") && said.contains("Mailprogramm"),
        "{said}"
    );
    assert!(line(&screen, "Abflug").contains("Familie · Gate 7"));

    device.press("Abflug");
    let screen = device.press("Ganze Serie");
    assert_eq!(value(&screen, "Wiederholung"), "jeden Tag, 3 Mal");
    assert_eq!(value(&screen, "Beschreibung"), "Mit Pass");
    assert!(value(&screen, "Zeitzone Ende").starts_with("Tokyo"));
}

/// The display is slow, so whoever taps once more means what was there before.
#[test]
fn a_second_tap_opens_nothing_twice() {
    let (mut device, day) = Device::new(today());
    let form = device.tap(day.action.unwrap().act);
    let line = does(&form, "Kalender").unwrap();
    let calendars = device.tap(line.clone());
    assert_eq!(device.tap(line).name, calendars.name);
    assert_eq!(device.press("Familie").name, form.name);
}

#[test]
fn one_of_a_series_is_changed_alone() {
    let today = today();
    let (mut device, day) = Device::new(today);
    let screen = device.press("Standup");
    assert_eq!(screen.title, "Serientermin bearbeiten");
    // Back to where it was asked.
    assert_eq!(device.press("Abbrechen").name, day.name);

    device.press("Standup");
    let screen = device.press("Nur diesen Termin");
    assert_eq!(value(&screen, "Titel"), "Standup");
    let screen = save(&mut device, &[("title", "Standup im Park")]);
    assert_eq!(screen.name, day.name);
    assert!(titles(&screen).contains(&"Standup im Park"));
    let tomorrow = device.press("Vor");
    assert!(titles(&tomorrow).contains(&"Standup"));

    // From here on it is gone, and before it is not.
    device.press("Standup");
    device.press("Diesen und alle folgenden");
    let screen = device.press("Löschen");
    assert!(screen.name.ends_with("/event/question"), "{}", screen.name);
    let screen = device.press("Löschen");
    assert_eq!(screen.name, tomorrow.name);
    assert!(!titles(&screen).contains(&"Standup"));
    assert!(titles(&device.press("Zurück")).contains(&"Standup im Park"));
}

#[test]
fn a_change_goes_to_the_other_calendar() {
    let today = today();
    let (mut device, day) = Device::new(today);
    device.press("Zahnarzt");
    let screen = save(&mut device, &[("location", "Hauptstraße 3")]);
    assert_eq!(screen.title, "Die anderen Kopien");
    // The save itself is through, and says so.
    assert!(screen.notice.unwrap().contains("Zahnarzt"));
    let screen = device.press("Mitziehen");
    assert_eq!(screen.name, day.name);
    assert_eq!(screen.notice.as_deref(), Some("Eine Kopie aktualisiert."));
    // Both say the same, so they are one line still.
    let dentists = titles(&screen).into_iter();
    assert_eq!(dentists.filter(|title| *title == "Zahnarzt").count(), 1);

    device.press("Zahnarzt");
    save(&mut device, &[("location", "Hauptstraße 4")]);
    let screen = device.press("Andere unverändert lassen");
    assert_eq!(screen.name, day.name);
    assert!(line(&screen, "Zahnarzt").contains("Hauptstraße 4"));

    // Its guests are not theirs, so nothing is asked, and what was said stays.
    device.press("Zahnarzt");
    device.press("Teilnehmer");
    let guest = [("guest.0", "bob@example.com")];
    device.type_and_press(&guest, "Hinzufügen");
    let screen = save(&mut device, &[]);
    assert_eq!(screen.name, day.name);
    let said = screen.notice.unwrap();
    assert!(
        said.contains("Zahnarzt") && said.contains("Mailprogramm"),
        "{said}"
    );
}

#[test]
fn what_is_new_can_become_a_task_and_back() {
    let today = today();
    let (mut device, day) = Device::new(today);
    device.tap(day.action.unwrap().act);
    let screen = device.type_and_press(&[("title", "Kuchen")], "Aufgabe");
    assert_eq!(screen.title, "Neue Aufgabe");
    assert_eq!(screen.name, format!("{}/task", day.name));
    assert_eq!(value(&screen, "Titel"), "Kuchen");
    assert_ne!(value(&screen, "Geplant für"), "Geplanten Tag hinzufügen");

    // What the other form has no place for goes only with a word.
    let screen = device.type_and_press(&[("description", "Mit Kirschen")], "Termin");
    assert_eq!(screen.title, "Änderungen verwerfen?");
    let screen = device.press("Weiter bearbeiten");
    assert_eq!(value(&screen, "Beschreibung"), "Mit Kirschen");
    device.press("Termin");
    let screen = device.press("Verwerfen");
    assert_eq!(screen.title, "Neuer Termin");
    assert_eq!(value(&screen, "Titel"), "Kuchen");
    assert_eq!(value(&screen, "Beschreibung"), "");

    // It is still new, so the title would be lost.
    let screen = device.tap(Act::Back);
    assert_eq!(screen.title, "Änderungen verwerfen?");
    assert_eq!(device.press("Verwerfen").name, day.name);
    // Nothing was typed, so nothing is asked.
    device.tap(Act::NewEvent { day: Some(today) });
    assert_eq!(device.tap(Act::Back).name, day.name);
}

#[test]
fn whole_days_and_birthdays() {
    let today = today();
    let (mut device, day) = Device::new(today);
    device.press("Besuch von Oma (2/3)");
    let screen = device.press("Ganztägig");
    assert!(!value(&screen, "Startzeit").is_empty());
    let screen = device.press("Ganztägig");
    assert!(!body(&screen).iter().any(|line| line.contains("Startzeit")));
    device.press("Enddatum");
    let screen = device.tap(Act::Take {
        field: "end.day".into(),
        value: serde_json::json!(today),
    });
    assert_ne!(value(&screen, "Enddatum"), value(&screen, "Startdatum"));
    let screen = save(&mut device, &[]);
    assert!(line(&screen, "Besuch von Oma").contains("(2/2)"));

    // A birthday is only shown.
    let ada = titles(&screen).into_iter().find(|it| it.contains("Ada"));
    let ada = ada.unwrap().to_owned();
    let screen = device.press(&ada);
    assert_eq!(screen.title, "Geburtstag");
    assert!(screen.action.is_none());
    assert_eq!(device.tap(Act::Back).name, day.name);

    // On a day of its own, where one looks at one.
    let next = device.press("Vor");
    let screen = device.tap(next.action.unwrap().act);
    let there = (today + Days::new(1)).format("%-d. ").to_string();
    assert!(value(&screen, "Startdatum").contains(&there));
    assert_eq!(taken(&screen, ""), ["Termin"]);
}

/// Not every tablet shows colours.
#[test]
fn a_colour_of_its_own_is_named() {
    let (device, day) = Device::new(today());
    let mut device = device.after(|engine| {
        let label = json!({ "name": "Wichtig", "hex": "#c0392b" });
        engine.ask::<Value>("create_color_label", &label).unwrap();
    });
    assert!(!line(&day, "Konzert").contains("Farbe"));
    device.press("Konzert (1/2)");
    device.press("Farb-Label");
    let screen = device.press("Wichtig");
    assert_eq!(value(&screen, "Farb-Label"), "Wichtig");
    let screen = save(&mut device, &[]);
    assert!(line(&screen, "Konzert").ends_with("(1/2) (Familie · Farbe Wichtig)"));
}
