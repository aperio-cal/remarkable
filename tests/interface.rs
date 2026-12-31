//! What the interface must not do, though Qt in CI has nothing against it.

/// Its display has no layers. Qt takes one for each of these without asking whether there is any,
/// and ends the tablet's own software with it.
const NEEDS_A_LAYER: [&str; 5] = [
    "grabToImage",
    "layer.",
    "ShaderEffect",
    "MultiEffect",
    "OpacityMask",
];

/// The files the interface is made of, by their names.
fn files() -> Vec<(String, String)> {
    let files = std::fs::read_dir("ui").unwrap().map(|entry| {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();
        (name, std::fs::read_to_string(entry.path()).unwrap())
    });
    let files: Vec<_> = files.collect();
    assert!(files.len() > 10, "{} files", files.len());
    files
}

#[test]
fn nothing_is_drawn_that_needs_a_layer() {
    for (name, text) in files() {
        for word in NEEDS_A_LAYER {
            assert!(!text.contains(word), "{name}: {word}");
        }
    }
}

/// `Words` shows a text as it is. By itself Qt takes one that looks like it for rich text, and
/// fetches the pictures in it.
#[test]
fn every_text_is_plain() {
    for (name, text) in files() {
        let is_plain = name == "Words.qml" || !text.contains("Text {");
        assert!(is_plain, "{name} has a Text of its own");
    }
}
