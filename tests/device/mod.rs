//! A tablet in Berlin with the sample on it, and somebody who taps.

#[path = "../../examples/sample.rs"]
#[allow(dead_code)]
mod sample;

use std::sync::mpsc::{channel, Receiver};

use aperio_remarkable::screen::{Act, Screen, Sent};
use aperio_remarkable::{text, App, News};
use chrono::NaiveDate;

pub struct Device {
    app: App,
    news: Receiver<News>,
    _dir: tempfile::TempDir,
}

impl Device {
    /// The sample stands around `today`. With what is to be seen first.
    pub fn new(today: NaiveDate) -> (Self, Screen) {
        let dir = tempfile::tempdir().unwrap();
        sample::fill(dir.path(), today).unwrap();
        let (told, news) = channel();
        let mut app = App::new(dir.path().to_owned(), move |news| {
            let _ = told.send(news);
        });
        app.take(Sent::Hello {
            language: "de_DE".into(),
        });
        let mut device = Self {
            app,
            news,
            _dir: dir,
        };
        let screen = device.tap(Act::TakeZone {
            zone: "Europe/Berlin".into(),
        });
        (device, screen)
    }

    /// What is to be seen right after a tap.
    pub fn touch(&mut self, act: Act) -> Screen {
        let typed = Default::default();
        self.app.take(Sent::Tapped { act, typed });
        self.app.screen()
    }

    /// What is to be seen once all of it is through.
    pub fn tap(&mut self, act: Act) -> Screen {
        self.touch(act);
        while self.app.is_busy() {
            self.app.hear(self.news.recv().unwrap());
        }
        self.app.screen()
    }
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
