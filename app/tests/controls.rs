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

/// Slint puts its own tooltip at the pointer, where a long one left the window.
#[test]
fn the_row_hover_box_stays_inside_the_window() {
    let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
    let read = |name: &str| std::fs::read_to_string(ui.join(name)).unwrap();
    assert!(!read("list.slint").contains("Tooltip { Tip { text: root.item.tip"));
    assert!(read("main.slint").contains("max(4px, min(Hover.middle - self.width / 2, root.width - self.width - 4px))"));
}

/// In one sideways-scrolling line the last chip, or Pre-release, was cut off.
#[test]
fn the_source_chips_wrap() {
    let main = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/main.slint")).unwrap();
    let row = main.split("// Source chips").nth(1).and_then(|rest| rest.split("root.can-select").next()).unwrap();
    assert!(row.contains("FlexboxLayout") && row.contains("flex-wrap: wrap") && !row.contains("Flickable"));
}

/// A sentence that wrapped to two lines made the list too short, so it scrolled and cut it off.
#[test]
fn a_list_is_as_tall_as_its_wrapped_sentences() {
    let sheet = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/sheet.slint")).unwrap();
    assert!(sheet.contains("max-height: max(48px, root.tall + sentences.preferred-height);"));
}

/// A longer language must wrap or stack, not run past the edge of the page.
#[test]
fn long_words_have_somewhere_to_go() {
    let read = |name: &str| std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui").join(name)).unwrap();
    assert!(read("sheet.slint").contains("flex-wrap: wrap"));
    assert!(read("history.slint").contains("flex-wrap: wrap") && read("history.slint").contains("if root.stacked"));
    assert!(read("settings.slint").contains("probe.preferred-width > root.width"));
    assert!(read("about.slint").contains("max(100px, one.need, two.need, three.need)"));
}
