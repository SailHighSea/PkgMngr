//! What PkgMngr has run, for the History page.

use serde::{Deserialize, Serialize};

use crate::{developer, leftovers::key, Action, Package};

/// The oldest entries go once there are this many.
pub const KEPT: usize = 500;
/// A failure message is only a line on the page.
const NOTE: usize = 300;
/// The note of a removal PkgMngr only noticed.
pub const OUTSIDE: &str = "outside PkgMngr";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Seconds since 1970, when the command finished.
    pub time: u64,
    pub action: Action,
    pub id: String,
    pub name: String,
    pub source: String,
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub to: String,
    pub ok: bool,
    /// Why it failed.
    #[serde(default)]
    pub note: String,
}

/// `None` when this is not a history at all. An entry that cannot be read is left out.
pub fn parse(bytes: &[u8]) -> Option<Vec<Entry>> {
    let entries: Vec<serde_json::Value> = serde_json::from_slice(bytes).ok()?;
    Some(entries.into_iter().filter_map(|e| serde_json::from_value(e).ok()).collect())
}

/// Entries are kept oldest first.
pub fn add(list: &mut Vec<Entry>, mut entry: Entry) {
    if let Some((end, _)) = entry.note.char_indices().nth(NOTE) {
        entry.note.truncate(end);
    }
    list.push(entry);
    list.drain(..list.len().saturating_sub(KEPT));
}

/// Apps in the last list that the new one no longer has, as entries for the History page.
///
/// `answered` names the package managers that replied: one that has gone says nothing about
/// its apps. `since` is when the last list was saved, so that what PkgMngr removed after
/// that is not recorded twice. Developer packages are left out, as in Cleanup.
pub fn removed_outside(before: &[Package], now: &[Package], answered: &[&str], done: &[Entry], since: u64, time: u64) -> Vec<Entry> {
    if now.is_empty() {
        return Vec::new();
    }
    // By name too: an update can change the id Windows gives an app.
    let same = |id: &str, name: &str, app: &Package| id.eq_ignore_ascii_case(&app.id) || key(name) == key(&app.name);
    let mut found: Vec<Entry> = Vec::new();
    for app in before {
        let manager = match app.source.as_str() {
            "scoop" => "scoop",
            "choco" => "choco",
            _ => "winget",
        };
        if developer(&app.source) || app.id.ends_with('…') || !answered.contains(&manager) {
            continue;
        }
        let ours = done.iter().any(|e| e.ok && e.action == Action::Uninstall && e.time >= since && same(&e.id, &e.name, app));
        if ours || now.iter().any(|p| same(&p.id, &p.name, app)) || found.iter().any(|e| same(&e.id, &e.name, app)) {
            continue;
        }
        found.push(Entry {
            time,
            action: Action::Uninstall,
            id: app.id.clone(),
            name: app.name.clone(),
            // An app Windows lists without a source is winget's to remove.
            source: if app.source.is_empty() { manager.into() } else { app.source.clone() },
            from: app.version.clone(),
            to: String::new(),
            ok: true,
            note: OUTSIDE.into(),
        });
    }
    found
}
