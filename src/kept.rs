//! What this tablet keeps for itself, each in a small file beside the database.

use std::path::Path;

use serde::de::DeserializeOwned;
use serde::Serialize;

/// What was kept last; what is there at first where that cannot be read.
pub(crate) fn read<T: DeserializeOwned + Default>(dir: &Path, file: &str) -> T {
    let kept = std::fs::read_to_string(dir.join(file)).unwrap_or_default();
    serde_json::from_str(&kept).unwrap_or_default()
}

/// Where it cannot be kept it is so until the app ends.
pub(crate) fn keep(dir: &Path, file: &str, value: &impl Serialize) {
    let value = serde_json::to_string(value).expect("what is kept is JSON");
    let _ = std::fs::write(dir.join(file), value);
}
