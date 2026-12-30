//! What the screen holds and what follows from it: lists, ticks, filters and the commands
//! they mean. No Slint here, so it is tested headless.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use pkgmngr_backend::{api::Item, settings::Settings};
use pkgmngr_core::{selfupdate, Action, Package};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    Search,
    Installed,
    #[default]
    Updates,
    Collections,
    Cleanup,
    History,
    Settings,
    About,
}

impl Page {
    pub const ALL: [Page; 8] = [Page::Search, Page::Installed, Page::Updates, Page::Collections, Page::Cleanup, Page::History, Page::Settings, Page::About];

    pub fn title(self) -> &'static str {
        match self {
            Page::Search => "Search",
            Page::Installed => "Installed",
            Page::Updates => "Updates",
            Page::Collections => "Collections",
            Page::Cleanup => "Cleanup",
            Page::History => "History",
            Page::Settings => "Settings",
            Page::About => "About",
        }
    }

    /// The name the backend knows its list by, and what ticking a row there does.
    pub fn list(self) -> Option<(&'static str, Action)> {
        match self {
            Page::Search => Some(("search", Action::Install)),
            Page::Installed => Some(("installed", Action::Uninstall)),
            Page::Updates => Some(("updates", Action::Upgrade)),
            _ => None,
        }
    }
}

#[derive(Default)]
pub struct List {
    /// `None` until anything is known.
    pub rows: Option<Vec<Package>>,
    pub error: String,
    pub busy: bool,
    /// Asked again while busy.
    pub again: bool,
}

#[derive(Default)]
pub struct State {
    pub tab: Page,
    lists: [List; 3],
    /// Ticked, in the order ticked: it is the order they run in.
    pub picked: Vec<(String, Item)>,
    /// What is typed in the box, for the tab shown.
    pub filter: String,
    pub settings: Settings,
    /// The source chip pressed; empty for all of them.
    pub source: String,
    /// Keys of the apps installed for everyone.
    pub machine: HashSet<String>,
}

use pkgmngr_core::drivers::{from_windows, SECURITY, SOURCE as DRIVERS};

pub fn key(p: &Package) -> String {
    format!("{}\n{}", p.source, p.id)
}

/// winget also reports "msstore" and nothing at all.
pub fn tool_of(source: &str) -> &str {
    if matches!(source, "scoop" | "choco" | "pip" | "npm" | "cargo" | "github" | "drivers" | "security") {
        source
    } else {
        "winget"
    }
}

fn is_this_app(p: &Package) -> bool {
    p.source == "github" && selfupdate::is_self(&p.id)
}

/// Short commands leave the unattended options out of sight; they still run.
pub fn shortened(line: &str) -> String {
    if !["winget ", "scoop ", "choco "].iter().any(|p| line.starts_with(p)) {
        return line.into();
    }
    let words: Vec<&str> = line.split(' ').collect();
    match words.iter().position(|w| *w == "--id") {
        Some(at) if at + 1 < words.len() => [words[0], words[1], "--id", words[at + 1]].join(" "),
        _ => words.iter().take(3).copied().collect::<Vec<_>>().join(" "),
    }
}

/// The ticks and the tab, kept in the settings while PkgMngr restarts as administrator. The
/// same shape earlier versions wrote.
pub fn restart_note(items: &[Item], tab: Page) -> String {
    let picked: Vec<(String, &Item)> = items.iter().map(|i| (format!("{}\n{}", i.source, i.id), i)).collect();
    serde_json::json!({ "picked": picked, "tab": tab.title().to_lowercase() }).to_string()
}

/// A damaged note only loses the ticks and the tab.
pub fn read_restart_note(text: &str) -> (Vec<Item>, Option<Page>) {
    let note: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
    let picked = note["picked"].as_array().into_iter().flatten();
    let items = picked.filter_map(|entry| serde_json::from_value(entry.get(1)?.clone()).ok()).collect();
    let tab = Page::ALL.into_iter().find(|t| note["tab"].as_str() == Some(&t.title().to_lowercase()));
    (items, tab)
}

impl State {
    pub fn setting<'a>(&'a self, name: &str, otherwise: &'a str) -> &'a str {
        self.settings.get(name).map_or(otherwise, String::as_str)
    }

    pub fn list(&self, tab: Page) -> Option<&List> {
        self.lists.get(index(tab)?)
    }

    pub fn list_mut(&mut self, tab: Page) -> Option<&mut List> {
        self.lists.get_mut(index(tab)?)
    }

    pub fn off_sources(&self) -> Vec<String> {
        let mut off: Vec<String> = serde_json::from_str(self.setting("off", "[]")).unwrap_or_default();
        // Windows' own updates are off until turned on, unlike the package managers.
        off.retain(|o| !from_windows(o));
        for name in [DRIVERS, SECURITY] {
            if self.setting(name, "off") != "on" {
                off.push(name.into());
            }
        }
        off
    }

    /// Whether an update is hidden: all of an app's, or this one version.
    fn ignored(&self, p: &Package) -> bool {
        // PkgMngr's own update cannot be ignored.
        if is_this_app(p) {
            return false;
        }
        let all: BTreeMap<String, serde_json::Value> = serde_json::from_str(self.setting("ignored", "{}")).unwrap_or_default();
        all.get(&key(p)).is_some_and(|entry| {
            let skip = entry.get("skip").and_then(|v| v.as_str()).unwrap_or("");
            skip.is_empty() || p.available.as_deref() == Some(skip)
        })
    }

    /// The rows a tab offers, before the box's filter.
    pub fn offered(&self, tab: Page) -> Vec<&Package> {
        let off = self.off_sources();
        let rows = self.list(tab).and_then(|l| l.rows.as_deref()).unwrap_or_default();
        rows.iter().filter(|p| !off.iter().any(|o| o == tool_of(&p.source))).filter(|p| tab != Page::Updates || !self.ignored(p)).collect()
    }

    /// Windows Update was asked for drivers, with success, and offered none. An empty list
    /// would otherwise look as if nothing had happened.
    pub fn no_driver_offers(&self) -> bool {
        let asked = self.list(Page::Updates).filter(|l| !l.busy && l.error.is_empty()).and_then(|l| l.rows.as_deref());
        let off = self.off_sources();
        let wanted = [DRIVERS, SECURITY].iter().any(|name| !off.iter().any(|o| o == name));
        wanted && asked.is_some_and(|rows| !rows.iter().any(|p| from_windows(&p.source)))
    }

    /// The sources among a tab's rows, for its chips, in the order they first appear.
    pub fn sources_of(&self, tab: Page) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for p in self.offered(tab) {
            if !p.source.is_empty() && !found.contains(&p.source) {
                found.push(p.source.clone());
            }
        }
        found
    }

    /// What is on screen. On Search the box is the query itself, so it filters nothing.
    pub fn shown(&self) -> Vec<&Package> {
        let wanted = self.filter.trim().to_lowercase();
        let mut rows = self.offered(self.tab);
        // A source which has left the list filters nothing.
        if !self.source.is_empty() && rows.iter().any(|p| p.source == self.source) {
            rows.retain(|p| p.source == self.source);
        }
        if self.tab != Page::Search && !wanted.is_empty() {
            rows.retain(|p| p.name.to_lowercase().contains(&wanted) || p.id.to_lowercase().contains(&wanted));
        }
        rows
    }

    pub fn is_picked(&self, p: &Package) -> bool {
        let Some((_, action)) = self.tab.list() else { return false };
        let key = key(p);
        self.picked.iter().any(|(k, i)| *k == key && i.action == action)
    }

    /// Ticks everything shown, or unticks it. Only for Updates and Search: on Installed it
    /// would mean uninstalling it all.
    pub fn select_all(&mut self, on: bool) {
        if self.tab == Page::Installed {
            return;
        }
        let keys: Vec<String> = self.shown().into_iter().filter(|p| !p.id.ends_with('…') && self.is_picked(p) != on).map(key).collect();
        for key in keys {
            self.toggle(&key);
        }
    }

    /// The download button: fetches the installer without running it.
    pub fn toggle_download(&mut self, key_wanted: &str) {
        let Some(p) = self.shown().into_iter().find(|p| key(p) == key_wanted).cloned() else { return };
        let had = self.picked.iter().position(|(k, i)| k == key_wanted && i.action == Action::Download);
        if let Some(at) = had {
            self.picked.remove(at);
            return;
        }
        let name = Some(p.name.clone());
        // The version being fetched, so that it can be told apart from a later one.
        let (from, to) = (String::new(), p.available.clone().unwrap_or_else(|| p.version.clone()));
        self.pick(Item { action: Action::Download, id: p.id, source: p.source, everyone: false, name, from, to, reopen: false, options: None });
    }

    /// Ticks a row for something other than what its tab does, or unticks it.
    pub fn toggle_as(&mut self, key_wanted: &str, action: Action) {
        let Some(p) = self.shown().into_iter().find(|p| key(p) == key_wanted).cloned() else { return };
        if action == Action::Uninstall && is_this_app(&p) {
            return;
        }
        if let Some(at) = self.picked.iter().position(|(k, i)| k == key_wanted && i.action == action) {
            self.picked.remove(at);
            return;
        }
        let (name, from, to) = (Some(p.name), p.version, String::new());
        self.pick(Item { action, id: p.id, source: p.source, everyone: false, name, from, to, reopen: false, options: None });
    }

    pub fn downloading(&self, p: &Package) -> bool {
        let key = key(p);
        self.picked.iter().any(|(k, i)| *k == key && i.action == Action::Download)
    }

    /// Ticks or unticks a row. A row ticked for something else changes to this tab's action.
    pub fn toggle(&mut self, key_wanted: &str) {
        let Some((_, action)) = self.tab.list() else { return };
        let Some(p) = self.shown().into_iter().find(|p| key(p) == key_wanted).cloned() else { return };
        // It cannot remove itself.
        if action == Action::Uninstall && is_this_app(&p) {
            return;
        }
        let was = self.picked.iter().position(|(k, _)| k == key_wanted);
        if let Some(at) = was {
            let (_, item) = self.picked.remove(at);
            if item.action == action {
                return;
            }
        }
        let from = if action == Action::Install { String::new() } else { p.version.clone() };
        let to = match action {
            Action::Uninstall => String::new(),
            Action::Upgrade => p.available.clone().unwrap_or_default(),
            _ => p.version.clone(),
        };
        let item =
            Item { action, id: p.id.clone(), source: p.source.clone(), everyone: false, name: Some(p.name.clone()), from, to, reopen: false, options: None };
        self.picked.push((key_wanted.into(), item));
    }

    /// Ticks something from outside the lists, in place of any tick the package had.
    pub fn pick(&mut self, item: Item) {
        let key = format!("{}\n{}", item.source, item.id);
        self.picked.retain(|(k, _)| *k != key);
        self.picked.push((key, item));
    }

    pub fn items(&self) -> Vec<Item> {
        self.picked.iter().map(|(_, i)| i.clone()).collect()
    }

    pub fn removing(&self) -> bool {
        self.picked.iter().any(|(_, i)| i.action == Action::Uninstall)
    }

    /// A tick must not outlive its row, or it would stay in the command with no way to see it.
    pub fn prune(&mut self, tab: Page) {
        let Some((_, action)) = tab.list() else { return };
        if tab == Page::Search {
            return;
        }
        let here: BTreeSet<String> = self.offered(tab).into_iter().map(key).collect();
        self.picked.retain(|(k, i)| i.action != action || here.contains(k));
    }
}

fn index(tab: Page) -> Option<usize> {
    match tab {
        Page::Search => Some(0),
        Page::Installed => Some(1),
        Page::Updates => Some(2),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(id: &str, source: &str, available: Option<&str>) -> Package {
        Package {
            name: id.to_uppercase(),
            id: id.into(),
            version: "1".into(),
            available: available.map(Into::into),
            source: source.into(),
            about: String::new(),
        }
    }

    fn with(tab: Page, rows: Vec<Package>) -> State {
        let mut state = State { tab, ..State::default() };
        state.list_mut(tab).unwrap().rows = Some(rows);
        state
    }

    #[test]
    fn ignored_and_off_updates_are_not_offered_but_its_own_is() {
        let mut state = with(Page::Updates, vec![package("a", "winget", Some("2")), package("b", "pip", Some("2")), package("c", "msstore", Some("3"))]);
        state.list_mut(Page::Updates).unwrap().rows.as_mut().unwrap().push(package("SailHighSea/PkgMngr", "github", Some("9")));
        assert_eq!(state.offered(Page::Updates).len(), 4, "its own release is offered too");
        state.settings.insert("off".into(), r#"["pip"]"#.into());
        state.settings.insert("ignored".into(), "{\"winget\\na\":{\"skip\":\"2\"},\"msstore\\nc\":{\"skip\":\"2\"}}".into());
        let left: Vec<_> = state.offered(Page::Updates).iter().map(|p| p.id.clone()).collect();
        assert_eq!(left, ["c", "SailHighSea/PkgMngr"], "a skipped version that was replaced is offered again");
        state.settings.insert("ignored".into(), "not json".into());
        assert_eq!(state.offered(Page::Updates).len(), 3);
        state.settings.insert("ignored".into(), "{\"github\\nSailHighSea/PkgMngr\":{}}".into());
        assert!(state.offered(Page::Updates).iter().any(|p| p.source == "github"), "its own update cannot be ignored");
        state.tab = Page::Installed;
        state.list_mut(Page::Installed).unwrap().rows = Some(vec![package("SailHighSea/PkgMngr", "github", None)]);
        state.toggle("github\nSailHighSea/PkgMngr");
        assert!(state.items().is_empty(), "it cannot remove itself");
    }

    #[test]
    fn an_empty_answer_about_drivers_is_said() {
        let mut state = State::default();
        state.list_mut(Page::Updates).unwrap().rows = Some(Vec::new());
        assert!(!state.no_driver_offers(), "the source is off");
        state.settings.insert("drivers".into(), "on".into());
        assert!(state.no_driver_offers());
        state.list_mut(Page::Updates).unwrap().busy = true;
        assert!(!state.no_driver_offers(), "not answered yet");
        state.list_mut(Page::Updates).unwrap().busy = false;
        state.list_mut(Page::Updates).unwrap().rows = Some(vec![package("abc", "drivers", Some("2"))]);
        assert!(!state.no_driver_offers());
    }

    #[test]
    fn windows_updates_are_off_until_turned_on_and_then_tick_like_any_update() {
        let mut state = State { tab: Page::Updates, ..State::default() };
        state.list_mut(Page::Updates).unwrap().rows = Some(vec![package("abc", "drivers", Some("2"))]);
        assert!(state.off_sources().contains(&"drivers".to_string()) && state.offered(Page::Updates).is_empty());
        state.settings.insert("drivers".into(), "on".into());
        assert_eq!(state.offered(Page::Updates).len(), 1);
        state.toggle("drivers\nabc");
        assert_eq!((state.items().len(), state.items()[0].action), (1, Action::Upgrade));
        // Each of the two has its own switch.
        state.list_mut(Page::Updates).unwrap().rows = Some(vec![package("def", "security", Some("KB1"))]);
        assert!(state.offered(Page::Updates).is_empty());
        state.settings.insert("security".into(), "on".into());
        assert_eq!(state.offered(Page::Updates).len(), 1);
    }

    #[test]
    fn ticks_keep_their_order_and_change_with_the_tab() {
        let mut state = with(Page::Updates, vec![package("a", "winget", Some("2")), package("b", "winget", Some("2"))]);
        state.toggle("winget\nb");
        state.toggle("winget\na");
        assert_eq!(state.items().iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["b", "a"]);
        assert_eq!((state.items()[0].from.as_str(), state.items()[0].to.as_str()), ("1", "2"));
        assert!(!state.removing());
        state.tab = Page::Installed;
        state.list_mut(Page::Installed).unwrap().rows = Some(vec![package("a", "winget", None)]);
        state.toggle("winget\na");
        assert!(state.removing());
        assert_eq!(state.items().len(), 2);
        state.toggle("winget\na");
        assert_eq!(state.items().len(), 1);
    }

    #[test]
    fn a_tick_goes_with_its_row() {
        let mut state = with(Page::Updates, vec![package("a", "winget", Some("2"))]);
        state.toggle("winget\na");
        state.list_mut(Page::Updates).unwrap().rows = Some(Vec::new());
        state.prune(Page::Updates);
        assert!(state.picked.is_empty());
    }

    #[test]
    fn the_box_filters_lists_but_not_search_results() {
        let mut state = with(Page::Installed, vec![package("git", "winget", None), package("vlc", "winget", None)]);
        state.filter = " GI ".into();
        assert_eq!(state.shown().len(), 1);
        state.tab = Page::Search;
        state.list_mut(Page::Search).unwrap().rows = Some(vec![package("vlc", "winget", None)]);
        assert_eq!(state.shown().len(), 1);
    }

    #[test]
    fn a_source_chip_filters_and_select_all_follows_it() {
        let mut state = with(Page::Updates, vec![package("a", "winget", Some("2")), package("b", "pip", Some("2"))]);
        assert_eq!(state.sources_of(Page::Updates), ["winget", "pip"]);
        state.source = "pip".into();
        state.select_all(true);
        assert_eq!(state.items().iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["b"]);
        state.select_all(true);
        assert_eq!(state.items().len(), 1, "what is ticked stays ticked");
        state.source = "gone".into();
        assert_eq!(state.shown().len(), 2);
        state.select_all(false);
        assert!(state.items().is_empty());
        state.tab = Page::Installed;
        state.list_mut(Page::Installed).unwrap().rows = Some(vec![package("a", "winget", None)]);
        state.select_all(true);
        assert!(state.items().is_empty(), "never everything to uninstall");
    }

    #[test]
    fn the_download_button_ticks_and_unticks() {
        let mut state = with(Page::Updates, vec![package("a", "winget", Some("2"))]);
        state.toggle_download("winget\na");
        assert!(state.items()[0].action == Action::Download);
        state.toggle_download("winget\na");
        assert!(state.items().is_empty());
    }

    #[test]
    fn short_commands_keep_what_names_the_package() {
        assert_eq!(shortened("winget upgrade --exact --id Git.Git --disable-interactivity"), "winget upgrade --id Git.Git");
        assert_eq!(shortened("scoop update ripgrep --quiet"), "scoop update ripgrep");
        assert_eq!(shortened("pip install --upgrade requests"), "pip install --upgrade requests");
    }

    #[test]
    fn ticks_come_back_after_a_restart() {
        let mut state = with(Page::Updates, vec![package("a", "winget", Some("2"))]);
        state.toggle("winget\na");
        let (items, tab) = read_restart_note(&restart_note(&state.items(), Page::Updates));
        assert_eq!((items.len(), items[0].id.as_str(), tab == Some(Page::Updates)), (1, "a", true));
        assert_eq!(items[0].action, Action::Upgrade);
        assert!(read_restart_note("{broken").0.is_empty());
    }
}
