//! The Cleanup tab: one scan for what removed apps left behind. Nothing starts ticked, and
//! only the rows of the last scan can be removed. No Slint here.

use std::collections::{BTreeSet, HashMap};

use pkgmngr_backend::{api::Pick, leftovers::Leftover};

use crate::{
    left,
    sheet::{self, Act, Line},
};

#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub enum Busy {
    #[default]
    No,
    Scan,
    Remove,
}

#[derive(Default)]
pub struct Cleanup {
    /// `None` until a scan.
    pub items: Option<Vec<Leftover>>,
    pub ticked: BTreeSet<usize>,
    /// What removing each one said; `None` for done.
    pub results: HashMap<usize, Option<String>>,
    pub busy: Busy,
    pub error: String,
    /// When the last scan was.
    pub at: String,
}

impl Cleanup {
    /// The path of a find, and whether its folder can still be opened.
    pub fn found(&self, index: usize) -> Option<(String, bool)> {
        let item = self.items.as_ref()?.get(index)?;
        Some((item.path.clone(), item.kind == "folder" && !self.cleaned(index)))
    }

    fn cleaned(&self, index: usize) -> bool {
        matches!(self.results.get(&index), Some(None))
    }

    pub fn scanned(&mut self, result: Result<Vec<Leftover>, String>, at: String) {
        self.busy = Busy::No;
        match result {
            Ok(items) => {
                self.items = Some(items);
                self.ticked.clear();
                self.results.clear();
                self.at = at;
            }
            Err(error) => self.error = format!("Could not scan: {error}"),
        }
    }

    pub fn removed(&mut self, result: Result<Vec<(usize, Option<String>)>, String>) {
        self.busy = Busy::No;
        match result {
            Ok(done) => {
                for (index, error) in done {
                    self.results.insert(index, error);
                    self.ticked.remove(&index);
                }
            }
            Err(error) => self.error = error,
        }
    }

    /// The rows each app's heading stands for, in the order found.
    fn groups(&self) -> Vec<(&str, Vec<usize>)> {
        let mut groups: Vec<(&str, Vec<usize>)> = Vec::new();
        for (i, item) in self.items.iter().flatten().enumerate() {
            match groups.iter_mut().find(|(app, _)| *app == item.app) {
                Some((_, rows)) => rows.push(i),
                None => groups.push((&item.app, vec![i])),
            }
        }
        groups
    }

    /// Ticks a row, or with a heading's number (from the end of the list) all of an app's.
    pub fn toggle(&mut self, index: usize) {
        if self.busy != Busy::No {
            return;
        }
        let count = self.items.as_ref().map_or(0, Vec::len);
        let rows = match index.checked_sub(count) {
            None => vec![index],
            Some(group) => self.groups().get(group).map(|(_, rows)| rows.clone()).unwrap_or_default(),
        };
        let open: Vec<usize> = rows.into_iter().filter(|i| !self.cleaned(*i)).collect();
        let on = open.iter().any(|i| !self.ticked.contains(i));
        for i in open {
            if on {
                self.ticked.insert(i);
            } else {
                self.ticked.remove(&i);
            }
        }
    }

    pub fn picks(&self) -> Vec<Pick> {
        let items = self.items.as_deref().unwrap_or_default();
        self.ticked.iter().filter_map(|&index| Some(Pick { index, path: items.get(index)?.path.clone() })).collect()
    }

    fn waiting(&self) -> impl Iterator<Item = &Leftover> {
        self.items.iter().flatten().enumerate().filter(|(i, _)| !self.cleaned(*i)).map(|(_, item)| item)
    }

    /// The line under the page's title.
    pub fn status(&self) -> String {
        if self.busy == Busy::Scan {
            return "Scanning… · This can take a minute.".into();
        }
        if self.items.is_none() {
            return "Find what removed apps left behind".into();
        }
        let apps = self.waiting().map(|i| i.app.as_str()).collect::<BTreeSet<_>>().len();
        let title = match apps {
            0 => "Nothing left behind".into(),
            n => format!("{} left things behind", sheet::many(n, "app")),
        };
        let size: u64 = self.waiting().filter_map(|i| i.size).sum();
        let size = if size > 0 { format!(" · {}", left::size(size)) } else { String::new() };
        format!("{title} · Last scan {}{size}", self.at)
    }

    pub fn lines(&self) -> Vec<Line> {
        let mut lines = Vec::new();
        if self.items.is_none() {
            let title = if self.busy == Busy::Scan { "Scanning…" } else { "Find what removed apps left behind" };
            let note = if self.busy == Busy::Scan { "This can take a minute." } else { "Folders, registry keys and program folders with no program in them." };
            lines.push(Line {
                kind: 7,
                text: title.into(),
                sub: note.into(),
                icon: "cleanup",
                act: "scan".into(),
                enabled: self.busy == Busy::No,
                ..Line::default()
            });
        }
        if !self.error.is_empty() {
            lines.push(sheet::error(&self.error));
        }
        let Some(items) = &self.items else { return lines };
        let idle = self.busy == Busy::No;
        for (group, (app, rows)) in self.groups().into_iter().enumerate() {
            let open: Vec<usize> = rows.iter().copied().filter(|i| !self.cleaned(*i)).collect();
            let on = open.iter().filter(|i| self.ticked.contains(i)).count();
            let total: u64 = rows.iter().filter_map(|&i| items[i].size).sum();
            lines.push(Line {
                kind: 2,
                index: items.len() + group,
                text: app.into(),
                note: if total > 0 { left::size(total) } else { String::new() },
                tick: match on {
                    0 => 0,
                    n if n == open.len() => 1,
                    _ => 2,
                },
                enabled: idle && !open.is_empty(),
                ..Line::default()
            });
            for i in rows {
                let item = &items[i];
                let gone = self.cleaned(i);
                let registry = item.kind == "registry";
                let note = if gone {
                    "removed".into()
                } else {
                    [
                        item.size.map(left::size).unwrap_or_default(),
                        if registry { "registry".into() } else { String::new() },
                        item.note.into(),
                        if item.admin { "needs admin".into() } else { String::new() },
                    ]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · ")
                };
                lines.push(Line {
                    kind: 3,
                    index: i,
                    text: item.path.clone(),
                    note,
                    icon: if registry { "database" } else { "folder" },
                    tick: i32::from(self.ticked.contains(&i)),
                    enabled: idle && !gone,
                    open: !registry && !gone,
                    gone,
                    ..Line::default()
                });
                if let Some(Some(error)) = self.results.get(&i) {
                    lines.push(sheet::error(error));
                }
            }
        }
        lines
    }

    fn listed(&self) -> bool {
        self.waiting().next().is_some() || !self.results.is_empty()
    }

    pub fn hint(&self) -> String {
        if !self.listed() {
            return String::new();
        }
        "Check each one before you tick it: a folder named after a removed app can still hold your own files. \
         Folders go to the Recycle Bin, registry keys are saved first."
            .into()
    }

    pub fn acts(&self, running: bool) -> Vec<Act> {
        if !self.listed() {
            return Vec::new();
        }
        let count = self.ticked.len();
        let text = if self.busy == Busy::Remove { "Removing…".into() } else { format!("Remove {count}") };
        vec![sheet::act("remove", text, "", true, count > 0 && self.busy == Busy::No && !running)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(app: &str, path: &str) -> Leftover {
        Leftover { app: app.into(), kind: "folder", path: path.into(), size: Some(2048), sure: true, note: "", admin: false }
    }

    fn scanned() -> Cleanup {
        let mut cleanup = Cleanup::default();
        cleanup.scanned(Ok(vec![item("A", "a1"), item("B", "b"), item("A", "a2")]), "10:00".into());
        cleanup
    }

    #[test]
    fn nothing_starts_ticked_and_a_heading_ticks_its_app() {
        let mut cleanup = scanned();
        assert!(cleanup.picks().is_empty(), "even what the scan is sure of");
        cleanup.toggle(3);
        assert_eq!(cleanup.picks().iter().map(|p| p.path.as_str()).collect::<Vec<_>>(), ["a1", "a2"]);
        cleanup.toggle(0);
        assert_eq!(cleanup.lines()[0].tick, 2);
        cleanup.toggle(3);
        cleanup.toggle(3);
        assert!(cleanup.picks().is_empty());
    }

    #[test]
    fn a_removed_row_cannot_be_ticked_again() {
        let mut cleanup = scanned();
        cleanup.toggle(1);
        cleanup.removed(Ok(vec![(1, None)]));
        cleanup.toggle(1);
        assert!(cleanup.picks().is_empty());
        assert!(cleanup.status().starts_with("1 app left things behind"));
        cleanup.scanned(Err("no".into()), "11:00".into());
        assert!(cleanup.lines().iter().any(|l| l.kind == 1));
        assert_eq!(cleanup.items.as_ref().map(Vec::len), Some(3), "a failed scan keeps the last one");
    }
}
