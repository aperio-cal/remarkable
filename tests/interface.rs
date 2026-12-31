//! What Qt in CI draws and the tablet does not.

/// Its display has no layers. Qt takes one for each of these without asking whether there is any,
/// and ends the tablet's own software with it.
const NEEDS_A_LAYER: [&str; 5] = [
    "grabToImage",
    "layer.",
    "ShaderEffect",
    "MultiEffect",
    "OpacityMask",
];

#[test]
fn nothing_is_drawn_that_needs_a_layer() {
    let mut files = 0;
    for entry in std::fs::read_dir("ui").unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        for word in NEEDS_A_LAYER {
            assert!(!text.contains(word), "{}: {word}", path.display());
        }
        files += 1;
    }
    assert!(files > 10, "{files} files");
}
