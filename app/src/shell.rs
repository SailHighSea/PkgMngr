//! What ties the window to Windows: the tray, one copy at a time, links, start with Windows
//! and notifications.

use pkgmngr_core::i18n::{tr, trf};
use std::{rc::Rc, time::Duration};

use pkgmngr_backend::{api, instance, links, tray};
use pkgmngr_core::{link, selfupdate::is_self};
use slint::{
    winit_030::{winit::window::Theme as WinTheme, WinitWindowAccessor},
    ComponentHandle, PhysicalPosition, PhysicalSize,
};

use crate::{on_ui, own, prefs, state::Page, Ui};

/// Position, size and maximized. A window shown again is a new one, so it is put back.
pub type Place = (PhysicalPosition, PhysicalSize, bool);

/// `None` when another copy is running: it was given the link, or asked to show itself.
pub fn claim(link: Option<&str>, hidden: bool, restart: bool) -> Option<instance::Instance> {
    // After a restart the old copy is still closing, so that is waited for.
    let wait = Duration::from_secs(if restart { 10 } else { 0 });
    let claimed = instance::claim_within(&instance::name(), wait);
    if claimed.is_none() {
        let message = link.unwrap_or(if hidden { "ping" } else { "show" });
        // It may still be starting, so it is given a moment to listen.
        let taken = (0..30).any(|_| {
            links::forward(&links::pipe_name(), message) || {
                std::thread::sleep(Duration::from_millis(100));
                false
            }
        });
        if !taken && !hidden {
            instance::say_already_running();
        }
    }
    claimed
}

/// Starts the tray icon and listens for what later copies hand over.
pub fn start() {
    tray::start(|ask| on_ui(move |ui| asked(ui, ask)));
    std::thread::spawn(|| {
        links::listen(&links::pipe_name(), |text| {
            on_ui(move |ui| match text.as_str() {
                "ping" => {}
                "show" => show(ui),
                _ => {
                    show(ui);
                    take_link(ui, &text);
                }
            });
        });
    });
}

fn asked(ui: &Rc<Ui>, ask: tray::Ask) {
    match ask {
        tray::Ask::Open => show(ui),
        tray::Ask::Updates => {
            show(ui);
            ui.open(Page::Updates);
        }
        tray::Ask::Check => {
            ui.load(Page::Updates);
            ui.load(Page::Installed);
        }
        // Not in the middle of an install: show what is running instead.
        tray::Ask::Exit if ui.run.borrow().active() => show(ui),
        tray::Ask::Exit => drop(slint::quit_event_loop()),
    }
}

/// An "Add to PkgMngr" link only searches: the user still ticks and runs.
pub fn take_link(ui: &Rc<Ui>, text: &str) {
    let Some(repo) = link::repo(text) else {
        ui.run.borrow_mut().say(tr("That link was not understood."));
        ui.terminal();
        return;
    };
    ui.screen.borrow_mut().genre = None;
    ui.apps.borrow_mut().linked = repo.clone();
    ui.open(Page::Search);
    ui.state.borrow_mut().filter = repo.clone();
    if let Some(app) = ui.window.upgrade() {
        app.set_filter(repo.into());
    }
    ui.load(Page::Search);
}

pub fn show(ui: &Rc<Ui>) {
    let Some(app) = ui.window.upgrade() else { return };
    // Before it is shown: afterwards the window's own first size would win.
    if let Some((position, size, maximized)) = ui.place.take() {
        app.window().set_position(position);
        app.window().set_size(size);
        app.window().set_maximized(maximized);
    }
    if app.show().is_err() {
        return;
    }
    app.window().set_minimized(false);
    // A window shown again has a new native one, which exists once the loop has turned.
    let ui = ui.clone();
    slint::Timer::single_shot(Duration::from_millis(1), move || {
        if let Some(app) = ui.window.upgrade() {
            let theme = app.window().with_winit_window(|w| w.theme()).flatten();
            if let Some(theme) = theme {
                ui.system_dark.set(theme != WinTheme::Light);
            }
            app.window().with_winit_window(|w| w.focus_window());
        }
        ui.look();
    });
}

fn hide(ui: &Rc<Ui>) {
    if let Some(app) = ui.window.upgrade() {
        let window = app.window();
        // A minimized window has no place worth keeping.
        if !window.is_minimized() {
            ui.place.set(Some((window.position(), window.size(), window.is_maximized())));
        }
        drop(app.hide());
    }
}

/// Closing the window: asked about the first time, then to the tray, not at all while
/// commands run, or for good.
pub fn close(ui: &Rc<Ui>) {
    let Some(app) = ui.window.upgrade() else { return };
    let (chosen, to_tray) = {
        let state = ui.state.borrow();
        (state.settings.contains_key("tray"), prefs::get(&state.settings, "tray") == "on")
    };
    // The welcome screen asks it, so closing from there just closes.
    let welcoming = prefs::welcoming(&ui.state.borrow().settings);
    if welcoming && !ui.run.borrow().active() {
        drop(slint::quit_event_loop());
    } else if !chosen {
        app.set_ask_tray(true);
    } else if to_tray {
        hide(ui);
    } else if !ui.run.borrow().active() {
        drop(slint::quit_event_loop());
    }
}

/// The answer to the first close: 0 leave it open, 1 close, 2 keep in the tray.
pub fn tray_answer(ui: &Rc<Ui>, answer: i32) {
    if let Some(app) = ui.window.upgrade() {
        app.set_ask_tray(false);
    }
    if answer > 0 {
        ui.save("tray", if answer == 2 { "on" } else { "off" });
        ui.redraw();
        close(ui);
    }
}

pub fn autostart(on: bool) -> Result<(), String> {
    links::autostart(links::RUN, &std::env::current_exe().map_err(|e| e.to_string())?, on)
}

/// At a start: what Windows was told before is told again, so a moved exe is found.
pub fn apply(ui: &Rc<Ui>) {
    let (debug, links_on, startup) = {
        let state = ui.state.borrow();
        let on = |key| prefs::get(&state.settings, key) == "on";
        (on("debug"), on("links"), on("startup"))
    };
    if debug {
        set_debug(true);
    }
    let mut failed = Vec::new();
    if links_on {
        failed.extend(api::set_links(true).err().map(|e| trf("Links not set up: {}", &[&e])));
    }
    if startup {
        failed.extend(autostart(true).err().map(|e| trf("Start with Windows not set: {}", &[&e])));
    }
    for note in failed {
        ui.run.borrow_mut().say(note);
    }
}

pub fn set_debug(on: bool) {
    api::set_debug(on, |line| {
        let line = line.to_string();
        // Not from inside a borrow: the line may come while the window's thread is busy.
        on_ui(move |ui| {
            ui.run.borrow_mut().say(line);
            ui.terminal();
        });
    });
}

/// Once for each new update, and not while the user is looking at the window.
pub fn notify(ui: &Rc<Ui>) {
    let (found, seen, failed, wanted) = {
        let state = ui.state.borrow();
        let found: Vec<String> =
            state.offered(Page::Updates).iter().map(|p| format!("{}:{}@{}", p.source, p.id, p.available.as_deref().unwrap_or_default())).collect();
        let seen: Vec<String> = serde_json::from_str(state.setting("notified", "[]")).unwrap_or_default();
        let failed = state.list(Page::Updates).is_some_and(|l| !l.error.is_empty());
        (found, seen, failed, prefs::get(&state.settings, "notify") == "on")
    };
    let fresh = found.iter().filter(|f| !seen.contains(f)).count();
    // A source that failed has not lost its updates.
    let mut kept = found.clone();
    if failed {
        kept.extend(seen.iter().filter(|s| !found.contains(s)).cloned());
    }
    if kept != seen {
        ui.save("notified", &serde_json::to_string(&kept).unwrap_or_default());
    }
    let looking = ui.window.upgrade().is_some_and(|app| app.window().is_visible() && app.window().with_winit_window(|w| w.has_focus()) == Some(true));
    if fresh > 0 && wanted && !looking {
        let (mine, others): (Vec<_>, Vec<_>) = {
            let state = ui.state.borrow();
            state.offered(Page::Updates).into_iter().map(|p| (p.source == "github" && is_self(&p.id), p.available.clone())).partition(|(mine, _)| *mine)
        };
        let mine = mine.first().and_then(|(_, version)| version.as_deref());
        tray::notify(&tr("Updates available"), &own::notice(mine, others.len()));
    }
}
