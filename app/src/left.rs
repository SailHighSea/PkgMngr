//! What an uninstalled app left behind, as the lines of a checklist. No Slint.

use pkgmngr_core::i18n::{tr, trf};
use std::collections::{BTreeMap, BTreeSet};

use pkgmngr_backend::leftovers::{Found, Leftover};

pub struct Gone {
    pub items: Vec<Leftover>,
    pub skipped: Vec<String>,
    /// The apps searched for, to name each when there are several.
    pub apps: Vec<String>,
    /// Nothing starts ticked.
    pub ticked: BTreeSet<usize>,
    /// What came of removing: `None` went, `Some` says why not.
    pub results: BTreeMap<usize, Option<String>>,
    pub busy: bool,
}

impl Gone {
    /// The path of a find, and whether its folder can still be opened.
    pub fn found(&self, index: usize) -> Option<(String, bool)> {
        let item = self.items.get(index)?;
        Some((item.path.clone(), item.kind == "folder" && !matches!(self.results.get(&index), Some(None))))
    }
}

pub struct Line {
    /// 0 a heading, 1 a find, 2 a remark, 3 an error.
    pub kind: i32,
    pub index: usize,
    pub mark: &'static str,
    pub tag: String,
    pub path: String,
    pub notes: String,
    pub folder: bool,
    pub gone: bool,
}

fn text(kind: i32, path: impl Into<String>) -> Line {
    Line { kind, index: 0, mark: "", tag: String::new(), path: path.into(), notes: String::new(), folder: false, gone: false }
}

pub fn size(bytes: u64) -> String {
    if bytes < 1 << 20 {
        format!("{} KB", bytes.div_ceil(1024))
    } else {
        format!("{} MB", (bytes + (1 << 19)) >> 20)
    }
}

impl Gone {
    pub fn new(found: Found, apps: Vec<String>) -> Self {
        Gone { items: found.items, skipped: found.skipped, apps, ticked: BTreeSet::new(), results: BTreeMap::new(), busy: false }
    }

    fn open(&self, index: usize) -> bool {
        self.results.get(&index).is_none_or(Option::is_some)
    }

    pub fn waiting(&self) -> bool {
        (0..self.items.len()).any(|i| self.open(i))
    }

    pub fn toggle(&mut self, index: usize) {
        if index < self.items.len() && self.open(index) && !self.ticked.remove(&index) {
            self.ticked.insert(index);
        }
    }

    /// The ticked rows still there, with the path that says what was ticked.
    pub fn picks(&self) -> Vec<(usize, String)> {
        self.ticked.iter().filter(|i| self.open(**i)).filter_map(|&i| Some((i, self.items.get(i)?.path.clone()))).collect()
    }

    fn row(&self, index: usize, out: &mut Vec<Line>) {
        let item = &self.items[index];
        let gone = !self.open(index);
        let notes = [item.size.map(size).unwrap_or_default(), item.note.as_str().into(), if item.admin { tr("needs admin") } else { String::new() }];
        out.push(Line {
            kind: 1,
            index,
            mark: if gone {
                "✓"
            } else if self.ticked.contains(&index) {
                "[x]"
            } else {
                "[ ]"
            },
            tag: item.kind.into(),
            path: item.path.clone(),
            notes: notes.into_iter().filter(|n| !n.is_empty()).collect::<Vec<_>>().join(" · "),
            folder: item.kind == "folder" && !gone,
            gone,
        });
        if let Some(Some(error)) = self.results.get(&index) {
            out.push(text(3, error.clone()));
        }
    }

    pub fn lines(&self) -> Vec<Line> {
        let count = self.items.len();
        let mut out = vec![text(0, if count == 0 { tr("No leftovers found.") } else { trf("Leftovers found: {}", &[&count]) })];
        if self.apps.len() < 2 {
            (0..count).for_each(|i| self.row(i, &mut out));
            out.extend(self.skipped.iter().map(|s| text(2, s.clone())));
            return out;
        }
        for name in &self.apps {
            out.push(text(0, name.clone()));
            let before = out.len();
            (0..count).filter(|&i| self.items[i].app == *name).for_each(|i| self.row(i, &mut out));
            let said: Vec<&String> = self.skipped.iter().filter(|s| s.starts_with(&format!("{name}:"))).collect();
            if out.len() == before && said.is_empty() {
                out.push(text(2, tr("Nothing found.")));
            }
            out.extend(said.into_iter().map(|s| text(2, s.clone())));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(app: &str, path: &str) -> Leftover {
        Leftover { app: app.into(), kind: "folder", path: path.into(), size: Some(1536), sure: true, note: String::new(), admin: false }
    }

    #[test]
    fn nothing_starts_ticked_and_a_removed_row_cannot_be_ticked() {
        let mut gone = Gone::new(Found { items: vec![item("a", "x"), item("a", "y")], skipped: vec![] }, vec!["a".into()]);
        assert!(gone.picks().is_empty());
        gone.toggle(1);
        gone.toggle(9);
        assert_eq!(gone.picks(), [(1, "y".to_string())]);
        gone.results.insert(1, None);
        gone.ticked.clear();
        gone.toggle(1);
        assert!(gone.picks().is_empty() && gone.waiting());
        let lines = gone.lines();
        assert_eq!((lines[1].mark, lines[2].mark, lines[1].notes.as_str()), ("[ ]", "✓", "2 KB"));
    }

    #[test]
    fn each_app_is_named_when_several_were_removed() {
        let gone = Gone::new(Found { items: vec![item("a", "x")], skipped: vec![] }, vec!["a".into(), "b".into()]);
        let said: Vec<String> = gone.lines().into_iter().map(|l| l.path).collect();
        assert_eq!(said, ["Leftovers found: 1", "a", "x", "b", "Nothing found."]);
    }
}
