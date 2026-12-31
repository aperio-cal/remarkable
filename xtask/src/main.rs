//! `cargo xtask bundle [program] [folder]`: the folder AppLoad starts, from the interface (`ui/`),
//! what stands in `app/`, and the program as the tablet runs it. Without a program it holds only
//! what changes with the interface.

mod resources;

use std::path::{Path, PathBuf};

type Done<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn main() -> Done {
    let mut arguments = std::env::args().skip(1);
    match arguments.next().as_deref() {
        Some("bundle") => {
            let program = arguments.next().map(PathBuf::from);
            let to = arguments.next().unwrap_or_else(|| "target/aperio".into());
            bundle(program.as_deref(), Path::new(&to))
        }
        _ => Err("cargo xtask bundle [program] [folder]".into()),
    }
}

fn bundle(program: Option<&Path>, to: &Path) -> Done {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("no repository")?;
    std::fs::create_dir_all(to)?;
    for name in ["manifest.json", "icon.png"] {
        std::fs::copy(repository.join("app").join(name), to.join(name))?;
    }
    let mut files = Vec::new();
    collect(&repository.join("ui"), "ui", &mut files)?;
    std::fs::write(to.join("resources.rcc"), resources::packed(&files))?;
    if let Some(program) = program {
        std::fs::create_dir_all(to.join("backend"))?;
        std::fs::copy(program, to.join("backend").join("entry"))?;
    }
    println!("{}", to.display());
    Ok(())
}

/// Every file under `dir`, by its path in the bundle.
fn collect(dir: &Path, at: &str, files: &mut Vec<(String, Vec<u8>)>) -> Done {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let name = path.file_name().and_then(|name| name.to_str());
        let at = format!("{at}/{}", name.ok_or("a file without a name")?);
        if path.is_dir() {
            collect(&path, &at, files)?;
        } else {
            files.push((at, std::fs::read(&path)?));
        }
    }
    Ok(())
}
