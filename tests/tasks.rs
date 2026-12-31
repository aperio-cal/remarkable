//! The task list as somebody uses it: look, group, fold, tick off.

mod device;

use aperio_remarkable::screen::{Act, Block, Screen};
use cal_core::task_grouping::TaskGroupBy;
use cal_core::TaskStatus;
use chrono::Utc;
use device::{body, Device};

/// What a tap on the box of this task does.
fn press(screen: &Screen, title: &str) -> Act {
    let press = screen.body.iter().find_map(|block| match block {
        Block::Entry(entry) if entry.title == title => entry.press.clone(),
        _ => None,
    });
    press.unwrap_or_else(|| panic!("{title}: {screen:?}"))
}

fn heading(screen: &Screen, named: &str) -> Act {
    let act = screen.body.iter().find_map(|block| match block {
        Block::Heading { text, act, .. } if text.starts_with(named) => act.clone(),
        _ => None,
    });
    act.unwrap_or_else(|| panic!("{named}: {screen:?}"))
}

#[test]
fn tasks_are_grouped_folded_and_ticked_off() {
    let today = cal_core::Zone::named("Europe/Berlin").unwrap();
    let today = today.wall(Utc::now()).date();
    let (mut device, _) = Device::new(today);
    let screen = device.tap(Act::OpenTasks);
    assert_eq!(screen.title, "Aufgaben");
    let taken = screen.bar.iter().flatten().filter(|tab| tab.taken);
    let taken: Vec<_> = taken.map(|tab| tab.text.as_str()).collect();
    assert_eq!(taken, ["Zustand", "Aufgaben"]);
    let lines = body(&screen);
    assert_eq!(lines[0], "1. # Heute (3) [-]");
    // The box, then the rest of it.
    assert!(lines[1].starts_with("2/3. [ ] Einkaufen (Zuhause · Geplant: "));
    assert!(lines[2].starts_with("4/5. [/] Geschenk besorgen (Zuhause · Geplant: "));
    assert_eq!(lines[3], "6/7. - [ ] Karte schreiben (Zuhause)");
    assert_eq!(lines[4], "8. # Backlog (2) [-]");
    assert_eq!(lines[5], "9. ## Zuhause (2) [-]");
    // The heading names the list, so the row does not.
    assert_eq!(lines[6], "10/11. - [ ] Fenster putzen (hohe Priorität)");
    assert_eq!(lines[8], "14. # Erledigt (1) [+]");
    assert_eq!(lines.len(), 9);

    // It says so right away, and a second tap is the first again.
    let shopping = press(&screen, "Einkaufen");
    let screen = device.touch(shopping.clone());
    assert!(body(&screen)[1].starts_with("2/3. [...] Einkaufen"));
    let screen = device.tap(shopping.clone());
    assert!(screen.notice.as_ref().unwrap().contains("Einkaufen"));
    assert_eq!(body(&screen).last().unwrap(), "12. # Erledigt (2) [+]");

    // Unfolded it is there, and can be taken back.
    let screen = device.tap(heading(&screen, "Erledigt"));
    assert!(body(&screen)[8].starts_with("13/14. [x] Einkaufen (Zuhause · Erledigt: "));
    let screen = device.tap(shopping);
    assert!(body(&screen)[1].starts_with("2/3. [ ] Einkaufen"));

    // Another grouping is remembered, also by the menu.
    let by = TaskGroupBy::List;
    let screen = device.tap(Act::GroupTasks { by });
    assert_eq!(body(&screen)[0], "1. # Zuhause (5) [-]");
    device.tap(Act::OpenMenu);
    assert_eq!(body(&device.tap(Act::Back))[0], "1. # Zuhause (5) [-]");

    // The calendar ticks off as well.
    let today = screen.bar.iter().flatten().find(|tab| tab.text == "Tag");
    let screen = device.tap(today.unwrap().act.clone());
    assert!(screen.name.starts_with("day-"));
    let screen = device.tap(press(&screen, "Steuererklärung"));
    let done = screen.body.iter().find_map(|block| match block {
        Block::Entry(entry) if entry.title == "Steuererklärung" => {
            Some((entry.state, entry.is_off))
        }
        _ => None,
    });
    // A finished one leaves the calendar where that is set so.
    assert!(matches!(
        done,
        None | Some((Some(TaskStatus::Completed), true))
    ));
}
