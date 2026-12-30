//! Settings, History, About and the leftovers list: what they show and what their controls do.

use pkgmngr_core::i18n::{tr, trf};
use std::{
    rc::Rc,
    time::{SystemTime, UNIX_EPOCH},
};

use pkgmngr_backend::{
    api::{self, Item, Pick},
    leftovers::App as Gone,
};
use pkgmngr_core::{history::Entry, Action};
use slint::{Model, ModelRc, SharedString, VecModel};

use crate::idle;
use crate::saved;
use crate::{
    history, left,
    models::show,
    on_ui, prefs, run, shell,
    state::{tool_of, Page},
    window, App, Held, Left, Past, Pref, SourceRow, Ui,
};

/// What the History page holds.
#[derive(Default)]
pub struct Log {
    /// Newest first; `None` until read.
    pub entries: Option<Vec<Entry>>,
    pub error: String,
    pub filter: usize,
    /// "Clear" was pressed once.
    pub clearing: bool,
}

fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items))
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs())
}

fn counted(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

impl Ui {
    /// Draws whichever of these pages is shown.
    pub fn pages(self: &Rc<Self>, app: &App) {
        let tab = self.state.borrow().tab;
        // The welcome screen shows the same choices as Settings.
        if tab != Page::Settings && prefs::welcoming(&self.state.borrow().settings) {
            self.settings_page(app);
        }
        match tab {
            Page::Settings => self.settings_page(app),
            Page::History => self.history_page(app),
            Page::Cleanup | Page::Collections => self.sheet_page(app),
            _ => {}
        }
    }

    fn settings_page(&self, app: &App) {
        let state = self.state.borrow();
        // The words of each choice never change, so the ones already there are kept.
        let had = app.get_prefs();
        let prefs: Vec<Pref> = prefs::ALL
            .iter()
            .enumerate()
            .map(|(at, p)| Pref {
                key: p.key.into(),
                group: tr(p.group).into(),
                title: tr(p.title).into(),
                note: tr(p.note).into(),
                options: had.row_data(at).map_or_else(|| model(p.options.iter().map(|(_, words)| SharedString::from(tr(words))).collect()), |old| old.options),
                current: prefs::chosen(&state.settings, p) as i32,
                last: prefs::ALL.get(at + 1).is_none_or(|next| !next.group.is_empty()),
            })
            .collect();
        show!(app, get_prefs, set_prefs, prefs);
        // Measured only while it can be seen.
        if state.tab == Page::Settings {
            let size = api::temp_size();
            app.set_temp_clearable(size > 0 && !self.run.borrow().active());
            let label = if size > 0 { trf("Clear temporary downloads ({})", &[&idle::bytes(size)]) } else { tr("No temporary downloads") };
            app.set_temp_label(label.into());
        }
        let until = api::updates_paused_until();
        app.set_paused(until.is_some());
        let note = match until {
            None => tr("Not paused"),
            Some(day) if state.settings.get(crate::KEEP_PAUSED).is_some_and(|k| !k.is_empty()) => {
                trf("Paused until {}, renewed at each start", &[&saved::day_text(&day)])
            }
            Some(day) => trf("Paused until {}", &[&saved::day_text(&day)]),
        };
        app.set_pause_note(note.into());
        let off = state.off_sources();
        let versions = self.versions.borrow();
        let running = self.run.borrow().active();
        let (windows, others) = grouped(
            self.sources
                .borrow()
                .iter()
                .map(|&(name, found)| {
                    let setup = prefs::setup(name).filter(|_| !found);
                    let picked = setup.is_some_and(|(id, source, _)| state.picked.iter().any(|(k, _)| *k == format!("{source}\n{id}")));
                    let note = if name == pkgmngr_core::drivers::SECURITY {
                        tr("Security updates from Windows Update")
                    } else if name == pkgmngr_core::drivers::SOURCE {
                        tr("Driver updates offered by Windows Update")
                    } else if found {
                        versions.get(name).cloned().flatten().unwrap_or_else(|| tr("Installed"))
                    } else {
                        setup.map_or_else(|| tr("Not installed"), |(_, _, how)| trf("Not installed · {}", &[&tr(how)]))
                    };
                    SourceRow {
                        name: name.into(),
                        title: match name {
                            pkgmngr_core::drivers::SOURCE => tr("Windows drivers").into(),
                            pkgmngr_core::drivers::SECURITY => tr("Security updates").into(),
                            _ => prefs::source_title(name).into(),
                        },
                        note: note.into(),
                        found,
                        on: !off.iter().any(|o| o == name),
                        setup: setup.map_or_else(String::new, |_| tr(if picked { "Press Run" } else { "Install" })).into(),
                        can_setup: !picked && !running,
                        first: false,
                        last: false,
                    }
                })
                .collect(),
        );
        show!(app, get_windows_rows, set_windows_rows, windows);
        show!(app, get_source_rows, set_source_rows, others);
    }

    fn history_page(&self, app: &App) {
        let log = self.log.borrow();
        let state = self.state.borrow();
        let running = self.run.borrow().active();
        let all = log.entries.as_deref().unwrap_or_default();
        let off = state.off_sources();
        let today = window::local(now()).0;
        let yesterday = window::local(now().saturating_sub(86400)).0;
        let mut last = String::new();
        let mut rows: Vec<Past> = all
            .iter()
            .enumerate()
            .filter(|(_, e)| history::matches(e, log.filter))
            .map(|(index, e)| {
                let (date, hour, minute) = window::local(e.time);
                let day = history::day(date, today, yesterday);
                let heading = if day == last { String::new() } else { day.clone() };
                last = day;
                let key = format!("{}\n{}", e.source, e.id);
                let picked = state.picked.iter().any(|(k, i)| *k == key && i.action == e.action);
                let retry = history::may_retry(e, all, !off.iter().any(|o| o == tool_of(&e.source)));
                Past {
                    day: heading.into(),
                    index: index as i32,
                    ok: e.ok,
                    name: e.name.as_str().into(),
                    said: history::said(e).into(),
                    time: format!("{hour:02}:{minute:02}").into(),
                    retry: if !retry {
                        String::new()
                    } else if picked {
                        tr("Press Run")
                    } else {
                        tr("Retry")
                    }
                    .into(),
                    can_retry: !picked && !running,
                    folder: e.ok && e.action == Action::Download,
                    scan: history::may_scan(e, all),
                    last: false,
                }
            })
            .collect();
        // The last row of each day closes its card.
        for at in 0..rows.len() {
            rows[at].last = rows.get(at + 1).is_none_or(|next| !next.day.is_empty());
        }
        let empty = match (&log.entries, rows.is_empty()) {
            _ if !log.error.is_empty() => log.error.clone(),
            (None, _) => tr("Reading…"),
            (Some(e), true) if e.is_empty() => tr("Nothing yet. What you install, update or remove with Run is listed here, as is an app removed another way."),
            (_, true) => tr("Nothing of this kind."),
            _ => String::new(),
        };
        show!(app, get_past_filters, set_past_filters, history::FILTERS.iter().map(|f| SharedString::from(tr(f))).collect());
        app.set_past_filter(log.filter as i32);
        app.set_can_clear_past(!all.is_empty());
        app.set_clearing_past(log.clearing);
        app.set_past_empty(empty.into());
        show!(app, get_past, set_past, rows);
    }

    pub fn read_history(&self) {
        std::thread::spawn(|| {
            let result = api::run_history();
            on_ui(move |ui| {
                {
                    let mut log = ui.log.borrow_mut();
                    match result {
                        Ok(entries) => {
                            log.entries = Some(entries);
                            log.error.clear();
                        }
                        Err(error) => log.error = error,
                    }
                }
                ui.redraw();
            });
        });
    }

    pub fn read_versions(&self) {
        std::thread::spawn(|| {
            let Ok(found) = api::versions() else { return };
            on_ui(move |ui| {
                *ui.versions.borrow_mut() = found.into_iter().collect();
                ui.redraw();
            });
        });
    }

    pub fn read_about(&self) {
        std::thread::spawn(|| {
            let data = api::data_info();
            on_ui(move |ui| {
                let Some(app) = ui.window.upgrade() else { return };
                let Some(data) = data else { return };
                let held = |name: &str, value: String| Held { name: name.into(), value: value.into() };
                let logos = if data.logos == 0 { "none".into() } else { format!("{} · {}", counted(data.logos, "logo"), left::size(data.logo_bytes)) };
                app.set_data_folder(data.path.into());
                app.set_held(model(vec![
                    held(&tr("Settings"), left::size(data.settings_bytes)),
                    held(&tr("Backups"), format!("{} · {}", counted(data.backups, &tr("app backup")), counted(data.registry_files, &tr("registry file")))),
                    held(&tr("Logos"), logos),
                ]));
            });
        });
    }

    /// The leftovers list under the terminal.
    pub fn leftovers(&self, app: &App, running: bool) {
        let gone = self.gone.borrow();
        let lines = gone.as_ref().map(left::Gone::lines).unwrap_or_default();
        show!(
            app,
            get_leftovers,
            set_leftovers,
            lines
                .into_iter()
                .map(|l| Left {
                    kind: l.kind,
                    index: l.index as i32,
                    mark: l.mark.into(),
                    tag: l.tag.into(),
                    path: l.path.into(),
                    notes: l.notes.into(),
                    folder: l.folder,
                    gone: l.gone,
                })
                .collect()
        );
        let gone = gone.as_ref();
        let count = gone.map_or(0, |g| g.picks().len());
        let busy = gone.is_some_and(|g| g.busy);
        app.set_remove_label(if busy { tr("Removing…").into() } else { trf("Remove {}", &[&count]).into() });
        app.set_can_remove(count > 0 && !busy && !running);
        app.set_leftovers_waiting(gone.is_some_and(left::Gone::waiting));
        app.set_leftovers_busy(busy);
    }
}

/// Searches for what removed apps left, off the window's thread, and lists it.
pub fn find_leftovers(apps: Vec<Gone>) {
    std::thread::spawn(move || {
        let names = apps.iter().map(|a| a.name.clone()).collect();
        let result = api::find_leftovers(apps);
        on_ui(move |ui| {
            match result {
                Ok(found) => *ui.gone.borrow_mut() = Some(left::Gone::new(found, names)),
                Err(error) => ui.run.borrow_mut().say(trf("Leftovers could not be searched: {}", &[&error])),
            }
            ui.terminal();
        });
    });
}

/// Looks for what an app removed some other way left, by the name typed.
pub fn find_leftovers_named(ui: &Rc<Ui>, text: String) {
    if ui.run.borrow().active() {
        return;
    }
    std::thread::spawn(move || {
        let name = text.clone();
        let result = api::find_leftovers_named(text);
        on_ui(move |ui| {
            match result {
                Ok(found) => *ui.gone.borrow_mut() = Some(left::Gone::new(found, vec![name])),
                Err(error) => ui.run.borrow_mut().say(trf("Leftovers could not be searched: {}", &[&error])),
            }
            ui.terminal();
        });
    });
}

pub fn chose(ui: &Rc<Ui>, key: &str, index: usize) {
    let Some(pref) = prefs::ALL.iter().find(|p| p.key == key) else { return };
    let Some((value, _)) = pref.options.get(index) else { return };
    let on = *value == "on";
    // Windows first: a choice it refused is not saved.
    let done = match key {
        "startup" => shell::autostart(on).map_err(|e| trf("Start with Windows not set: {}", &[&e])),
        "links" => api::set_links(on).map_err(|e| trf("Links not set up: {}", &[&e])),
        "debug" => {
            shell::set_debug(on);
            Ok(())
        }
        _ => Ok(()),
    };
    match done {
        Ok(()) => ui.save(key, value),
        Err(error) => ui.run.borrow_mut().say(error),
    }
    ui.run.borrow_mut().sample = match key {
        "output" => Some(run::Sample::Output),
        "commands" => Some(run::Sample::Commands),
        _ => None,
    };
    match key {
        "look" | "theme" | "material" => ui.look(),
        "keep-downloads" if !ui.run.borrow().active() && prefs::get(&ui.state.borrow().settings, key) == "week" => api::clear_temp(7),
        _ => {}
    }
    ui.redraw();
}

/// "Get started" or "Skip": the welcome screen is left, and what it held back is done.
pub fn welcomed(ui: &Rc<Ui>, start: bool) {
    let (saved, week) = {
        let mut state = ui.state.borrow_mut();
        prefs::welcomed(&mut state.settings, start);
        (api::save_settings(state.settings.clone()), prefs::get(&state.settings, "keep-downloads") == "week")
    };
    if let Err(error) = saved {
        ui.run.borrow_mut().say(trf("Settings not saved: {}", &[&error]));
    }
    if week {
        std::thread::spawn(|| api::clear_temp(7));
    }
    ui.redraw();
    ui.terminal();
}

pub fn set_source(ui: &Rc<Ui>, name: &str, on: bool) {
    if pkgmngr_core::drivers::from_windows(name) {
        ui.save(name, if on { "on" } else { "off" });
    } else {
        let off = prefs::set_source(&ui.state.borrow().off_sources(), name, on);
        ui.save("off", &off);
    }
    if !on {
        ui.state.borrow_mut().picked.retain(|(_, i)| tool_of(&i.source) != name);
    }
    ui.run.borrow_mut().changed();
    ui.redraw();
    ui.load(Page::Installed);
    ui.load(Page::Updates);
}

fn tick(ui: &Rc<Ui>, item: Item) {
    if ui.run.borrow().active() {
        return;
    }
    ui.state.borrow_mut().pick(item);
    {
        let mut run = ui.run.borrow_mut();
        run.changed();
        run.sample = None;
    }
    ui.redraw();
}

fn item(action: Action, id: &str, source: &str, name: Option<String>) -> Item {
    Item { action, id: id.into(), source: source.into(), everyone: false, name, from: String::new(), to: String::new(), reopen: false, options: None }
}

/// Ticks the command that installs a missing source; Run still does the work.
pub fn setup(ui: &Rc<Ui>, name: &str) {
    if let Some((id, source, _)) = prefs::setup(name) {
        tick(ui, item(Action::Install, id, source, None));
    }
}

fn entry(ui: &Ui, index: i32) -> Option<Entry> {
    ui.log.borrow().entries.as_ref()?.get(usize::try_from(index).ok()?).cloned()
}

pub fn retry_past(ui: &Rc<Ui>, index: i32) {
    if let Some(e) = entry(ui, index) {
        tick(ui, item(e.action, &e.id, &e.source, Some(e.name)));
    }
}

pub fn scan_past(ui: &Rc<Ui>, index: i32) {
    if let Some(e) = entry(ui, index) {
        find_leftovers(vec![Gone { id: e.id, name: e.name }]);
    }
}

pub fn clear_past(ui: &Rc<Ui>) {
    let clearing = std::mem::replace(&mut ui.log.borrow_mut().clearing, true);
    if clearing {
        ui.log.borrow_mut().clearing = false;
        if let Err(error) = api::clear_history() {
            ui.run.borrow_mut().say(error);
        }
        ui.read_history();
    }
    ui.redraw();
}

pub fn remove_leftovers(ui: &Rc<Ui>) {
    if ui.run.borrow().active() {
        return;
    }
    let picks: Vec<Pick> = {
        let mut gone = ui.gone.borrow_mut();
        let Some(gone) = gone.as_mut().filter(|g| !g.busy) else { return };
        let picks: Vec<Pick> = gone.picks().into_iter().map(|(index, path)| Pick { index, path }).collect();
        if picks.is_empty() {
            return;
        }
        gone.busy = true;
        picks
    };
    ui.terminal();
    std::thread::spawn(move || {
        let result = api::remove_leftovers(picks);
        on_ui(move |ui| {
            let failed = {
                let mut gone = ui.gone.borrow_mut();
                // Unless it was cleared or searched again meanwhile.
                let gone = gone.as_mut().filter(|g| g.busy);
                match (result, gone) {
                    (Ok(done), Some(gone)) => {
                        for (index, error) in done {
                            gone.results.insert(index, error);
                            gone.ticked.remove(&index);
                        }
                        gone.busy = false;
                        None
                    }
                    (Err(error), gone) => {
                        if let Some(gone) = gone {
                            gone.busy = false;
                        }
                        Some(error)
                    }
                    (Ok(_), None) => None,
                }
            };
            if let Some(error) = failed {
                ui.run.borrow_mut().say(error);
            }
            ui.terminal();
        });
    });
}

/// Windows' own sources go under Windows Update, below the pause; the rest make up Sources.
fn grouped(rows: Vec<SourceRow>) -> (Vec<SourceRow>, Vec<SourceRow>) {
    let (mut windows, mut others): (Vec<_>, Vec<_>) = rows.into_iter().partition(|r| pkgmngr_core::drivers::from_windows(&r.name));
    // The pause card is above the first of Windows' rows, so none of them opens the group.
    if let Some(row) = windows.last_mut() {
        row.last = true;
    }
    if let Some(row) = others.first_mut() {
        row.first = true;
    }
    if let Some(row) = others.last_mut() {
        row.last = true;
    }
    (windows, others)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_sources_join_the_windows_update_group() {
        let row = |name: &str| SourceRow { name: name.into(), ..SourceRow::default() };
        let (windows, others) = grouped(["winget", "cargo", pkgmngr_core::drivers::SOURCE, pkgmngr_core::drivers::SECURITY].map(row).to_vec());
        assert_eq!(windows.iter().map(|r| (r.first, r.last)).collect::<Vec<_>>(), [(false, false), (false, true)]);
        assert_eq!(others.iter().map(|r| (r.name.as_str(), r.first, r.last)).collect::<Vec<_>>(), [("winget", true, false), ("cargo", false, true)]);
    }
}
