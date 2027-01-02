//! What a day was like: the points you check in with, which of them a day has, and the page where
//! you keep them (`cal_core::day_marker`).

use cal_core::message::{key, Sentence, Slot};
use cal_core::{ColorLabelId, DayLog, DayMarker};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::app::{App, Place};
use crate::engine::{taken, Answer, Engine};
use crate::errand::Errand;
use crate::page::{Done, Led, Page};
use crate::screen::{Act, Block, Choice, Input, Screen, Typed};
use crate::shelf::Shelf;
use crate::words::Words;

const DAY: &str = "dialogs.dayLog";
const POINTS: &str = "dialogs.settings.dayMarkers";

/// What a tap asks for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "check_in", rename_all = "snake_case")]
pub enum OfCheckIn {
    /// The points this day has.
    Day { day: NaiveDate },
    /// It has this one, or no longer.
    Mark {
        day: NaiveDate,
        point: String,
        on: bool,
    },
    /// The points there are. `day`: the one the way back leads to, or the settings.
    Points { day: Option<NaiveDate> },
    /// The form of a new one.
    New,
    /// The form of this one.
    Open { id: String },
    /// Bring the one that is open to this place, 0 being the first.
    Move { to: usize },
}

pub(crate) fn points(engine: &Engine) -> Answer<Vec<DayMarker>> {
    engine.ask("list_day_markers", &json!({}))
}

/// The points of one day.
pub(crate) struct CheckIn(pub NaiveDate);

impl Page for CheckIn {
    fn take(&mut self, _: &Typed) {}

    fn tapped(&mut self, act: &Act, engine: &Engine, _: &Words) -> Answer<Led> {
        let Act::CheckIn {
            of: OfCheckIn::Mark { day, point, on },
        } = act
        else {
            return Ok(Led::Past);
        };
        let mark = json!({ "day": day, "marker": point, "marked": on });
        engine.ask::<Value>("mark_day", &mark)?;
        Ok(Led::Done)
    }

    fn screen(&self, engine: &Engine, words: &Words) -> Answer<Screen> {
        let Self(day) = *self;
        let named = Slot::NamedDate { named_date: day };
        let mut screen = Screen {
            name: format!("day-{day}/check-in"),
            title: words.say(&key(format!("{DAY}.title")).with("day", named).into()),
            ..Screen::default()
        };
        let points = points(engine)?;
        if points.is_empty() {
            screen.text(words.text(&format!("{POINTS}.empty")));
        } else {
            let shelf = Shelf::read(engine, words)?;
            let log: DayLog = engine.ask("day_log", &json!({ "day": day }))?;
            screen.text(words.own("checkIn.why"));
            let options = points.into_iter().map(|point| {
                let taken = log.markers.contains(&point.id);
                Choice {
                    text: point.name,
                    color: shelf.color_of(point.color_label.as_ref()),
                    taken,
                    act: Act::CheckIn {
                        of: OfCheckIn::Mark {
                            day,
                            point: point.id,
                            on: !taken,
                        },
                    },
                }
            });
            screen.body.push(Block::Choice {
                label: String::new(),
                several: true,
                options: options.collect(),
            });
        }
        let of = OfCheckIn::Points { day: Some(day) };
        screen.button(words.own("checkIn.points"), Act::CheckIn { of });
        Ok(screen)
    }
}

/// The points there are.
pub(crate) struct Points {
    /// The day the way back leads to; without one it leads to the settings.
    pub day: Option<NaiveDate>,
    open: Option<Form>,
}

/// The form of one.
struct Form {
    /// None for one to be added.
    id: Option<String>,
    now: Held,
    /// What it held as it was opened.
    began: Held,
}

#[derive(Clone, Default, PartialEq)]
struct Held {
    name: String,
    symbol: String,
    color: Option<ColorLabelId>,
}

impl Form {
    fn of(point: Option<DayMarker>) -> Self {
        let (id, held) = match point {
            Some(point) => (
                Some(point.id),
                Held {
                    name: point.name,
                    symbol: point.symbol.unwrap_or_default(),
                    color: point.color_label,
                },
            ),
            None => Default::default(),
        };
        Self {
            id,
            began: held.clone(),
            now: held,
        }
    }
}

impl Points {
    pub fn new(day: Option<NaiveDate>) -> Self {
        Self { day, open: None }
    }

    /// Keep what the form holds.
    fn save(&self, engine: &Engine) -> Answer<Option<Done>> {
        let Some(form) = &self.open else {
            return Ok(None);
        };
        let Held {
            name,
            symbol,
            color,
        } = &form.now;
        let symbol = Some(symbol.trim()).filter(|symbol| !symbol.is_empty());
        let Some(id) = &form.id else {
            let new = json!({ "name": name, "symbol": symbol, "color_label": color });
            return engine.ask("create_day_marker", &new).map(Some);
        };
        let mut points = points(engine)?.into_iter();
        // One that is gone by now has nothing to be kept.
        let Some(point) = points.find(|point| point.id == *id) else {
            return Ok(None);
        };
        let point = DayMarker {
            name: name.clone(),
            symbol: symbol.map(str::to_owned),
            color_label: color.clone(),
            ..point
        };
        let changed = json!({ "marker": point });
        engine.ask("update_day_marker", &changed).map(Some)
    }

    /// Bring the one that is open to another place.
    fn bring(&self, to: usize, engine: &Engine) -> Answer<Led> {
        let id = self.open.as_ref().and_then(|form| form.id.as_ref());
        let Some(id) = id else { return Ok(Led::Done) };
        let moved = json!({ "id": id, "to": to });
        let points: Vec<DayMarker> = engine.ask("move_day_marker", &moved)?;
        let at = points.iter().position(|point| point.id == *id);
        let Some(at) = at else { return Ok(Led::Done) };
        let said = place(&points, at, "moved");
        Ok(Led::Came(Done::whole(said)))
    }
}

/// Which of all it is.
fn place(points: &[DayMarker], at: usize, text: &str) -> Sentence {
    key(format!("{POINTS}.{text}"))
        .with("name", points[at].name.as_str())
        .with("position", (at + 1).to_string())
        .with("count", points.len().to_string())
}

impl Page for Points {
    fn take(&mut self, typed: &Typed) {
        let Some(form) = &mut self.open else { return };
        for (id, held) in [
            ("name", &mut form.now.name),
            ("symbol", &mut form.now.symbol),
        ] {
            if let Some(text) = typed.get(id) {
                held.clone_from(text);
            }
        }
    }

    fn is_changed(&self) -> bool {
        self.open.as_ref().is_some_and(|it| it.now != it.began)
    }

    fn tapped(&mut self, act: &Act, engine: &Engine, words: &Words) -> Answer<Led> {
        match (act, &mut self.open) {
            (Act::CheckIn { of }, _) => match of {
                OfCheckIn::New => self.open = Some(Form::of(None)),
                OfCheckIn::Open { id } => {
                    let mut points = points(engine)?.into_iter();
                    let point = points.find(|point| point.id == *id);
                    self.open = point.map(|point| Form::of(Some(point)));
                }
                OfCheckIn::Move { to } => return self.bring(*to, engine),
                _ => return Ok(Led::Past),
            },
            (Act::Back, Some(_)) => self.open = None,
            (Act::Take { value, .. }, Some(form)) => form.now.color = taken(value.clone())?,
            (Act::Save, Some(_)) => {
                let Some(done) = self.save(engine)? else {
                    self.open = None;
                    return Ok(Led::Done);
                };
                if done.stands != "nothing" {
                    self.open = None;
                }
                return Ok(Led::Came(done));
            }
            (Act::Delete, Some(Form { id: Some(id), .. })) => {
                let mut points = points(engine)?.into_iter();
                let Some(point) = points.find(|point| point.id == *id) else {
                    self.open = None;
                    return Ok(Led::Done);
                };
                let gone = json!({ "marker": point });
                let busy = words.own("deleting");
                let errand = Errand::new("delete_day_marker", gone, busy, deleted).asks();
                return Ok(Led::Runs(Box::new(errand)));
            }
            _ => return Ok(Led::Past),
        }
        Ok(Led::Done)
    }

    fn screen(&self, engine: &Engine, words: &Words) -> Answer<Screen> {
        let text = |name: &str| words.text(&format!("{POINTS}.{name}"));
        let does = |of| Act::CheckIn { of };
        let mut screen = Screen {
            name: match self.day {
                Some(day) => format!("day-{day}/check-in/points"),
                None => "settings/check-in".into(),
            },
            title: text("heading"),
            ..Screen::default()
        };
        let points = points(engine)?;
        let Some(form) = &self.open else {
            screen.text(text("intro"));
            for point in points {
                let of = OfCheckIn::Open { id: point.id };
                let symbol = point.symbol.unwrap_or_default();
                screen.line(point.name, symbol, Some(does(of)));
            }
            screen.button(text("add"), does(OfCheckIn::New));
            return Ok(screen);
        };
        screen.name.push_str("/point");
        let at = points
            .iter()
            .position(|point| Some(&point.id) == form.id.as_ref());
        screen.title = match &form.id {
            Some(_) => {
                let heading = key(format!("{POINTS}.editHeading"));
                let heading = heading.with("name", form.began.name.as_str());
                words.say(&heading.into())
            }
            None => text("addHeading"),
        };
        let Held {
            name,
            symbol,
            color,
        } = &form.now;
        screen.field("name", text("nameLabel"), name.clone(), Input::Text);
        screen.body.push(Block::Field {
            id: "symbol".into(),
            label: text("symbolLabel"),
            hint: Some(words.own("checkIn.symbolHint")),
            value: symbol.clone(),
            input: Input::Text,
            act: None,
            button: None,
        });
        let shelf = Shelf::read(engine, words)?;
        shelf.colors("color", color.as_ref(), words, &mut screen);
        if let Some(Block::Choice { label, .. }) = screen.body.last_mut() {
            *label = text("colorLabel");
        }
        screen.button(text("save"), Act::Save);
        if let Some(at) = at {
            if at > 0 {
                screen.button(text("moveUp"), does(OfCheckIn::Move { to: at - 1 }));
            }
            if at + 1 < points.len() {
                screen.button(text("moveDown"), does(OfCheckIn::Move { to: at + 1 }));
            }
            screen.button(text("delete"), Act::Delete);
        }
        Ok(screen)
    }
}

fn deleted(app: &mut App, answer: Answer<Value>) {
    match answer.and_then(taken::<Done>) {
        Ok(done) => {
            if let (true, Place::Points(page)) = (done.stands != "nothing", &mut app.place) {
                page.open = None;
            }
            app.tell(&done.said, &done.stands);
        }
        Err(failure) => app.failed_to_write(&failure),
    }
}
