//! Opens the right-click menu and does what is chosen from it.

use pkgmngr_core::i18n::{tr, trf};
use std::{rc::Rc, time::Duration};

use pkgmngr_backend::api;
use pkgmngr_core::{backup::App as SavedApp, backup::Step, Action, Package};

use crate::{
    apps,
    menu::{self, entry, line, About, Entry},
    models::show,
    on_ui, sheets,
    state::{self, Page},
    App, Ui,
};

/// What the menu shown is about.
#[derive(Default, Clone)]
pub enum Subject {
    #[default]
    Nothing,
    Row(Package),
    /// Choosing a collection for it.
    Collect(Package),
    /// The folder of a tracked app.
    Folder(Package),
    /// A thing left behind: its path, and whether its folder can be opened.
    Found {
        path: String,
        index: usize,
        open: bool,
        terminal: bool,
    },
    Terminal,
    Page,
}

fn show_menu(app: &App, entries: Vec<Entry>, naming: bool) {
    let entries: Vec<crate::Entry> =
        entries.into_iter().map(|e| crate::Entry { id: e.id.into(), text: e.text.into(), enabled: e.enabled, note: e.note.into() }).collect();
    show!(app, get_menu_entries, set_menu_entries, entries);
    app.set_menu_naming(naming);
    app.set_menu_open(true);
}

fn about(ui: &Ui, p: &Package) -> About {
    let here = ui.github_here();
    let tab = ui.state.borrow().tab;
    let key = state::key(p);
    let apps = ui.apps.borrow();
    let state = ui.state.borrow();
    let has = |action: Action| state.picked.iter().any(|(k, i)| *k == key && i.action == action);
    About {
        running: ui.run.borrow().active(),
        ticked: state.is_picked(p),
        removing: has(Action::Uninstall),
        fresh: tab == Page::Search && ui.is_fresh(p, &here),
        pre: apps.pre.contains(&p.id.to_lowercase()),
        tracked: apps.places.contains_key(&p.id.to_lowercase()),
    }
}

/// The row with this key, among what is shown.
fn package(ui: &Ui, key: &str) -> Option<Package> {
    ui.state.borrow().shown().into_iter().find(|p| state::key(p) == key).cloned()
}

fn entries(ui: &Ui, app: &App, subject: &Subject) -> Vec<Entry> {
    match subject {
        Subject::Row(p) => {
            let tab = ui.state.borrow().tab;
            menu::package(tab, p, about(ui, p))
        }
        Subject::Folder(_) => {
            let mut list = vec![entry("folder", tr("Open folder"), true)];
            list.extend(menu::folder(ui.run.borrow().active()));
            list
        }
        Subject::Found { open, .. } => {
            let mut list = Vec::new();
            if *open {
                list.push(entry("open-found", tr("Open folder"), true));
            }
            list.push(entry("path", tr("Copy path"), true));
            list
        }
        Subject::Terminal => {
            vec![entry("copy", tr("Copy commands"), !app.get_command().is_empty()), entry("clear", tr("Clear"), app.get_can_clear())]
        }
        Subject::Page => {
            let state = ui.state.borrow();
            let tab = state.tab;
            match state.list(tab).filter(|_| tab != Page::Search) {
                Some(list) => vec![entry("refresh", tr("Refresh"), !list.busy)],
                None => Vec::new(),
            }
        }
        Subject::Nothing | Subject::Collect(_) => Vec::new(),
    }
}

fn open_with(ui: &Rc<Ui>, subject: Subject, x: f32, y: f32) {
    let Some(app) = ui.window.upgrade() else { return };
    let list = entries(ui, &app, &subject);
    if list.is_empty() {
        return;
    }
    *ui.subject.borrow_mut() = subject;
    app.set_menu_x(x);
    app.set_menu_y(y);
    show_menu(&app, list, false);
}

/// A right-click: a row's key, "" for the page, "terminal", or "found:N" and "left:N".
pub fn open(ui: &Rc<Ui>, what: &str, x: f32, y: f32) {
    let subject = if what == "terminal" {
        Subject::Terminal
    } else if what.is_empty() {
        Subject::Page
    } else if let Some((terminal, index)) = what.strip_prefix("found:").map(|i| (false, i)).or_else(|| what.strip_prefix("left:").map(|i| (true, i))) {
        let Ok(index) = index.parse::<usize>() else { return };
        let found = if terminal { ui.gone.borrow().as_ref().and_then(|g| g.found(index)) } else { ui.cleanup.borrow().found(index) };
        let Some((path, open)) = found else { return };
        Subject::Found { path, index, open, terminal }
    } else {
        match package(ui, what) {
            Some(p) => Subject::Row(p),
            None => return,
        }
    };
    open_with(ui, subject, x, y);
}

pub fn close(ui: &Rc<Ui>) {
    *ui.subject.borrow_mut() = Subject::Nothing;
    if let Some(app) = ui.window.upgrade() {
        app.set_menu_open(false);
    }
}

/// The collections, with the one which has the app marked.
fn collections(ui: &Rc<Ui>, p: Package) {
    let Some(app) = ui.window.upgrade() else { return };
    let lists = match sheets::lists(ui) {
        Ok(lists) => lists,
        Err(error) => {
            close(ui);
            ui.flash(&tr("Collections could not be read, so nothing was added"));
            ui.run.borrow_mut().say(error);
            ui.terminal();
            return;
        }
    };
    let mut list = vec![entry("back", "‹ Back", true), line()];
    list.extend(lists.iter().enumerate().map(|(i, c)| {
        let has = c.items.iter().any(|s| s.action == "install" && s.app.id == p.id && s.app.source == p.source);
        let mut made = entry(format!("add:{i}"), if has { format!("✓ {}", c.name) } else { c.name.clone() }, !has);
        if has {
            made.note = tr("Already in this collection");
        }
        made
    }));
    *ui.subject.borrow_mut() = Subject::Collect(p);
    show_menu(&app, list, true);
}

fn step(p: &Package) -> Step {
    Step { action: "install".into(), app: SavedApp { id: p.id.clone(), source: p.source.clone(), name: p.name.clone() } }
}

fn added(ui: &Rc<Ui>, result: Result<String, String>) {
    match result {
        Ok(name) => ui.flash(&trf("✓ Added to {}", &[&name])),
        Err(error) => {
            ui.flash(&tr("Not added"));
            ui.run.borrow_mut().say(error);
            ui.terminal();
        }
    }
    ui.redraw();
}

pub fn named(ui: &Rc<Ui>, name: &str) {
    let subject = ui.subject.borrow().clone();
    let (Subject::Collect(p), false) = (subject, name.trim().is_empty()) else { return };
    close(ui);
    let name = name.trim().to_string();
    let result = sheets::add_collection(ui, &name, vec![step(&p)]).map(|()| name);
    added(ui, result);
}

/// The page of Settings where Windows installs driver updates.
pub(crate) fn windows_update(ui: &Rc<Ui>) {
    if let Err(error) = api::open_windows_update() {
        ui.flash(&error);
    }
}

pub(crate) fn copy(ui: &Rc<Ui>, text: &str) {
    if let Some(app) = ui.window.upgrade() {
        app.invoke_copy_text(text.into());
        ui.flash("✓ Copied");
    }
}

fn open_page(ui: &Rc<Ui>, p: &Package, news: bool) {
    ui.flash(&tr("Opening in the browser…"));
    let (id, source) = (p.id.clone(), p.source.clone());
    std::thread::spawn(move || {
        let result = api::open_page(id, source, news);
        on_ui(move |ui| match result {
            Ok(Some(note)) => ui.flash(&note),
            Ok(None) => {}
            Err(error) => {
                ui.run.borrow_mut().say(error);
                ui.terminal();
            }
        });
    });
}

fn hide_updates(ui: &Rc<Ui>, p: &Package, skip: &str) {
    let saved = menu::ignore(ui.state.borrow().setting("ignored", "{}"), p, skip);
    ui.save("ignored", &saved);
    ui.state.borrow_mut().picked.retain(|(k, i)| *k != state::key(p) || i.action != Action::Upgrade);
    ui.run.borrow_mut().changed();
    ui.redraw();
}

pub fn unignore(ui: &Rc<Ui>, key: &str) {
    let saved = menu::stop_ignoring(ui.state.borrow().setting("ignored", "{}"), key);
    ui.save("ignored", &saved);
    ui.redraw();
}

/// The button "⋯" of a tracked app.
pub fn more(ui: &Rc<Ui>, key: &str, x: f32, y: f32) {
    if let Some(p) = package(ui, key) {
        open_with(ui, Subject::Folder(p), x, y);
    }
}

pub fn chose(ui: &Rc<Ui>, id: &str) {
    let subject = ui.subject.borrow().clone();
    // The collections take the menu's place.
    match (&subject, id) {
        (Subject::Row(p), "collect") => return collections(ui, p.clone()),
        (Subject::Collect(p), "back") => {
            let p = p.clone();
            let Some(app) = ui.window.upgrade() else { return };
            let subject = Subject::Row(p);
            let list = entries(ui, &app, &subject);
            *ui.subject.borrow_mut() = subject;
            return show_menu(&app, list, false);
        }
        _ => {}
    }
    close(ui);
    match (subject, id) {
        (Subject::Collect(p), id) => {
            let Some(at) = id.strip_prefix("add:").and_then(|i| i.parse().ok()) else { return };
            let result = sheets::add_to(ui, at, step(&p));
            added(ui, result);
        }
        (Subject::Row(p) | Subject::Folder(p), id) => match id {
            "get" => apps::get(ui, apps::Wanted { id: p.id, name: p.name }),
            "tick" | "uninstall" => {
                let key = state::key(&p);
                {
                    let mut state = ui.state.borrow_mut();
                    if id == "tick" {
                        state.toggle(&key);
                    } else {
                        state.toggle_as(&key, Action::Uninstall);
                    }
                }
                ui.run.borrow_mut().changed();
                ui.redraw();
            }
            "skip" => hide_updates(ui, &p, p.available.as_deref().unwrap_or_default()),
            "ignore" => hide_updates(ui, &p, ""),
            "pre" => apps::set_channel(ui, &p.id, true),
            "stable" => apps::set_channel(ui, &p.id, false),
            "folder" => {
                if let Err(error) = api::open_github(p.id) {
                    ui.flash(&error);
                }
            }
            "change" => apps::choose_folder(ui, apps::Wanted { id: p.id, name: p.name }),
            "forget" => apps::stop_tracking(ui, &p.id),
            "winupdate" => windows_update(ui),
            "news" => open_page(ui, &p, true),
            "website" => open_page(ui, &p, false),
            "badge" => copy(ui, &menu::badge(&p.id)),
            "name" => copy(ui, &p.name),
            "id" => copy(ui, &p.id),
            _ => {}
        },
        (Subject::Found { path, .. }, "path") => copy(ui, &path),
        (Subject::Found { index, terminal, .. }, "open-found") => {
            let result = if terminal { api::open_leftover(index) } else { api::open_cleanup(index) };
            if let Err(error) = result {
                ui.run.borrow_mut().say(error);
                ui.terminal();
            }
        }
        (Subject::Terminal, "copy") => {
            if let Some(app) = ui.window.upgrade() {
                copy(ui, &app.get_command());
            }
        }
        (Subject::Terminal, "clear") => {
            if let Some(app) = ui.window.upgrade() {
                app.invoke_clear();
            }
        }
        (Subject::Page, "refresh") => {
            let tab = ui.state.borrow().tab;
            ui.load(tab);
        }
        _ => {}
    }
}

impl Ui {
    /// A short answer to a click, in the status bar, which then gives way.
    pub fn flash(&self, text: &str) {
        let Some(app) = self.window.upgrade() else { return };
        app.set_notice(text.into());
        let count = self.notices.get() + 1;
        self.notices.set(count);
        slint::Timer::single_shot(Duration::from_millis(2500), move || {
            on_ui(move |ui| {
                // A later message has its own time.
                if ui.notices.get() == count {
                    if let Some(app) = ui.window.upgrade() {
                        app.set_notice(Default::default());
                    }
                }
            });
        });
    }
}
