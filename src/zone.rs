//! The time zone. The tablet itself runs on UTC and knows no other, so the app keeps yours, and
//! starts with it as its clock: everything in the core that asks for the local time then hears it.

use std::io::ErrorKind;
use std::path::Path;

use anyhow::Context;
use cal_core::canonical_zone;

const FILE: &str = "zone";

/// The zone that was chosen here; `None` where none was, or one Aperio does not know any more.
pub fn kept(dir: &Path) -> anyhow::Result<Option<&'static str>> {
    match std::fs::read_to_string(dir.join(FILE)) {
        Ok(zone) => Ok(canonical_zone(zone.trim())),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err).context("read the time zone"),
    }
}

pub fn keep(dir: &Path, zone: &str) -> anyhow::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(FILE), zone).context("keep the time zone")
}

/// Run on the clock of `zone` from now on. Only while nothing runs beside: another thread could
/// read the environment as it changes.
pub fn run_on(zone: &str) {
    std::env::set_var("TZ", zone);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zone_is_kept_as_it_was_chosen() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path().join("not there yet");
        assert_eq!(kept(&dir).unwrap(), None);
        keep(&dir, "Europe/Berlin").unwrap();
        assert_eq!(kept(&dir).unwrap(), Some("Europe/Berlin"));
        // Whatever is in there, a zone nobody knows is none.
        std::fs::write(dir.join(FILE), "Nowhere/Here").unwrap();
        assert_eq!(kept(&dir).unwrap(), None);
    }
}
