//! What the History page says about what was run, and what may be done about it. No Slint.

use pkgmngr_core::i18n::{tr, trf};
use pkgmngr_core::{developer, history::Entry, Action};

pub const FILTERS: [&str; 6] = ["All", "Installed", "Updated", "Removed", "Downloaded", "Failed"];

pub fn matches(entry: &Entry, filter: usize) -> bool {
    let done = |action| entry.ok && entry.action == action;
    match filter {
        1 => done(Action::Install),
        2 => done(Action::Upgrade),
        3 => done(Action::Uninstall),
        4 => done(Action::Download),
        5 => !entry.ok,
        _ => true,
    }
}

pub fn said(entry: &Entry) -> String {
    let (past, noun) = match entry.action {
        Action::Install => ("Installed", "Install"),
        Action::Upgrade => ("Updated", "Update"),
        Action::Uninstall => ("Removed", "Uninstall"),
        Action::Download => ("Downloaded", "Download"),
    };
    let what = if entry.ok {
        let versions = match (entry.action, entry.from.is_empty(), entry.to.is_empty()) {
            (Action::Uninstall, ..) => String::new(),
            (_, false, false) => trf(" {} to {}", &[&entry.from, &entry.to]),
            (_, _, false) => format!(" {}", entry.to),
            _ => String::new(),
        };
        // A successful entry has a note only when the removal was noticed, not run.
        let how = if entry.note.is_empty() { String::new() } else { format!(" {}", tr(&entry.note)) };
        format!("{}{versions}{how}", tr(past))
    } else {
        trf("{} failed: {}", &[&tr(noun), &entry.note])
    };
    format!("{what} · {}", if entry.source == "setup" { &entry.id } else { &entry.source })
}

/// Whether this is the last word on the app. `all` is newest first.
fn latest(entry: &Entry, all: &[Entry]) -> bool {
    all.iter().find(|e| e.source == entry.source && e.id == entry.id).is_some_and(|e| std::ptr::eq(e, entry))
}

/// Not a new GitHub app: its folder and names are asked for first.
pub fn may_retry(entry: &Entry, all: &[Entry], source_on: bool) -> bool {
    !entry.ok && source_on && latest(entry, all) && !(entry.source == "github" && entry.action == Action::Install)
}

/// What a removed app left can be searched for until it is installed again. Not developer
/// packages: their names match other things' folders.
pub fn may_scan(entry: &Entry, all: &[Entry]) -> bool {
    entry.ok && entry.action == Action::Uninstall && !developer(&entry.source) && latest(entry, all)
}

/// A date as (year, month, day).
pub type Date = (u16, u16, u16);

pub fn day(date: Date, today: Date, yesterday: Date) -> String {
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    if date == today {
        tr("Today")
    } else if date == yesterday {
        tr("Yesterday")
    } else {
        trf("{0} {1} {2}", &[&date.2, &tr(MONTHS[usize::from(date.1.clamp(1, 12) - 1)]), &date.0])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(action: Action, source: &str, ok: bool, note: &str) -> Entry {
        Entry { time: 0, action, id: "a".into(), name: "A".into(), source: source.into(), from: "1".into(), to: "2".into(), ok, note: note.into() }
    }

    #[test]
    fn an_entry_says_what_happened() {
        assert_eq!(said(&entry(Action::Upgrade, "winget", true, "")), "Updated 1 to 2 · winget");
        assert_eq!(said(&entry(Action::Uninstall, "winget", true, "outside PkgMngr")), "Removed outside PkgMngr · winget");
        assert_eq!(said(&entry(Action::Install, "pip", false, "No network.")), "Install failed: No network. · pip");
    }

    #[test]
    fn only_the_last_word_on_an_app_can_be_acted_on() {
        let all = [entry(Action::Uninstall, "winget", true, ""), entry(Action::Upgrade, "winget", false, "x")];
        assert!(may_scan(&all[0], &all));
        assert!(!may_retry(&all[1], &all, true), "it was removed since");
        assert!(may_retry(&all[1], &all[1..], true));
        assert!(!may_retry(&all[1], &all[1..], false));
        let pip = [entry(Action::Uninstall, "pip", true, "")];
        assert!(!may_scan(&pip[0], &pip));
        let new = [entry(Action::Install, "github", false, "x")];
        assert!(!may_retry(&new[0], &new, true));
    }

    #[test]
    fn filters_and_days() {
        let failed = entry(Action::Install, "winget", false, "x");
        assert!(matches(&failed, 0) && matches(&failed, 5) && !matches(&failed, 1));
        let today = (2026, 3, 2);
        assert_eq!(day(today, today, (2026, 3, 1)), "Today");
        assert_eq!(day((2026, 3, 1), today, (2026, 3, 1)), "Yesterday");
        assert_eq!(day((2025, 12, 5), today, (2026, 3, 1)), "5 December 2025");
    }
}
