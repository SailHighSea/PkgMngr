//! Draws the Cleanup and Collections tabs and does what their controls ask.

use pkgmngr_core::i18n::{tr, trf};
use std::{
    rc::Rc,
    time::{SystemTime, UNIX_EPOCH},
};

use pkgmngr_backend::api::{self, Item};
use pkgmngr_core::{backup::App as SavedApp, Action, Package};
use slint::{ComponentHandle, SharedString};

use crate::progress;
use crate::{
    cleanup::Busy,
    letter_tile,
    models::show,
    on_ui,
    saved::{self, Ask, Here},
    sheet,
    state::Page,
    window, Act, App, Chip, Line, Ui,
};

/// Today, as a backup's name holds it, and the time of day.
fn clock() -> (String, String) {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs());
    let ((year, month, day), hour, minute) = window::local(now);
    (format!("{year:04}-{month:02}-{day:02}"), format!("{hour:02}:{minute:02}"))
}

impl Ui {
    /// The installed apps, and whether every source has answered.
    fn installed(&self) -> (Vec<Package>, bool, String) {
        let state = self.state.borrow();
        let list = state.list(Page::Installed);
        let rows = list.and_then(|l| l.rows.clone());
        let known = rows.is_some() && !list.is_some_and(|l| l.busy);
        (rows.unwrap_or_default(), known, list.map(|l| l.error.clone()).unwrap_or_default())
    }

    /// Reads what the view shown needs and has not been read yet.
    fn feed(&self) {
        let (rows, known, error) = self.installed();
        let mut saves = self.saves.borrow_mut();
        if saves.lists.is_none() && saves.error.is_empty() {
            match api::load_collections() {
                Ok(lists) => saves.lists = Some(lists),
                Err(error) => saves.error = error,
            }
        }
        // A list still being read may lack apps.
        if saves.view == 1 && saves.kept.is_none() && known {
            // A shortened id cannot be installed or matched later.
            let apps: Vec<SavedApp> =
                rows.iter().filter(|p| !p.id.ends_with('…')).map(|p| SavedApp { id: p.id.clone(), source: p.source.clone(), name: p.name.clone() }).collect();
            let info = api::classify(apps.clone());
            saves.sorted(apps, info);
            saves.anyway = false;
            if !error.is_empty() {
                saves.error = error;
            }
        }
        if saves.view == 1 && saves.drivers.is_none() && !saves.reading {
            saves.reading = true;
            std::thread::spawn(|| {
                let list = api::list_drivers();
                on_ui(move |ui| {
                    let mut saves = ui.saves.borrow_mut();
                    saves.reading = false;
                    saves.listed(list);
                    drop(saves);
                    ui.redraw();
                });
            });
        }
        if let (2, false, None, Some((file, backup))) = (saves.view, saves.reading, &saves.found, &saves.opened) {
            if !backup.drivers.is_empty() {
                let (file, folder, list) = (file.clone(), backup.drivers_folder.clone(), backup.drivers.clone());
                saves.reading = true;
                std::thread::spawn(move || {
                    let found = api::check_drivers(&file, &folder, &list);
                    on_ui(move |ui| {
                        let mut saves = ui.saves.borrow_mut();
                        saves.reading = false;
                        // Another backup may have been opened meanwhile; then this is asked again.
                        if saves.opened.as_ref().is_some_and(|(open, _)| *open == file) {
                            saves.checked(found);
                        }
                        drop(saves);
                        ui.redraw();
                    });
                });
            }
        }
        if saves.view == 2 {
            match &saves.opened {
                Some((_, backup)) if known => saves.compared = Some(api::compare_backup(backup.apps.clone(), rows)),
                None if saves.backups.is_none() => saves.backups = Some(api::list_backups()),
                _ => {}
            }
        }
    }

    pub fn sheet_page(self: &Rc<Self>, app: &App) {
        let tab = self.state.borrow().tab;
        let mut views: Vec<&str> = Vec::new();
        let (mut view, mut message, mut failed, mut choosers, mut pasting) = (0, String::new(), false, false, false);
        let (lines, chips, hint, acts);
        if tab == Page::Cleanup {
            let cleanup = self.cleanup.borrow();
            lines = cleanup.lines();
            chips = Vec::new();
            hint = cleanup.hint();
            acts = cleanup.acts(self.run.borrow().active());
            app.set_can_rescan(cleanup.items.is_some() && cleanup.busy == Busy::No);
        } else {
            self.feed();
            let (rows, known, missing) = self.installed();
            let here = Here { rows: &rows, known };
            let saves = self.saves.borrow();
            views = saved::VIEWS.to_vec();
            view = saves.view;
            failed = !saves.error.is_empty();
            message = if failed { saves.error.clone() } else { saves.note.clone() };
            choosers = saves.choosers();
            pasting = saves.view == 0 && (saves.pasting || saves.lists.as_ref().is_some_and(Vec::is_empty));
            let waiting = saves.view == 1 && saves.kept.is_none();
            lines = if waiting {
                let text = if missing.is_empty() { tr("Waiting for the list of installed apps…") } else { missing.clone() };
                vec![sheet::remark(text)]
            } else {
                saves.lines(here)
            };
            chips = saves.chips();
            hint = saves.hint();
            let mut under = saves.acts(here, &missing);
            if pasting {
                let ticked = self.state.borrow().picked.len();
                under = vec![
                    sheet::act("save-pasted", tr("Save pasted commands"), "", true, true),
                    sheet::act("save-ticked", trf("Save the {} ticked", &[&ticked]), "", false, ticked > 0),
                ];
            }
            acts = under;
        }

        // Known only after what the view needs has been read.
        if tab == Page::Collections {
            app.set_status(self.saves.borrow().status().into());
        }
        app.set_pasting(pasting);
        show!(app, get_sheet_views, set_sheet_views, views.into_iter().map(|v| SharedString::from(tr(v))).collect());
        app.set_sheet_view(view as i32);
        app.set_sheet_message(message.into());
        app.set_sheet_failed(failed);
        app.set_sheet_choosers(choosers);
        app.set_sheet_hint(hint.into());
        show!(
            app,
            get_sheet_chips,
            set_sheet_chips,
            chips.into_iter().map(|(text, on, dashed)| Chip { text: text.into(), on, dashed, id: SharedString::new() }).collect()
        );
        show!(
            app,
            get_sheet_acts,
            set_sheet_acts,
            acts.into_iter()
                .map(|a| Act { id: a.id.into(), text: a.text.into(), icon: a.icon.into(), primary: a.primary, enabled: a.enabled, danger: a.danger })
                .collect()
        );
        app.set_sheet_height(sheet::height(&lines));
        self.fetch_for(&lines);
        let pictures = self.pictures.borrow();
        let lines: Vec<Line> = lines
            .into_iter()
            .map(|l| {
                let picture = l.app.as_ref().and_then(|id| pictures.get(id));
                let (letter, tile) = l.app.as_deref().map(|id| letter_tile(id, &l.text)).unwrap_or_default();
                Line {
                    kind: l.kind,
                    index: l.index as i32,
                    text: l.text.into(),
                    sub: l.sub.into(),
                    note: l.note.into(),
                    tick: l.tick,
                    enabled: l.enabled,
                    open: l.open,
                    gone: l.gone,
                    latest: l.latest,
                    icon: l.icon.into(),
                    has_picture: picture.is_some(),
                    picture: picture.cloned().unwrap_or_default(),
                    letter: letter.into(),
                    tile,
                    act: l.act.into(),
                    act_on: l.act_on,
                    danger: false,
                }
            })
            .collect();
        show!(app, get_sheet_lines, set_sheet_lines, lines);
    }

    /// Asks for the pictures of the apps on these lines.
    fn fetch_for(self: &Rc<Self>, lines: &[sheet::Line]) {
        let (rows, ..) = self.installed();
        let mut here = Vec::new();
        for (id, _) in saved::wanted(lines) {
            // A driver has no picture, and its name is not sent anywhere.
            if id.starts_with("driver:") || self.pictures.borrow().contains_key(id) {
                continue;
            }
            match rows.iter().find(|p| p.id == id) {
                Some(p) => here.push(p.clone()),
                None => self.want_logo(id),
            }
        }
        if !here.is_empty() {
            self.fetch_icons(&here);
        }
    }

    /// Runs something that may fail and says what happened above the page.
    fn attempt(self: &Rc<Self>, result: Result<Option<String>, String>) {
        {
            let mut saves = self.saves.borrow_mut();
            saves.note.clear();
            saves.error.clear();
            match result {
                Ok(note) => saves.note = note.unwrap_or_default(),
                Err(error) => saves.error = error,
            }
        }
        self.redraw();
    }
}

pub fn scan(ui: &Rc<Ui>) {
    {
        let mut cleanup = ui.cleanup.borrow_mut();
        if cleanup.busy != Busy::No {
            return;
        }
        cleanup.busy = Busy::Scan;
        cleanup.error.clear();
    }
    ui.redraw();
    std::thread::spawn(|| {
        let result = api::scan_cleanup();
        on_ui(move |ui| {
            ui.cleanup.borrow_mut().scanned(result, clock().1);
            ui.redraw();
        });
    });
}

fn remove(ui: &Rc<Ui>) {
    let picks = {
        let mut cleanup = ui.cleanup.borrow_mut();
        let picks = cleanup.picks();
        if picks.is_empty() || cleanup.busy != Busy::No || ui.run.borrow().active() {
            return;
        }
        cleanup.busy = Busy::Remove;
        cleanup.error.clear();
        picks
    };
    ui.redraw();
    std::thread::spawn(move || {
        let result = api::clean_leftovers(picks);
        on_ui(move |ui| {
            ui.cleanup.borrow_mut().removed(result);
            ui.redraw();
        });
    });
}

/// Puts commands in the terminal in place of the ticks. Run starts them.
fn tick_all(ui: &Rc<Ui>, items: Vec<(Action, SavedApp)>, skipped: usize) {
    if ui.run.borrow().active() {
        return ui.attempt(Err(tr("Wait for the commands to finish.")));
    }
    let count = items.len();
    {
        let mut state = ui.state.borrow_mut();
        state.picked.clear();
        for (action, app) in items {
            let name = Some(app.name);
            state.pick(Item {
                action,
                id: app.id,
                source: app.source,
                everyone: false,
                name,
                from: String::new(),
                to: String::new(),
                reopen: false,
                options: None,
            });
        }
    }
    {
        let mut run = ui.run.borrow_mut();
        run.changed();
        run.sample = None;
    }
    ui.saves.borrow_mut().ticked(count, skipped);
    ui.redraw();
}

/// Saves the lists and keeps them only when that worked.
fn keep(ui: &Ui, lists: Vec<pkgmngr_backend::collections::Collection>) -> Result<(), String> {
    api::save_collections(lists.clone())?;
    ui.saves.borrow_mut().lists = Some(lists);
    Ok(())
}

pub fn add_collection(ui: &Ui, name: &str, items: Vec<pkgmngr_core::backup::Step>) -> Result<(), String> {
    let Some(mut lists) = ui.saves.borrow().lists.clone() else { return Err(tr("Your collections could not be read, so nothing is changed.")) };
    lists.push(pkgmngr_backend::collections::Collection { name: saved::unique(&lists, name), items });
    let last = lists.len() - 1;
    keep(ui, lists)?;
    let mut saves = ui.saves.borrow_mut();
    saves.current = last;
    saves.off.clear();
    saves.pasting = false;
    Ok(())
}

/// The saved collections, read if they have not been.
pub fn lists(ui: &Ui) -> Result<Vec<pkgmngr_backend::collections::Collection>, String> {
    if let Some(lists) = ui.saves.borrow().lists.clone() {
        return Ok(lists);
    }
    let lists = api::load_collections()?;
    ui.saves.borrow_mut().lists = Some(lists.clone());
    Ok(lists)
}

/// Adds one step to a collection, and says its name.
pub fn add_to(ui: &Ui, at: usize, step: pkgmngr_core::backup::Step) -> Result<String, String> {
    let mut lists = lists(ui)?;
    let list = lists.get_mut(at).ok_or(tr("That collection is gone."))?;
    list.items.push(step);
    let name = list.name.clone();
    keep(ui, lists)?;
    Ok(name)
}

pub fn view(ui: &Rc<Ui>, view: usize) {
    ui.saves.borrow_mut().show(view);
    ui.redraw();
}

pub fn chip(ui: &Rc<Ui>, index: usize) {
    let import = ui.saves.borrow_mut().chose_chip(index);
    ui.redraw();
    if !import {
        return;
    }
    let Some(app) = ui.window.upgrade() else { return };
    let owner = window::owner(app.window());
    std::thread::spawn(move || {
        let found = api::import_collection(owner);
        on_ui(move |ui| {
            let result = found.and_then(|found| match found {
                Some(c) => add_collection(ui, &c.name, c.items.into_iter().filter(|s| s.action == "install" || s.action == "uninstall").collect()),
                None => Ok(()),
            });
            ui.attempt(result.map(|()| None));
        });
    });
}

pub fn select_all(ui: &Rc<Ui>, on: bool) {
    ui.saves.borrow_mut().select_all(on);
    ui.redraw();
}

pub fn tick(ui: &Rc<Ui>, index: usize) {
    if ui.state.borrow().tab == Page::Cleanup {
        ui.cleanup.borrow_mut().toggle(index);
    } else {
        ui.saves.borrow_mut().tick(index);
    }
    ui.redraw();
}

pub fn press(ui: &Rc<Ui>, index: usize, what: &str) {
    if ui.state.borrow().tab == Page::Cleanup {
        match what {
            "scan" => scan(ui),
            "open" => {
                if let Err(error) = api::open_cleanup(index) {
                    ui.cleanup.borrow_mut().error = error;
                    ui.redraw();
                }
            }
            _ => {}
        }
        return;
    }
    if what == "remove" {
        let without = ui.saves.borrow().without(index);
        if let Some((lists, undo)) = without {
            let result = keep(ui, lists);
            if result.is_ok() {
                ui.saves.borrow_mut().removed(undo);
            }
            ui.attempt(result.map(|()| None));
        }
        return;
    }
    let ask = ui.saves.borrow_mut().press(index, what);
    match ask {
        Ask::Open(name) => open_backup(ui, Some(name)),
        Ask::Choose => open_backup(ui, None),
        Ask::Show(name) => ui.attempt(api::show_backup(name).map(|()| None)),
        Ask::Delete(name) => {
            let result = api::delete_backup(name);
            ui.saves.borrow_mut().backups = None;
            ui.attempt(result.map(|()| None));
        }
        _ => ui.redraw(),
    }
}

/// Without a name the user picks the file.
fn open_backup(ui: &Rc<Ui>, name: Option<String>) {
    let Some(app) = ui.window.upgrade() else { return };
    let owner = window::owner(app.window());
    std::thread::spawn(move || {
        let found = api::open_backup(owner, name);
        on_ui(move |ui| {
            let result = found.map(|found| {
                if let Some((file, backup)) = found {
                    let compared = api::compare_backup(backup.apps.clone(), ui.installed().0);
                    ui.saves.borrow_mut().open(file, backup, compared);
                }
                None
            });
            ui.attempt(result);
        });
    });
}

fn save_backup(ui: &Rc<Ui>, choose: bool, tab: bool) {
    let Some(app) = ui.window.upgrade() else { return };
    let owner = window::owner(app.window());
    let (part, apps, drivers) = {
        let mut saves = ui.saves.borrow_mut();
        saves.saving = true;
        saves.contents(tab)
    };
    let level = ui.saves.borrow().level;
    let (count, total) = (apps.len(), drivers.len());
    // Drivers take a while, so the terminal follows them.
    *ui.backup.borrow_mut() = (total > 0).then(|| progress::Log::new(total));
    ui.backup_started.set(std::time::Instant::now());
    ui.redraw();
    std::thread::spawn(move || {
        let done = api::save_backup(owner, apps, drivers, clock().0, part.into(), level, choose, move |step| {
            on_ui(move |ui| {
                if let Some(log) = ui.backup.borrow_mut().as_mut() {
                    log.seconds = ui.backup_started.get().elapsed().as_secs();
                    log.take(step);
                }
                ui.redraw();
            });
        });
        on_ui(move |ui| {
            ui.saves.borrow_mut().saving = false;
            let mut log = ui.backup.borrow_mut();
            if let Some(log) = log.as_mut() {
                log.seconds = ui.backup_started.get().elapsed().as_secs();
                match &done {
                    Ok(Some((file, _))) => log.ended = Some(Ok(file.clone())),
                    Ok(None) => {}
                    Err(error) => log.ended = Some(Err(error.clone())),
                }
            }
            // With a log, the terminal says it; cancelling the dialog leaves neither.
            let logged = log.is_some();
            if matches!(done, Ok(None)) {
                *log = None;
            }
            drop(log);
            if logged {
                return ui.redraw();
            }
            ui.attempt(done.map(|done| done.map(|(file, _)| trf("Saved {} apps to {}", &[&count, &file]))));
        });
    });
}

pub fn act(ui: &Rc<Ui>, id: &str) {
    if ui.state.borrow().tab == Page::Cleanup {
        if id == "remove" {
            remove(ui);
        }
        return;
    }
    let Some(app) = ui.window.upgrade() else { return };
    match id {
        "add" => {
            let (rows, known, _) = ui.installed();
            let ask = ui.saves.borrow().add(Here { rows: &rows, known });
            if let Ask::Tick(items, skipped) = ask {
                tick_all(ui, items, skipped);
            }
        }
        "undo" => {
            let lists = ui.saves.borrow().restored();
            if let Some(lists) = lists {
                let result = keep(ui, lists);
                if result.is_ok() {
                    ui.saves.borrow_mut().put_back();
                }
                ui.attempt(result.map(|()| None));
            }
        }
        "delete" => {
            // The second press says in words what it will do.
            let sure = std::mem::replace(&mut ui.saves.borrow_mut().deleting, true);
            if !sure {
                return ui.redraw();
            }
            let (lists, current) = {
                let saves = ui.saves.borrow();
                (saves.lists.clone(), saves.current)
            };
            let Some(mut lists) = lists.filter(|l| current < l.len()) else { return };
            lists.remove(current);
            let result = keep(ui, lists);
            {
                let mut saves = ui.saves.borrow_mut();
                saves.deleting = false;
                saves.current = 0;
                saves.off.clear();
                saves.undo = None;
            }
            ui.attempt(result.map(|()| None));
        }
        "export" => {
            let list = {
                let saves = ui.saves.borrow();
                saves.lists.as_ref().and_then(|l| l.get(saves.current)).cloned()
            };
            let Some(list) = list else { return };
            let owner = window::owner(app.window());
            std::thread::spawn(move || {
                let file = api::export_collection(owner, list);
                on_ui(move |ui| ui.attempt(file.map(|file| file.map(|file| trf("Saved to {}", &[&file])))));
            });
        }
        "save-pasted" => {
            let steps = api::parse_commands(app.get_paste().into());
            let result = if steps.is_empty() {
                Err(tr("No install or uninstall commands found in that text."))
            } else {
                add_collection(ui, &app.get_collection_name(), steps)
            };
            if result.is_ok() {
                app.set_paste(SharedString::new());
                app.set_collection_name(SharedString::new());
            }
            ui.attempt(result.map(|()| None));
        }
        "save-ticked" => {
            let steps = saved::steps_of(&ui.state.borrow().items());
            let result = add_collection(ui, &app.get_collection_name(), steps);
            if result.is_ok() {
                app.set_collection_name(SharedString::new());
            }
            ui.attempt(result.map(|()| None));
        }
        "backup" => save_backup(ui, false, false),
        "backup-tab" => save_backup(ui, false, true),
        "save-as" => save_backup(ui, true, false),
        "copy-drivers" => {
            let commands = ui.saves.borrow().commands().join("\n");
            crate::context::copy(ui, &commands);
        }
        "with-drivers" => {
            ui.saves.borrow_mut().toggle_with_drivers();
            ui.redraw();
        }
        "level" => {
            {
                let mut saves = ui.saves.borrow_mut();
                saves.level = saves.level.next();
            }
            ui.redraw();
        }
        "anyway" => {
            ui.saves.borrow_mut().anyway = true;
            ui.redraw();
        }
        "bloat" => {
            ui.saves.borrow_mut().tick_bloat();
            ui.redraw();
        }
        _ => {}
    }
}
