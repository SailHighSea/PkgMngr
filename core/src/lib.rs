//! Package source adapters: build the command line and parse its output.
//! No UI, Tauri or process code here.

use serde::{Deserialize, Serialize};

pub mod backup;
pub mod cargo;
pub mod choco;
pub mod drivers;
pub mod failure;
pub mod genres;
pub mod github;
pub mod history;
pub mod i18n;
pub mod later;
pub mod leftovers;
pub mod link;
pub mod logo;
pub mod names;
pub mod npm;
pub mod pages;
pub mod pause;
pub mod pip;
pub mod restart;
pub mod scoop;
pub mod screen;
pub mod selfupdate;
pub mod sizes;
pub mod summary;
pub mod tools;
pub mod winget;

/// A package name that is safe to hand to a command: no spaces, quotes or leading dash.
pub(crate) fn plain_name(name: &str) -> Option<&str> {
    let ok = !name.is_empty() && !name.starts_with(['-', '.']) && name.chars().all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c));
    ok.then_some(name)
}

/// Packages of a programming language, and apps unpacked from GitHub. Windows does not
/// know them, so their names must not be matched against folders, registry keys or other apps.
pub fn developer(source: &str) -> bool {
    matches!(source, "pip" | "npm" | "cargo" | "github")
}

/// A description from a source, made safe to show on one row: no control characters,
/// single spaces, and at most 160 characters.
pub fn one_line(text: &str) -> String {
    let words: Vec<&str> = text.split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty()).collect();
    let joined = words.join(" ");
    match joined.char_indices().nth(160) {
        Some((cut, _)) => format!("{}…", joined[..cut].trim_end()),
        None => joined,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Package {
    pub name: String,
    pub id: String,
    pub version: String,
    /// Newer version, when the source reports one.
    pub available: Option<String>,
    pub source: String,
    /// What the app is for, in one line, when the source says; empty otherwise.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub about: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Query {
    Search(String),
    Installed,
    Updates,
    /// Installed for all users.
    Machine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Install,
    Upgrade,
    Uninstall,
    /// Fetch the installer and leave it; nothing is installed.
    Download,
}

/// What the other package managers say when asked for one.
pub(crate) const NO_DOWNLOAD: &str = "Only winget and GitHub apps can download an installer.";
