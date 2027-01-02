//! What a day was like: the points for that, and the days that have them.

mod device;

use aperio_remarkable::screen::{Act, Block, DayOfHours, OfCheckIn, Screen, View};
use chrono::NaiveDate;
use device::{body, does, taken, Device};

/// A Thursday.
const TODAY: NaiveDate = NaiveDate::from_ymd_opt(2026, 6, 18).unwrap();

fn show(view: View) -> Act {
    let day = Some(TODAY);
    Act::Show { view, day }
}

/// Add a point called `name`.
fn add(device: &mut Device, name: &str) -> Screen {
    device.press("Punkt hinzufügen");
    device.type_and_press(&[("name", name)], "Speichern")
}

fn lines(screen: &Screen) -> Vec<(&str, &str)> {
    let lines = screen.body.iter().filter_map(|block| match block {
        Block::Line { label, value, .. } => Some((label.as_str(), value.as_str())),
        _ => None,
    });
    lines.collect()
}

#[test]
fn a_day_is_marked_and_says_so() {
    let (mut device, _) = Device::new(TODAY);
    // Nobody is asked who has no points.
    let day = device.tap(show(View::Day));
    assert!(does(&day, "Check-in").is_none());

    device.tap(Act::OpenSettings);
    let points = device.press("Check-in");
    assert_eq!(points.name, "settings/check-in");
    add(&mut device, "Sport");
    let points = add(&mut device, "Gelesen");
    assert_eq!(lines(&points), [("Sport", ""), ("Gelesen", "")]);
    let said = "Check-in-Punkt Gelesen hinzugefügt.";
    assert_eq!(points.notice.as_deref(), Some(said));
    assert_eq!(device.tap(Act::Back).name, "settings");

    device.tap(show(View::Day));
    let check_in = device.press("Check-in");
    assert_eq!(check_in.title, "Check-in: Donnerstag, 18. Juni 2026");
    assert!(taken(&check_in, "").is_empty());
    device.press("Gelesen");
    let both = device.press("Sport");
    assert_eq!(taken(&both, ""), ["Sport", "Gelesen"]);
    // The display is slow: who taps twice on the same one means it once.
    let off = does(&both, "Sport").unwrap();
    device.tap(off.clone());
    assert_eq!(taken(&device.tap(off), ""), ["Gelesen"]);
    device.press("Sport");

    let day = device.tap(Act::Back);
    assert!(day.name.starts_with("day-"));
    assert_eq!(body(&day)[0], "1. Check-in: Sport, Gelesen");

    // The week names it above the hours, and under the day in the list.
    let on_it = |week: &Screen| match week.body.last() {
        Some(Block::Hours { days, .. }) => days.iter().map(above).collect::<Vec<_>>(),
        _ => panic!("{week:?}"),
    };
    fn above(day: &DayOfHours) -> bool {
        let first = day.above.first();
        first.is_some_and(|entry| entry.title == "Check-in: Sport, Gelesen")
    }
    let week = device.tap(show(View::Week));
    let today = [false, false, false, true, false, false, false];
    assert_eq!(on_it(&week), today);
    let open = does(&week, "Check-in: Sport, Gelesen").unwrap();
    assert_eq!(
        open,
        Act::CheckIn {
            of: OfCheckIn::Day { day: TODAY }
        }
    );
    device.tap(Act::OpenLook);
    let look = device.tap(Act::OpenLook);
    let list = look.body.iter().find_map(|block| match block {
        Block::Choice { label, options, .. } if label == "Woche" => Some(options[0].act.clone()),
        _ => None,
    });
    device.tap(list.unwrap());
    let week = body(&device.tap(show(View::Week)));
    let at = week.iter().position(|line| line.contains("18. Juni"));
    assert!(week[at.unwrap() + 1].ends_with("Check-in: Sport, Gelesen"));
}

#[test]
fn the_points_can_be_changed_moved_and_deleted() {
    let (mut device, _) = Device::new(TODAY);
    // A day without points leads to where they are made, and back.
    let day = Act::CheckIn {
        of: OfCheckIn::Day { day: TODAY },
    };
    device.tap(day);
    let points = device.press("Check-in-Punkte bearbeiten");
    assert!(points.name.ends_with("check-in/points"));
    for name in ["Sport", "Gelesen", "Kopfweh"] {
        add(&mut device, name);
    }

    // Without a name it says what is missing, and what was typed stays.
    device.press("Gelesen");
    let typed = [("name", " "), ("symbol", "G")];
    let form = device.type_and_press(&typed, "Speichern");
    assert!(form.notice.is_some());
    assert!(form.has_field("symbol"));
    // What was typed is not thrown away unasked.
    let question = device.tap(Act::Back);
    assert!(question.name.ends_with("/question"));
    device.press("Weiter bearbeiten");
    let points = device.type_and_press(&[("name", "Buch")], "Speichern");
    assert_eq!(
        lines(&points),
        [("Sport", ""), ("Buch", "G"), ("Kopfweh", "")]
    );

    device.press("Kopfweh");
    let form = device.press("Nach oben");
    assert_eq!(form.notice.as_deref(), Some("Kopfweh ist jetzt 2 von 3."));
    let form = device.press("Nach oben");
    assert!(does(&form, "Nach oben").is_none());
    let question = device.press("Punkt löschen");
    assert_eq!(question.title, "Check-in-Punkt löschen");
    device.press("Abbrechen");
    device.press("Punkt löschen");
    let points = device.press("Löschen");
    assert_eq!(lines(&points), [("Sport", ""), ("Buch", "G")]);
    let day = device.tap(Act::Back);
    assert_eq!(day.name, format!("day-{TODAY}/check-in"));
    assert!(device.tap(Act::Back).name.starts_with("day-"));
}
