//! The frame around the pages: the rail, the chips, the status bar and the idle terminal.

use pkgmngr_core::i18n::{tr, trf};
use std::{rc::Rc, time::Instant};

use pkgmngr_backend::api;
use pkgmngr_core::Package;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::{
    apps, idle, menu,
    models::show,
    on_ui, pages,
    state::{self, Page, State},
    App, Category, Chip, Fact, Gauge, Icons, Tab, Ui,
};

#[derive(Default)]
pub struct Screen {
    /// The category whose apps Search shows.
    pub genre: Option<(&'static str, &'static str)>,
    /// Download sizes, by package and the version offered.
    sizes: std::collections::HashMap<String, u64>,
    system: Option<serde_json::Value>,
    cpu: idle::Trace,
    down: idle::Trace,
    up: idle::Trace,
    read: Option<Instant>,
    /// A reading is on its way.
    metering: bool,
}

fn size_key(p: &Package) -> String {
    format!("{}\n{}", state::key(p), p.available.as_deref().unwrap_or_default())
}

impl Screen {
    pub fn size(&self, tab: Page, p: &Package) -> Option<u64> {
        self.sizes.get(&size_key(p)).copied().filter(|_| tab == Page::Updates)
    }

    /// What the ticked updates come to, as far as their sources say.
    pub fn picked_size(&self, state: &State) -> String {
        let (mut total, mut unknown) = (0, false);
        // What is already downloaded costs nothing more.
        let saved = api::saved_downloads();
        let ticked = |p: &&Package| state.picked.iter().any(|(k, _)| *k == state::key(p));
        let wanted = |p: &&Package| !crate::run::is_saved(&saved, &p.source, &p.id, p.available.as_deref().unwrap_or_default());
        for p in state.offered(Page::Updates).into_iter().filter(ticked).filter(wanted) {
            match self.sizes.get(&size_key(p)) {
                Some(size) => total += size,
                None => unknown = true,
            }
        }
        match total {
            0 => String::new(),
            total => format!(" · {} {}", if unknown { tr("at least") } else { tr("about") }, idle::bytes(total)),
        }
    }

    pub fn read_now(&mut self) {
        self.read = Some(Instant::now());
    }
}

const GLYPHS: [&str; 8] = ["/", "[x]", "↑", "{}", "rm", "~", ":", "?"];
const TAB_ICONS: [&str; 8] = ["search", "installed", "updates", "collections", "cleanup", "history", "settings", "about"];

/// What never changes, set once.
pub fn begin(app: &App) {
    let words = |lines: &[&str]| ModelRc::new(VecModel::from(lines.iter().map(|l| SharedString::from(*l)).collect::<Vec<_>>()));
    app.set_logo(words(&idle::LOGO));
    app.set_parcel(words(&idle::PARCEL));
}

impl Ui {
    /// Draws the rail, the chips, the status bar and the facts.
    pub fn chrome(&self, app: &App) {
        let state = self.state.borrow();
        let screen = self.screen.borrow();
        let tab = state.tab;
        let icons = app.global::<Icons>();
        let list = |t: Page| state.list(t).and_then(|l| l.rows.as_ref()).map(|_| state.offered(t).len());
        let (installed, updates) = (list(Page::Installed), list(Page::Updates));

        show!(
            app,
            get_tabs,
            set_tabs,
            Page::ALL
                .iter()
                .zip(TAB_ICONS.iter().zip(GLYPHS))
                .map(|(t, (icon, glyph))| {
                    let badge = updates.filter(|n| *t == Page::Updates && *n > 0).map_or_else(SharedString::new, |n| n.to_string().into());
                    Tab { title: tr(t.title()).into(), icon: icons.invoke_named((*icon).into()), glyph: glyph.into(), badge }
                })
                .collect()
        );

        let terminal = crate::prefs::get(&state.settings, "look") == "terminal";
        let chip = |text: String, on: bool| Chip { text: if terminal { text.to_lowercase() } else { text }.into(), on, dashed: false, id: SharedString::new() };
        let searched = state.list(Page::Search).is_some_and(|l| l.rows.is_some() || l.busy);
        let mut chips = Vec::new();
        if let (Page::Search, Some((_, title))) = (tab, screen.genre) {
            chips = vec![chip(tr("‹ Categories"), false), chip(tr(title), true)];
        } else if tab.list().is_some() && (tab != Page::Search || searched) {
            if tab == Page::Search {
                chips.push(chip(tr("‹ Categories"), false));
            }
            let sources = state.sources_of(tab);
            let chosen = if sources.contains(&state.source) { state.source.as_str() } else { "" };
            if !sources.is_empty() {
                chips.push(chip(tr("All sources"), chosen.is_empty()));
                chips.extend(sources.iter().map(|s| chip(s.clone(), s == chosen)));
            }
        }
        let special = |id: &str, text: String, on: bool| Chip { id: id.into(), ..chip(text, on) };
        let apps = self.apps.borrow();
        let mut channel = -1;
        let hidden = if tab == Page::Updates { self.ignored_now(&state).len() } else { 0 };
        let showing = apps.show_ignored && hidden > 0;
        if showing {
            chips.iter_mut().for_each(|c| c.on = false);
        }
        if hidden > 0 {
            chips.push(special("ignored", trf("Ignored {}", &[&hidden]), showing));
        }
        if tab == Page::Updates && !showing {
            let saved = api::saved_downloads();
            if !saved.is_empty() {
                chips.push(special("downloaded", trf("Downloaded {}", &[&saved.len()]), apps.show_downloaded));
                let size = idle::bytes(saved.iter().map(|s| s.size).sum());
                chips.push(special("clear-downloads", trf("Clear downloads ({})", &[&size]), false));
            }
        }
        // Nothing installed matches what was typed: offer to look for what it left behind.
        let typed = state.filter.trim();
        if tab == Page::Installed && typed.chars().count() >= 3 && state.list(tab).is_some_and(|l| l.rows.is_some()) && state.shown().is_empty() {
            chips.push(special("leftovers", trf("Find leftovers of “{}”", &[&typed]), false));
        }
        if tab == Page::Search {
            let typed = menu::typed_repo(typed);
            let found = if searched { state.shown().into_iter().find(|p| p.source == "github").map(|p| p.id.clone()) } else { None };
            if let Some(repo) = found.as_ref().or(typed.as_ref()) {
                channel = i32::from(apps.pre.contains(&repo.to_lowercase()));
            }
            // A repository with no release to list still has a way in, for a folder already here.
            let busy = state.list(tab).is_some_and(|l| l.busy);
            if let (Some(typed), None, false) = (&typed, &found, busy) {
                chips.push(special("get", trf("Get {}…", &[&typed]), false));
            }
            chips.push(special("find", if apps.finding { tr("Searching GitHub…") } else { tr("Find the repo for a folder…") }, false));
        }
        drop(apps);
        show!(app, get_chips, set_chips, chips);
        app.set_channel(channel);
        app.set_can_select(tab == Page::Updates && !showing && !state.shown().is_empty());

        let browsing = tab == Page::Search && !searched && state.list(tab).is_some_and(|l| l.error.is_empty());
        let categories: Vec<Category> = if browsing && !state.off_sources().iter().any(|o| o == "winget") {
            api::categories().iter().map(|g| Category { id: g.id.into(), title: tr(g.title).into(), icon: icons.invoke_named(g.icon.into()) }).collect()
        } else {
            Vec::new()
        };
        show!(app, get_categories, set_categories, categories);

        app.set_installed_total(installed.map_or_else(String::new, |n| trf("{} installed", &[&n])).into());
        app.set_updates_total(updates.map_or_else(String::new, |n| if n == 1 { tr("↑ 1 update") } else { trf("↑ {} updates", &[&n]) }).into());

        let versions = self.versions.borrow();
        let found: Vec<Fact> = self
            .sources
            .borrow()
            .iter()
            // Windows Update has no version to show.
            .filter(|(name, there)| *there && !pkgmngr_core::drivers::from_windows(name))
            .map(|(name, _)| {
                let value = versions.get(name).map_or("…".into(), |v| v.clone().unwrap_or_else(|| "–".into()));
                Fact { name: (*name).into(), value: value.into(), tone: 0 }
            })
            .collect();
        show!(app, get_found_versions, set_found_versions, found.clone());

        let system = |key: &str| screen.system.as_ref().and_then(|s| s.get(key)).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let free = screen.system.as_ref().and_then(|s| s.get("free_gb")).and_then(serde_json::Value::as_u64);
        app.set_user(system("user").into());
        app.set_host(system("host").into());
        let fact = |name: &str, value: String, tone: i32| Fact { name: name.into(), value: value.into(), tone };
        let count = |n: Option<usize>, word: &str| n.map_or_else(|| "…".into(), |n| format!("{n} {word}"));
        let mut facts = vec![fact("PkgMngr", api::version().to_string(), 0), fact("OS", system("os"), 0)];
        facts.extend(found);
        facts.push(fact(&tr("Packages"), count(installed, "installed"), 0));
        facts.push(fact(&tr("Updates"), count(updates, &tr("available")), i32::from(updates.is_some_and(|n| n > 0))));
        facts.push(fact(&tr("Admin"), tr(if api::is_admin() { "yes" } else { "no" }), 0));
        facts.push(fact(&trf("Disk {}", &[&system("drive")]), free.map_or_else(|| "–".into(), |n| trf("{} GB free", &[&n])), 0));
        let status = pkgmngr_backend::api::self_status();
        // Under PkgMngr's own version.
        let said = match status.state {
            "available" => Some((tr("available"), 1)),
            "updated" => Some((tr("ready: restart"), 2)),
            _ => None,
        };
        if let (Some((text, colour)), Some(at)) = (said, facts.iter().position(|f| f.name == "PkgMngr")) {
            facts.insert(at + 1, fact("", status.detail, colour));
            facts.insert(at + 2, fact("", text, colour));
        }
        facts.push(fact(&tr("Checked"), screen.read.map_or_else(|| "…".into(), |at| idle::since(at.elapsed().as_secs())), 0));
        show!(app, get_facts, set_facts, facts);
    }

    /// Asks how big each update is; winget takes a while to say.
    pub fn read_sizes(&self) {
        let rows: Vec<(String, serde_json::Value)> = {
            let state = self.state.borrow();
            let screen = self.screen.borrow();
            state
                .offered(Page::Updates)
                .into_iter()
                .filter(|p| !screen.sizes.contains_key(&size_key(p)))
                .filter_map(|p| Some((size_key(p), serde_json::json!({ "id": p.id, "source": p.source, "version": p.available.as_ref()? }))))
                .collect()
        };
        if rows.is_empty() {
            return;
        }
        std::thread::spawn(move || {
            let (keys, asked): (Vec<String>, Vec<serde_json::Value>) = rows.into_iter().unzip();
            let Ok(asked) = serde_json::from_value(serde_json::Value::Array(asked)) else { return };
            let Ok(found) = api::update_sizes(asked) else { return };
            on_ui(move |ui| {
                ui.screen.borrow_mut().sizes.extend(keys.into_iter().zip(found).filter_map(|(key, size)| Some((key, size?))));
                ui.redraw();
                ui.terminal();
            });
        });
    }
}

/// Reads what does not change while the app runs: who, which Windows, which apps are for all.
pub fn read_facts() {
    std::thread::spawn(|| {
        let system = serde_json::to_value(api::system_info()).ok();
        on_ui(move |ui| {
            ui.screen.borrow_mut().system = system;
            ui.redraw();
        });
    });
    std::thread::spawn(|| {
        let Ok(listing) = api::query("machine".into(), String::new(), Vec::new(), |_| {}) else { return };
        let machine = listing.packages.iter().map(state::key).collect();
        on_ui(move |ui| {
            ui.state.borrow_mut().machine = machine;
            ui.redraw();
        });
    });
}

/// Once a second: the graphs, while they can be seen.
pub fn tick(ui: &Rc<Ui>) {
    let Some(app) = ui.window.upgrade() else { return };
    if !app.window().is_visible() || app.window().is_minimized() || !app.get_wide() || ui.screen.borrow().metering {
        return;
    }
    ui.screen.borrow_mut().metering = true;
    std::thread::spawn(|| {
        let usage = api::usage().ok().and_then(|u| serde_json::to_value(u).ok());
        on_ui(move |ui| {
            ui.screen.borrow_mut().metering = false;
            let (Some(app), Some(u)) = (ui.window.upgrade(), usage) else { return };
            let n = |key: &str| u.get(key).and_then(serde_json::Value::as_u64).unwrap_or(0);
            let gauge = |name: &str, value: String, graph: String, tone: i32| Gauge { name: name.into(), value: value.into(), graph: graph.into(), tone };
            let mut screen = ui.screen.borrow_mut();
            let (used, total) = (n("used"), n("total"));
            let gib = f64::from(1u32 << 30);
            let gauges = vec![
                gauge("cpu", format!("{}%", n("cpu")), screen.cpu.add(n("cpu"), 100), 0),
                gauge("ram", format!("{:.1}/{:.0} GB", used as f64 / gib, total as f64 / gib), idle::fill(used, total), 0),
                gauge("↓", format!("{}/s", idle::bytes(n("down"))), screen.down.add(n("down"), 0), 0),
                gauge("↑", format!("{}/s", idle::bytes(n("up"))), screen.up.add(n("up"), 0), 2),
                gauge(&tr("↓ total"), idle::bytes(n("received")), String::new(), 1),
                gauge(&tr("↑ total"), idle::bytes(n("sent")), String::new(), 1),
            ];
            show!(app, get_gauges, set_gauges, gauges);
        });
    });
}

pub fn chose_chip(ui: &Rc<Ui>, index: usize) {
    let Some(app) = ui.window.upgrade() else { return };
    let Some(chip) = app.get_chips().row_data(index) else { return };
    let tab = ui.state.borrow().tab;
    let typed = ui.state.borrow().filter.trim().to_string();
    match chip.id.as_str() {
        "ignored" => {
            let show = !ui.apps.borrow().show_ignored;
            ui.apps.borrow_mut().show_ignored = show;
            return ui.redraw();
        }
        "downloaded" => {
            let show = !ui.apps.borrow().show_downloaded;
            ui.apps.borrow_mut().show_downloaded = show;
            return ui.redraw();
        }
        "clear-downloads" => {
            if !ui.run.borrow().active() {
                api::clear_downloads();
                ui.apps.borrow_mut().show_downloaded = false;
                ui.redraw();
            }
            return;
        }
        "leftovers" => return pages::find_leftovers_named(ui, typed),
        "get" => {
            if let Some(repo) = menu::typed_repo(&typed) {
                apps::get(ui, apps::wanted(&repo));
            }
            return;
        }
        "find" => return apps::find(ui),
        _ => {}
    }
    ui.apps.borrow_mut().show_ignored = false;
    if chip.text.starts_with('‹') {
        ui.screen.borrow_mut().genre = None;
        {
            let mut state = ui.state.borrow_mut();
            state.filter.clear();
            state.source.clear();
            if let Some(list) = state.list_mut(tab) {
                list.rows = None;
                list.error.clear();
            }
        }
        app.set_filter(SharedString::new());
    } else if ui.screen.borrow().genre.is_none() {
        let mut state = ui.state.borrow_mut();
        let sources = state.sources_of(tab);
        // The first chip after "‹ Categories" is All sources.
        let skip = if tab == Page::Search { 2 } else { 1 };
        state.source = index.checked_sub(skip).and_then(|at| sources.get(at)).cloned().unwrap_or_default();
    }
    ui.redraw();
}

/// Lists what winget has in one category.
pub fn browse(ui: &Rc<Ui>, id: String) {
    let Some(genre) = api::categories().iter().find(|g| g.id == id) else { return };
    {
        let mut state = ui.state.borrow_mut();
        let Some(list) = state.list_mut(Page::Search) else { return };
        if list.busy {
            return;
        }
        // The picked apps; "Show more from winget" asks for the rest.
        list.rows = Some(genre.picked());
        list.error.clear();
    }
    ui.screen.borrow_mut().genre = Some((genre.id, genre.title));
    ui.apps.borrow_mut().widened = false;
    ui.redraw();
}
