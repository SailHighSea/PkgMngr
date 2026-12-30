//! Running the ticked commands, and the terminal that shows them.

use pkgmngr_core::i18n::{tr, trf};
use std::{rc::Rc, time::Instant};

use pkgmngr_backend::later::Saved;
use pkgmngr_backend::{
    api::{self, Candidate, Item},
    leftovers::App as Gone,
};
use pkgmngr_core::{developer, failure::Fix, Action};
use slint::{ComponentHandle, StyledText};

use crate::progress;
use crate::{
    jobs::{self, Job, Stage},
    models::show,
    on_ui, pages, prefs,
    state::{shortened, Page},
    term, JobView, Theme, Ui,
};

/// What a choice on Settings shows in the terminal, with nothing run.
#[derive(Clone, Copy, PartialEq)]
pub enum Sample {
    Output,
    Commands,
}

#[derive(Default)]
pub struct Run {
    running: bool,
    /// Asking which apps are open.
    checking: bool,
    /// Run was pressed once, where it asks twice.
    confirming: bool,
    /// The ticks were kept over a restart, so they are confirmed before they run.
    pub restored: bool,
    /// Waiting for the answer about open apps: their keys.
    open: Vec<String>,
    /// What that answer will run.
    asked: Vec<Item>,
    jobs: Vec<Job>,
    notes: Vec<String>,
    started: Option<Instant>,
    pub sample: Option<Sample>,
}

impl Run {
    /// Whether commands are running or about to be: ticks must not change and it must not close.
    pub fn active(&self) -> bool {
        self.running || self.checking
    }

    pub fn say(&mut self, note: String) {
        self.notes.push(note);
        // Debug can say a great deal.
        let extra = self.notes.len().saturating_sub(300);
        self.notes.drain(..extra);
    }

    /// For what a refresh would otherwise repeat.
    pub fn say_once(&mut self, note: String) {
        if !self.notes.contains(&note) {
            self.say(note);
        }
    }

    /// The ticks changed, so what was asked no longer stands.
    pub fn changed(&mut self) {
        self.confirming = false;
        self.open.clear();
    }

    pub fn clear(&mut self) {
        self.changed();
        self.restored = false;
        self.jobs.clear();
        self.notes.clear();
        self.sample = None;
    }

    /// What the last command for this GitHub app said, if it failed.
    pub fn failed(&self, id: &str) -> Option<String> {
        let job = self.jobs.iter().rev().find(|j| j.source == "github" && j.id == id)?;
        (job.stage == Stage::Fail).then(|| if job.said.is_empty() { tr("It did not finish.") } else { job.said.clone() })
    }

    /// The failed command for this GitHub app, to run again.
    pub fn retry_of(&self, id: &str) -> Option<Item> {
        let job = self.jobs.iter().rev().find(|j| j.source == "github" && j.id == id && j.stage == Stage::Fail)?;
        let (action, id, source, name) = (job.action, job.id.clone(), job.source.clone(), Some(job.name.clone()));
        Some(Item { action, id, source, everyone: false, name, from: job.from.clone(), to: job.to.clone(), reopen: false, options: None })
    }

    pub fn open_job(&mut self, index: usize) {
        if let Some(job) = self.jobs.get_mut(index) {
            job.open = !job.open;
        }
    }
}

/// Run, or Stop while commands run. An uninstall needs a second press.
pub fn press(ui: &Rc<Ui>) {
    {
        let run = ui.run.borrow();
        if run.running {
            api::stop();
            return;
        }
        if run.checking || !run.open.is_empty() {
            return;
        }
    }
    let (items, removing) = {
        let state = ui.state.borrow();
        (state.items(), state.removing())
    };
    if items.is_empty() {
        return;
    }
    if (removing || ui.run.borrow().restored) && !ui.run.borrow().confirming {
        ui.run.borrow_mut().confirming = true;
        ui.terminal();
        return;
    }
    ask_then_start(ui, items);
}

/// Starts these, asking first about any app to be updated that is open.
fn ask_then_start(ui: &Rc<Ui>, items: Vec<Item>) {
    let upgrades: Vec<Candidate> = items
        .iter()
        .filter(|i| i.action == Action::Upgrade)
        .map(|i| Candidate { id: i.id.clone(), name: i.name.clone().unwrap_or_else(|| i.id.clone()), source: i.source.clone() })
        .collect();
    if upgrades.is_empty() {
        return start(ui, items);
    }
    // An update cannot replace files in use, so open apps are asked about first.
    ui.run.borrow_mut().checking = true;
    ui.terminal();
    std::thread::spawn(move || {
        let open = api::running_apps(upgrades).unwrap_or_default();
        on_ui(move |ui| {
            ui.run.borrow_mut().checking = false;
            if open.is_empty() {
                return start(ui, items);
            }
            let mut run = ui.run.borrow_mut();
            run.open = open;
            run.asked = items;
            drop(run);
            ui.terminal();
        });
    });
}

/// Whether exactly this version is already downloaded.
pub fn is_saved(saved: &[Saved], source: &str, id: &str, version: &str) -> bool {
    saved.iter().any(|s| s.source == source && s.id == id && s.version == version)
}

/// What of the ticked updates can be fetched now and installed later.
pub fn to_download(items: &[Item], saved: &[Saved]) -> Vec<Item> {
    items
        .iter()
        .filter(|i| !is_saved(saved, &i.source, &i.id, &i.to))
        .filter(|i| matches!(i.action, Action::Upgrade | Action::Download))
        // PkgMngr updates itself its own way.
        .filter(|i| i.source == "winget" || (i.source == "github" && !pkgmngr_core::selfupdate::is_self(&i.id)))
        .map(|i| Item { action: Action::Download, everyone: false, reopen: false, ..i.clone() })
        .collect()
}

/// The terminal's Download button: fetches them at once and installs nothing.
pub fn download(ui: &Rc<Ui>) {
    if ui.run.borrow().active() || ui.offline.get() {
        return;
    }
    let items = to_download(&ui.state.borrow().items(), &api::saved_downloads());
    if !items.is_empty() {
        start(ui, items);
    }
}

/// Ticks one command and runs only it: "Update now" and a row's Retry.
pub fn one(ui: &Rc<Ui>, item: Item) {
    if ui.run.borrow().active() {
        return;
    }
    ui.state.borrow_mut().pick(item.clone());
    ask_then_start(ui, vec![item]);
}

/// The answer about open apps.
pub fn answer(ui: &Rc<Ui>, reopen: bool) {
    let open = std::mem::take(&mut ui.run.borrow_mut().open);
    let mut items = std::mem::take(&mut ui.run.borrow_mut().asked);
    for item in &mut items {
        item.reopen = reopen && item.action == Action::Upgrade && open.contains(&item.id);
    }
    start(ui, items);
}

fn start(ui: &Rc<Ui>, items: Vec<Item>) {
    let lines = match api::preview(items.clone()) {
        Ok(lines) => lines,
        Err(error) => {
            ui.run.borrow_mut().say(error);
            ui.terminal();
            return;
        }
    };
    *ui.gone.borrow_mut() = None;
    {
        let mut run = ui.run.borrow_mut();
        run.changed();
        run.restored = false;
        run.sample = None;
        run.running = true;
        run.started = Some(Instant::now());
        run.jobs = items
            .iter()
            .zip(lines)
            .map(|(i, line)| {
                let name = i.name.as_deref().unwrap_or(&i.id);
                Job::new(&i.id, &i.source, name, i.action, &i.from, &i.to, line)
            })
            .collect();
    }
    ui.redraw();
    std::thread::spawn(move || {
        let removed: Vec<Gone> = items
            .iter()
            .filter(|i| i.action == Action::Uninstall && !developer(&i.source))
            .map(|i| Gone { id: i.id.clone(), name: i.name.clone().unwrap_or_else(|| i.id.clone()) })
            .collect();
        // Afterwards Windows no longer says where a program was.
        if !removed.is_empty() {
            let apps = removed.iter().map(|a| Gone { id: a.id.clone(), name: a.name.clone() }).collect();
            drop(api::note_places(apps));
        }
        let result = api::execute(items, &|event| {
            on_ui(move |ui| {
                if let Some(job) = ui.run.borrow_mut().jobs.get_mut(event.index) {
                    job.take(event.kind, event.text, event.summary, event.advice);
                }
                ui.terminal();
            });
        });
        on_ui(move |ui| {
            let done: Vec<String> = {
                let mut run = ui.run.borrow_mut();
                run.running = false;
                if let Err(error) = result {
                    run.say(error);
                }
                run.jobs.iter().filter(|j| j.stage == Stage::Ok).map(|j| j.key.clone()).collect()
            };
            // What failed stays ticked.
            ui.state.borrow_mut().picked.retain(|(k, _)| !done.contains(k));
            if ui.offline.get() {
                let updated: Vec<(String, String)> = {
                    let run = ui.run.borrow();
                    run.jobs.iter().filter(|j| j.stage == Stage::Ok && j.action == Action::Upgrade).map(|j| (j.source.clone(), j.id.clone())).collect()
                };
                if let Some(rows) = ui.state.borrow_mut().list_mut(Page::Updates).and_then(|l| l.rows.as_mut()) {
                    rows.retain(|p| !updated.iter().any(|(source, id)| *source == p.source && *id == p.id));
                }
            }
            let gone: Vec<Gone> = {
                let run = ui.run.borrow();
                removed.into_iter().filter(|a| run.jobs.iter().any(|j| j.id == a.id && j.stage == Stage::Ok)).collect()
            };
            if !gone.is_empty() {
                pages::find_leftovers(gone);
            }
            ui.redraw();
            ui.read_history();
            ui.load(Page::Installed);
            ui.load(Page::Updates);
        });
    });
}

/// What the button under a failed command says; empty for no button.
fn retry_label(fix: Option<Fix>, admin: bool) -> String {
    match fix {
        Some(Fix::Everyone) if admin => tr("Retry for everyone"),
        Some(Fix::Everyone) => tr("Retry for everyone as admin"),
        Some(Fix::Admin) if !admin => tr("Retry as admin"),
        // Already administrator, so that was not the trouble.
        Some(Fix::Admin) | None => String::new(),
    }
}

#[derive(Debug, PartialEq)]
enum Next {
    /// Start again elevated; the tick goes with it, and Run asks first.
    Elevate,
    Run,
    /// Ticked only: a removal is confirmed with Run.
    Wait,
}

fn after_retry(action: Action, admin: bool) -> Next {
    match action {
        _ if !admin => Next::Elevate,
        Action::Uninstall => Next::Wait,
        _ => Next::Run,
    }
}

/// Runs a failed command again, as its advice says to.
pub fn retry(ui: &Rc<Ui>, index: usize) {
    let item = {
        let run = ui.run.borrow();
        if run.active() {
            return;
        }
        let Some(job) = run.jobs.get(index) else { return };
        Item {
            action: job.action,
            id: job.id.clone(),
            source: job.source.clone(),
            everyone: job.advice.as_ref().is_some_and(|a| a.fix == Some(Fix::Everyone)),
            name: Some(job.name.clone()),
            from: job.from.clone(),
            to: job.to.clone(),
            reopen: false,
            options: None,
        }
    };
    match after_retry(item.action, api::is_admin()) {
        Next::Run => one(ui, item),
        next => {
            ui.state.borrow_mut().pick(item);
            ui.redraw();
            if next == Next::Elevate {
                if let Some(app) = ui.window.upgrade() {
                    app.invoke_restart_admin();
                }
            }
        }
    }
}

fn view(job: &Job, number: usize, style: i32, admin: bool, running: bool) -> JobView {
    let mark = match job.stage {
        Stage::Wait => number.to_string(),
        Stage::Run => "↓".into(),
        Stage::Ok => "✓".into(),
        Stage::Fail => "!".into(),
    };
    let detailed = matches!(job.stage, Stage::Run | Stage::Fail);
    let (title, sub, right) = match style {
        0 => (
            job.name.clone(),
            if detailed { job.describe() } else { job.versions() },
            match job.stage {
                Stage::Ok => job.duration(),
                Stage::Wait => "waiting".into(),
                _ => String::new(),
            },
        ),
        1 => (job.name.clone(), String::new(), job.describe()),
        _ => (format!("› {} {}", job.verb(), job.name), String::new(), String::new()),
    };
    let steps = job.summary.as_ref().map(|s| s.steps.join(" · ")).unwrap_or_default();
    let last = match job.stage {
        Stage::Ok => format!("✓ {}", job.describe()),
        Stage::Fail => format!("! {}", job.describe()),
        _ => job.describe(),
    };
    let summary = job.summary.as_ref().filter(|_| job.stage == Stage::Ok);
    let note = match (&job.advice, summary) {
        (Some(advice), _) if job.stage == Stage::Fail => tr(advice.text),
        (_, Some(s)) if s.reboot => tr("Restart Windows to finish"),
        (_, Some(s)) if s.restart && !developer(&job.source) => tr("Restart the app to finish the update. It stays in Updates until then."),
        _ => String::new(),
    };
    let fix = job.advice.as_ref().filter(|_| job.stage == Stage::Fail && !running).and_then(|a| a.fix);
    let retry = retry_label(fix, admin);
    JobView {
        mark: mark.into(),
        stage: job.stage as i32,
        title: title.into(),
        sub: sub.into(),
        right: right.into(),
        steps: steps.into(),
        last: last.into(),
        bar: job.percent().map(|p| jobs::bar(p, 30)).unwrap_or_default().into(),
        raw: if job.open { job.raw() } else { String::new() }.into(),
        note: note.into(),
        retry: retry.into(),
    }
}

const SAMPLE_COMMANDS: [&str; 2] = [
    "winget upgrade --exact --id Sample.Editor --source winget --accept-package-agreements --accept-source-agreements --disable-interactivity",
    "winget upgrade --exact --id Sample.Player --source winget --accept-package-agreements --accept-source-agreements --disable-interactivity",
];

impl Ui {
    /// The terminal and the Run button, from what is ticked and what has run.
    pub fn terminal(&self) {
        let Some(app) = self.window.upgrade() else { return };
        let theme = app.global::<Theme>();
        let ink = term::ink(theme.get_dark(), theme.get_terminal());
        let run = self.run.borrow();
        let state = self.state.borrow();
        let items = state.items();
        let short = prefs::get(&state.settings, "commands") == "short";
        let style = match prefs::get(&state.settings, "output") {
            "cards" => 0,
            "list" => 1,
            "tidy" => 2,
            _ => 3,
        };
        let command = |line: &str| term::command(&if short { shortened(line) } else { line.to_string() }, ink);
        let sample = run.sample.filter(|_| state.tab == Page::Settings && !run.running);
        let samples = if sample == Some(Sample::Output) { jobs::samples() } else { Vec::new() };
        let shown: &[Job] = if sample.is_some() { &samples } else { &run.jobs };
        let mut lines: Vec<String> = Vec::new();

        if sample.is_some() {
            lines.push(term::tinted(ink.muted, &tr("Sample: nothing is run.")));
        } else {
            lines.extend(run.notes.iter().map(|n| term::tinted(ink.fail, n)));
        }
        if sample == Some(Sample::Commands) {
            lines.extend(SAMPLE_COMMANDS.iter().map(|l| command(l)));
        }
        // The full log is all text; the other styles draw each command as a block.
        if style == 3 {
            for job in shown {
                lines.push(command(&job.line));
                lines.extend(job.screen.lines().map(term::escape));
                if matches!(job.stage, Stage::Ok | Stage::Fail) {
                    let (mark, colour) = if job.stage == Stage::Ok { ("✓", ink.ok) } else { ("!", ink.fail) };
                    lines.push(term::tinted(colour, &format!("{mark} {}", job.said)));
                }
                if let Some(advice) = &job.advice {
                    lines.push(term::tinted(ink.fail, &tr(advice.text)));
                }
                lines.push(String::new());
            }
        }
        let mut command_text = String::new();
        if sample.is_none() && !run.running && !items.is_empty() {
            match api::preview(items.clone()) {
                Ok(preview) => {
                    command_text = preview.join(" ; ");
                    lines.extend(preview.iter().map(|l| command(l)));
                }
                Err(error) => lines.push(term::tinted(ink.fail, &error)),
            }
        }
        if let Some(log) = self.backup.borrow().as_ref() {
            lines.extend(log.lines(ink));
        }
        let backing_up = self.backup.borrow().as_ref().is_some_and(|l| l.running());
        // Anything to show takes the place of the prompt under the facts.
        let picking = !lines.is_empty() || !shown.is_empty() || self.gone.borrow().is_some();
        let markdown = term::block(&lines);
        app.set_terminal(StyledText::from_markdown(&markdown).unwrap_or_else(|_| StyledText::from_plain_text(&markdown)));

        let admin = api::is_admin();
        let blocks: Vec<JobView> =
            if style == 3 { Vec::new() } else { shown.iter().enumerate().map(|(i, j)| view(j, i + 1, style, admin, run.running)).collect() };
        show!(app, get_jobs, set_jobs, blocks);
        app.set_job_style(style);
        let seconds = run.started.map_or(0, |s| s.elapsed().as_secs());
        app.set_total(if run.running { jobs::total(&run.jobs, seconds) } else { String::new() }.into());
        self.leftovers(&app, run.running);

        let count = items.len();
        // The Run button is Stop for a backup too.
        app.set_running(run.running || backing_up);
        app.set_can_run(run.running || backing_up || (count > 0 && !run.checking && run.open.is_empty()));
        app.set_can_clear(
            !run.running
                && (count > 0
                    || !run.jobs.is_empty()
                    || !run.notes.is_empty()
                    || (self.backup.borrow().is_some() && !backing_up)
                    || self.gone.borrow().is_some()),
        );
        app.set_can_download(!run.running && !run.checking && !self.offline.get() && !to_download(&items, &api::saved_downloads()).is_empty());
        app.set_picking(picking);
        app.set_command(command_text.into());
        let size = self.screen.borrow().picked_size(&state);
        let done = run.jobs.iter().filter(|j| matches!(j.stage, Stage::Ok | Stage::Fail)).count();
        app.set_ticked(
            if run.running { format!("Running {}:{:02} · {done} done", seconds / 60, seconds % 60) } else { format!("{count} selected{size}") }.into(),
        );
        app.set_run_label(
            if run.running || backing_up {
                tr("Stop").to_string()
            } else if run.checking {
                tr("Checking…")
            } else if run.confirming && state.removing() {
                trf("Confirm uninstall ({})", &[&count])
            } else if run.confirming {
                trf("Confirm run ({})", &[&count])
            } else {
                tr("Run")
            }
            .into(),
        );
        let names: Vec<String> = items.iter().filter(|i| run.open.contains(&i.id)).map(|i| i.name.clone().unwrap_or_else(|| i.id.clone())).collect();
        app.set_open_apps(names.join(", ").into());
        // The status bar: what is running and how far it is.
        let backup = self.backup.borrow();
        let (word, gauge) = match backup.as_ref().and_then(|l| l.status()) {
            Some(status) => status,
            None if run.running => (trf("Running {}/{}", &[&done, &run.jobs.len()]), progress::bar(done, run.jobs.len(), 12)),
            None => Default::default(),
        };
        app.set_working(word.to_uppercase().into());
        app.set_working_bar(gauge.into());
        app.set_backup_folder(backup.as_ref().is_some_and(|l| l.file().is_some()));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn what_is_downloaded_is_not_offered_again() {
        use super::*;
        let item = |to: &str| Item {
            action: Action::Upgrade,
            id: "o/r".into(),
            source: "github".into(),
            everyone: false,
            name: None,
            from: "1".into(),
            to: to.into(),
            reopen: false,
            options: None,
        };
        let saved =
            [Saved { source: "github".into(), id: "o/r".into(), name: "r".into(), version: "2".into(), file: "r.zip".into(), size: 1, sha256: String::new() }];
        assert!(to_download(&[item("2")], &saved).is_empty());
        assert_eq!(to_download(&[item("3")], &saved).len(), 1, "a later version is fetched");
    }

    use super::*;

    #[test]
    fn the_retry_button_does_what_it_says() {
        assert_eq!(after_retry(Action::Upgrade, false), Next::Elevate);
        assert_eq!(after_retry(Action::Upgrade, true), Next::Run);
        assert_eq!(after_retry(Action::Uninstall, true), Next::Wait);
        assert_eq!(retry_label(Some(Fix::Everyone), false), "Retry for everyone as admin");
        assert_eq!(retry_label(Some(Fix::Everyone), true), "Retry for everyone");
        assert_eq!(retry_label(Some(Fix::Admin), false), "Retry as admin");
        assert_eq!(retry_label(Some(Fix::Admin), true), "");
        assert_eq!(retry_label(None, false), "");
    }
}
