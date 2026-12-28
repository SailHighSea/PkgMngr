//! Rules for the window's files that the compiler does not check.

fn pages() -> Vec<(String, String)> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/ui");
    let files = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path());
    files.map(|p| (p.display().to_string(), std::fs::read_to_string(&p).unwrap())).collect()
}

/// Slint's own text boxes ignore the theme, and stretch to fill whatever room there is.
#[test]
fn text_boxes_are_the_themed_ones() {
    for (name, text) in pages() {
        assert!(!text.contains("LineEdit") && !text.contains("TextEdit"), "{name}: use Field or Area from parts.slint");
    }
}

/// Every movement has to stop when Windows has animations off.
#[test]
fn movements_honour_the_windows_setting() {
    let mut found = 0;
    for (name, text) in pages() {
        for part in text.split("\n").filter(|l| l.trim_start().starts_with("animate ")) {
            found += 1;
            // The page's rise is stopped by its start and end being the same.
            let rise = part.contains("animate y, opacity") && text.contains("body.settled || !Theme.motion");
            assert!(rise || part.contains("Theme.motion"), "{name}: {part}");
        }
    }
    assert!(found >= 3);
}
