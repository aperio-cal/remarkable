//! The texts, in the language the tablet is set to: the core's, and what only this app says
//! (`locales/`).

use cal_core::message::{key, Message, Texts};
use cal_core::Zone;

pub struct Words {
    /// "de" or "en".
    pub language: &'static str,
    texts: Texts,
    own: Texts,
    /// The clock times are said by.
    pub clock: Zone,
}

impl Words {
    /// `locale` as the tablet names it ("de_DE"). English where there are no texts for it.
    pub fn of(locale: &str) -> Self {
        let language = match locale.split(['_', '-']).next() {
            Some("de") => "de",
            _ => "en",
        };
        let read = |file: &str| Texts::read(file).expect("a locale file is JSON");
        Self {
            language,
            texts: read(aperio_locales::file(language).expect("the core has both")),
            own: read(own(language)),
            clock: Zone::UTC,
        }
    }

    /// The text of the core's by this key.
    pub fn text(&self, name: &str) -> String {
        self.texts.text(name).to_owned()
    }

    /// What the core says.
    pub fn say(&self, message: &Message) -> String {
        self.texts.say(message, &self.clock)
    }

    /// The text of this app by this key.
    pub fn own(&self, name: &str) -> String {
        self.own_with(&key(name).into())
    }

    /// The same with its slots filled.
    pub fn own_with(&self, message: &Message) -> String {
        self.own.say(message, &self.clock)
    }
}

fn own(language: &str) -> &'static str {
    match language {
        "de" => include_str!("../locales/de.json"),
        _ => include_str!("../locales/en.json"),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn flat(value: &serde_json::Value, at: &str, all: &mut BTreeMap<String, String>) {
        match value {
            serde_json::Value::Object(parts) => {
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
            flat(&serde_json::from_str(own(language)).unwrap(), "", &mut all);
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
