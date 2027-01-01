//! What is set for all devices alike, and what comes of it here.

mod device;

use aperio_remarkable::screen::{Act, Block, Screen, View};
use chrono::NaiveDate;
use device::{body, does, taken, value, Device};

/// A Thursday.
const TODAY: NaiveDate = NaiveDate::from_ymd_opt(2026, 6, 18).unwrap();

fn show(view: View) -> Act {
    Act::Show {
        view,
        day: Some(TODAY),
    }
}

/// Whether the switch called `text` is on.
fn is_on(screen: &Screen, text: &str) -> bool {
    let on = screen.body.iter().find_map(|block| match block {
        Block::Switch { text: one, on, .. } if one == text => Some(*on),
        _ => None,
    });
    on.unwrap_or_else(|| panic!("{text}: {screen:?}"))
}

#[test]
fn what_is_set_is_so_at_once_and_stays() {
    let (mut device, _) = Device::new(TODAY);
    device.tap(show(View::Week));
    device.tap(Act::OpenMenu);
    let settings = device.press("Einstellungen");
    assert_eq!(settings.name, "settings");
    assert_eq!(value(&settings, "Sprache der App"), "Systemsprache");
    assert_eq!(value(&settings, "Zeitschritte"), "15 Minuten");
    assert_eq!(value(&settings, "Zeitzone"), "Europe/Berlin");

    // One of several is chosen on a screen of its own, which is done then.
    let days = device.press("Wochenanfang");
    assert_eq!(days.name, "settings/week_start");
    assert_eq!(taken(&days, ""), ["Montag"]);
    let settings = device.press("Sonntag");
    assert_eq!(settings.name, "settings");
    assert_eq!(value(&settings, "Wochenanfang"), "Sonntag");
    // The way back leaves it as it is, and is one step also after two taps: the second one was
    // on the screen before.
    let steps = does(&settings, "Zeitschritte").unwrap();
    device.tap(steps.clone());
    assert_eq!(device.tap(steps).name, "settings/time_step");
    assert_eq!(device.tap(Act::Back).name, "settings");

    let numbers = "Kalenderwochen anzeigen und ansagen";
    assert!(is_on(&settings, numbers));
    assert!(!is_on(&device.press(numbers), numbers));
    assert_eq!(device.tap(Act::Back).name, "home");
    let week = device.tap(Act::Back);
    assert_eq!(week.title, "14. bis 20. Juni 2026");

    // The next start knows it as well.
    let mut device = device.again(&[]);
    let settings = device.tap(Act::OpenSettings);
    assert_eq!(value(&settings, "Wochenanfang"), "Sonntag");
}

#[test]
fn the_hours_that_are_shown() {
    let (mut device, _) = Device::new(TODAY);
    let settings = device.tap(Act::OpenSettings);
    assert_eq!(value(&settings, "Tag beginnt um"), "00:00");
    assert_eq!(value(&settings, "Tag endet um"), "24:00");
    let of_a_whole_day = |screen: &Screen| body(screen).iter().any(|line| line.contains("Raster"));
    assert!(of_a_whole_day(&settings));

    device.press("Tag endet um");
    let settings = device.press("18:00");
    assert!(settings.notice.is_none() && !of_a_whole_day(&settings));
    // One end takes the other along, and says so.
    device.press("Tag beginnt um");
    let settings = device.press("19:30");
    assert_eq!(value(&settings, "Tag beginnt um"), "19:30");
    assert_eq!(value(&settings, "Tag endet um"), "20:00");
    assert_eq!(
        settings.notice.as_deref(),
        Some("Endzeit auf 20:00 angepasst")
    );
}

#[test]
fn it_speaks_the_language_that_is_set() {
    let (mut device, _) = Device::new(TODAY);
    device.tap(Act::OpenSettings);
    device.press("Sprache der App");
    let settings = device.press("English");
    assert_eq!(settings.title, "Settings");
    assert_eq!(device.tap(show(View::Day)).title, "Thursday, June 18, 2026");
    // Also from the first screen on.
    let mut device = device.again(&[]);
    device.tap(Act::OpenSettings);
    device.press("App language");
    assert_eq!(device.press("System language").title, "Einstellungen");
}

#[test]
fn a_task_list_has_something_of_its_own() {
    let (mut device, _) = Device::new(TODAY);
    device.tap(Act::OpenSettings);
    let lists = device.press("Pro Aufgabenliste");
    assert_eq!(lists.name, "settings/lists");
    let list = device.press("Zuhause");
    assert_eq!(list.title, "Zuhause");
    assert_eq!(taken(&list, "Status-Kopplung"), ["Globaler Standard"]);
    let off = |screen: &Screen, label: &str| {
        let options = screen.body.iter().find_map(|block| match block {
            Block::Choice {
                label: one,
                options,
                ..
            } if one == label => Some(options),
            _ => None,
        });
        options.unwrap()[2].act.clone()
    };
    device.tap(off(&list, "Status-Kopplung"));
    let list = device.tap(off(&list, "Auto-Datum beim Start"));
    // It stays there, as there is more to set. The second tap was on what was there before the
    // first, and leaves that one as it is.
    assert_eq!(taken(&list, "Status-Kopplung"), ["Aus"]);
    assert_eq!(taken(&list, "Auto-Datum beim Start"), ["Aus"]);
    let finished = "Erledigte Aufgaben in Kalenderansicht anzeigen";
    assert!(!is_on(&list, finished));
    assert!(is_on(&device.press(finished), finished));
    assert_eq!(device.tap(Act::Back).name, "settings/lists");
    assert_eq!(device.tap(Act::Back).name, "settings");
}

/// The time zone is this tablet's own.
#[test]
fn the_time_zone_leads_back_to_where_one_was() {
    let (mut device, _) = Device::new(TODAY);
    let tasks = device.tap(Act::OpenTasks).name;
    device.tap(Act::OpenSettings);
    let zone = device.press("Zeitzone");
    assert_eq!(zone.name, "settings/zone");
    assert_eq!(device.tap(Act::Back).name, "settings");

    // The app starts anew with it. The clock is one for all tests here, so it is the same one.
    device.press("Zeitzone");
    let found = device.type_and_tap(&[("city", "berl")], Act::FindZone);
    let berlin = body(&found).pop().unwrap();
    let settings = device.press(berlin.split_once(". ").unwrap().1);
    assert_eq!(settings.name, "settings");
    assert_eq!(value(&settings, "Zeitzone"), "Europe/Berlin");
    assert_eq!(device.tap(Act::Back).name, "home");
    assert_eq!(device.tap(Act::Back).name, tasks);
}

/// The libraries the app is built from are there, each with its licence.
#[test]
fn the_licences_are_there() {
    let (mut device, _) = Device::new(TODAY);
    device.tap(Act::OpenSettings);
    let about = device.press("Über Aperio");
    assert_eq!(about.name, "settings/about");
    let of = |it: &Block| match it {
        Block::Line { label, act, .. } if label.starts_with("serde_json ") => act.clone(),
        _ => None,
    };
    let serde = about.body.iter().find_map(of).expect("serde_json is one");
    let licence = device.tap(serde);
    assert!(licence.title.contains("serde_json"), "{}", licence.title);
    let has = |words: &str| {
        let has = |it: &Block| matches!(it, Block::Text { text } if text.contains(words));
        licence.body.iter().any(has)
    };
    assert!(has("MIT") && has("Permission is hereby granted"));
    assert_eq!(device.tap(Act::Back).name, "settings/about");
}
