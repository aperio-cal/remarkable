//! Aperio on the tablet. AppLoad starts it with the path of its socket; `--text` runs it in a
//! terminal instead.

use std::path::{Path, PathBuf};

use anyhow::{bail, Context};
use aperio_remarkable::screen::Screen;
use aperio_remarkable::text;

const HOW: &str = "aperio --text <folder> [language]";

fn main() -> anyhow::Result<()> {
    let mut arguments = std::env::args_os().skip(1);
    let Some(first) = arguments.next() else {
        bail!("AppLoad starts Aperio. To try it here: {HOW}");
    };
    let draw: fn(&Screen) -> String = match first.to_str() {
        Some("--text") => text::drawn,
        // For the check of the interface (`tests/ui`).
        Some("--json") => text::as_json,
        _ => return on_the_tablet(Path::new(&first)),
    };
    let dir: PathBuf = arguments.next().context(HOW)?.into();
    let language = arguments.next().unwrap_or_default();
    let (input, out) = (std::io::stdin().lock(), std::io::stdout().lock());
    text::run(dir, &language.to_string_lossy(), draw, input, out)
}

/// The folder of a package is replaced with every version, so the data is not beside the program.
#[cfg(unix)]
fn on_the_tablet(socket: &Path) -> anyhow::Result<()> {
    let home = std::env::home_dir().context("whose tablet is this?")?;
    // `cargo xtask bundle` writes down beside the program which interface is its own.
    let ui = std::env::current_exe()?.with_file_name("ui");
    let ui = std::fs::read_to_string(&ui).with_context(|| ui.display().to_string())?;
    aperio_remarkable::loader::run(socket, &home.join(".local/share/aperio"), &ui)
}

#[cfg(not(unix))]
fn on_the_tablet(_: &Path) -> anyhow::Result<()> {
    bail!("AppLoad is only on the tablet")
}
