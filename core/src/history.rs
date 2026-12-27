//! What PkgMngr has run, for the History page.

use serde::{Deserialize, Serialize};

use crate::Action;

/// The oldest entries go once there are this many.
pub const KEPT: usize = 500;
/// A failure message is only a line on the page.
const NOTE: usize = 300;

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
