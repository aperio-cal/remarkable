//! The calendar as somebody sees it who opens the app on a day with something on it.

mod device;

use aperio_remarkable::screen::{Act, Block, DayOfHours, Entry, Screen, View};
use chrono::{Months, NaiveDate};
use device::{body, taken, Device};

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
            "1. Ganztags Besuch von Oma (2/3) (Familie)",
            "2. Ganztags Ada Lovelace (34) (Geburtstage – Freunde)",
            "3. 09:00–09:15 Standup (Arbeit)",
            "4. 10:00–11:30 Planung des nächsten Quartals mit allen Abteilungen und Gästen \
             (Arbeit · Besprechungsraum 3)",
            // One line, although it is in two calendars.
            "5. 14:30–15:00 Zahnarzt (Arbeit · Familie)",
            "6/7. 17:00–18:00 [ ] Einkaufen (Zuhause)",
            "8. 22:00–24:00 Konzert (1/2) (Familie)",
            "# Aufgaben",
            "9/10. [/] Geschenk besorgen (Zuhause · bis 21. Juni)",
            "11/12. [ ] Steuererklärung (Zuhause · fällig)",
        ]
    );
    let blue = Some("#1f5fbf");
    let colours = screen.body.iter().filter_map(|block| match block {
        Block::Entry(entry) if entry.color.as_deref() == blue => Some(entry.title.as_str()),
        _ => None,
    });
    // The dentist among them, as one of its two.
    assert_eq!(colours.count(), 3);

    // One day on, by what the bar says; the concert ends there.
    let next = screen
        .bar
        .iter()
        .flatten()
        .find(|tab| tab.text == "Vor")
        .unwrap();
    let screen = device.tap(next.act.clone());
    assert_eq!(screen.title, "Freitag, 19. Juni 2026");
    assert_eq!(body(&screen)[1], "2. 00:00–01:00 Konzert (2/2) (Familie)");

    // A week as a list.
    let look = device.tap(Act::OpenLook);
    assert_eq!(taken(&look, "Tag"), ["Liste"]);
    let look = device.tap(lay_out(&look, "Woche", "Liste"));
    assert_eq!(taken(&look, "Woche"), ["Liste"]);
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
            "3. 09:00–09:15 Standup (Arbeit)"
        ]
    );

    // From the menu back to where one was.
    device.tap(Act::OpenMenu);
    assert_eq!(device.tap(Act::Back).name, week.name);

    // What is switched off is not there any more, and says so where it is switched.
    let calendars = "Local: Kalender";
    let look = device.tap(Act::OpenLook);
    assert_eq!(
        taken(&look, calendars),
        ["Arbeit", "Familie", "Geburtstage – Freunde"]
    );
    let look = device.press("Familie");
    assert_eq!(taken(&look, calendars), ["Arbeit", "Geburtstage – Freunde"]);
    assert_eq!(device.tap(Act::Back).name, week.name);
    let screen = device.tap(show(View::Day, Some(TODAY)));
    // Only the dentist stays, who is in the other calendar as well.
    let lines = body(&screen);
    let family = lines.iter().filter(|line| line.contains("Familie"));
    let family: Vec<_> = family.collect();
    assert_eq!(family, ["4. 14:30–15:00 Zahnarzt (Arbeit · Familie)"]);
    assert_eq!(lines.len(), 8);
}

/// What is offered for `label` as `text`.
fn lay_out(screen: &Screen, label: &str, text: &str) -> Act {
    let options = screen.body.iter().find_map(|block| match block {
        Block::Choice {
            label: one,
            options,
            ..
        } if one == label => Some(options),
        _ => None,
    });
    let mut options = options.unwrap().iter();
    options.find(|one| one.text == text).unwrap().act.clone()
}

/// The grid of `screen`: its hours, and its days.
fn grid(screen: &Screen) -> (Vec<(&str, f64)>, &[DayOfHours]) {
    let [Block::Hours { hours, days }] = screen.body.as_slice() else {
        panic!("{screen:?}");
    };
    let hours = hours.iter().map(|hour| (hour.text.as_str(), hour.at));
    (hours.collect(), days)
}

#[test]
fn a_week_on_the_grid_of_hours() {
    let (mut device, _) = Device::new(TODAY);
    let show = |view| Act::Show {
        view,
        day: Some(TODAY),
    };
    let week = device.tap(show(View::Week));
    assert!(!week.is_turned);
    let (hours, days) = grid(&week);
    // Nobody chose any hours: the night is not among them.
    assert_eq!(hours[0], ("07:00", 0.0));
    assert_eq!(*hours.last().unwrap(), ("22:00", 1.0));
    assert_eq!(hours.len(), 16);
    let names: Vec<_> = days.iter().map(|day| day.text.as_str()).collect();
    assert_eq!(
        names,
        ["Mo 15", "Di 16", "Mi 17", "Do 18", "Fr 19", "Sa 20", "So 21"]
    );
    assert_eq!(days[3].act, show(View::Day));

    let titles = |entries: &[Entry]| {
        let titles = entries.iter().map(|entry| {
            let from = entry.from.as_deref();
            format!("{} {}", from.unwrap_or("-"), entry.title)
        });
        titles.collect::<Vec<_>>()
    };
    // What has no hour stands above them, and what begins later below.
    let today = &days[3];
    assert_eq!(
        titles(&today.above),
        [
            "- Besuch von Oma (2/3)",
            "- Ada Lovelace (34)",
            "- Geschenk besorgen",
            "- Steuererklärung"
        ]
    );
    assert_eq!(titles(&today.below), ["22:00 Konzert (1/2)"]);
    assert_eq!(
        titles(&days[4].above),
        ["- Besuch von Oma (3/3)", "00:00 Konzert (2/2)"]
    );
    let at = |hour: f64| (hour - 7.0) / 15.0;
    let is_near = |one: f64, other: f64| (one - other).abs() < 1e-9;
    let within = |title: &str| {
        let mut within = today.within.iter();
        let one = within.find(|one| one.entry.title.starts_with(title));
        one.unwrap_or_else(|| panic!("{title}"))
    };
    let planning = within("Planung");
    assert!(is_near(planning.top, at(10.0)));
    assert!(is_near(planning.height, 1.5 / 15.0));
    // A quarter of an hour is as high as a line of text.
    let standup = within("Standup");
    assert!(is_near(standup.top, at(9.0)));
    assert!(is_near(standup.height, 1.0 / 25.0));
    assert!(today.within.iter().all(|one| one.columns == 1));
    // Its box is for the list: it is opened here.
    let shopping = &within("Einkaufen").entry;
    assert!(shopping.press.is_none() && shopping.act.is_some());
    assert_eq!(
        body(&week)[..3],
        [
            "1. # Mo 15",
            "2. # Di 16",
            "3. 09:00–09:15 Standup (Arbeit)"
        ]
    );

    // Sideways, and that is remembered. The day stays as it is, and so does what is opened.
    let look = device.tap(Act::OpenLook);
    device.tap(lay_out(&look, "Woche im Raster", "Querformat"));
    let week = device.tap(Act::Back);
    assert!(week.is_turned);
    assert!(!device.tap(show(View::Day)).is_turned);
    let mut device = device.again(&[]);
    device.tap(show(View::Week));
    let form = device.press("Zahnarzt");
    assert!(
        form.name.starts_with("week-") && !form.is_turned,
        "{form:?}"
    );
    assert!(device.tap(Act::Back).is_turned);

    // The hours that were chosen, wherever that was.
    let mut device = device.again(&[("dayStartMin", 9 * 60 + 30), ("dayEndMin", 15 * 60)]);
    let week = device.tap(show(View::Week));
    let (hours, days) = grid(&week);
    assert_eq!(hours[0].0, "10:00");
    assert_eq!(*hours.last().unwrap(), ("15:00", 1.0));
    // No more than there is room for: the day has the rest.
    assert_eq!(
        titles(&days[3].above),
        [
            "- Besuch von Oma (2/3)",
            "- Ada Lovelace (34)",
            "- Geschenk besorgen",
            "- + 2 weitere"
        ]
    );
    assert_eq!(days[3].above[3].act, Some(show(View::Day)));
    assert_eq!(
        titles(&days[3].below),
        ["17:00 Einkaufen", "22:00 Konzert (1/2)"]
    );

    // A day alone holds all of it.
    let look = device.tap(Act::OpenLook);
    device.tap(lay_out(&look, "Tag", "Stundenraster"));
    let day = device.tap(show(View::Day));
    let (_, days) = grid(&day);
    assert_eq!(days.len(), 1);
    assert_eq!(days[0].above.len(), 5);
    assert_eq!(body(&day)[0], "1. Besuch von Oma (2/3) (Familie)");
}

#[test]
fn a_week_without_anything_says_so() {
    let (mut device, _) = Device::new(TODAY);
    let empty = device.tap(Act::Show {
        view: View::Week,
        day: TODAY.checked_sub_months(Months::new(3)),
    });
    assert_eq!(body(&empty)[0], "Diese Woche ist nichts geplant.");
    assert!(matches!(empty.body[1], Block::Hours { .. }));
}
