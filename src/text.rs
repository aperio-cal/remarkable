//! The app in a terminal: each screen as lines, and what can be tapped with a number. For whoever
//! tries it on a computer, or cannot see the tablet.

use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::mpsc::channel;

use cal_core::TaskStatus;

use crate::screen::{Act, Block, Entry, Input, Screen, Sent, Typed};
use crate::App;

/// Run the app with what it keeps in `dir`, until the input ends. `draw` puts a screen into words
/// ([`drawn`]).
pub fn run(
    dir: PathBuf,
    language: &str,
    draw: impl Fn(&Screen) -> String,
    input: impl BufRead,
    mut out: impl Write,
) -> anyhow::Result<()> {
    let (told, news) = channel();
    let mut app = App::new(dir, move |news| {
        // Nobody listens any more once the app ends.
        let _ = told.send(news);
    });
    let mut typed = Typed::new();
    let mut name = String::new();
    let mut show = |app: &mut App, typed: &mut Typed| {
        // A line goes on until all it did is through.
        while app.is_busy() {
            app.hear(news.recv().expect("the app has the other end"));
        }
        news.try_iter().for_each(|news| app.hear(news));
        let mut screen = app.screen();
        if screen.name != name {
            typed.clear();
            name.clone_from(&screen.name);
        }
        for block in &mut screen.body {
            if let Block::Field { id, value, .. } = block {
                if let Some(typed) = typed.get(id) {
                    value.clone_from(typed);
                }
            }
        }
        out.write_all(draw(&screen).as_bytes())?;
        out.flush()?;
        anyhow::Ok(screen)
    };
    app.take(Sent::Hello {
        language: language.to_owned(),
    });
    let mut screen = show(&mut app, &mut typed)?;
    for line in input.lines() {
        match said(&screen, &line?) {
            Said::Typed(field, text) => {
                typed.insert(field, text);
                continue;
            }
            Said::Tapped(field, act) => {
                typed.extend(field);
                let typed = typed.clone();
                app.take(Sent::Tapped { act, typed });
            }
            Said::Nothing => {}
        }
        screen = show(&mut app, &mut typed)?;
    }
    app.leave();
    Ok(())
}

/// The screen as lines. What can be tapped has its number before it.
pub fn drawn(screen: &Screen) -> String {
    let mut lines = vec![String::new(), screen.title.clone()];
    let mut number = 0;
    let mut to_tap = |lines: &mut Vec<String>, text: &str| {
        number += 1;
        lines.push(format!("{number}. {text}"));
    };
    if let Some(back) = &screen.back {
        to_tap(&mut lines, &back.text);
    }
    for tab in screen.bar.iter().flatten() {
        let taken = if tab.taken { " [x]" } else { "" };
        to_tap(&mut lines, &format!("{}{taken}", tab.text));
    }
    for block in &screen.body {
        match block {
            Block::Text { text } => lines.push(text.clone()),
            Block::Heading {
                text,
                act,
                folded,
                depth,
            } => {
                let folded = match folded {
                    Some(true) => " [+]",
                    Some(false) => " [-]",
                    None => "",
                };
                let line = format!("{} {text}{folded}", "#".repeat(depth + 1));
                match act {
                    Some(_) => to_tap(&mut lines, &line),
                    None => lines.push(line),
                }
            }
            Block::Entry(entry) if entry.press.is_some() => to_tap(&mut lines, &in_a_line(entry)),
            Block::Entry(entry) => lines.push(in_a_line(entry)),
            Block::Row { text, .. } | Block::Button { text, .. } => to_tap(&mut lines, text),
            Block::Switch { text, on, .. } => {
                to_tap(&mut lines, &format!("{} {text}", mark(*on)));
            }
            Block::Choice { label, options } => {
                lines.push(format!("{label}:"));
                for option in options {
                    let text = format!("{} {}", mark(option.taken), option.text);
                    to_tap(&mut lines, &text);
                }
            }
            Block::Field {
                label,
                hint,
                value,
                input,
                ..
            } => {
                let value = match input {
                    Input::Secret => "*".repeat(value.chars().count()),
                    _ => value.clone(),
                };
                to_tap(&mut lines, &format!("{label}: {value}"));
                lines.extend(hint.clone());
            }
        }
    }
    lines.extend(screen.notice.iter().map(|notice| format!("! {notice}")));
    lines.join("\n") + "\n"
}

/// "09:00–10:00 Standup (Work · Room 1)".
fn in_a_line(entry: &Entry) -> String {
    let mut when = entry.from.clone().unwrap_or_default();
    when.extend(entry.to.iter().flat_map(|to| ["–", to]));
    let state = entry.state.map(|state| match state {
        _ if entry.is_pressed => "[...]",
        TaskStatus::Open => "[ ]",
        TaskStatus::InProgress => "[/]",
        TaskStatus::Completed => "[x]",
        TaskStatus::Cancelled => "[-]",
    });
    let parts = [when.as_str(), state.unwrap_or_default(), &entry.title];
    let parts = parts.into_iter().filter(|part| !part.is_empty());
    let mut line = "- ".repeat(entry.depth) + &parts.collect::<Vec<_>>().join(" ");
    if !entry.detail.is_empty() {
        line += &format!(" ({})", entry.detail.join(" · "));
    }
    line
}

fn mark(on: bool) -> &'static str {
    if on {
        "[x]"
    } else {
        "[ ]"
    }
}

/// The screen as the interface on the tablet gets it, in one line.
pub fn as_json(screen: &Screen) -> String {
    serde_json::to_string(screen).expect("a screen is JSON") + "\n"
}

/// What a line does.
#[derive(Debug, PartialEq)]
enum Said {
    /// It fills this field, and that is all: there is nothing new to see.
    Typed(String, String),
    /// It taps, and what it typed goes along.
    Tapped(Option<(String, String)>, Act),
    /// It only shows what is new.
    Nothing,
}

/// "3" taps the third, "1 Berlin" types into the first and is done there.
fn said(screen: &Screen, line: &str) -> Said {
    let (number, text) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
    let mut all: Vec<(Option<&String>, Option<&Act>)> = Vec::new();
    all.extend(screen.back.iter().map(|back| (None, Some(&back.act))));
    let bar = screen.bar.iter().flatten();
    all.extend(bar.map(|tab| (None, Some(&tab.act))));
    for block in &screen.body {
        match block {
            Block::Text { .. } => {}
            Block::Heading { act, .. } => all.extend(act.iter().map(|act| (None, Some(act)))),
            Block::Entry(entry) => all.extend(entry.press.iter().map(|act| (None, Some(act)))),
            Block::Field { id, act, .. } => all.push((Some(id), act.as_ref())),
            Block::Row { act, .. } | Block::Button { act, .. } | Block::Switch { act, .. } => {
                all.push((None, Some(act)));
            }
            Block::Choice { options, .. } => {
                all.extend(options.iter().map(|option| (None, Some(&option.act))));
            }
        }
    }
    let number = number.parse::<usize>().ok();
    let to_tap = number.and_then(|number| all.get(number.checked_sub(1)?));
    let Some((field, act)) = to_tap else {
        return Said::Nothing;
    };
    let typed = field.map(|field| (field.clone(), text.to_owned()));
    match (typed, act) {
        (typed, Some(act)) => Said::Tapped(typed, (*act).clone()),
        (Some((field, text)), None) => Said::Typed(field, text),
        (None, None) => Said::Nothing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::{Back, Choice};

    fn zone(zone: &str) -> Act {
        Act::TakeZone { zone: zone.into() }
    }

    fn field(id: &str, input: Input, act: Option<Act>) -> Block {
        Block::Field {
            id: id.into(),
            label: id.into(),
            hint: None,
            value: "abc".into(),
            input,
            act,
        }
    }

    fn screen() -> Screen {
        let options = ["Berlin", "Bonn"].map(|name| Choice {
            text: name.into(),
            taken: name == "Bonn",
            act: zone(name),
        });
        Screen {
            title: "Where?".into(),
            back: Some(Back {
                text: "Back".into(),
                act: Act::Back,
            }),
            body: vec![
                Block::Text { text: "Say".into() },
                field("city", Input::Text, Some(Act::FindZone)),
                field("secret", Input::Secret, None),
                Block::Choice {
                    label: "Near".into(),
                    options: options.into(),
                },
                Block::Row {
                    text: "Rome".into(),
                    act: zone("Rome"),
                },
            ],
            notice: Some("No".into()),
            ..Screen::default()
        }
    }

    #[test]
    fn what_can_be_tapped_has_a_number() {
        assert_eq!(
            drawn(&screen()),
            "\nWhere?\n1. Back\nSay\n2. city: abc\n3. secret: ***\nNear:\n4. [ ] Berlin\n\
             5. [x] Bonn\n6. Rome\n! No\n"
        );
    }

    #[test]
    fn a_number_taps_and_text_after_it_is_typed() {
        let screen = screen();
        let typed = |id: &str, text: &str| (id.to_owned(), text.to_owned());
        let (secret, open_me) = typed("secret", "open me");
        assert_eq!(said(&screen, "3 open me"), Said::Typed(secret, open_me));
        let new_york = Some(typed("city", "New York"));
        let found = Said::Tapped(new_york, Act::FindZone);
        assert_eq!(said(&screen, "2 New York"), found);
        for (line, act) in [("1", Act::Back), (" 5 ", zone("Bonn")), ("6", zone("Rome"))] {
            assert_eq!(said(&screen, line), Said::Tapped(None, act), "{line}");
        }
        for nothing in ["", "0", "7", "Bonn", "-1"] {
            assert_eq!(said(&screen, nothing), Said::Nothing, "{nothing}");
        }
    }
}
