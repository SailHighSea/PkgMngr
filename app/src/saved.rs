//! The Collections tab: saved app lists, a backup before reinstalling Windows, and putting
//! things back afterwards. It only ever ticks packages; Run does the work. No Slint here.

use pkgmngr_core::i18n::{tr, trf};
use std::collections::{BTreeMap, BTreeSet, HashSet};

use pkgmngr_backend::{
    api::{Item, Saved},
    collections::{Backup, Collection},
};
use pkgmngr_core::{
    backup::{App, Comparison, Info, Step},
    developer, Action, Package,
};

use crate::sheet::{self, Act, Line};

pub const VIEWS: [&str; 3] = ["Collections", "Back up", "Restore"];
const FILTERS: [&str; 5] = ["All", "Missing", "Extra", "Bloat", "Already here"];

/// The groups of a collection, what still needs doing first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Group {
    Missing,
    Drop,
    Here,
    Gone,
    All,
}

impl Group {
    fn title(self) -> String {
        match self {
            Group::Missing => tr("Not on this PC"),
            Group::Drop => tr("To remove"),
            Group::Here => tr("Installed"),
            Group::Gone => tr("Already removed"),
            Group::All => tr("Apps"),
        }
    }
}

/// An app just taken out of a collection.
pub struct Undo {
    pub list: usize,
    pub at: usize,
    pub step: Step,
}

/// The app to back up, and how Windows sees it.
pub struct Kept {
    pub app: App,
    pub info: Info,
}

#[derive(Default)]
pub struct Saves {
    pub view: usize,
    /// `None` until read; stays so when the file cannot be read, and then nothing is saved.
    pub lists: Option<Vec<Collection>>,
    pub current: usize,
    /// Unticked lines of the collection shown.
    pub off: BTreeSet<usize>,
    folded: BTreeSet<Group>,
    pub undo: Option<Undo>,
    pub pasting: bool,
    /// "Delete" was pressed once.
    pub deleting: bool,

    /// `None` until the installed apps are sorted.
    pub kept: Option<Vec<Kept>>,
    system: bool,
    left_out: HashSet<String>,
    /// Back up even though the list may lack apps.
    pub anyway: bool,

    /// `None` until listed.
    pub backups: Option<Vec<Saved>>,
    pub opened: Option<(String, Backup)>,
    pub compared: Option<Comparison>,
    filter: usize,
    not_install: HashSet<String>,
    remove: HashSet<String>,
    pub confirm: Option<String>,

    pub note: String,
    pub error: String,
}

/// What a press asks the window to do; the rest is done here.
#[derive(Debug, PartialEq)]
pub enum Ask {
    Nothing,
    /// Put these in the terminal, in place of the ticks; the number were already done.
    Tick(Vec<(Action, App)>, usize),
    Open(String),
    Show(String),
    Delete(String),
    Choose,
}

/// What is installed, and whether every source has answered.
#[derive(Clone, Copy)]
pub struct Here<'a> {
    pub rows: &'a [Package],
    pub known: bool,
}

/// A Store package shows as `MSIX\Name_version_…`; a pasted command names it `Name`.
pub fn on_this_pc<'a>(app: &App, rows: &'a [Package]) -> Option<&'a Package> {
    let same = |p: &Package| p.id.eq_ignore_ascii_case(&app.id);
    rows.iter().find(|p| {
        // A pip or npm package is only itself, whatever else shares its name.
        if developer(&p.source) || developer(&app.source) {
            return p.source == app.source && same(p);
        }
        same(p) || p.id.to_lowercase().starts_with(&format!("msix\\{}_", app.id.to_lowercase())) || (app.name != app.id && p.name == app.name)
    })
}

/// The ticked packages, as the steps of a collection.
pub fn steps_of(items: &[Item]) -> Vec<Step> {
    items
        .iter()
        .map(|i| Step {
            action: if i.action == Action::Uninstall { "uninstall" } else { "install" }.into(),
            app: App { id: i.id.clone(), source: i.source.clone(), name: i.name.clone().unwrap_or_else(|| i.id.clone()) },
        })
        .collect()
}

/// A name no other collection has.
pub fn unique(lists: &[Collection], wanted: &str) -> String {
    let wanted = if wanted.trim().is_empty() { tr("My collection") } else { wanted.trim().to_string() };
    let wanted = wanted.as_str();
    let taken = |name: &str| lists.iter().any(|c| c.name == name);
    if !taken(wanted) {
        return wanted.into();
    }
    (2..).map(|n| format!("{wanted} {n}")).find(|name| !taken(name)).unwrap_or_default()
}

/// Ticks go by position, so the lines after a removed or returned one move with it.
fn shifted(off: &BTreeSet<usize>, from: usize, removed: bool) -> BTreeSet<usize> {
    off.iter()
        .filter(|&&i| !removed || i != from)
        .map(|&i| {
            if i < from {
                i
            } else if removed {
                i - 1
            } else {
                i + 1
            }
        })
        .collect()
}

fn line(kind: i32, index: usize, app: &App) -> Line {
    Line { kind, index, text: app.name.clone(), app: Some(app.id.clone()), enabled: true, ..Line::default() }
}

impl Saves {
    pub fn show(&mut self, view: usize) {
        self.view = view;
        self.note.clear();
        self.error.clear();
        self.deleting = false;
        // What is installed may have changed.
        self.kept = None;
        self.backups = None;
        self.confirm = None;
    }

    fn list(&self) -> Option<&Collection> {
        self.lists.as_ref()?.get(self.current)
    }

    fn grouped(&self, here: Here) -> Vec<(Group, usize, &Step)> {
        let Some(list) = self.list() else { return Vec::new() };
        let mut rows: Vec<_> = list
            .items
            .iter()
            .enumerate()
            .map(|(index, step)| {
                let found = on_this_pc(&step.app, here.rows).is_some();
                let group = match (here.known, step.action.as_str(), found) {
                    (false, ..) => Group::All,
                    (_, "install", true) => Group::Here,
                    (_, "install", false) => Group::Missing,
                    (_, _, true) => Group::Drop,
                    (_, _, false) => Group::Gone,
                };
                (group, index, step)
            })
            .collect();
        rows.sort_by_key(|(group, index, _)| (*group, *index));
        rows
    }

    pub fn chips(&self) -> Vec<(String, bool, bool)> {
        match self.view {
            0 => {
                let Some(lists) = &self.lists else { return Vec::new() };
                let mut chips: Vec<_> =
                    lists.iter().enumerate().map(|(i, c)| (format!("{} {}", c.name, c.items.len()), i == self.current && !self.pasting, false)).collect();
                chips.push(("+ New".into(), self.pasting, true));
                chips.push((tr("Import…"), false, true));
                chips
            }
            1 => {
                let Some(kept) = &self.kept else { return Vec::new() };
                let count = |system: bool| kept.iter().filter(|k| (k.info.group == "system") == system).count();
                vec![(trf("My apps {}", &[&count(false)]), !self.system, false), (trf("Windows and maker apps {}", &[&count(true)]), self.system, false)]
            }
            _ => {
                if self.opened.is_none() || self.compared.is_none() {
                    return Vec::new();
                }
                let rows = self.restore_rows();
                FILTERS
                    .iter()
                    .enumerate()
                    .map(|(i, name)| (format!("{} {}", tr(name), rows.iter().filter(|r| r.matches(i)).count()), i == self.filter, false))
                    .collect()
            }
        }
    }

    pub fn chose_chip(&mut self, index: usize) -> bool {
        match self.view {
            0 => {
                let count = self.lists.as_ref().map_or(0, Vec::len);
                self.deleting = false;
                if index > count {
                    return true; // Import
                }
                self.pasting = index == count;
                if index < count {
                    self.current = index;
                    self.off.clear();
                    self.undo = None;
                }
            }
            1 => self.system = index == 1,
            _ => self.filter = index,
        }
        false
    }

    pub fn choosers(&self) -> bool {
        match self.view {
            0 => !self.pasting && self.list().is_some_and(|l| !l.items.is_empty()),
            1 => self.kept.is_some(),
            _ => self.compared.is_some() && self.restore_rows().iter().any(|r| r.matches(self.filter) && r.verb.is_some()),
        }
    }

    pub fn select_all(&mut self, on: bool) {
        match self.view {
            0 => {
                let count = self.list().map_or(0, |l| l.items.len());
                self.off = if on { BTreeSet::new() } else { (0..count).collect() };
            }
            1 => {
                let shown: Vec<String> = self.shown_kept().map(|k| k.app.id.clone()).collect();
                for id in shown {
                    if on {
                        self.left_out.remove(&id);
                    } else {
                        self.left_out.insert(id);
                    }
                }
            }
            _ => {
                let rows: Vec<(String, bool, bool)> = self
                    .restore_rows()
                    .iter()
                    .filter(|r| r.matches(self.filter) && r.verb.is_some())
                    .map(|r| (r.app.id.clone(), r.kind == Kind::Extra, r.hardware))
                    .collect();
                for (id, extra, hardware) in rows {
                    // Hardware's own software is only ever ticked one at a time.
                    if !(on && hardware) {
                        self.set(&id, extra, on);
                    }
                }
            }
        }
    }

    fn set(&mut self, id: &str, extra: bool, on: bool) {
        match (extra, on) {
            (true, true) => self.remove.insert(id.into()),
            (true, false) => self.remove.remove(id),
            (false, true) => self.not_install.remove(id),
            (false, false) => self.not_install.insert(id.into()),
        };
    }

    /// The line under the page's title.
    pub fn status(&self) -> String {
        match self.view {
            0 => self.lists.as_ref().map_or_else(String::new, |l| sheet::many(l.len(), "collection")),
            1 => self.kept.as_ref().map_or_else(String::new, |k| trf("{} of {} picked", &[&self.chosen().len(), &sheet::many(k.len(), "app")])),
            _ => match (&self.opened, &self.backups) {
                (Some((_, backup)), _) => trf("{} in this backup", &[&sheet::many(backup.apps.len(), "app")]),
                (None, Some(saved)) => sheet::many(saved.len(), "backup"),
                _ => String::new(),
            },
        }
    }

    pub fn lines(&self, here: Here) -> Vec<Line> {
        match self.view {
            0 => self.collection_lines(here),
            1 => self
                .shown_kept()
                .map(|k| {
                    let index = self.kept.iter().flatten().position(|o| o.app.id == k.app.id).unwrap_or(0);
                    let sub = if k.app.source.is_empty() { tr("install by hand") } else { k.app.source.clone() };
                    Line { sub, tick: i32::from(!self.left_out.contains(&k.app.id)), ..line(6, index, &k.app) }
                })
                .collect(),
            _ => self.restore_lines(here),
        }
    }

    fn collection_lines(&self, here: Here) -> Vec<Line> {
        if self.lists.is_none() {
            let text = if self.error.is_empty() { tr("Reading…") } else { tr("Your collections could not be read, so nothing is changed.") };
            return vec![sheet::remark(text)];
        }
        let Some(list) = self.list() else { return Vec::new() };
        if list.items.is_empty() {
            return vec![sheet::remark(tr("No apps in this collection. Tick packages, then use + New to save them."))];
        }
        let rows = self.grouped(here);
        let mut lines = Vec::new();
        let mut last = None;
        for (group, index, step) in &rows {
            if last != Some(*group) {
                last = Some(*group);
                let count = rows.iter().filter(|r| r.0 == *group).count();
                lines.push(Line {
                    kind: 4,
                    index: *group as usize,
                    text: format!("{} · {count}", group.title()),
                    open: !self.folded.contains(group),
                    ..Line::default()
                });
            }
            if self.folded.contains(group) {
                continue;
            }
            // What is installed gives the better name and picture.
            let found = on_this_pc(&step.app, here.rows);
            let app = found.map_or_else(|| step.app.clone(), |p| App { id: p.id.clone(), source: p.source.clone(), name: p.name.clone() });
            let sub = if step.app.source.is_empty() { tr("by hand") } else { step.app.source.clone() };
            lines.push(Line { sub, tick: i32::from(!self.off.contains(index)), ..line(5, *index, &app) });
        }
        lines
    }

    fn shown_kept(&self) -> impl Iterator<Item = &Kept> {
        self.kept.iter().flatten().filter(|k| (k.info.group == "system") == self.system)
    }

    /// What the backup will hold.
    pub fn chosen(&self) -> Vec<App> {
        self.kept.iter().flatten().filter(|k| !self.left_out.contains(&k.app.id)).map(|k| k.app.clone()).collect()
    }

    /// The installed apps sorted into the two groups. Some are installed twice, for 32 and
    /// 64 bit, and are listed once.
    pub fn sorted(&mut self, apps: Vec<App>, info: Vec<Option<Info>>) {
        let mut seen = HashSet::new();
        let mut kept: Vec<Kept> =
            apps.into_iter().zip(info).filter_map(|(app, info)| Some(Kept { app, info: info? })).filter(|k| seen.insert(k.app.id.clone())).collect();
        kept.sort_by_key(|k| k.app.name.to_lowercase());
        self.kept = Some(kept);
    }

    fn restore_rows(&self) -> Vec<RestoreRow> {
        let (Some((_, backup)), Some(compared)) = (&self.opened, &self.compared) else { return Vec::new() };
        let missing: HashSet<&str> = compared.install.iter().chain(&compared.by_hand).map(|a| a.id.as_str()).collect();
        let row = |app: &App, kind, note: &str, verb| RestoreRow { app: app.clone(), kind, note: note.into(), verb, bloat: false, hardware: false };
        let mut rows: Vec<RestoreRow> = Vec::new();
        rows.extend(compared.install.iter().map(|a| row(a, Kind::Missing, &tr("in backup, not on this PC"), Some(tr("Install")))));
        rows.extend(compared.by_hand.iter().map(|a| row(a, Kind::Missing, &tr("in backup, install by hand"), None)));
        rows.extend(compared.extras.iter().map(|(a, info)| {
            let why = match info.needed {
                Some("windows") => tr("needed by Windows"),
                Some("hardware") => tr("needed by hardware"),
                _ if info.bloat => tr("usual bloat"),
                _ => String::new(),
            };
            let note = if why.is_empty() { tr("not in backup") } else { trf("not in backup · {}", &[&why]) };
            let remove = tr("Remove");
            let verb = (info.needed != Some("windows")).then_some(remove);
            RestoreRow { bloat: info.bloat, hardware: info.needed.is_some(), ..row(a, Kind::Extra, &note, verb) }
        }));
        rows.extend(backup.apps.iter().filter(|a| !missing.contains(a.id.as_str())).map(|a| row(a, Kind::Here, &tr("already here"), None)));
        rows
    }

    fn on(&self, row: &RestoreRow) -> bool {
        match row.kind {
            Kind::Missing => !self.not_install.contains(&row.app.id),
            _ => self.remove.contains(&row.app.id),
        }
    }

    /// What tr("Add to terminal") on Restore would tick.
    fn restoring(&self) -> Vec<(Action, App)> {
        self.restore_rows()
            .into_iter()
            .filter(|r| r.verb.is_some() && self.on(r))
            .map(|r| (if r.kind == Kind::Missing { Action::Install } else { Action::Uninstall }, r.app))
            .collect()
    }

    fn restore_lines(&self, here: Here) -> Vec<Line> {
        let card =
            |index, text: String, sub: String, icon, act: &str| Line { kind: 7, index, text, sub, icon, act: act.into(), enabled: true, ..Line::default() };
        let Some((file, backup)) = &self.opened else {
            let mut lines = vec![sheet::remark(tr("After reinstalling Windows, open your backup to put your apps back and to see what came extra."))];
            match &self.backups {
                None => lines.push(sheet::remark(tr("Looking for backups…"))),
                Some(saved) if saved.is_empty() => lines.push(sheet::remark(tr("No backup in PkgMngrData yet. Make one under Back up, or choose a file."))),
                Some(saved) => lines.extend(saved.iter().enumerate().map(|(i, b)| {
                    let day = day_text(&b.created);
                    if self.confirm.as_ref() == Some(&b.name) {
                        return card(i, trf("Delete the {} backup?", &[&day]), tr("It goes to the Recycle Bin."), "trash", "confirm");
                    }
                    let missing = match b.missing {
                        None => String::new(),
                        Some(0) => tr(" · all on this PC"),
                        Some(n) => trf(" · {} missing on this PC", &[&n]),
                    };
                    Line { latest: i == 0, ..card(i, day, format!("{}{missing}", sheet::many(b.apps, "app")), "restore", "backup") }
                })),
            }
            lines.push(card(0, tr("Choose a backup file…"), tr("One you saved somewhere else"), "file", "file"));
            return lines;
        };
        let head = card(0, day_text(&backup.created), format!("{} · {file}", sheet::many(backup.apps.len(), "app")), "restore", "back");
        if !here.known || self.compared.is_none() {
            return vec![head, sheet::remark(tr("Waiting for the list of installed apps…"))];
        }
        let rows = self.restore_rows();
        let mut lines = vec![head];
        lines.extend(rows.iter().enumerate().filter(|(_, r)| r.matches(self.filter)).map(|(i, r)| {
            let act = match r.verb.as_deref() {
                Some(verb) if self.on(r) => format!("✓ {verb}"),
                Some(verb) => verb.into(),
                None if r.kind == Kind::Missing => tr("by hand"),
                None => "kept".into(),
            };
            Line { sub: r.note.clone(), act, act_on: r.verb.is_some() && self.on(r), enabled: r.verb.is_some(), ..line(8, i, &r.app) }
        }));
        if lines.len() == 1 {
            lines.push(sheet::remark(tr("Nothing here.")));
        }
        lines
    }

    pub fn hint(&self) -> String {
        match self.view {
            1 if self.kept.is_some() => {
                "Apps marked “install by hand” are remembered, but no package manager can install them. Keep a copy of the file off the Windows drive, \
                 or it goes with the reinstall."
                    .into()
            }
            2 if self.opened.is_some() && self.compared.is_some() => {
                let adds = self.restoring().iter().filter(|(a, _)| *a == Action::Install).count();
                trf("{} to install · {} to remove", &[&adds, &(self.restoring().len() - adds)])
            }
            _ => String::new(),
        }
    }

    /// `missing` is why the installed list may lack apps.
    pub fn acts(&self, here: Here, missing: &str) -> Vec<Act> {
        match self.view {
            0 => {
                if self.pasting || self.list().is_none() {
                    return Vec::new();
                }
                let chosen = self.list().is_some_and(|l| (0..l.items.len()).any(|i| !self.off.contains(&i)));
                let mut acts = Vec::new();
                if let Some(undo) = self.undo.as_ref().filter(|u| u.list == self.current) {
                    acts.push(sheet::act("undo", trf("Undo removing {}", &[&undo.step.app.name]), "", false, true));
                }
                acts.push(sheet::act("add", tr("Add to terminal"), "", true, chosen && here.known));
                acts.push(sheet::act("export", "", "export", false, true));
                let delete = if self.deleting { tr("Confirm delete") } else { String::new() };
                acts.push(Act { danger: self.deleting, ..sheet::act("delete", &delete, if self.deleting { "" } else { "trash" }, false, true) });
                acts
            }
            1 => {
                if self.kept.is_none() {
                    return Vec::new();
                }
                let count = self.chosen().len();
                // A source that failed has its apps missing, which a backup must not do quietly.
                let held = !missing.is_empty() && !self.anyway;
                let main = if held {
                    sheet::act("anyway", trf("Back up {} anyway…", &[&count]), "", false, count > 0)
                } else {
                    sheet::act("backup", trf("Back up {}", &[&count]), "", true, count > 0)
                };
                vec![main, sheet::act("save-as", "", "saveAs", false, count > 0 && !held)]
            }
            _ => {
                if self.opened.is_none() || self.compared.is_none() {
                    return Vec::new();
                }
                let mut acts = vec![sheet::act("add", tr("Add to terminal"), "", true, !self.restoring().is_empty())];
                if self.compared.as_ref().is_some_and(|c| c.extras.iter().any(|(_, i)| i.bloat && i.needed != Some("windows"))) {
                    acts.push(sheet::act("bloat", "", "bloat", false, true));
                }
                acts
            }
        }
    }

    pub fn tick(&mut self, index: usize) {
        match self.view {
            0 => {
                if !self.off.remove(&index) {
                    self.off.insert(index);
                }
            }
            1 => {
                let Some(id) = self.kept.as_ref().and_then(|k| k.get(index)).map(|k| k.app.id.clone()) else { return };
                if !self.left_out.remove(&id) {
                    self.left_out.insert(id);
                }
            }
            _ => {}
        }
    }

    /// A press on a line. "remove" needs the lists saved, so it is left to the window.
    pub fn press(&mut self, index: usize, what: &str) -> Ask {
        let name = self.backups.as_ref().and_then(|b| b.get(index)).map(|b| b.name.clone());
        match what {
            "fold" => {
                if let Some(group) = [Group::Missing, Group::Drop, Group::Here, Group::Gone, Group::All].get(index) {
                    if !self.folded.remove(group) {
                        self.folded.insert(*group);
                    }
                }
            }
            "act" => {
                if let Some(row) = self.restore_rows().get(index).filter(|r| r.verb.is_some()) {
                    let (id, extra, on) = (row.app.id.clone(), row.kind == Kind::Extra, self.on(row));
                    self.set(&id, extra, !on);
                }
            }
            "open" => return name.map_or(Ask::Nothing, Ask::Open),
            "show" => return name.map_or(Ask::Nothing, Ask::Show),
            "delete" => self.confirm = name,
            "keep" => self.confirm = None,
            "confirm" => return self.confirm.take().map_or(Ask::Nothing, Ask::Delete),
            "file" => return Ask::Choose,
            "back" => {
                self.opened = None;
                self.compared = None;
                self.backups = None;
            }
            _ => {}
        }
        Ask::Nothing
    }

    /// The commands tr("Add to terminal") means.
    pub fn add(&self, here: Here) -> Ask {
        if self.view == 2 {
            return Ask::Tick(self.restoring(), 0);
        }
        let Some(list) = self.list() else { return Ask::Nothing };
        let chosen: Vec<&Step> = list.items.iter().enumerate().filter(|(i, _)| !self.off.contains(i)).map(|(_, s)| s).collect();
        let items: Vec<(Action, App)> = chosen
            .iter()
            .filter_map(|step| {
                let found = on_this_pc(&step.app, here.rows);
                if step.action == "install" {
                    (found.is_none() && !step.app.source.is_empty()).then(|| (Action::Install, step.app.clone()))
                } else {
                    found.map(|p| (Action::Uninstall, App { id: p.id.clone(), source: p.source.clone(), name: p.name.clone() }))
                }
            })
            .collect();
        let skipped = chosen.len() - items.len();
        Ask::Tick(items, skipped)
    }

    pub fn tick_bloat(&mut self) {
        let bloat: Vec<String> =
            self.compared.iter().flat_map(|c| &c.extras).filter(|(_, i)| i.bloat && i.needed != Some("windows")).map(|(a, _)| a.id.clone()).collect();
        self.remove.extend(bloat);
    }

    /// A backup was opened.
    pub fn open(&mut self, file: String, backup: Backup, compared: Comparison) {
        self.opened = Some((file, backup));
        self.compared = Some(compared);
        self.not_install.clear();
        self.remove.clear();
        self.filter = 0;
    }

    /// The lists with the app at `index` of the one shown taken out, and what to remember.
    pub fn without(&self, index: usize) -> Option<(Vec<Collection>, Undo)> {
        let mut lists = self.lists.clone()?;
        let items = &mut lists.get_mut(self.current)?.items;
        if index >= items.len() {
            return None;
        }
        let step = items.remove(index);
        Some((lists, Undo { list: self.current, at: index, step }))
    }

    pub fn removed(&mut self, undo: Undo) {
        self.off = shifted(&self.off, undo.at, true);
        self.undo = Some(undo);
    }

    /// The lists with the removed app back where it was.
    pub fn restored(&self) -> Option<Vec<Collection>> {
        let undo = self.undo.as_ref()?;
        let mut lists = self.lists.clone()?;
        let items = &mut lists.get_mut(undo.list)?.items;
        items.insert(undo.at.min(items.len()), undo.step.clone());
        Some(lists)
    }

    pub fn put_back(&mut self) {
        if let Some(undo) = self.undo.take() {
            self.off = shifted(&self.off, undo.at, false);
        }
    }

    /// The note after ticking.
    pub fn ticked(&mut self, count: usize, skipped: usize) {
        self.error.clear();
        self.note = if count == 0 { tr("Nothing to do.") } else { trf("{} in the terminal: check them, then press Run.", &[&count]) };
        if skipped > 0 {
            self.note += &trf(" {} already done, skipped.", &[&skipped]);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Missing,
    Extra,
    Here,
}

struct RestoreRow {
    app: App,
    kind: Kind,
    note: String,
    verb: Option<String>,
    bloat: bool,
    hardware: bool,
}

impl RestoreRow {
    fn matches(&self, filter: usize) -> bool {
        match filter {
            1 => self.kind == Kind::Missing,
            2 => self.kind == Kind::Extra,
            3 => self.bloat,
            4 => self.kind == Kind::Here,
            _ => true,
        }
    }
}

/// "2026-12-21" as `21 Dec 2026`; anything else as it is.
pub fn day_text(created: &str) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let parts: Vec<usize> = created.split('-').filter_map(|p| p.parse().ok()).collect();
    match parts[..] {
        [year, month @ 1..=12, day] => trf("{0} {1} {2}", &[&day, &tr(MONTHS[month - 1]), &year]),
        _ => created.into(),
    }
}

/// Keeps the pictures wanted by the lines, by id.
pub fn wanted(lines: &[Line]) -> BTreeMap<&str, &str> {
    lines.iter().filter_map(|l| Some((l.app.as_deref()?, l.text.as_str()))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, source: &str) -> App {
        App { id: id.into(), source: source.into(), name: id.into() }
    }

    fn package(id: &str, source: &str) -> Package {
        Package { name: id.into(), id: id.into(), version: "1".into(), available: None, source: source.into(), about: String::new() }
    }

    fn step(action: &str, id: &str) -> Step {
        Step { action: action.into(), app: app(id, "winget") }
    }

    fn with(steps: Vec<Step>) -> Saves {
        Saves { lists: Some(vec![Collection { name: "c".into(), items: steps }]), ..Saves::default() }
    }

    #[test]
    fn only_what_still_needs_doing_is_ticked() {
        let saves = with(vec![step("install", "A"), step("install", "B"), step("uninstall", "C"), step("uninstall", "D")]);
        let rows = [package("b", "winget"), package("C", "winget")];
        let here = Here { rows: &rows, known: true };
        let Ask::Tick(items, skipped) = saves.add(here) else { panic!("no ticks") };
        assert_eq!(items.iter().map(|(a, app)| (*a, app.id.as_str())).collect::<Vec<_>>(), [(Action::Install, "A"), (Action::Uninstall, "C")]);
        assert_eq!(skipped, 2);
        let heads: Vec<_> = saves.lines(here).into_iter().filter(|l| l.kind == 4).map(|l| l.text).collect();
        assert_eq!(heads, ["Not on this PC · 1", "To remove · 1", "Installed · 1", "Already removed · 1"]);
    }

    #[test]
    fn a_package_of_a_developer_tool_is_only_itself() {
        let rows = [package("tool", "pip"), package("MSIX\\Store.App_1.0", "winget")];
        assert!(on_this_pc(&app("tool", "winget"), &rows).is_none());
        assert!(on_this_pc(&app("tool", "pip"), &rows).is_some());
        assert!(on_this_pc(&app("Store.App", "winget"), &rows).is_some());
    }

    #[test]
    fn ticks_follow_their_lines_when_one_is_taken_out_and_put_back() {
        let mut saves = with(vec![step("install", "A"), step("install", "B"), step("install", "C")]);
        saves.tick(2);
        let (lists, undo) = saves.without(0).unwrap();
        saves.lists = Some(lists);
        saves.removed(undo);
        assert_eq!(saves.off, BTreeSet::from([1]));
        saves.lists = saves.restored();
        saves.put_back();
        assert_eq!(saves.off, BTreeSet::from([2]));
        assert_eq!(saves.lists.as_ref().map(|l| l[0].items.len()), Some(3));
        assert_eq!(unique(saves.lists.as_ref().unwrap(), " c "), "c 2");
    }

    #[test]
    fn restore_never_offers_to_remove_what_windows_needs() {
        let mut saves = Saves { view: 2, ..Saves::default() };
        let info = |needed, bloat| Info { group: "system", needed, bloat };
        let compared = Comparison {
            install: vec![app("gone", "winget")],
            by_hand: vec![app("hand", "")],
            extras: vec![
                (app("junk", ""), info(None, true)),
                (app("core", ""), info(Some("windows"), false)),
                (app("audio", ""), info(Some("hardware"), false)),
            ],
        };
        let backup =
            Backup { kind: "pkgmngr-backup".into(), created: "2026-12-21".into(), apps: vec![app("gone", "winget"), app("hand", ""), app("kept", "winget")] };
        saves.open("f".into(), backup, compared);
        saves.select_all(true);
        saves.tick_bloat();
        let Ask::Tick(items, _) = saves.add(Here { rows: &[], known: true }) else { panic!("no ticks") };
        assert_eq!(items.iter().map(|(_, a)| a.id.as_str()).collect::<Vec<_>>(), ["gone", "junk"]);
        assert_eq!(saves.hint(), "1 to install · 1 to remove");
        assert_eq!(day_text("2026-12-21"), "21 Dec 2026");
        assert_eq!(day_text("soon"), "soon");
    }

    #[test]
    fn a_backup_is_held_while_apps_may_be_missing() {
        let mut saves = Saves { view: 1, ..Saves::default() };
        saves.sorted(vec![app("a", "winget"), app("a", "winget")], vec![Some(Info { group: "mine", needed: None, bloat: false }); 2]);
        let here = Here { rows: &[], known: true };
        assert_eq!(saves.acts(here, "pip failed.")[0].id, "anyway");
        assert_eq!(saves.acts(here, "")[0].text, "Back up 1");
    }
}
