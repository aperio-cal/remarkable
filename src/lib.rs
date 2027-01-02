//! Aperio on a tablet of reMarkable: what lies between the core and the tablet.
//!
//! Everything Aperio decides is in the core (`core/`). This crate opens it and hands over what only
//! the tablet has: where the database is, where passwords are kept, which adapters are there.

mod accounts;
mod adapters;
mod app;
mod calendar;
mod check_in;
pub mod device;
mod editor;
pub mod engine;
mod errand;
mod event_editor;
mod form;
mod join;
mod kept;
mod layout;
#[cfg(unix)]
pub mod loader;
mod page;
mod pick;
mod repeat;
pub mod screen;
mod secrets;
mod settings;
mod shelf;
mod sources;
mod syncing;
mod task_editor;
mod tasks;
pub mod text;
mod words;
mod zone;

pub use app::{App, News};
pub use secrets::FileSecrets;
