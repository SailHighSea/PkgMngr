//! The "What's new" box shown once after an update. No Slint here.

/// What the box says: change these lines for a release that has something to tell. The box
/// comes up again only when a heading changes.
pub const NOTES: &[(&str, &str)] = &[
    ("Faster and lighter", "Now drawn with Slint"),
    ("No WebView2 needed", "One small program, one process"),
    ("Your things stay", "Settings, history, collections and backups"),
    ("New About page", "A pill for each package source"),
];

/// Measured on one PC: what, the web view version, this one. Empty for no table.
pub const MEASURES: &[(&str, &str, &str)] = &[
    ("Start, list on screen", "1.4 s", "0.6 s"),
    ("Memory in use", "136 MB", "16 MB"),
    ("CPU while idle", "12%", "under 1%"),
    ("Processes", "7", "1"),
    ("Download", "2.3 MB", "7.9 MB"),
];

/// The setting holding what was last read.
pub const SEEN: &str = "news";

pub fn mark() -> String {
    NOTES.iter().map(|(title, _)| *title).collect::<Vec<_>>().join(" / ")
}

/// Whether to show the box. A first ever start has nothing to compare with, so it does not.
pub fn due(seen: Option<&str>, used_before: bool) -> bool {
    used_before && seen != Some(mark().as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shown_once_after_an_update_and_not_to_a_new_user() {
        assert!(!due(None, false), "a new user has nothing to catch up on");
        assert!(due(None, true), "someone coming from the web view");
        assert!(due(Some("Older notes"), true));
        assert!(!due(Some(&mark()), true));
        assert!(!NOTES.is_empty() && NOTES.iter().all(|(title, text)| !title.is_empty() && !text.is_empty()));
        assert!(MEASURES.iter().all(|(name, before, now)| !name.is_empty() && !before.is_empty() && !now.is_empty()));
    }
}
