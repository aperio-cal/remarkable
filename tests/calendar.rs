//! The calendar as somebody sees it who opens the app on a day with something on it.

mod device;

use aperio_remarkable::screen::{Act, Block, Screen, View};
use chrono::NaiveDate;
use device::{body, Device};

/// A Thursday.
const TODAY: NaiveDate = NaiveDate::from_ymd_opt(2026, 6, 18).unwrap();

#[test]
fn a_day_and_its_week() {
    // It begins with the day it is, on which there is nothing.
    let (mut device, today) = Device::new(TODAY);
    assert!(today.name.starts_with("day-20"), "{today:?}");
    assert!(today
        .bar
        .iter()
        .flatten()
        .any(|tab| tab.taken && tab.text == "Tag"));

    let show = |view, day| Act::Show { view, day };
    let screen = device.tap(show(View::Day, Some(TODAY)));
    assert_eq!(screen.title, "Donnerstag, 18. Juni 2026");
    assert_eq!(
        body(&screen),
        [
            "Ganztags Besuch von Oma (2/3) (Familie)",
            "09:00–09:15 Standup (Arbeit)",
            "10:00–11:30 Planung des nächsten Quartals mit allen Abteilungen und Gästen \
             (Arbeit · Besprechungsraum 3)",
            "14:30–15:00 Zahnarzt (Familie)",
            "1/2. 17:00–18:00 [ ] Einkaufen (Zuhause)",
            "22:00–24:00 Konzert (1/2) (Familie)",
            "# Aufgaben",
            "3/4. [/] Geschenk besorgen (Zuhause · bis 21. Juni)",
            "5/6. [ ] Steuererklärung (Zuhause · fällig)",
        ]
    );
    let blue = Some("#1f5fbf");
    let colours = screen.body.iter().filter_map(|block| match block {
        Block::Entry(entry) if entry.color.as_deref() == blue => Some(entry.title.as_str()),
        _ => None,
    });
    assert_eq!(colours.count(), 2);

    // One day on, by what the bar says; the concert ends there.
    let next = screen
        .bar
        .iter()
        .flatten()
        .find(|tab| tab.text == "Vor")
        .unwrap();
    let screen = device.tap(next.act.clone());
    assert_eq!(screen.title, "Freitag, 19. Juni 2026");
    assert_eq!(body(&screen)[1], "00:00–01:00 Konzert (2/2) (Familie)");

    let week = device.tap(show(View::Week, Some(TODAY)));
    assert!(
        week.title == "KW 25, 15. bis 21. Juni 2026",
        "{}",
        week.title
    );
    let days = week.body.iter().filter_map(|block| match block {
        Block::Heading { text, act, .. } => Some((text.as_str(), act.clone().unwrap())),
        _ => None,
    });
    let days: Vec<_> = days.collect();
    assert_eq!(days.len(), 7);
    assert_eq!(
        days[3],
        ("Donnerstag, 18. Juni", show(View::Day, Some(TODAY)))
    );
    assert_eq!(
        body(&week)[..3],
        [
            "1. # Montag, 15. Juni",
            "2. # Dienstag, 16. Juni",
            "09:00–09:15 Standup (Arbeit)"
        ]
    );

    // From the menu back to where one was.
    device.tap(Act::OpenMenu);
    assert_eq!(device.tap(Act::Back).name, week.name);

    // What is switched off is not there any more, and says so where it is switched.
    let sources = device.tap(Act::OpenSources);
    let family = switch(&sources, "Familie");
    assert!(family.0);
    let sources = device.tap(family.1);
    assert!(!switch(&sources, "Familie").0);
    let screen = device.tap(show(View::Day, Some(TODAY)));
    assert!(!body(&screen).iter().any(|line| line.contains("Familie")));
    assert_eq!(body(&screen).len(), 6);
}

fn switch(screen: &Screen, name: &str) -> (bool, Act) {
    let found = screen.body.iter().find_map(|block| match block {
        Block::Switch { text, on, act } if text == name => Some((*on, act.clone())),
        _ => None,
    });
    found.unwrap_or_else(|| panic!("{name}: {screen:?}"))
}
