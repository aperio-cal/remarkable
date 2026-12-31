//! The texts, in the language that is set, or else in the tablet's: the core's, and what only this app says
//! (`locales/`).

use cal_core::message::{key, Message, Sentence, Slot, Texts};
use cal_core::operation::PendingMark;
use cal_core::Zone;
use chrono::{NaiveDate, Utc};
use serde_json::Value;

pub struct Words {
    /// "de" or "en".
    pub language: &'static str,
    /// The core's, and under [`OWN`] those of this app.
    texts: Texts,
    /// The clock times are said by.
    pub clock: Zone,
}

const OWN: &str = "tablet";

/// What only this app says, by its key in `locales/`.
pub fn own(name: &str) -> Sentence {
    key(format!("{OWN}.{name}"))
}

impl Words {
    pub fn of(locale: &str) -> Self {
        let language = language_of(locale);
        let read = |file: &str| -> Value { serde_json::from_str(file).expect("it is JSON") };
        let mut texts = read(aperio_locales::file(language).expect("the core has both"));
        texts[OWN] = read(file(language));
        Self {
            language,
            texts: Texts::read(&texts.to_string()).expect("it still is"),
            clock: Zone::UTC,
        }
    }

    /// The day it is here.
    pub fn today(&self) -> NaiveDate {
        self.clock.wall(Utc::now()).date()
    }

    /// The text of the core's by this key.
    pub fn text(&self, name: &str) -> String {
        self.texts.text(name).to_owned()
    }

    /// The text of this app by this key.
    pub fn own(&self, name: &str) -> String {
        self.say(&own(name).into())
    }

    /// What the core says, or this app with [`own`].
    pub fn say(&self, message: &Message) -> String {
        self.texts.say(message, &self.clock)
    }

    /// That a change of something has not arrived yet, on whatever has one.
    pub fn waits(&self, mark: Option<PendingMark>) -> Option<String> {
        let mark = serde_json::to_value(mark?).ok()?;
        Some(self.text(&format!("pendingChanges.mark.{}", mark.as_str()?)))
    }

    /// What fills a slot, by itself: a day, for one.
    pub fn slot(&self, slot: Slot) -> String {
        self.say(&own("alone").with("it", slot).into())
    }
}

/// The one of the two for `locale` as the tablet names it ("de_DE"). English where there are no
/// texts for it.
pub fn language_of(locale: &str) -> &'static str {
    match locale.split(['_', '-']).next() {
        Some("de") => "de",
        _ => "en",
    }
}

fn file(language: &str) -> &'static str {
    match language {
        "de" => include_str!("../locales/de.json"),
        _ => include_str!("../locales/en.json"),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn flat(value: &Value, at: &str, all: &mut BTreeMap<String, String>) {
        match value {
            Value::Object(parts) => {
                for (name, part) in parts {
                    flat(part, &format!("{at}.{name}"), all);
                }
            }
            text => {
                all.insert(at.to_owned(), text.as_str().unwrap().to_owned());
            }
        }
    }

    #[test]
    fn both_languages_have_the_same_texts_with_the_same_slots() {
        let shape = |language| {
            let mut all = BTreeMap::new();
            flat(&serde_json::from_str(file(language)).unwrap(), "", &mut all);
            let slots = |text: &str| {
                let slots = text.split("{{").skip(1);
                let mut slots: Vec<_> = slots
                    .map(|slot| slot.split("}}").next().unwrap().to_owned())
                    .collect();
                slots.sort();
                slots
            };
            let all = all.into_iter().map(|(name, text)| (name, slots(&text)));
            all.collect::<BTreeMap<_, _>>()
        };
        assert_eq!(shape("de"), shape("en"));
    }

    #[test]
    fn it_speaks_the_language_of_the_tablet() {
        for (locale, day, own) in [
            ("de_DE", "Montag", "Wo bist du?"),
            ("de", "Montag", "Wo bist du?"),
            ("de-AT", "Montag", "Wo bist du?"),
            ("en_US", "Monday", "Where are you?"),
            ("fr_FR", "Monday", "Where are you?"),
            ("", "Monday", "Where are you?"),
        ] {
            let words = Words::of(locale);
            assert_eq!(words.text("dates.weekdays.monday"), day, "{locale}");
            assert_eq!(words.own("zone.title"), own, "{locale}");
        }
    }
}
