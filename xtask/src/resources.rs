//! Files as Qt reads them from one (`QResource::registerResource`), as its `rcc --binary` writes
//! them, so that nobody needs Qt to build the app. A tree of folders and files, their names, and
//! their contents, all numbers with the largest byte first.

use std::collections::BTreeMap;

const VERSION: u32 = 1;
/// The header of this version: its mark, the version, and where the three parts begin.
const HEADER: usize = 20;
const IS_FOLDER: u16 = 2;
/// Of any country, in no language.
const ANYWHERE: u16 = 0;
const NO_LANGUAGE: u16 = 1;

#[derive(Default)]
struct Folder<'a>(BTreeMap<&'a str, Node<'a>>);

enum Node<'a> {
    Folder(Folder<'a>),
    File(&'a [u8]),
}

/// `files` by their paths, parted by slashes.
pub fn packed(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut root = Folder::default();
    for (path, content) in files {
        root.put(path, content);
    }
    let mut parts = Parts::default();
    parts.tree.extend(line(0, IS_FOLDER, root.0.len(), 1));
    parts.add(&root, 1);

    let data_at = HEADER + parts.tree.len();
    let names_at = data_at + parts.data.len();
    let mut out = b"qres".to_vec();
    for number in [VERSION, place(HEADER), place(data_at), place(names_at)] {
        out.extend(number.to_be_bytes());
    }
    out.extend(parts.tree);
    out.extend(parts.data);
    out.extend(parts.names);
    out
}

impl<'a> Folder<'a> {
    fn put(&mut self, path: &'a str, content: &'a [u8]) {
        match path.split_once('/') {
            None => {
                self.0.insert(path, Node::File(content));
            }
            Some((name, rest)) => {
                let folder = self
                    .0
                    .entry(name)
                    .or_insert(Node::Folder(Folder::default()));
                if let Node::Folder(folder) = folder {
                    folder.put(rest, content);
                }
            }
        }
    }

    /// Qt looks a name up by its hash.
    fn in_order(&self) -> Vec<(&'a str, &Node<'a>)> {
        let mut all: Vec<_> = self.0.iter().map(|(name, node)| (*name, node)).collect();
        all.sort_by_key(|(name, _)| hash(name));
        all
    }
}

#[derive(Default)]
struct Parts {
    tree: Vec<u8>,
    data: Vec<u8>,
    names: Vec<u8>,
}

impl Parts {
    /// The lines of `folder`, the first of which is the `first` of the tree, and after them those
    /// of the folders in it, one after the other. The number of the next free line.
    fn add(&mut self, folder: &Folder, first: usize) -> usize {
        let inside = folder.in_order();
        let mut next = first + inside.len();
        let mut folders = Vec::new();
        for (name, node) in inside {
            let name = self.name(name);
            let line = match node {
                Node::Folder(folder) => {
                    let begins = next;
                    next += folder.lines();
                    folders.push((folder, begins));
                    line(name, IS_FOLDER, folder.0.len(), begins)
                }
                Node::File(content) => {
                    let at = self.data.len();
                    self.data.extend(place(content.len()).to_be_bytes());
                    self.data.extend(*content);
                    let of_nobody = usize::from(ANYWHERE) << 16 | usize::from(NO_LANGUAGE);
                    line(name, 0, of_nobody, at)
                }
            };
            self.tree.extend(line);
        }
        for (folder, begins) in folders {
            self.add(folder, begins);
        }
        next
    }

    /// Where `name` is among the names.
    fn name(&mut self, name: &str) -> usize {
        let at = self.names.len();
        let letters: Vec<u16> = name.encode_utf16().collect();
        let length = u16::try_from(letters.len()).expect("a name is short");
        self.names.extend(length.to_be_bytes());
        self.names.extend(hash(name).to_be_bytes());
        for letter in letters {
            self.names.extend(letter.to_be_bytes());
        }
        at
    }
}

impl Folder<'_> {
    /// How many lines all that is in it takes.
    fn lines(&self) -> usize {
        let inside = self.0.values().map(|node| match node {
            Node::Folder(folder) => folder.lines(),
            Node::File(_) => 0,
        });
        self.0.len() + inside.sum::<usize>()
    }
}

/// One line of the tree.
fn line(name: usize, flags: u16, of: usize, at: usize) -> Vec<u8> {
    let mut line = place(name).to_be_bytes().to_vec();
    line.extend(flags.to_be_bytes());
    line.extend(place(of).to_be_bytes());
    line.extend(place(at).to_be_bytes());
    line
}

fn place(at: usize) -> u32 {
    u32::try_from(at).expect("an interface is small")
}

/// Qt's own (`qt_hash`).
fn hash(name: &str) -> u32 {
    name.encode_utf16().fold(0, |hash: u32, letter| {
        let hash = (hash << 4).wrapping_add(letter.into());
        let high = hash & 0xF000_0000;
        (hash ^ (high >> 23)) & 0x0FFF_FFFF
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads it as Qt does: from the root down, by the names.
    fn find(all: &[u8], path: &str) -> Option<Vec<u8>> {
        let long = |at: usize| u32::from_be_bytes(all[at..at + 4].try_into().unwrap()) as usize;
        let short = |at: usize| u16::from_be_bytes(all[at..at + 2].try_into().unwrap());
        let (tree, data, names) = (long(8), long(12), long(16));
        let mut at = tree;
        for part in path.split('/') {
            assert_eq!(short(at + 4), IS_FOLDER);
            let (many, first) = (long(at + 6), long(at + 10));
            let lines = (first..first + many).map(|line| tree + line * 14);
            let hashes: Vec<_> = lines
                .clone()
                .map(|line| long(names + long(line) + 2))
                .collect();
            assert!(hashes.is_sorted());
            at = lines.into_iter().find(|line| {
                let name = names + long(*line);
                let letters = 0..usize::from(short(name));
                let letters: Vec<_> = letters.map(|n| short(name + 6 + n * 2)).collect();
                assert_eq!(
                    long(name + 2),
                    hash(&String::from_utf16(&letters).unwrap()) as usize
                );
                letters == part.encode_utf16().collect::<Vec<_>>()
            })?;
        }
        assert_eq!((short(at + 4), short(at + 8)), (0, NO_LANGUAGE));
        let content = data + long(at + 10);
        Some(all[content + 4..content + 4 + long(content)].to_vec())
    }

    #[test]
    fn every_file_is_found_by_its_path() {
        let paths = [
            "ui/Main.qml",
            "ui/parts/Row.qml",
            "ui/parts/Ü.qml",
            "ui/a/b/c",
            "x",
        ];
        let files = paths.map(|path| (path.to_owned(), format!("in {path}").into_bytes()));
        let all = packed(&files);
        assert_eq!(&all[..8], b"qres\0\0\0\x01");
        for (path, content) in &files {
            assert_eq!(find(&all, path).as_ref(), Some(content), "{path}");
        }
        assert_eq!(find(&all, "ui/None.qml"), None);
    }

    /// The values are Qt's own: `rcc` writes them beside the names.
    #[test]
    fn a_name_has_the_hash_qt_gives_it() {
        assert_eq!(hash(""), 0);
        assert_eq!(hash("a"), 0x61);
        assert_eq!(hash("images"), 0x0703_7dc3);
        assert_eq!(hash("qml"), 0x0000_783c);
    }
}
