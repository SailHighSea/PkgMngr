//! PkgMngr drawn with Slint. The package work is in `pkgmngr-backend`; what the screen holds
//! is in `state`. This file joins them.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod apps;
mod cleanup;
mod context;
mod fonts;
mod history;
mod idle;
mod jobs;
mod language;
mod left;
mod menu;
mod models;
mod news;
mod own;
mod pages;
mod picture;
mod prefs;
mod progress;
mod run;
mod saved;
mod screen;
mod sheet;
mod sheets;
mod shell;
mod state;
mod term;
mod window;

use pkgmngr_core::i18n::{tr, trf};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    path::PathBuf,
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    time::Duration,
};

use base64::Engine;
use pkgmngr_backend::{admin, api, icons, unelevated};
use pkgmngr_core::{developer, Package};
use slint::{
    winit_030::{winit::window::Theme as WinTheme, WinitWindowAccessor},
    ComponentHandle, Model, ModelRc, SharedString, VecModel,
};
use state::{Page, State};

slint::include_modules!();

/// Everything the window's thread keeps.
pub struct Ui {
    pub window: slint::Weak<App>,
    pub state: RefCell<State>,
    pub run: RefCell<run::Run>,
    rows: Rc<VecModel<Row>>,
    pictures: RefCell<HashMap<String, slint::Image>>,
    /// Ids already asked for, with a picture or without.
    asked: RefCell<HashSet<String>>,
    /// Each package manager, and whether it is installed.
    sources: RefCell<Vec<(&'static str, bool)>>,
    /// The driver backup running or last run.
    backup: RefCell<Option<progress::Log>>,
    backup_started: std::cell::Cell<std::time::Instant>,
    versions: RefCell<HashMap<&'static str, Option<String>>>,
    log: RefCell<pages::Log>,
    /// What the last search for leftovers found.
    gone: RefCell<Option<left::Gone>>,
    /// Ids whose maker's logo is wanted.
    logos: mpsc::Sender<String>,
    system_dark: std::cell::Cell<bool>,
    /// Windows says the internet cannot be reached.
    pub offline: std::cell::Cell<bool>,
    pub screen: RefCell<screen::Screen>,
    cleanup: RefCell<cleanup::Cleanup>,
    saves: RefCell<saved::Saves>,
    pub apps: RefCell<apps::Apps>,
    /// What the right-click menu shown is about.
    subject: RefCell<context::Subject>,
    /// How many status messages have been shown.
    notices: std::cell::Cell<u32>,
    /// Where the window was when it went to the tray.
    place: std::cell::Cell<Option<shell::Place>>,
}

/// Off while the Logos setting is, so that nothing more is fetched.
static LOGOS: AtomicBool = AtomicBool::new(true);
/// Three at a time.
const LOGO_WORKERS: usize = 3;
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

fn decode(url: &str) -> Option<slint::Image> {
    let (_, data) = url.split_once("base64,")?;
    picture::decode(&base64::engine::general_purpose::STANDARD.decode(data).ok()?)
}

fn logo_workers() -> mpsc::Sender<String> {
    let (wanted, queue) = mpsc::channel::<String>();
    let queue = Arc::new(Mutex::new(queue));
    for _ in 0..LOGO_WORKERS {
        let queue = queue.clone();
        std::thread::spawn(move || loop {
            let Ok(id) = api::lock(&queue).recv() else { return };
            if !LOGOS.load(Ordering::SeqCst) {
                on_ui(move |ui| {
                    ui.asked.borrow_mut().remove(&format!("logo {id}"));
                });
                continue;
            }
            let Ok(Some(url)) = api::web_logo(id.clone()) else { continue };
            on_ui(move |ui| {
                if let Some(image) = decode(&url) {
                    ui.pictures.borrow_mut().insert(id, image);
                    ui.redraw();
                }
            });
        });
    }
    wanted
}

thread_local! {
    static UI: RefCell<Option<Rc<Ui>>> = const { RefCell::new(None) };
}

/// Hands work done elsewhere back to the window's thread.
pub fn on_ui(work: impl FnOnce(&Rc<Ui>) + Send + 'static) {
    // Fails only when the window has closed, and then there is nothing to show.
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = UI.with(|ui| ui.borrow().clone()) {
            work(&ui);
        }
    });
}

/// What stands in for a picture. The same package always gets the same tile colour.
fn letter_tile(id: &str, name: &str) -> (String, i32) {
    let tile = id.bytes().fold(0u32, |sum, b| sum.wrapping_mul(31).wrapping_add(b.into())) % 8;
    let letter = name.trim_start_matches('@').chars().next().unwrap_or('?').to_uppercase().to_string();
    (letter, tile as i32)
}

fn row(state: &State, pictures: &HashMap<String, slint::Image>, size: Option<u64>, p: &Package) -> Row {
    let picture = pictures.get(&p.id);
    let (letter, tile) = letter_tile(&p.id, &p.name);
    Row {
        key: state::key(p).into(),
        name: p.name.as_str().into(),
        detail: format!("{} · {}", p.id, p.source).into(),
        about: tr(&p.about).into(),
        version: p.version.as_str().into(),
        available: match (p.available.as_deref(), size) {
            (Some(new), Some(size)) => format!("{new} · {}", idle::bytes(size)).into(),
            (new, _) => new.unwrap_or_default().into(),
        },
        has_picture: picture.is_some(),
        picture: picture.cloned().unwrap_or_default(),
        letter: letter.into(),
        tile,
        ticked: state.is_picked(p),
        admin: p.source == "choco" || state.machine.contains(&state::key(p)),
        // Store apps need a sign-in to download, and the other managers have no such command.
        download: matches!(p.source.as_str(), "winget" | "github") && !p.id.ends_with('…'),
        downloading: state.downloading(p),
        ..Row::default()
    }
}

/// Keeps a row to two lines: where an app lives is shown on hover. What went wrong stays.
fn fold(row: &mut Row) {
    if row.r#where.is_empty() || row.where_failed {
        return;
    }
    let apart = if row.tip.is_empty() { "" } else { "\n" };
    row.tip = format!("{}{apart}{}", row.tip, row.r#where).into();
    row.r#where = Default::default();
}

fn material(state: &State) -> i32 {
    match state.setting("material", "acrylic") {
        "mica" => 1,
        "micaalt" => 2,
        "solid" => 3,
        _ => 0,
    }
}

fn mode(state: &State) -> i32 {
    match state.setting("theme", "system") {
        "light" => 1,
        "dark" => 2,
        _ => 0,
    }
}

impl Ui {
    /// Puts the colours and the backdrop as the settings say.
    fn look(&self) {
        let Some(app) = self.window.upgrade() else { return };
        let (mode, material) = {
            let state = self.state.borrow();
            (mode(&state), material(&state))
        };
        let dark = mode == 2 || (mode == 0 && self.system_dark.get());
        app.global::<Theme>().set_dark(dark);
        app.global::<Theme>().set_motion(window::animations());
        app.global::<Theme>().set_material(material);
        app.global::<Theme>().set_terminal(prefs::get(&self.state.borrow().settings, "look") == "terminal");
        window::backdrop(app.window(), material, dark);
        self.terminal();
    }

    /// Draws the page from what is held.
    pub fn redraw(self: &Rc<Self>) {
        let Some(app) = self.window.upgrade() else { return };
        app.set_welcome(prefs::welcoming(&self.state.borrow().settings));
        let state = self.state.borrow();
        let tab = state.tab;
        let shown: Vec<Package> = state.shown().into_iter().cloned().collect();
        let pictures = self.pictures.borrow();
        let screen = self.screen.borrow();
        let mut rows: Vec<Row> = shown.iter().map(|p| row(&state, &pictures, screen.size(tab, p), p)).collect();
        drop(screen);
        drop(state);
        drop(pictures);
        self.decorate(&mut rows, &shown);
        let hidden = tab == Page::Updates && self.apps.borrow().show_ignored && !self.ignored_now(&self.state.borrow()).is_empty();
        if hidden {
            rows = self.ignored_rows();
        }
        if tab == Page::Updates && !hidden {
            let saved = api::saved_downloads();
            for (row, p) in rows.iter_mut().zip(&shown) {
                if run::is_saved(&saved, &p.source, &p.id, p.available.as_deref().unwrap_or_default()) {
                    row.saved = true;
                    // Short, as the buttons leave little room; the rest is in the hover box.
                    let apart = if row.tip.is_empty() { "" } else { "\n" };
                    row.tip = format!("{}{apart}{}", row.tip, row.detail).into();
                    row.detail = format!("✓ {}", tr("Downloaded")).into();
                } else if self.offline.get() {
                    row.detail = format!("{} · {}", tr("Needs internet"), row.detail).into();
                }
            }
            if self.apps.borrow().show_downloaded && rows.iter().any(|r| r.saved) {
                rows.retain(|r| r.saved);
            }
        }
        for row in &mut rows {
            fold(row);
        }
        let listed = rows.len();
        let state = self.state.borrow();
        if rows.len() == self.rows.row_count() {
            for (at, row) in rows.into_iter().enumerate() {
                if self.rows.row_data(at).as_ref() != Some(&row) {
                    self.rows.set_row_data(at, row);
                }
            }
        } else {
            self.rows.set_vec(rows);
        }

        let list = state.list(tab);
        let busy = list.is_some_and(|l| l.busy);
        let error = list.map(|l| l.error.clone()).unwrap_or_default();
        let known = list.is_some_and(|l| l.rows.is_some());
        // What went wrong is said in the terminal.
        let status = if busy && !known {
            tr("Checking…")
        } else if list.is_none() || !known {
            String::new()
        } else {
            let count = if shown.len() == 1 { tr("1 package") } else { trf("{} packages", &[&shown.len()]) };
            format!("{count}{}", if busy { tr(", checking…") } else { String::new() })
        };
        let empty = match (tab, list) {
            (_, None) => "",
            (Page::Search, _) if !known && !busy => "",
            (_, _) if !known && busy => &tr("Checking…"),
            (_, _) if listed == 0 => &tr("Nothing to show."),
            _ => "",
        };
        app.set_tab(Page::ALL.iter().position(|t| *t == tab).unwrap_or(0) as i32);
        app.set_heading(tab.title().into());
        app.set_title_shown(tr(tab.title()).into());
        app.set_has_list(list.is_some());
        app.set_busy(busy);
        let status = match tab {
            Page::Settings => tr("Changes are saved at once."),
            Page::History => tr("What PkgMngr has run, and apps it saw removed"),
            Page::About => trf("Version {}", &[&api::version()]),
            Page::Cleanup => self.cleanup.borrow().status(),
            Page::Collections => self.saves.borrow().status(),
            Page::Search if !known && !busy && error.is_empty() => tr("Type a name and press Enter, or pick a category."),
            Page::Updates if hidden => trf("{} ignored", &[&listed]),
            Page::Updates if state.no_driver_offers() => format!("{status} · {}", tr("Windows Update offers no security or driver updates")),
            _ => status,
        };
        app.set_status(status.into());
        app.set_row_size(match prefs::get(&state.settings, "rows") {
            "compact" => 0,
            "comfortable" => 2,
            _ => 1,
        });
        // Nothing is asked of makers' websites before the welcome screen has been answered.
        LOGOS.store(prefs::get(&state.settings, "logos") == "on" && !prefs::welcoming(&state.settings), Ordering::SeqCst);
        app.set_empty(empty.into());

        let installed = state.list(Page::Installed).and_then(|l| l.rows.as_ref()).map(|_| state.offered(Page::Installed).len());
        let updates = state.list(Page::Updates).and_then(|l| l.rows.as_ref()).map(|_| state.offered(Page::Updates).len());
        app.set_installed_total(installed.map_or_else(String::new, |n| trf("{} installed", &[&n])).into());
        app.set_updates_total(updates.map_or_else(String::new, |n| trf("{} to update", &[&n])).into());
        drop(state);
        self.chrome(&app);
        self.banners(&app);
        self.own(&app);
        self.pages(&app);
        self.terminal();
        self.fetch_icons(&shown);
    }

    pub fn open(self: &Rc<Self>, tab: Page) {
        {
            let mut state = self.state.borrow_mut();
            state.tab = tab;
            state.filter.clear();
            state.source.clear();
        }
        context::close(self);
        self.run.borrow_mut().sample = None;
        self.log.borrow_mut().clearing = false;
        if let Some(app) = self.window.upgrade() {
            app.set_filter(SharedString::new());
        }
        self.redraw();
        match tab {
            Page::Settings => self.read_versions(),
            Page::History => self.read_history(),
            Page::About => self.read_about(),
            _ => {}
        }
    }

    /// Asks for the logo of an app not installed, or with no picture here.
    fn want_logo(&self, id: &str) {
        if LOGOS.load(Ordering::SeqCst) && !id.ends_with('…') && self.asked.borrow_mut().insert(format!("logo {id}")) {
            // The workers only end with the app.
            let _ = self.logos.send(id.into());
        }
    }

    /// Asks for the pictures of installed apps not asked for yet.
    fn fetch_icons(&self, shown: &[Package]) {
        if self.state.borrow().tab == Page::Search {
            let pictures = self.pictures.borrow();
            for p in shown.iter().filter(|p| p.source == "winget" && !pictures.contains_key(&p.id)) {
                self.want_logo(&p.id);
            }
            return;
        }
        let mut asked = self.asked.borrow_mut();
        let wanted: Vec<icons::Row> = shown
            .iter()
            .filter(|p| !developer(&p.source) || p.source == "github")
            .filter(|p| asked.insert(p.id.clone()))
            .map(|p| icons::Row { id: p.id.clone(), name: p.name.clone(), source: p.source.clone(), program: None })
            .collect();
        if wanted.is_empty() {
            return;
        }
        std::thread::spawn(move || {
            let ids: Vec<String> = wanted.iter().filter(|r| r.source == "winget").map(|r| r.id.clone()).collect();
            let Ok(found) = api::app_icons(wanted) else { return };
            on_ui(move |ui| {
                for id in ids.iter().filter(|id| !found.contains_key(*id)) {
                    ui.want_logo(id);
                }
                let mut pictures = ui.pictures.borrow_mut();
                for (id, url) in found {
                    if let Some(image) = decode(&url) {
                        pictures.insert(id, image);
                    }
                }
                drop(pictures);
                ui.redraw();
            });
        });
    }

    /// Reads a list again, showing each source as soon as it answers.
    pub fn load(self: &Rc<Self>, tab: Page) {
        let Some((kind, _)) = tab.list() else { return };
        let (text, off) = {
            let mut state = self.state.borrow_mut();
            let off = state.off_sources();
            // The box is the query on Search, and only a filter elsewhere.
            let text = if tab == Page::Search { state.filter.trim().to_string() } else { String::new() };
            if tab == Page::Search && text.is_empty() {
                return;
            }
            let Some(list) = state.list_mut(tab) else { return };
            if list.busy {
                list.again = true;
                return;
            }
            // Offline, the last lists stay: asking again would only lose them.
            if self.offline.get() && tab == Page::Updates && list.rows.is_some() {
                return;
            }
            list.busy = true;
            list.error.clear();
            if tab == Page::Search {
                list.rows = None;
            }
            (text, off)
        };
        self.redraw();
        std::thread::spawn(move || {
            let result = api::query(kind.into(), text, off, |answered| {
                on_ui(move |ui| {
                    if let Some(list) = ui.state.borrow_mut().list_mut(tab) {
                        let rows = list.rows.get_or_insert_default();
                        rows.retain(|p| p.source != answered.source);
                        rows.extend(answered.packages);
                    }
                    ui.redraw();
                });
            });
            on_ui(move |ui| {
                let again = {
                    let mut state = ui.state.borrow_mut();
                    let Some(list) = state.list_mut(tab) else { return };
                    list.busy = false;
                    match result {
                        Ok(listing) => {
                            list.error = listing.errors.join(" ");
                            list.rows = Some(listing.packages);
                        }
                        Err(error) => list.error = error,
                    }
                    if !list.error.is_empty() {
                        ui.run.borrow_mut().say_once(list.error.clone());
                    }
                    let again = std::mem::take(&mut list.again);
                    if list.error.is_empty() {
                        state.prune(tab);
                    }
                    if tab == Page::Installed {
                        apps::load_places(ui);
                    }
                    ui.screen.borrow_mut().read_now();
                    again
                };
                ui.redraw();
                if again {
                    ui.load(tab);
                } else if tab == Page::Updates {
                    shell::notify(ui);
                    ui.read_sizes();
                }
            });
        });
    }

    pub fn save(&self, name: &str, value: &str) {
        let mut state = self.state.borrow_mut();
        state.settings.insert(name.into(), value.into());
        if let Err(error) = api::save_settings(state.settings.clone()) {
            drop(state);
            self.run.borrow_mut().say(trf("Settings not saved: {}", &[&error]));
        }
    }
}

/// The setting holding when the pause made here ends; empty once resumed.
const KEEP_PAUSED: &str = "keep-paused";

fn wire(app: &App, ui: &Rc<Ui>) {
    macro_rules! on {
        ($handler:ident, |$ui:ident $(, $arg:ident)*| $body:block) => {{
            let $ui = ui.clone();
            app.$handler(move |$($arg),*| $body);
        }};
    }
    on!(on_chose_tab, |ui, i| {
        if let Some(tab) = Page::ALL.get(i as usize) {
            ui.open(*tab);
        }
    });
    on!(on_tick, |ui, key| {
        if !ui.run.borrow().active() {
            ui.state.borrow_mut().toggle(&key);
            ui.run.borrow_mut().changed();
            ui.redraw();
        }
    });
    on!(on_download, |ui, key| {
        if !ui.run.borrow().active() {
            ui.state.borrow_mut().toggle_download(&key);
            ui.run.borrow_mut().changed();
            ui.redraw();
        }
    });
    on!(on_chose_chip, |ui, i| { screen::chose_chip(&ui, i as usize) });
    on!(on_select_all, |ui, on| {
        if !ui.run.borrow().active() {
            ui.state.borrow_mut().select_all(on);
            ui.run.borrow_mut().changed();
            ui.redraw();
        }
    });
    on!(on_browse, |ui, id| { screen::browse(&ui, id.into()) });
    on!(on_row_press, |ui, key, what, x, y| {
        match what.as_str() {
            "unignore" => context::unignore(&ui, &key),
            "more" => context::more(&ui, &key, x, y),
            // Puts the command in the terminal; Run does it.
            "update-now" => {
                if !ui.run.borrow().active() {
                    let picked = ui
                        .state
                        .borrow()
                        .items()
                        .iter()
                        .any(|i| format!("{}\n{}", i.source, i.id) == key.as_str() && i.action == pkgmngr_core::Action::Upgrade);
                    if !picked {
                        ui.state.borrow_mut().toggle(&key);
                        ui.run.borrow_mut().changed();
                    }
                    ui.redraw();
                }
            }
            "delete-download" => {
                if let (false, Some((source, id))) = (ui.run.borrow().active(), key.split_once('\n')) {
                    api::remove_download(source, id);
                    ui.redraw();
                }
            }
            "get" | "retry" => {
                let Some((source, id)) = key.split_once('\n') else { return };
                let found = ui.state.borrow().shown().into_iter().find(|p| p.source == source && p.id == id).map(|p| p.name.clone());
                let Some(name) = found else { return };
                if what == "get" {
                    apps::get_row(&ui, id, &name);
                } else {
                    let job = ui.run.borrow().retry_of(id);
                    if let Some(item) = job {
                        run::one(&ui, item);
                    }
                }
            }
            _ => {}
        }
    });
    on!(on_menu, |ui, what, x, y| { context::open(&ui, &what, x, y) });
    on!(on_menu_chose, |ui, id| { context::chose(&ui, &id) });
    on!(on_menu_named, |ui, name| { context::named(&ui, &name) });
    on!(on_menu_close, |ui| { context::close(&ui) });
    on!(on_news_close, |ui| {
        ui.save(news::SEEN, &news::mark());
        if let Some(app) = ui.window.upgrade() {
            app.set_news(ModelRc::default());
        }
    });
    on!(on_news_all, |ui| {
        if let Err(error) = api::open_releases() {
            ui.run.borrow_mut().say(error);
            ui.terminal();
        }
    });
    on!(on_popup_answer, |ui, choice| { apps::answer(&ui, choice) });
    on!(on_own_press, |ui| { own::press(&ui) });
    on!(on_popup_press, |ui, id| { apps::press(&ui, &id) });
    on!(on_chose_channel, |ui, i| {
        let repo = {
            let state = ui.state.borrow();
            let found = state.list(Page::Search).and_then(|l| l.rows.as_ref()).and_then(|r| r.iter().find(|p| p.source == "github"));
            found.map(|p| p.id.clone()).or_else(|| menu::typed_repo(&state.filter))
        };
        if let Some(repo) = repo {
            apps::set_channel(&ui, &repo, i == 1);
        }
    });
    on!(on_use_repo, |ui, id| { apps::use_repo(&ui, &id) });
    on!(on_copy_address, |ui| {
        let linked = ui.apps.borrow().linked.clone();
        if let Some(app) = ui.window.upgrade() {
            app.invoke_copy_text(format!("https://github.com/{linked}").into());
            ui.flash("✓ Copied");
        }
    });
    on!(on_more, |ui| { apps::widen(&ui) });
    on!(on_rescan, |ui| { sheets::scan(&ui) });
    on!(on_sheet_chose_view, |ui, view| { sheets::view(&ui, view as usize) });
    on!(on_sheet_chose_chip, |ui, i| { sheets::chip(&ui, i as usize) });
    on!(on_sheet_all, |ui, on| { sheets::select_all(&ui, on) });
    on!(on_sheet_tick, |ui, i| { sheets::tick(&ui, i as usize) });
    on!(on_sheet_press, |ui, i, what| { sheets::press(&ui, i as usize, &what) });
    on!(on_sheet_act, |ui, id| { sheets::act(&ui, &id) });
    on!(on_restart_admin, |ui| {
        let note = {
            let state = ui.state.borrow();
            state::restart_note(&state.items(), state.tab)
        };
        ui.save("restore", &note);
        match api::restart_as_admin() {
            // The elevated copy waits for this one to go.
            Ok(()) => {
                let _ = slint::quit_event_loop();
            }
            Err(error) => {
                // Not restarting after all.
                ui.save("restore", "");
                ui.run.borrow_mut().say(error);
                ui.terminal();
            }
        }
    });
    on!(on_typed, |ui, text| {
        let searching = ui.state.borrow().tab == Page::Search;
        ui.state.borrow_mut().filter = text.into();
        if !searching {
            ui.redraw();
        }
    });
    on!(on_search, |ui, text| {
        ui.state.borrow_mut().filter = text.into();
        let tab = ui.state.borrow().tab;
        if tab == Page::Search {
            ui.screen.borrow_mut().genre = None;
            ui.load(tab);
        }
    });
    on!(on_refresh, |ui| {
        let tab = ui.state.borrow().tab;
        if tab == Page::History {
            ui.read_history();
        } else {
            ui.load(tab);
        }
    });
    on!(on_run, |ui| {
        if ui.backup.borrow().as_ref().is_some_and(|l| l.running()) {
            api::stop_backup();
        } else {
            run::press(&ui);
        }
    });
    on!(on_open_backup, |ui| {
        let file = ui.backup.borrow().as_ref().and_then(|l| l.file().map(str::to_string));
        if let Some(Err(error)) = file.map(|file| api::show_file(&file)) {
            ui.flash(&error);
        }
    });
    on!(on_close_and_update, |ui| { run::answer(&ui, true) });
    on!(on_update_anyway, |ui| { run::answer(&ui, false) });
    on!(on_cancel_run, |ui| {
        ui.run.borrow_mut().changed();
        ui.terminal();
    });
    on!(on_clear, |ui| {
        ui.run.borrow_mut().clear();
        ui.gone.borrow_mut().take();
        ui.backup.borrow_mut().take_if(|l| !l.running());
        ui.state.borrow_mut().picked.clear();
        ui.redraw();
    });
    on!(on_chose, |ui, key, i| { pages::chose(&ui, &key, i as usize) });
    on!(on_download_ticked, |ui| { run::download(&ui) });
    on!(on_clear_temp, |ui| {
        if !ui.run.borrow().active() {
            api::clear_temp(0);
            ui.redraw();
        }
    });
    on!(on_source, |ui, name, on| { pages::set_source(&ui, &name, on) });
    on!(on_setup, |ui, name| { pages::setup(&ui, &name) });
    on!(on_chose_filter, |ui, i| {
        {
            let mut log = ui.log.borrow_mut();
            log.filter = i as usize;
            log.clearing = false;
        }
        ui.redraw();
    });
    on!(on_pause, |ui, paused| {
        match api::pause_updates(paused) {
            Ok(()) => {
                let kept = paused.then(api::pause_expiry).flatten().unwrap_or_default();
                ui.save(KEEP_PAUSED, &kept);
            }
            Err(error) => ui.flash(&error),
        }
        ui.redraw();
    });
    on!(on_open_updates, |ui| {
        if let Err(error) = api::open_update_settings() {
            ui.flash(&error);
        }
    });
    on!(on_clear_past, |ui| { pages::clear_past(&ui) });
    on!(on_retry_past, |ui, i| { pages::retry_past(&ui, i) });
    on!(on_scan_past, |ui, i| { pages::scan_past(&ui, i) });
    on!(on_open_installers, |ui| {
        if let Err(error) = api::open_installers() {
            ui.run.borrow_mut().say(error);
            ui.terminal();
        }
    });
    on!(on_open_data, |ui| {
        if let Err(error) = api::open_data_folder() {
            ui.run.borrow_mut().say(error);
            ui.terminal();
        }
    });
    on!(on_copied, |ui, what| {
        ui.run.borrow_mut().say(format!("✓ {what}"));
        ui.terminal();
    });
    on!(on_toggle_job, |ui, i| {
        ui.run.borrow_mut().open_job(i as usize);
        ui.terminal();
    });
    on!(on_retry_job, |ui, i| { run::retry(&ui, i as usize) });
    on!(on_tick_left, |ui, i| {
        if let Some(gone) = ui.gone.borrow_mut().as_mut().filter(|g| !g.busy) {
            gone.toggle(i as usize);
        }
        ui.terminal();
    });
    on!(on_open_left, |ui, i| {
        if let Err(error) = api::open_leftover(i as usize) {
            ui.run.borrow_mut().say(error);
            ui.terminal();
        }
    });
    on!(on_remove_left, |ui| { pages::remove_leftovers(&ui) });
    on!(on_keep_left, |ui| {
        ui.gone.borrow_mut().take();
        ui.terminal();
    });
    on!(on_tray_answer, |ui, answer| { shell::tray_answer(&ui, answer) });
    on!(on_welcome_done, |ui, start| { pages::welcomed(&ui, start) });
    on!(on_minimize, |ui| {
        if let Some(app) = ui.window.upgrade() {
            app.window().set_minimized(true);
        }
    });
    on!(on_maximize, |ui| {
        if let Some(app) = ui.window.upgrade() {
            app.window().set_maximized(!app.window().is_maximized());
        }
    });
    on!(on_quit, |ui| { shell::close(&ui) });
    let held = ui.clone();
    app.window().on_close_requested(move || {
        // Decides for itself whether to hide, ask or quit.
        let ui = held.clone();
        slint::Timer::single_shot(Duration::ZERO, move || shell::close(&ui));
        slint::CloseRequestResponse::KeepWindowShown
    });
}

fn main() -> Result<(), slint::PlatformError> {
    // Before anything is said, the elevated helper included.
    let language = language::choose();
    // Started by an elevated copy, only to run winget without its rights.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [flag, report, rest @ ..] = &args[..] {
        if flag == unelevated::FLAG {
            std::process::exit(unelevated::serve(std::path::Path::new(report), rest));
        }
    }
    // Before there are other threads.
    if admin::is_elevated() {
        admin::clean_environment();
    }
    // `python -m pip` and npm read files from the folder they are started in, which for a
    // portable app may be Downloads.
    if let Some(windows) = std::env::var_os("SystemRoot") {
        // If this fails the folder simply stays what it was.
        let _ = std::env::set_current_dir(PathBuf::from(windows).join("System32"));
    }
    let link = args.first().filter(|a| pkgmngr_core::link::is_link(a)).cloned();
    let hidden = args.iter().any(|a| a == "--tray");
    // One copy at a time: a second one hands over its link and is done.
    let Some(_instance) = shell::claim(link.as_deref(), hidden, args.iter().any(|a| a == "--restart")) else { return Ok(()) };
    // What an update of this exe left behind.
    pkgmngr_backend::selfupdate::clean_up();
    slint::BackendSelector::new().backend_name("winit".into()).renderer_name("software".into()).select()?;
    // A window that cannot be made would otherwise fail without a word.
    let app = App::new().inspect_err(|e| pkgmngr_backend::instance::say_cannot_start(&e.to_string()))?;
    // Needs the window to exist: the fonts belong to it.
    fonts::cover_han(&mut slint::fontique_012::shared_collection(), language);
    if let Some(code) = language {
        // The files are built in, so this only fails if one was left out; English then.
        let _ = slint::select_bundled_translation(code);
    }

    let mut state = State::default();
    let mut run = run::Run::default();
    let mut unread = false;
    match api::load_settings() {
        Ok(settings) => state.settings = settings.unwrap_or_default(),
        Err(error) => {
            unread = true;
            run.say(error);
        }
    }
    // Ticked before a restart as administrator; used once.
    if let Some(note) = state.settings.remove("restore").filter(|n| !n.is_empty()) {
        let (items, tab) = state::read_restart_note(&note);
        for item in items {
            state.pick(item);
        }
        if let Some(tab) = tab {
            state.tab = tab;
        }
        if !state.picked.is_empty() {
            run.restored = true;
            run.say(trf("{} ticked before the restart. Check the commands, then confirm Run.", &[&state.picked.len()]));
        }
        if let Err(error) = api::save_settings(state.settings.clone()) {
            run.say(trf("Settings not saved: {}", &[&error]));
        }
    }
    // A pause the user made here is moved forward at every start, until resumed.
    if let Some(kept) = state.settings.get(KEEP_PAUSED).filter(|k| !k.is_empty()).cloned() {
        match api::renew_pause(&kept) {
            Ok(renewed) => {
                if let Some(day) = renewed.as_deref().and_then(|e| e.get(..10)) {
                    run.say(trf("Windows Update pause renewed until {}.", &[&saved::day_text(day)]));
                }
                state.settings.insert(KEEP_PAUSED.into(), renewed.unwrap_or_default());
                if let Err(error) = api::save_settings(state.settings.clone()) {
                    run.say(trf("Settings not saved: {}", &[&error]));
                }
            }
            Err(error) => run.say(error),
        }
    }
    // Someone who has used PkgMngr before has settings or kept lists.
    let used_before = !state.settings.is_empty() || api::cached("installed".into()).is_some();
    let seen = state.settings.get(news::SEEN).map(String::as_str);
    let show_news = news::due(seen, used_before);
    // A new user is not told later about what was there from the start.
    if !used_before {
        state.settings.insert(news::SEEN.into(), news::mark());
        // A file that could not be read is someone's, not a first start.
        if !unread {
            state.settings.insert(prefs::WELCOME.into(), "due".into());
        }
        if let Err(error) = api::save_settings(state.settings.clone()) {
            run.say(trf("Settings not saved: {}", &[&error]));
        }
    }
    // Not before the welcome screen has been answered: "Indefinitely" may be the answer.
    if prefs::get(&state.settings, "keep-downloads") == "week" && !prefs::welcoming(&state.settings) {
        std::thread::spawn(|| api::clear_temp(7));
    }
    if show_news {
        let notes: Vec<Note> = news::NOTES.iter().map(|&(title, text)| Note { title: tr(title).into(), text: tr(text).into() }).collect();
        app.set_news(ModelRc::new(VecModel::from(notes)));
        let measures: Vec<Bench> =
            news::MEASURES.iter().map(|&(name, before, now)| Bench { name: tr(name).into(), before: tr(before).into(), now: tr(now).into() }).collect();
        app.set_news_measures(ModelRc::new(VecModel::from(measures)));
        app.set_news_version(format!("PkgMngr {}", api::version()).into());
    }
    // The lists kept from last time show at once while they are read again.
    for tab in [Page::Installed, Page::Updates] {
        if let (Some((kind, _)), Some(list)) = (tab.list(), state.list_mut(tab)) {
            list.rows = api::cached(kind.into());
        }
    }
    let rows = Rc::new(VecModel::default());
    app.set_rows(ModelRc::from(rows.clone()));
    app.set_exe(std::env::current_exe().map(|e| e.display().to_string()).unwrap_or_default().into());
    app.set_admin(api::is_admin());
    app.set_offline(!api::online());
    app.set_version(format!("v{}", api::version()).into());

    let ui = Rc::new(Ui {
        window: app.as_weak(),
        state: RefCell::new(state),
        run: RefCell::new(run),
        rows,
        pictures: RefCell::default(),
        asked: RefCell::default(),
        sources: RefCell::default(),
        backup: RefCell::default(),
        backup_started: std::cell::Cell::new(std::time::Instant::now()),
        versions: RefCell::default(),
        log: RefCell::default(),
        gone: RefCell::default(),
        offline: std::cell::Cell::new(!api::online()),
        logos: logo_workers(),
        system_dark: std::cell::Cell::new(true),
        screen: RefCell::default(),
        cleanup: RefCell::default(),
        saves: RefCell::default(),
        apps: RefCell::default(),
        subject: RefCell::default(),
        notices: std::cell::Cell::new(0),
        place: Default::default(),
    });
    UI.with(|held| *held.borrow_mut() = Some(ui.clone()));
    wire(&app, &ui);
    screen::begin(&app);
    ui.look();
    shell::apply(&ui);
    ui.redraw();
    if !hidden {
        app.show()?;
    }
    shell::start();

    // The native window exists only once the event loop has turned.
    let first = slint::Timer::default();
    first.start(slint::TimerMode::SingleShot, Duration::from_millis(1), {
        let ui = ui.clone();
        move || {
            if let Some(app) = ui.window.upgrade() {
                let theme = app.window().with_winit_window(|w| w.theme()).flatten();
                ui.system_dark.set(theme != Some(WinTheme::Light));
            }
            ui.look();
            ui.load(Page::Updates);
            ui.load(Page::Installed);
            if let Some(link) = &link {
                shell::take_link(&ui, link);
            }
            std::thread::spawn(|| {
                let found = api::sources();
                on_ui(move |ui| {
                    *ui.sources.borrow_mut() = found;
                    ui.redraw();
                });
            });
            ui.read_versions();
            screen::read_facts();
        }
    });
    // Counts the time while commands run.
    let second = slint::Timer::default();
    second.start(slint::TimerMode::Repeated, Duration::from_secs(1), {
        let ui = ui.clone();
        move || {
            let backing_up = match ui.backup.borrow_mut().as_mut() {
                Some(log) if log.running() => {
                    log.seconds = ui.backup_started.get().elapsed().as_secs();
                    true
                }
                _ => false,
            };
            if backing_up || ui.run.borrow().active() {
                ui.terminal();
            }
            screen::tick(&ui);
            let offline = !api::online();
            if offline != ui.offline.replace(offline) {
                if let Some(app) = ui.window.upgrade() {
                    app.set_offline(offline);
                }
                if !offline {
                    ui.load(Page::Updates);
                }
                ui.redraw();
                ui.terminal();
            }
        }
    });
    let check = slint::Timer::default();
    check.start(slint::TimerMode::Repeated, CHECK_EVERY, {
        let ui = ui.clone();
        move || {
            ui.load(Page::Updates);
            ui.load(Page::Installed);
        }
    });
    let result = slint::run_event_loop_until_quit();
    pkgmngr_backend::tray::remove();
    UI.with(|held| held.borrow_mut().take());
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_keeps_to_two_lines_unless_something_failed() {
        let mut row = Row { r#where: "Replaces files in D:\\apps".into(), tip: "swiftdl".into(), ..Row::default() };
        fold(&mut row);
        assert_eq!((row.r#where.as_str(), row.tip.as_str()), ("", "swiftdl\nReplaces files in D:\\apps"));
        let mut row = Row { r#where: "Failed".into(), where_failed: true, ..Row::default() };
        fold(&mut row);
        assert_eq!(row.r#where.as_str(), "Failed");
    }
}
