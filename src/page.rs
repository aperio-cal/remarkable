//! A page with fields that are not about an appointment or a task: joining the sync, the accounts,
//! and how this tablet syncs. [`crate::app`] hands it every tap first.

use crate::engine::{Answer, Engine};
use crate::errand::Errand;
use crate::screen::{Act, Screen, Typed};
use crate::words::Words;

pub(crate) trait Page {
    /// Keep what was typed into the fields that are to be seen.
    fn take(&mut self, typed: &Typed);
    /// Whether something would be lost with it.
    fn is_changed(&self) -> bool {
        false
    }
    fn tapped(&mut self, act: &Act, engine: &Engine, words: &Words) -> Answer<Led>;
    fn screen(&self, engine: &Engine, words: &Words) -> Answer<Screen>;
}

/// What came of a tap on it.
pub(crate) enum Led {
    /// It is not for the page.
    Past,
    Done,
    Runs(Box<Errand>),
}
