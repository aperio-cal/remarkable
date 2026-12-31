//! Tasks as somebody writes them: a new one with everything, one that repeats, one that is
//! left or deleted again.

mod device;

use aperio_remarkable::screen::{Act, Block, Screen};
use chrono::{Datelike, Days, NaiveDate, Utc};
use device::{body, Device};

fn today() -> NaiveDate {
    let berlin = cal_core::Zone::named("Europe/Berlin").unwrap();
    berlin.wall(Utc::now()).date()
}

/// What stands on the line called `label`.
fn value<'a>(screen: &'a Screen, label: &str) -> &'a str {
    let value = screen.body.iter().find_map(|block| match block {
        Block::Line {
            label: one, value, ..
        }
        | Block::Field {
            label: one, value, ..
        } if one == label => Some(value),
        _ => None,
    });
    value.unwrap_or_else(|| panic!("{label}: {screen:?}"))
}

/// Which of those under `label` are taken.
fn taken(screen: &Screen, label: &str) -> Vec<String> {
    let options = screen.body.iter().find_map(|block| match block {
        Block::Choice {
            label: one,
            options,
            ..
        } if one == label => Some(options),
        _ => None,
    });
    let options = options.unwrap_or_else(|| panic!("{label}: {screen:?}"));
    let taken = options.iter().filter(|option| option.taken);
    taken.map(|option| option.text.clone()).collect()
}

/// The titles of the tasks on the screen.
fn titles(screen: &Screen) -> Vec<&str> {
    let titles = screen.body.iter().filter_map(|block| match block {
        Block::Entry(entry) => Some(entry.title.as_str()),
        _ => None,
    });
    titles.collect()
}

#[test]
fn a_new_task_has_everything_that_was_chosen() {
    let today = today();
    let (mut device, day) = Device::new(today);
    let screen = device.tap(day.action.unwrap().act);
    assert_eq!(screen.title, "Neue Aufgabe");
    assert_eq!(screen.name, format!("{}/task", day.name));
    assert_eq!(value(&screen, "Liste"), "Zuhause");
    let on_today = value(&screen, "Geplant für").to_owned();
    assert!(on_today.contains(&today.year().to_string()));

    // Without a title it stays, and says why.
    let screen = device.tap(Act::Save);
    let missing = "Bitte gib einen Titel ein.";
    assert_eq!(screen.notice.as_deref(), Some(missing));

    // Another day, by its place in the month.
    let screen = device.type_and_press(&[("title", "Blumen gießen")], "Geplant für");
    assert_eq!(screen.title, "Geplant für");
    let month = &screen.bar[0][1].text;
    let there = device.press("Vor");
    assert_ne!(&there.bar[0][1].text, month);
    let screen = device.press("Zurück");
    assert_eq!(&screen.bar[0][1].text, month);
    let tomorrow = screen.body.iter().find_map(|block| match block {
        Block::Row { text, .. } if text.starts_with("Morgen — ") => Some(text.clone()),
        _ => None,
    });
    let screen = device.press(&tomorrow.unwrap());
    assert_eq!(value(&screen, "Titel"), "Blumen gießen");
    assert_ne!(value(&screen, "Geplant für"), on_today);

    // A time: the hour stays there, the minute is the end of it.
    let screen = device.press("Geplant für – Uhrzeit");
    assert_eq!(screen.title, "Geplant für");
    let screen = device.press("14");
    assert_eq!(screen.title, "Geplant für");
    let screen = device.press("30");
    assert_eq!(value(&screen, "Geplant für – Uhrzeit"), "14:30");
    device.press("Bis");
    device.press("16");
    let screen = device.press("30");
    assert_eq!(value(&screen, "Bis"), "16:30");

    let screen = device.press("Hoch");
    assert_eq!(taken(&screen, "Priorität"), ["Hoch"]);
    let screen = device.press("Klein");
    assert_eq!(taken(&screen, "Aufwand"), ["Klein"]);

    // Two subtasks: one that is added, and one that is only typed. One that is taken away again
    // does not come back into the field.
    device.type_and_press(&[("subtask.0", "Schlauch")], "Hinzufügen");
    let screen = device.press("Unteraufgabe „Schlauch\" entfernen");
    assert!(screen.has_field("subtask.1"));
    let screen = device.type_and_press(&[("subtask.1", "Kanne füllen")], "Hinzufügen");
    assert!(body(&screen)
        .iter()
        .any(|line| line.contains("„Kanne füllen")));
    let typed = [
        ("subtask.2", "Balkon"),
        ("description", "Auch oben\nund unten"),
    ];
    let screen = device.type_and_tap(&typed, Act::Save);
    // Back on the day it was opened from.
    assert_eq!(screen.name, day.name);
    assert!(screen.notice.unwrap().contains("Blumen gießen"));

    // Tomorrow is still to come, and folded.
    let screen = device.tap(Act::OpenTasks);
    let folded = screen.body.iter().filter_map(|block| match block {
        Block::Heading { act, folded, .. } if *folded == Some(true) => act.clone(),
        _ => None,
    });
    let screen = folded.fold(screen.clone(), |_, unfold| device.tap(unfold));
    for title in ["Blumen gießen", "Kanne füllen", "Balkon"] {
        assert!(titles(&screen).contains(&title), "{title}: {screen:?}");
    }
    let screen = device.press("Blumen gießen");
    assert_eq!(screen.title, "Aufgabe bearbeiten");
    assert_eq!(value(&screen, "Beschreibung"), "Auch oben\nund unten");
    assert_eq!(value(&screen, "Geplant für – Uhrzeit"), "14:30");
    assert_eq!(value(&screen, "Bis"), "16:30");
    assert_eq!(taken(&screen, "Priorität"), ["Hoch"]);
    assert_eq!(titles(&screen).len(), 2);
}

#[test]
fn a_task_repeats_as_it_is_told_to() {
    let today = today();
    let (mut device, _) = Device::new(today);
    device.tap(Act::OpenTasks);
    device.press("Fenster putzen");
    let screen = device.press("Wiederholung");
    assert_eq!(taken(&screen, ""), ["Keine"]);
    device.press("Wöchentlich");
    let screen = device.type_and_press(&[("repeat.interval", "3")], "Mo");
    assert_eq!(value(&screen, "Alle wie viele Wochen"), "3");
    device.press("Fr");
    let screen = device.press("Bis Datum");
    assert_eq!(taken(&screen, "Wochentage"), ["Mo", "Fr"]);
    // An end on a day begins with one.
    let until = value(&screen, "Ende-Datum").to_owned();
    assert!(!until.is_empty());
    device.press("Ende-Datum");
    // The days of another month are there too, with the same numbers.
    let screen = device.press("15");
    assert_ne!(value(&screen, "Ende-Datum"), "");
    let screen = device.tap(Act::Back);
    let weekly = "alle 3 Wochen am Montag und Freitag";
    assert_eq!(value(&screen, "Wiederholung"), weekly);
    let screen = device.tap(Act::Save);
    assert_eq!(screen.name, "tasks");
    let screen = device.press("Fenster putzen");
    assert_eq!(value(&screen, "Wiederholung"), weekly);

    // On days of the year instead, and without them again.
    device.press("Wiederholung");
    device.press("Termin hinzufügen");
    let screen = device.press("1");
    assert!(body(&screen).iter().any(|line| line.contains(". 1. ")));
    let screen = device.tap(Act::Back);
    assert_eq!(value(&screen, "Wiederholung"), "Feste Termine");
}

#[test]
fn what_was_typed_is_not_lost_without_a_word() {
    let (mut device, _) = Device::new(today());
    device.tap(Act::OpenTasks);
    // Nothing was changed, so nothing is asked.
    device.press("Einkaufen");
    assert_eq!(device.tap(Act::Back).name, "tasks");

    device.press("Einkaufen");
    let screen = device.type_and_tap(&[("title", "Einkäufe")], Act::Back);
    assert_eq!(screen.title, "Änderungen verwerfen?");
    assert_eq!(screen.name, "tasks/task/question");
    let screen = device.press("Weiter bearbeiten");
    assert_eq!(value(&screen, "Titel"), "Einkäufe");
    device.tap(Act::Back);
    let screen = device.press("Verwerfen");
    assert_eq!(screen.name, "tasks");
    assert!(titles(&screen).contains(&"Einkaufen"));

    device.press("Einkaufen");
    let screen = device.press("Löschen");
    assert_eq!(screen.name, "tasks/task/question");
    let screen = device.press("Löschen");
    assert_eq!(screen.name, "tasks");
    assert!(screen.notice.unwrap().contains("Einkaufen"));
    assert!(!titles(&device.tap(Act::OpenTasks)).contains(&"Einkaufen"));
}

#[test]
fn a_day_that_was_set_can_be_removed() {
    let (mut device, _) = Device::new(today());
    device.tap(Act::OpenTasks);
    device.press("Einkaufen");
    device.press("Geplant für");
    let screen = device.press("Geplanten Tag entfernen");
    assert_eq!(value(&screen, "Geplant für"), "Geplanten Tag hinzufügen");
    let label = "Spätestens bis";
    device.press(label);
    let next_week = today() + Days::new(7);
    let screen = device.tap(Act::Turn { to: next_week });
    let day = next_week.day().to_string();
    let act = screen.body.iter().find_map(|block| match block {
        Block::Grid { cells, .. } => {
            let mut cells = cells.iter().filter(|cell| !cell.is_faint);
            cells.find(|cell| cell.text == day)?.act.clone()
        }
        _ => None,
    });
    let screen = device.tap(act.unwrap());
    assert!(value(&screen, label).contains(&format!(", {day}. ")));
    let screen = device.press("Frühe Erinnerung");
    assert_eq!(taken(&screen, ""), ["Standard (global)"]);
    let screen = device.press("2 Tage vorher");
    assert_eq!(value(&screen, "Frühe Erinnerung"), "2 Tage vorher");
}
