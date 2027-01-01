//! A tablet in Berlin with the sample on it, and somebody who taps.

// Each test takes what it needs.
#![allow(dead_code)]

#[path = "../../examples/sample.rs"]
mod sample;

use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

use aperio_remarkable::engine::Engine;
use aperio_remarkable::screen::{Act, Block, Cell, DayOfHours, Screen, Sent};
use aperio_remarkable::{text, App, News};
use chrono::{NaiveDate, Utc};
use serde_json::{json, Value};

pub struct Device {
    app: App,
    news: Receiver<News>,
    dir: tempfile::TempDir,
}

impl Device {
    /// The sample stands around `today`. With what is to be seen first.
    pub fn new(today: NaiveDate) -> (Self, Screen) {
        let dir = tempfile::tempdir().unwrap();
        sample::fill(dir.path(), today).unwrap();
        let mut device = Self::on(dir);
        let screen = device.tap(Act::TakeZone {
            zone: "Europe/Berlin".into(),
        });
        (device, screen)
    }

    /// One without anything on it whose system calls it `machine`.
    pub fn empty(machine: &str) -> Self {
        let mut device = Self::with(machine, tempfile::tempdir().unwrap());
        device.tap(Act::TakeZone {
            zone: "Europe/Berlin".into(),
        });
        device
    }

    fn on(dir: tempfile::TempDir) -> Self {
        Self::with("reMarkable Chiappa", dir)
    }

    fn with(machine: &str, dir: tempfile::TempDir) -> Self {
        let (told, news) = channel();
        let machine = aperio_remarkable::device::Device::named(machine);
        let mut app = App::on(machine, dir.path().to_owned(), move |news| {
            let _ = told.send(news);
        });
        app.take(Sent::Hello {
            language: "de_DE".into(),
        });
        Self { app, news, dir }
    }

    /// The app is started anew, after these settings came from another device.
    pub fn again(self, settings: &[(&str, i32)]) -> Self {
        self.after(|engine| {
            for (set, to) in settings {
                let change = json!({ "change": { "set": set, "to": to } });
                engine.ask::<Value>("set_setting", &change).unwrap();
            }
        })
    }

    /// The app is started anew, after something came from another device.
    pub fn after(self, came: impl FnOnce(&Engine)) -> Self {
        let Self { app, dir, .. } = self;
        app.leave();
        drop(app);
        let engine = Engine::open(dir.path(), Arc::new(sample::Deaf)).unwrap();
        came(&engine);
        drop(engine);
        Self::on(dir)
    }

    /// Tap the thing that says `text`.
    pub fn press(&mut self, text: &str) -> Screen {
        self.type_and_press(&[], text)
    }

    pub fn type_and_press(&mut self, typed: &[(&str, &str)], text: &str) -> Screen {
        let screen = self.app.screen();
        let act = does(&screen, text).unwrap_or_else(|| panic!("{text}: {screen:?}"));
        self.type_and_tap(typed, act)
    }

    /// What is to be seen right after a tap.
    pub fn touch(&mut self, act: Act) -> Screen {
        let typed = Default::default();
        self.app.take(Sent::Tapped { act, typed });
        self.app.screen()
    }

    /// What is to be seen once all of it is through.
    pub fn tap(&mut self, act: Act) -> Screen {
        self.type_and_tap(&[], act)
    }

    /// The same with these fields filled before.
    pub fn type_and_tap(&mut self, typed: &[(&str, &str)], act: Act) -> Screen {
        let typed = typed.iter().map(|(id, it)| ((*id).into(), (*it).into()));
        let typed = typed.collect();
        self.app.take(Sent::Tapped { act, typed });
        while self.app.is_busy() {
            self.app.hear(self.news.recv().unwrap());
        }
        self.app.screen()
    }
}

/// What a tap on the thing that says `text` does.
pub fn does(screen: &Screen, text: &str) -> Option<Act> {
    let tabs = screen.action.iter().chain(screen.bar.iter().flatten());
    let mut tabs = tabs.filter(|tab| tab.text == text);
    let tab = tabs.next().map(|tab| tab.act.clone());
    let mut blocks = screen.body.iter().filter_map(|block| match block {
        Block::Line { label, act, .. } if label == text => act.clone(),
        Block::Entry(entry) if entry.title == text => entry.act.clone(),
        Block::Hours { days, .. } => {
            let mut entries = days.iter().flat_map(DayOfHours::entries);
            entries.find(|entry| entry.title == text)?.act.clone()
        }
        Block::Row { text: it, act }
        | Block::Button { text: it, act }
        | Block::Switch { text: it, act, .. }
            if it == text =>
        {
            Some(act.clone())
        }
        Block::Field {
            button: Some(it),
            act,
            ..
        } if it == text => act.clone(),
        Block::Choice { options, .. } => {
            let mut options = options.iter().filter(|option| option.text == text);
            options.next().map(|option| option.act.clone())
        }
        Block::Grid { cells, .. } => {
            let is_it = |cell: &&Cell| cell.text == text && !cell.is_faint;
            cells.iter().find(is_it)?.act.clone()
        }
        _ => None,
    });
    tab.or_else(|| blocks.next())
}

/// Without the bar and what stands over it.
pub fn body(screen: &Screen) -> Vec<String> {
    let screen = Screen {
        body: screen.body.clone(),
        ..Screen::default()
    };
    let lines = text::drawn(&screen);
    lines.lines().skip(2).map(str::to_owned).collect()
}

/// The day it is in Berlin.
pub fn today() -> NaiveDate {
    let berlin = cal_core::Zone::named("Europe/Berlin").unwrap();
    berlin.wall(Utc::now()).date()
}

/// What stands on the line called `label`.
pub fn value<'a>(screen: &'a Screen, label: &str) -> &'a str {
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
pub fn taken(screen: &Screen, label: &str) -> Vec<String> {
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
pub fn titles(screen: &Screen) -> Vec<&str> {
    let titles = screen.body.iter().filter_map(|block| match block {
        Block::Entry(entry) => Some(entry.title.as_str()),
        _ => None,
    });
    titles.collect()
}
