//! The app: where one is in it, what is to be seen there, and what a tap changes.

use std::path::PathBuf;
use std::sync::Arc;

use aperio_host::HostObserver;
use cal_core::event_zone_form::{EdgePick, ZoneFormKind};
use cal_core::message::key;
use cal_core::zone_list::{RegionName, ZoneRegion};
use cal_core::zone_picker::{zone_picker, ZonesAsked};
use cal_core::{CalendarZones, Zone};
use chrono::Utc;
use serde_json::json;

use crate::screen::{Act, Block, Screen, Sent, Typed};
use crate::words::Words;
use crate::{zone, Engine};

pub struct App {
    dir: PathBuf,
    observer: Arc<dyn HostObserver>,
    words: Words,
    /// Opened once the time zone is known: the core asks for it as it starts.
    engine: Option<Engine>,
    place: Place,
}

/// Where one is.
#[derive(Debug, PartialEq)]
enum Place {
    /// Choosing the time zone, by what was typed.
    Zone {
        query: String,
    },
    Home,
    /// It cannot start, for this reason.
    Failed(String),
}

impl App {
    /// What it keeps is in `dir`. Nothing is opened before the interface is there.
    pub fn new(dir: PathBuf, observer: Arc<dyn HostObserver>) -> Self {
        Self {
            dir,
            observer,
            words: Words::of(""),
            engine: None,
            place: Place::Home,
        }
    }

    /// Do what the interface asks for.
    pub fn take(&mut self, sent: Sent) {
        match sent {
            Sent::Hello { language } => {
                let clock = self.words.clock;
                self.words = Words::of(&language);
                self.words.clock = clock;
                if self.engine.is_none() {
                    self.start();
                }
            }
            Sent::Tapped { act, typed } => self.tapped(act, &typed),
        }
    }

    fn tapped(&mut self, act: Act, typed: &Typed) {
        match act {
            Act::ChangeZone => {
                self.place = Place::Zone {
                    query: String::new(),
                }
            }
            Act::FindZone => {
                let query = typed.get("city").cloned().unwrap_or_default();
                self.place = Place::Zone { query };
            }
            Act::TakeZone { zone } => match zone::keep(&self.dir, &zone) {
                Ok(()) => self.start(),
                Err(err) => self.place = Place::Failed(format!("{err:#}")),
            },
        }
    }

    /// Open the engine on the clock of the zone that was chosen; ask for one where none was.
    fn start(&mut self) {
        // The one before ran on another clock, and nothing may run beside as it changes.
        self.engine = None;
        let opened = zone::kept(&self.dir).and_then(|kept| {
            let Some(name) = kept else {
                return Ok(None);
            };
            zone::run_on(name);
            self.words.clock = Zone::named(name).unwrap_or(Zone::UTC);
            Engine::open(&self.dir, self.observer.clone()).map(Some)
        });
        self.place = match opened {
            Ok(Some(engine)) => {
                self.engine = Some(engine);
                Place::Home
            }
            Ok(None) => Place::Zone {
                query: String::new(),
            },
            Err(err) => Place::Failed(format!("{err:#}")),
        };
    }

    /// What is to be seen now.
    pub fn screen(&self) -> Screen {
        match &self.place {
            Place::Zone { query } => self.zones(query),
            Place::Home => self
                .home()
                .unwrap_or_else(|err| self.failed(&format!("{err:#}"))),
            Place::Failed(reason) => self.failed(reason),
        }
    }

    fn zones(&self, query: &str) -> Screen {
        let words = &self.words;
        let now = Utc::now();
        let asked = ZonesAsked {
            kind: ZoneFormKind::Single,
            at: now,
            today: now,
            stored: None,
            device: None,
            calendar_zones: CalendarZones::Every,
            keeps_zone: false,
        };
        let regions = ZoneRegion::ALL.map(|region| RegionName {
            region,
            name: words.text(&format!("dialogs.seriesTimeZone.region.{}", region.word())),
        });
        let found = zone_picker(&asked, query, regions.into()).expect("each region is named");
        let mut body = vec![
            Block::Text {
                text: words.own("zone.why"),
            },
            Block::Field {
                id: "city",
                label: words.own("zone.search"),
                value: query.to_owned(),
                act: Act::FindZone,
            },
        ];
        let rows = found.rows.into_iter().filter_map(|row| match row.pick {
            EdgePick::Zone { zone: Some(zone) } => Some(Block::Row {
                text: words.say(&row.text),
                act: Act::TakeZone { zone },
            }),
            // "No zone of its own" is what an event may have, but no tablet.
            _ => None,
        });
        let before = body.len();
        body.extend(rows);
        if body.len() == before {
            body.push(Block::Text {
                text: words.say(&found.count),
            });
        }
        Screen {
            name: "zone",
            title: words.own("zone.title"),
            body,
            ..Screen::default()
        }
    }

    fn home(&self) -> anyhow::Result<Screen> {
        let words = &self.words;
        let mut body = Vec::new();
        let mut text = |text| body.push(Block::Text { text });
        if let Some(engine) = &self.engine {
            if engine.call("is_fresh_instance", &json!({}))? == json!(true) {
                text(words.own("home.empty"));
            }
            let many = |name| -> anyhow::Result<u32> {
                let rows = engine.call(name, &json!({}))?;
                Ok(rows.as_array().map_or(0, Vec::len).try_into()?)
            };
            let holds = key("home.holds")
                .with("calendars", many("list_calendars")?)
                .with("lists", many("list_task_lists")?);
            text(words.own_with(&holds.into()));
        }
        let zone = key("home.zone").with("zone", words.clock.name());
        text(words.own_with(&zone.into()));
        let version = key("home.version")
            .with("version", env!("CARGO_PKG_VERSION"))
            .with("core", cal_core::VERSION);
        text(words.own_with(&version.into()));
        body.push(Block::Button {
            text: words.own("zone.change"),
            act: Act::ChangeZone,
        });
        Ok(Screen {
            name: "home",
            title: words.own("home.title"),
            body,
            ..Screen::default()
        })
    }

    fn failed(&self, reason: &str) -> Screen {
        Screen {
            name: "failed",
            title: self.words.own("failed.title"),
            body: vec![Block::Text {
                text: reason.to_owned(),
            }],
            ..Screen::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use aperio_host::HostEvent;

    use super::*;

    struct Deaf;

    impl HostObserver for Deaf {
        fn told(&self, _: HostEvent) {}
    }

    fn hello() -> Sent {
        Sent::Hello {
            language: "de_DE".into(),
        }
    }

    fn tap(act: Act) -> Sent {
        Sent::Tapped {
            act,
            typed: Typed::new(),
        }
    }

    fn rows(screen: &Screen) -> Vec<(&str, &Act)> {
        let rows = screen.body.iter().filter_map(|block| match block {
            Block::Row { text, act } => Some((text.as_str(), act)),
            _ => None,
        });
        rows.collect()
    }

    /// One test, as the clock is one for the whole process.
    #[test]
    fn it_asks_for_the_zone_once_and_starts_on_its_clock() {
        let dir = tempfile::tempdir().unwrap();
        let app = || App::new(dir.path().to_owned(), Arc::new(Deaf));
        let mut first = app();
        first.take(hello());
        let screen = first.screen();
        assert_eq!(
            (screen.name, screen.title.as_str()),
            ("zone", "Wo bist du?")
        );
        // The groups, each with a zone behind it.
        assert!(rows(&screen).len() > 40);
        assert!(!dir.path().join("aperio.sqlite").exists());

        first.take(Sent::Tapped {
            act: Act::FindZone,
            typed: [("city".to_owned(), "berl".to_owned())].into(),
        });
        let screen = first.screen();
        let berlin = Act::TakeZone {
            zone: "Europe/Berlin".into(),
        };
        assert!(rows(&screen)[0].0.starts_with("Berlin, Europa, UTC+0"));
        assert_eq!(rows(&screen)[0].1, &berlin);

        first.take(tap(berlin));
        let screen = first.screen();
        assert_eq!(screen.name, "home");
        let zone = Block::Text {
            text: "Zeitzone: Europe/Berlin".into(),
        };
        assert!(screen.body.contains(&zone));
        #[cfg(unix)]
        assert_eq!(
            ical_mapping::zone_definitions::device_zone(),
            Some("Europe/Berlin")
        );

        // Another one, while it runs.
        first.take(tap(Act::ChangeZone));
        assert_eq!(first.screen().name, "zone");
        first.take(tap(Act::TakeZone {
            zone: "Pacific/Auckland".into(),
        }));
        assert_eq!(first.screen().name, "home");
        assert_eq!(first.words.clock.name(), "Pacific/Auckland");
        drop(first);

        // The next start knows it.
        let mut next = app();
        next.take(hello());
        assert_eq!(next.screen().name, "home");
        assert_eq!(next.words.clock.name(), "Pacific/Auckland");
    }

    #[test]
    fn a_city_nobody_knows_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().to_owned(), Arc::new(Deaf));
        app.take(hello());
        app.take(Sent::Tapped {
            act: Act::FindZone,
            typed: [("city".to_owned(), "xyzzy".to_owned())].into(),
        });
        let said = "Keine Zeitzone passt zu „xyzzy“.";
        let last = app.screen().body.pop();
        assert_eq!(last, Some(Block::Text { text: said.into() }));
    }

    #[test]
    fn what_keeps_it_from_starting_is_said() {
        let dir = tempfile::tempdir().unwrap();
        zone::keep(dir.path(), "Europe/Berlin").unwrap();
        // No database, and none can be made.
        std::fs::create_dir(dir.path().join("aperio.sqlite")).unwrap();
        let mut app = App::new(dir.path().to_owned(), Arc::new(Deaf));
        app.take(hello());
        let screen = app.screen();
        assert_eq!(screen.title, "Aperio konnte nicht starten");
        assert!(!screen.body.is_empty());
    }
}
