//! What a right-click offers, the updates the user does not want, and the small words of a
//! GitHub row. No Slint here.

use pkgmngr_core::i18n::{tr, trf};
use std::collections::BTreeMap;

use pkgmngr_core::{selfupdate, Package};
use serde_json::{json, Value};

use crate::state::{self, tool_of, Page};

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// Empty for a dividing line.
    pub id: String,
    pub text: String,
    pub enabled: bool,
    pub note: String,
}

pub fn entry(id: impl Into<String>, text: impl Into<String>, enabled: bool) -> Entry {
    Entry { id: id.into(), text: text.into(), enabled, note: String::new() }
}

fn noted(id: &str, text: String, enabled: bool, note: &str) -> Entry {
    Entry { note: note.into(), ..entry(id, text, enabled) }
}

pub fn line() -> Entry {
    entry("", "", false)
}

/// What is known about the row beside itself.
#[derive(Default, Clone, Copy)]
pub struct About {
    pub running: bool,
    /// Ticked for what this tab does.
    pub ticked: bool,
    /// Ticked to be removed, on Updates.
    pub removing: bool,
    /// An app from GitHub the user does not have yet: asked about before it is ticked.
    pub fresh: bool,
    /// Pre-releases are wanted for it.
    pub pre: bool,
    /// Its folder is noted down.
    pub tracked: bool,
}

/// Sources a web page can be found for; Store apps and bare Windows entries have none.
const PAGED: [&str; 7] = ["winget", "github", "pip", "npm", "cargo", "choco", "scoop"];

pub fn package(tab: Page, p: &Package, about: About) -> Vec<Entry> {
    let cut = p.id.ends_with('…');
    let own = p.source == "github" && selfupdate::is_self(&p.id);
    let free = !about.running && !cut;
    let toggle = |id: &str, text: &str, undo: &str, ticked: bool, enabled: bool| entry(id, if ticked { undo } else { text }, enabled);
    let mut menu = Vec::new();
    // A driver is ticked like any update; its menu has no uninstall or app pages.
    if pkgmngr_core::drivers::from_windows(&p.source) {
        menu.push(entry("winupdate", tr("Open Windows Update"), true));
        if let Some(new) = &p.available {
            menu.push(line());
            menu.push(noted("skip", trf("Skip version {}", &[&new]), !about.running, &tr("The next release is offered again")));
            menu.push(noted("ignore", tr("Ignore all updates"), !about.running, &tr("Until you stop ignoring it")));
        }
        menu.push(line());
        menu.push(entry("name", tr("Copy name"), true));
        return menu;
    }
    menu.push(match tab {
        _ if about.fresh && !about.ticked => entry("get", tr("Get…"), !about.running),
        Page::Search => toggle("tick", &tr("Select to install"), &tr("Do not install"), about.ticked, free),
        Page::Updates => toggle("tick", &tr("Select to update"), &tr("Do not update"), about.ticked, free),
        _ => toggle("tick", &tr("Uninstall"), &tr("Cancel uninstall"), about.ticked, free && !own),
    });
    if tab == Page::Updates {
        menu.push(toggle("uninstall", &tr("Uninstall"), &tr("Cancel uninstall"), about.removing, free && !own));
        if let Some(new) = p.available.as_deref().filter(|_| !own) {
            menu.push(line());
            menu.push(noted("skip", trf("Skip version {}", &[&new]), !about.running, &tr("The next release is offered again")));
            menu.push(noted("ignore", tr("Ignore all updates"), !about.running, &tr("Until you stop ignoring it")));
        }
    }
    menu.push(line());
    let note = if p.source.is_empty() { tr("No package manager can install this app") } else { String::new() };
    menu.push(noted("collect", tr("Add to collection ›"), !cut && !p.source.is_empty(), &note));
    menu.push(line());
    if p.source == "github" && tab != Page::Search {
        menu.push(if about.pre { entry("stable", tr("Use stable releases only"), true) } else { entry("pre", tr("Include pre-releases"), true) });
        menu.push(entry("folder", tr("Open folder"), true));
        if about.tracked {
            menu.extend(folder(about.running));
        }
    }
    if PAGED.contains(&p.source.as_str()) && !cut {
        menu.push(entry("news", tr("What’s new"), true));
        menu.push(entry("website", tr("Open website"), true));
    }
    if p.source == "github" {
        menu.push(entry("badge", tr("Copy \"Add to PkgMngr\" badge"), true));
    }
    menu.push(entry("name", tr("Copy name"), true));
    menu.push(entry("id", tr("Copy ID"), !cut));
    menu
}

/// What can be done about the folder of a tracked app.
pub fn folder(running: bool) -> [Entry; 2] {
    [entry("change", tr("Change folder…"), !running), noted("forget", tr("Stop tracking"), !running, &tr("The files stay where they are"))]
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ignored {
    pub id: String,
    pub source: String,
    pub name: String,
    /// The one version hidden; empty for all of them.
    pub skip: String,
}

fn read(saved: &str) -> BTreeMap<String, Value> {
    serde_json::from_str(saved).unwrap_or_default()
}

/// The saved list with this app's updates hidden: one version, or all for an empty `skip`.
pub fn ignore(saved: &str, p: &Package, skip: &str) -> String {
    let mut all = read(saved);
    all.insert(state::key(p), json!({ "id": p.id, "source": p.source, "name": p.name, "skip": skip }));
    serde_json::to_string(&all).unwrap_or_else(|_| "{}".into())
}

pub fn stop_ignoring(saved: &str, key: &str) -> String {
    let mut all = read(saved);
    all.remove(key);
    serde_json::to_string(&all).unwrap_or_else(|_| "{}".into())
}

/// The entries still hiding something: a skipped version that has been replaced no longer does.
pub fn ignored(saved: &str, updates: &[Package], off: &[String]) -> Vec<Ignored> {
    read(saved)
        .into_values()
        .map(|v| {
            let text = |key: &str| v.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
            Ignored { id: text("id"), source: text("source"), name: text("name"), skip: text("skip") }
        })
        .filter(|e| !e.id.is_empty() && !off.iter().any(|o| o == tool_of(&e.source)))
        .filter(|e| e.skip.is_empty() || updates.iter().any(|p| p.source == e.source && p.id == e.id && p.available.as_deref() == Some(e.skip.as_str())))
        .collect()
}

/// The small word before a version: the channel it names, or for a GitHub app the one it follows.
pub fn channel(source: &str, version: &str, pre: bool) -> Option<(String, String)> {
    const NAMES: [&str; 8] = ["nightly", "canary", "dev", "alpha", "beta", "preview", "rc", "pre"];
    let lower = version.to_ascii_lowercase();
    if let Some(named) = lower.split(|c: char| !c.is_ascii_alphabetic()).find(|word| NAMES.contains(word)) {
        return Some((named.into(), trf("The version is marked \"{}\"", &[&named])));
    }
    (source == "github").then(|| {
        let (word, title) = if pre { ("pre", tr("Takes pre-releases too")) } else { ("stable", tr("Takes stable releases only")) };
        (word.into(), title)
    })
}

/// `owner/repo`, when that is what was typed, with or without the address around it.
pub fn typed_repo(typed: &str) -> Option<String> {
    let mut text = typed.trim();
    for start in ["https://", "http://"] {
        text = text.strip_prefix(start).unwrap_or(text);
    }
    text = text.strip_prefix("github.com/").unwrap_or(text);
    text = text.strip_suffix('/').unwrap_or(text);
    text = text.strip_suffix(".git").unwrap_or(text);
    let (owner, repo) = text.split_once('/')?;
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let ok = !owner.is_empty() && !repo.is_empty() && owner.chars().all(word) && repo.chars().all(|c| word(c) || c == '.');
    ok.then(|| text.to_string())
}

pub fn badge(id: &str) -> String {
    format!("[![Add to PkgMngr](https://img.shields.io/badge/Add%20to-PkgMngr-blue)](https://sailhighsea.github.io/PkgMngr/add/?repo={id})")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(source: &str, id: &str, available: Option<&str>) -> Package {
        Package { name: id.into(), id: id.into(), version: "1.0".into(), available: available.map(String::from), source: source.into(), about: String::new() }
    }

    fn ids(menu: &[Entry]) -> Vec<&str> {
        menu.iter().map(|e| e.id.as_str()).filter(|i| !i.is_empty()).collect()
    }

    #[test]
    fn an_update_can_be_skipped_and_a_search_result_cannot() {
        let p = app("winget", "A.B", Some("2.0"));
        let updates = package(Page::Updates, &p, About::default());
        assert_eq!(ids(&updates), ["tick", "uninstall", "skip", "ignore", "collect", "news", "website", "name", "id"]);
        assert_eq!(ids(&package(Page::Search, &p, About::default())), ["tick", "collect", "news", "website", "name", "id"]);
    }

    #[test]
    fn a_new_github_app_is_asked_about_first() {
        let p = app("github", "a/b", None);
        let menu = package(Page::Search, &p, About { fresh: true, ..About::default() });
        assert_eq!(menu[0].id, "get");
        let installed = package(Page::Installed, &p, About { tracked: true, ..About::default() });
        assert!(ids(&installed).contains(&"forget"));
    }

    #[test]
    fn a_shortened_id_is_neither_ticked_nor_copied() {
        let menu = package(Page::Installed, &app("winget", "Long…", None), About::default());
        assert!(menu.iter().filter(|e| matches!(e.id.as_str(), "tick" | "id" | "collect")).all(|e| !e.enabled));
    }

    #[test]
    fn a_skipped_version_stops_counting_once_replaced() {
        let old = app("winget", "A.B", Some("2.0"));
        let saved = ignore("{}", &old, "2.0");
        assert_eq!(ignored(&saved, std::slice::from_ref(&old), &[]).len(), 1);
        assert!(ignored(&saved, &[app("winget", "A.B", Some("3.0"))], &[]).is_empty());
        assert!(ignored(&saved, std::slice::from_ref(&old), &["winget".into()]).is_empty());
        assert_eq!(stop_ignoring(&saved, &state::key(&old)), "{}");
        // All updates: still listed with nothing on offer.
        assert_eq!(ignored(&ignore("{}", &old, ""), &[], &[]).len(), 1);
        assert!(ignored("rubbish", &[], &[]).is_empty());
    }

    #[test]
    fn the_channel_is_read_from_the_version() {
        assert_eq!(channel("winget", "1.0-rc1", false).map(|c| c.0), Some("rc".into()));
        assert_eq!(channel("winget", "1.0 (developer)", false), None);
        assert_eq!(channel("github", "v1.0", true).map(|c| c.0), Some("pre".into()));
        assert_eq!(channel("github", "v1.0", false).map(|c| c.0), Some("stable".into()));
    }

    #[test]
    fn a_repository_is_seen_in_what_was_typed() {
        assert_eq!(typed_repo(" https://github.com/sharkdp/bat.git "), Some("sharkdp/bat".into()));
        assert_eq!(typed_repo("sharkdp/bat/"), Some("sharkdp/bat".into()));
        assert_eq!(typed_repo("bat"), None);
        assert_eq!(typed_repo("a/b/c"), None);
    }
}
