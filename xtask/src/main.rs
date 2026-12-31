//! `cargo xtask bundle [program] [folder]`: the folder AppLoad starts, from the interface (`ui/`),
//! what stands in `app/`, and the program as the tablet runs it. Without a program it holds only
//! what changes with the interface.

mod resources;

use std::hash::{DefaultHasher, Hash, Hasher};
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
    collect(&repository.join("ui"), "", &mut files)?;
    let folder = into_a_folder_of_its_own(&mut files);
    std::fs::write(to.join("resources.rcc"), resources::packed(&files))?;
    // The program reads there which one its interface is in.
    std::fs::create_dir_all(to.join("backend"))?;
    std::fs::write(to.join("backend").join("ui"), folder)?;
    if let Some(program) = program {
        std::fs::copy(program, to.join("backend").join("entry"))?;
    }
    println!("{}", to.display());
    Ok(())
}

/// All but what AppLoad starts moves to a folder no other version of it has, and which one is said.
/// Qt keeps what it once read of an interface by its path (`ui/Main.qml`).
fn into_a_folder_of_its_own(files: &mut [(String, Vec<u8>)]) -> String {
    files.sort();
    let mut hash = DefaultHasher::new();
    files.hash(&mut hash);
    let folder = format!("ui-{:016x}", hash.finish());
    for (path, _) in files {
        let of = if path == "Main.qml" { "ui" } else { &folder };
        *path = format!("{of}/{path}");
    }
    folder
}

/// Every file under `dir`, by its path in there.
fn collect(dir: &Path, at: &str, files: &mut Vec<(String, Vec<u8>)>) -> Done {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let name = path.file_name().and_then(|name| name.to_str());
        let at = format!("{at}{}", name.ok_or("a file without a name")?);
        if path.is_dir() {
            collect(&path, &format!("{at}/"), files)?;
        } else {
            files.push((at, std::fs::read(&path)?));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_interface_that_changed_is_elsewhere() {
        let laid_out = |text: &str| {
            let files = [("Sheet.qml", text), ("Main.qml", "")];
            let mut files = files.map(|(path, text)| (path.to_owned(), text.as_bytes().to_vec()));
            let folder = into_a_folder_of_its_own(&mut files);
            (folder, files.map(|(path, _)| path))
        };
        let (one, paths) = laid_out("one");
        assert_eq!(
            paths,
            ["ui/Main.qml".to_owned(), format!("{one}/Sheet.qml")]
        );
        assert_eq!(laid_out("one").0, one);
        assert_ne!(laid_out("another").0, one);
    }
}
