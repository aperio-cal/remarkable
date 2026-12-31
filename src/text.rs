//! The app in a terminal: each screen as lines, and what can be tapped with a number. For whoever
//! tries it on a computer, or cannot see the tablet.

use std::io::{BufRead, Write};

use crate::screen::{Act, Block, Screen, Sent, Typed};
use crate::App;

/// Go on until the input ends. `draw` puts a screen into words ([`drawn`]).
pub fn run(
    mut app: App,
    language: &str,
    draw: impl Fn(&Screen) -> String,
    input: impl BufRead,
    mut out: impl Write,
) -> anyhow::Result<()> {
    app.take(Sent::Hello {
        language: language.to_owned(),
    });
    let mut screen = app.screen();
    out.write_all(draw(&screen).as_bytes())?;
    out.flush()?;
    for line in input.lines() {
        match answered(&screen, &line?) {
            Some(sent) => {
                app.take(sent);
                screen = app.screen();
                out.write_all(draw(&screen).as_bytes())?;
            }
            None => writeln!(out, "?")?,
        }
        out.flush()?;
    }
    Ok(())
}

/// The screen as lines. What can be tapped has its number before it.
pub fn drawn(screen: &Screen) -> String {
    let mut lines = vec![String::new(), screen.title.clone()];
    let mut number = 0;
    for block in &screen.body {
        let text = match block {
            Block::Text { text } => {
                lines.push(text.clone());
                continue;
            }
            Block::Row { text, .. } | Block::Button { text, .. } => text.clone(),
            Block::Field { label, value, .. } => format!("{label}: {value}"),
        };
        number += 1;
        lines.push(format!("{number}. {text}"));
    }
    lines.join("\n") + "\n"
}

/// The screen as the interface on the tablet gets it, in one line.
pub fn as_json(screen: &Screen) -> String {
    serde_json::to_string(screen).expect("a screen is JSON") + "\n"
}

/// What `line` does: "3" taps the third, "1 Berlin" types into the first and is done there.
fn answered(screen: &Screen, line: &str) -> Option<Sent> {
    let (number, typed) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
    let number: usize = number.parse().ok()?;
    let mut to_tap = screen.body.iter().filter_map(|block| match block {
        Block::Text { .. } => None,
        Block::Field { id, act, .. } => Some((Some(*id), act)),
        Block::Row { act, .. } | Block::Button { act, .. } => Some((None, act)),
    });
    let (field, act): (_, &Act) = to_tap.nth(number.checked_sub(1)?)?;
    let typed = field.map(|id| (id.to_owned(), typed.to_owned()));
    Some(Sent::Tapped {
        act: act.clone(),
        typed: typed.into_iter().collect::<Typed>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen() -> Screen {
        let zone = |zone: &str| Block::Row {
            text: zone.into(),
            act: Act::TakeZone { zone: zone.into() },
        };
        Screen {
            title: "Where?".into(),
            body: vec![
                Block::Text { text: "Say".into() },
                Block::Field {
                    id: "city",
                    label: "City".into(),
                    value: "b".into(),
                    act: Act::FindZone,
                },
                zone("Berlin"),
                zone("Bonn"),
            ],
            ..Screen::default()
        }
    }

    #[test]
    fn what_can_be_tapped_has_a_number() {
        assert_eq!(
            drawn(&screen()),
            "\nWhere?\nSay\n1. City: b\n2. Berlin\n3. Bonn\n"
        );
    }

    #[test]
    fn a_number_taps_and_text_after_it_is_typed() {
        let screen = screen();
        let tapped = |act, typed: &[(&str, &str)]| {
            let typed = typed.iter().map(|(id, it)| ((*id).into(), (*it).into()));
            Some(Sent::Tapped {
                act,
                typed: typed.collect(),
            })
        };
        let find = |city| tapped(Act::FindZone, &[("city", city)]);
        assert_eq!(answered(&screen, "1 New York"), find("New York"));
        assert_eq!(answered(&screen, "1"), find(""));
        let bonn = Act::TakeZone {
            zone: "Bonn".into(),
        };
        assert_eq!(answered(&screen, " 3 "), tapped(bonn, &[]));
        for nothing in ["", "0", "4", "Bonn", "-1"] {
            assert_eq!(answered(&screen, nothing), None, "{nothing}");
        }
    }
}
