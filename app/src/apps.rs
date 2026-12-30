//! Apps from GitHub: getting one (new, or a folder already here), saying where each lives,
//! and what is asked about them.

use pkgmngr_core::i18n::{tr, trf};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    rc::Rc,
};

use pkgmngr_backend::{api, api::Item, github::Found, github::Place};
use pkgmngr_core::{selfupdate, Action, Package};
use slint::{ComponentHandle, SharedString};

use crate::{
    idle, letter_tile, menu,
    models::show,
    on_ui, run,
    state::{self, Page},
    window, Act, App, Popup, Row, Suggestion, Ui,
};

/// The app a question is about.
#[derive(Clone)]
pub struct Wanted {
    pub id: String,
    pub name: String,
}

#[derive(Default)]
pub enum Question {
    #[default]
    None,
    /// Do you already have it?
    Have {
        app: Wanted,
        mine: bool,
    },
    /// Is this the right folder?
    Folder {
        app: Wanted,
        path: String,
    },
    Added {
        app: Wanted,
    },
    /// Where a new one goes.
    Install {
        item: Item,
    },
}

#[derive(Default)]
pub struct Apps {
    /// Tracked apps, by their id in lower case.
    pub places: HashMap<String, Place>,
    /// Those for which pre-releases are wanted, in lower case.
    pub pre: HashSet<String>,
    /// Updates shows what is ignored instead of what is offered.
    pub show_ignored: bool,
    /// Only the downloaded updates are listed.
    pub show_downloaded: bool,
    /// Repositories suggested for a folder.
    found: Option<Found>,
    pub finding: bool,
    /// What a web link searched for.
    pub linked: String,
    /// winget's own results were added to the category shown.
    pub widened: bool,
    pub widening: bool,
    question: Question,
    /// A folder dialog is open.
    choosing: bool,
}

fn item(action: Action, app: &Wanted) -> Item {
    Item {
        action,
        id: app.id.clone(),
        source: "github".into(),
        everyone: false,
        name: Some(app.name.clone()),
        from: String::new(),
        to: String::new(),
        reopen: false,
        options: None,
    }
}

fn key_of(id: &str) -> String {
    format!("github\n{id}")
}

/// The app's name is the second half of its id.
pub fn wanted(id: &str) -> Wanted {
    Wanted { id: id.into(), name: id.rsplit('/').next().unwrap_or(id).into() }
}

fn act(id: &str, text: &str, primary: bool) -> Act {
    Act { id: id.into(), text: text.into(), icon: SharedString::new(), primary, enabled: true, danger: false }
}

fn popup(kind: &str, title: String, sub: &str, path: &str, text: &str, buttons: Vec<Act>) -> Popup {
    Popup {
        kind: kind.into(),
        title: title.into(),
        sub: sub.into(),
        path: path.into(),
        text: text.into(),
        problem: SharedString::new(),
        choice: 0,
        buttons: slint::ModelRc::new(slint::VecModel::from(buttons)),
    }
}

impl Ui {
    /// Ids of the GitHub apps installed here, in lower case.
    pub fn github_here(&self) -> HashSet<String> {
        let state = self.state.borrow();
        let rows = state.list(Page::Installed).and_then(|l| l.rows.as_deref()).unwrap_or_default();
        rows.iter().filter(|p| p.source == "github").map(|p| p.id.to_lowercase()).collect()
    }

    /// Whether a search result is asked about before it is ticked.
    pub fn is_fresh(&self, p: &Package, here: &HashSet<String>) -> bool {
        p.source == "github" && !here.contains(&p.id.to_lowercase()) && !selfupdate::is_self(&p.id)
    }

    /// What a row says beyond its package: where it lives, its channel and its buttons.
    pub fn decorate(&self, rows: &mut [Row], shown: &[Package]) {
        let tab = self.state.borrow().tab;
        let here = self.github_here();
        let apps = self.apps.borrow();
        let run = self.run.borrow();
        let state = self.state.borrow();
        for (row, p) in rows.iter_mut().zip(shown) {
            let cut = p.id.ends_with('…');
            let lower = p.id.to_lowercase();
            let fresh = tab == Page::Search && self.is_fresh(p, &here);
            let failed = (p.source == "github" && tab != Page::Installed).then(|| run.failed(&p.id)).flatten();
            let place = apps.places.get(&lower).filter(|_| p.source == "github");
            if let Some(said) = &failed {
                row.r#where = said.as_str().into();
                row.where_failed = true;
                row.retry = !fresh;
            } else if let Some(place) = place {
                row.r#where = match tab {
                    Page::Installed if place.own => trf("Your folder · {}", &[&place.dir]),
                    Page::Installed => trf("Installed by PkgMngr · {}", &[&place.dir]),
                    Page::Updates => trf("Replaces files in {} · backup first", &[&place.dir]),
                    _ => String::new(),
                }
                .into();
            }
            if let Some((word, title)) = menu::channel(&p.source, p.available.as_deref().unwrap_or(&p.version), apps.pre.contains(&lower)) {
                row.channel = word.into();
                row.channel_tip = title.into();
            }
            if fresh {
                let picked = state.picked.iter().any(|(k, _)| *k == state::key(p));
                row.get = if picked {
                    tr("In terminal ×")
                } else if failed.is_some() {
                    tr("Retry")
                } else {
                    tr("Get")
                }
                .into();
            }
            if row.version.is_empty() && p.available.is_none() && here.contains(&lower) && tab == Page::Search {
                row.version = "installed".into();
            }
            row.more = tab == Page::Installed && place.is_some();
            row.tip = if cut {
                tr("winget shortened this id, so it cannot be selected").into()
            } else {
                [p.name.as_str(), &p.about, &p.id, &p.version].iter().filter(|part| !part.is_empty()).copied().collect::<Vec<_>>().join("\n").into()
            };
        }
    }

    /// The rows of the ignored updates, in place of the offered ones.
    pub fn ignored_rows(&self) -> Vec<Row> {
        let state = self.state.borrow();
        let pictures = self.pictures.borrow();
        let wanted = state.filter.trim().to_lowercase();
        self.ignored_now(&state)
            .into_iter()
            .filter(|e| wanted.is_empty() || format!("{} {}", e.name, e.id).to_lowercase().contains(&wanted))
            .map(|e| {
                let (letter, tile) = letter_tile(&e.id, &e.name);
                Row {
                    key: format!("{}\n{}", e.source, e.id).into(),
                    detail: format!("{} · {}", e.id, e.source).into(),
                    ignored: if e.skip.is_empty() { tr("all updates").into() } else { trf("skips {}", &[&e.skip]).into() },
                    name: e.name.into(),
                    has_picture: pictures.contains_key(&e.id),
                    picture: pictures.get(&e.id).cloned().unwrap_or_default(),
                    letter: letter.into(),
                    tile,
                    ..Row::default()
                }
            })
            .collect()
    }

    pub fn ignored_now(&self, state: &state::State) -> Vec<menu::Ignored> {
        let updates = state.list(Page::Updates).and_then(|l| l.rows.as_deref()).unwrap_or_default();
        menu::ignored(state.setting("ignored", "{}"), updates, &state.off_sources())
    }

    /// The banners over a list and the button under a category.
    pub fn banners(&self, app: &App) {
        let tab = self.state.borrow().tab;
        let apps = self.apps.borrow();
        let search = tab == Page::Search;
        app.set_linked(if search && self.state.borrow().filter == apps.linked { apps.linked.as_str() } else { "" }.into());
        let found = apps.found.as_ref().filter(|_| search);
        app.set_suggest_title(
            found
                .map_or_else(String::new, |f| {
                    if f.repos.is_empty() {
                        trf("GitHub has nothing named {}", &[&f.name])
                    } else {
                        trf("Which one is in {}? Check before choosing.", &[&f.path])
                    }
                })
                .into(),
        );
        let repos: Vec<Suggestion> = found
            .map(|f| {
                f.repos
                    .iter()
                    .map(|r| {
                        let about = if r.about.is_empty() { String::new() } else { format!(" · {}", r.about) };
                        Suggestion { id: r.id.as_str().into(), note: format!("★ {}{about}", r.stars).into() }
                    })
                    .collect()
            })
            .unwrap_or_default();
        show!(app, get_suggestions, set_suggestions, repos);
        let listed = self.state.borrow().list(Page::Search).is_some_and(|l| l.rows.is_some());
        let more = search && listed && self.screen.borrow().genre.is_some() && !apps.widened;
        app.set_more_label(
            if !more {
                String::new()
            } else if apps.widening {
                tr("Asking winget…")
            } else {
                tr("Show more from winget")
            }
            .into(),
        );
    }

    fn ask(&self, question: Question, shown: Popup) {
        self.apps.borrow_mut().question = question;
        if let Some(app) = self.window.upgrade() {
            app.set_popup(shown);
        }
    }

    pub fn close_popup(&self) {
        self.ask(Question::None, Popup::default());
    }

    fn problem(&self, text: &str) {
        if let Some(app) = self.window.upgrade() {
            let mut shown = app.get_popup();
            shown.problem = text.into();
            app.set_popup(shown);
        }
    }

    fn fail(&self, error: String) {
        self.run.borrow_mut().say(error);
        self.terminal();
    }
}

/// Reads which apps are tracked and which follow pre-releases.
pub fn load_places(_ui: &Rc<Ui>) {
    std::thread::spawn(|| {
        let (places, pre) = (api::tracked_apps(), api::prereleases());
        on_ui(move |ui| {
            {
                let mut apps = ui.apps.borrow_mut();
                apps.places = places.into_iter().map(|p| (p.id.to_lowercase(), p)).collect();
                apps.pre = pre.into_iter().map(|id| id.to_lowercase()).collect();
            }
            ui.redraw();
        });
    });
}

/// Asked first, so that someone who has the app does not get a second copy.
pub fn get(ui: &Rc<Ui>, app: Wanted) {
    if ui.run.borrow().active() {
        return;
    }
    let shown = popup(
        "have",
        trf("Do you already have {}?", &[&app.name]),
        &app.id,
        "",
        "",
        vec![act("close", &tr("Cancel"), false), act("go", &tr("Choose folder…"), true)],
    );
    ui.ask(Question::Have { app, mine: true }, shown);
}

pub fn answer(ui: &Rc<Ui>, choice: i32) {
    let Some(app) = ui.window.upgrade() else { return };
    let mut shown = app.get_popup();
    if let Question::Have { mine, .. } = &mut ui.apps.borrow_mut().question {
        *mine = choice == 0;
    }
    shown.choice = choice;
    let go = if choice == 0 { tr("Choose folder…") } else { tr("Install a new copy") };
    shown.buttons = slint::ModelRc::new(slint::VecModel::from(vec![act("close", &tr("Cancel"), false), act("go", &go, true)]));
    app.set_popup(shown);
}

/// Asks for a folder on its own thread; only one dialog at a time.
fn with_dialog<T: Send + 'static>(ui: &Rc<Ui>, ask: impl FnOnce(isize) -> T + Send + 'static, then: impl FnOnce(&Rc<Ui>, T) + Send + 'static) {
    let Some(app) = ui.window.upgrade() else { return };
    if std::mem::replace(&mut ui.apps.borrow_mut().choosing, true) {
        return;
    }
    let owner = window::owner(app.window());
    std::thread::spawn(move || {
        let answer = ask(owner);
        on_ui(move |ui| {
            ui.apps.borrow_mut().choosing = false;
            then(ui, answer);
        });
    });
}

pub fn choose_folder(ui: &Rc<Ui>, app: Wanted) {
    with_dialog(ui, api::pick_app_folder, |ui, picked| match picked {
        Ok(Some(path)) => confirm_folder(ui, app, path),
        Ok(None) => {}
        Err(error) => ui.fail(error),
    });
}

/// What is in the folder, before anything is noted down. Nothing in it changes here.
pub fn confirm_folder(_ui: &Rc<Ui>, app: Wanted, path: String) {
    std::thread::spawn(move || {
        let found = api::check_folder(path.clone());
        on_ui(move |ui| {
            let found = match found {
                Ok(found) => found,
                Err(error) => return ui.fail(error),
            };
            let tracked = ui.apps.borrow().places.contains_key(&app.id.to_lowercase());
            let text = trf("✓ {} found\n✓ {} in the folder\n✓ A backup is kept before every update", &[&found.programs.join(", "), &idle::bytes(found.bytes)]);
            let add = if tracked { tr("Use this folder") } else { tr("Add this app") };
            let shown = popup("folder", tr("Is this the right folder?"), &app.id, &path, &text, vec![act("back", &tr("Back"), false), act("go", &add, true)]);
            ui.ask(Question::Folder { app, path }, shown);
        });
    });
}

fn track(_ui: &Rc<Ui>, app: Wanted, path: String) {
    std::thread::spawn(move || {
        let left = api::track_app(app.id.clone(), path.clone());
        on_ui(move |ui| match left {
            Ok(left) => added(ui, app, path, left.as_deref()),
            Err(error) => ui.problem(&error),
        });
    });
}

fn added(ui: &Rc<Ui>, app: Wanted, path: String, left: Option<&Path>) {
    if let Some(left) = left {
        ui.fail(trf("PkgMngr's own copy is no longer tracked. Its files are still in {}.", &[&left.display()]));
    }
    {
        let mut apps = ui.apps.borrow_mut();
        apps.found = None;
        apps.places.insert(app.id.to_lowercase(), Place { id: app.id.clone(), dir: path.clone(), own: true });
    }
    ui.load(Page::Installed);
    ui.load(Page::Updates);
    let shown = popup(
        "added",
        trf("{} is added", &[&app.name]),
        "",
        &path,
        &tr("Nothing in the folder has changed yet. Update now replaces it with the latest release, after a backup."),
        vec![act("close", &tr("Later"), false), act("go", &tr("Update now"), true)],
    );
    ui.ask(Question::Added { app }, shown);
    ui.redraw();
}

/// Where a new app goes and what it is called. It only fills the terminal.
fn ask_where(ui: &Rc<Ui>, item: Item) {
    if selfupdate::is_self(&item.id) {
        return;
    }
    let start = match api::install_defaults(item.id.clone()) {
        Ok(start) => start,
        Err(error) => return ui.fail(error),
    };
    let Some(app) = ui.window.upgrade() else { return };
    app.set_form_dir(start.dir.into());
    app.set_form_name(start.name.into());
    app.set_form_exe(start.exe.into());
    app.set_form_start(start.start_menu);
    app.set_form_desktop(start.desktop);
    let title = trf("Install {}", &[&item.name.as_deref().unwrap_or(&item.id)]);
    let shown = popup("install", title, &item.id, "", "", vec![act("close", &tr("Cancel"), false), act("go", &tr("Add to terminal"), true)]);
    ui.ask(Question::Install { item }, shown);
}

fn browse(ui: &Rc<Ui>) {
    with_dialog(ui, api::pick_location, |ui, picked| {
        let Some(app) = ui.window.upgrade() else { return };
        match picked {
            Ok(Some(parent)) => {
                let name = app.get_form_name().trim().to_string();
                let name = if name.is_empty() { "app".into() } else { name };
                app.set_form_dir(format!("{}\\{name}", parent.trim_end_matches('\\')).into());
            }
            Ok(None) => {}
            Err(error) => ui.problem(&error),
        }
    });
}

fn add_install(ui: &Rc<Ui>, mut item: Item) {
    let Some(app) = ui.window.upgrade() else { return };
    let options = pkgmngr_backend::github::Options {
        dir: app.get_form_dir().trim().into(),
        name: app.get_form_name().trim().into(),
        exe: app.get_form_exe().trim().into(),
        start_menu: app.get_form_start(),
        desktop: app.get_form_desktop(),
    };
    if let Err(error) = api::check_install(item.id.clone(), options.clone()) {
        return ui.problem(&error);
    }
    item.options = Some(options);
    ui.state.borrow_mut().pick(item);
    ui.run.borrow_mut().changed();
    ui.close_popup();
    ui.redraw();
}

/// A button of the popup.
pub fn press(ui: &Rc<Ui>, id: &str) {
    let question = std::mem::take(&mut ui.apps.borrow_mut().question);
    match (id, question) {
        ("close", _) => ui.close_popup(),
        ("go", Question::Have { app, mine }) => {
            ui.close_popup();
            if mine {
                choose_folder(ui, app);
            } else {
                ask_where(ui, item(Action::Install, &app));
            }
        }
        ("back", Question::Folder { app, .. }) => {
            ui.close_popup();
            choose_folder(ui, app);
        }
        ("go", Question::Folder { app, path }) => {
            ui.apps.borrow_mut().question = Question::Folder { app: app.clone(), path: path.clone() };
            track(ui, app, path);
        }
        ("go", Question::Added { app }) => {
            ui.close_popup();
            run::one(ui, item(Action::Upgrade, &app));
        }
        ("go", Question::Install { item }) => {
            ui.apps.borrow_mut().question = Question::Install { item: item.clone() };
            add_install(ui, item);
        }
        ("browse", question) => {
            ui.apps.borrow_mut().question = question;
            browse(ui);
        }
        (_, question) => ui.apps.borrow_mut().question = question,
    }
}

/// The button in place of a tick box: asks, or takes the app back out of the terminal.
pub fn get_row(ui: &Rc<Ui>, id: &str, name: &str) {
    if ui.run.borrow().active() {
        return;
    }
    let had = {
        let mut state = ui.state.borrow_mut();
        let before = state.picked.len();
        state.picked.retain(|(k, _)| *k != key_of(id));
        before != state.picked.len()
    };
    if had {
        ui.run.borrow_mut().changed();
        ui.redraw();
    } else {
        get(ui, Wanted { id: id.into(), name: name.into() });
    }
}

pub fn set_channel(ui: &Rc<Ui>, id: &str, pre: bool) {
    let lower = id.to_lowercase();
    if pre == ui.apps.borrow().pre.contains(&lower) {
        return;
    }
    if let Err(error) = api::set_prerelease(id.into(), pre) {
        return ui.fail(error);
    }
    {
        let mut apps = ui.apps.borrow_mut();
        if pre {
            apps.pre.insert(lower);
        } else {
            apps.pre.remove(&lower);
        }
    }
    ui.flash(&format!("{id}: {}", if pre { tr("pre-releases too") } else { tr("stable releases only") }));
    ui.state.borrow_mut().picked.retain(|(k, _)| *k != key_of(id));
    ui.run.borrow_mut().changed();
    if ui.state.borrow().tab == Page::Search {
        ui.load(Page::Search);
    }
    ui.load(Page::Updates);
    ui.redraw();
}

pub fn stop_tracking(ui: &Rc<Ui>, id: &str) {
    if let Err(error) = api::forget_app(id.into()) {
        return ui.fail(error);
    }
    ui.state.borrow_mut().picked.retain(|(k, _)| *k != key_of(id));
    ui.run.borrow_mut().changed();
    let place = ui.apps.borrow_mut().places.remove(&id.to_lowercase());
    let files = place.map_or_else(String::new, |p| trf(" Its files are still in {}.", &[&p.dir]));
    ui.fail(trf("{} is no longer tracked.{}", &[&id, &files]));
    ui.load(Page::Installed);
    ui.load(Page::Updates);
    ui.redraw();
}

/// Suggests where the program in a folder comes from.
pub fn find(ui: &Rc<Ui>) {
    if ui.run.borrow().active() || ui.apps.borrow().finding {
        return;
    }
    ui.apps.borrow_mut().finding = true;
    ui.redraw();
    with_dialog(ui, api::find_repo, |ui, found| {
        ui.apps.borrow_mut().finding = false;
        match found {
            Ok(found) => ui.apps.borrow_mut().found = found,
            Err(error) => ui.fail(error),
        }
        ui.redraw();
    });
}

pub fn use_repo(ui: &Rc<Ui>, id: &str) {
    let path = ui.apps.borrow().found.as_ref().map(|f| f.path.clone());
    if let Some(path) = path {
        confirm_folder(ui, wanted(id), path);
    }
}

/// Adds winget's whole category to the picked list.
pub fn widen(ui: &Rc<Ui>) {
    let Some((genre, _)) = ui.screen.borrow().genre else { return };
    if std::mem::replace(&mut ui.apps.borrow_mut().widening, true) {
        return;
    }
    ui.redraw();
    std::thread::spawn(move || {
        let result = api::browse(genre.into());
        on_ui(move |ui| {
            ui.apps.borrow_mut().widening = false;
            // Something else was searched for while winget answered.
            if ui.screen.borrow().genre.map(|g| g.0) != Some(genre) {
                return ui.redraw();
            }
            {
                let mut state = ui.state.borrow_mut();
                let Some(list) = state.list_mut(Page::Search) else { return };
                match result {
                    Ok(found) => {
                        let rows = list.rows.get_or_insert_default();
                        let listed: HashSet<String> = rows.iter().map(|p| p.id.to_lowercase()).collect();
                        rows.extend(found.into_iter().filter(|p| !listed.contains(&p.id.to_lowercase())));
                        ui.apps.borrow_mut().widened = true;
                    }
                    Err(error) => {
                        ui.run.borrow_mut().say_once(error.clone());
                        list.error = error;
                    }
                }
            }
            ui.redraw();
        });
    });
}
