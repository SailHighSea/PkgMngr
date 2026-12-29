//! A driver backup as it runs: the lines the terminal shows and what the status bar says.
//! No Slint here.

use pkgmngr_backend::drivers::Progress;
use pkgmngr_core::i18n::{tr, trf};

use crate::term::{self, Ink};

/// How wide the bar is, in characters.
const BAR: usize = 24;

#[derive(Default)]
pub struct Log {
    total: usize,
    /// Copied or given up on.
    done: usize,
    bytes: u64,
    /// Each finished driver: its name and size, or `None` when it was not copied.
    copied: Vec<(String, Option<u64>)>,
    /// The one being worked on.
    current: Option<String>,
    pub seconds: u64,
    /// Set once it has ended: the backup file, or why there is none.
    pub ended: Option<Result<String, String>>,
}

/// `████░░░░`: how much of `total` is done.
pub fn bar(done: usize, total: usize, width: usize) -> String {
    let full = (done.min(total) * width).checked_div(total).unwrap_or(0);
    "█".repeat(full) + &"░".repeat(width - full)
}

fn size(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_048_576.0)
}

fn clock(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

impl Log {
    pub fn new(total: usize) -> Log {
        Log { total, ..Log::default() }
    }

    pub fn running(&self) -> bool {
        self.ended.is_none()
    }

    pub fn take(&mut self, step: Progress) {
        match step {
            Progress::Start(name) => self.current = Some(name),
            Progress::Done(name, bytes) => {
                self.current = None;
                self.done += 1;
                self.bytes += bytes.unwrap_or(0);
                self.copied.push((name, bytes));
            }
        }
    }

    /// The backup file it wrote, when it wrote one.
    pub fn file(&self) -> Option<&str> {
        self.ended.as_ref()?.as_deref().ok()
    }

    /// `BACKUP 11/45`, and the bar beside it, while it runs.
    pub fn status(&self) -> Option<(String, String)> {
        self.running().then(|| (trf("Backup {}/{}", &[&self.done, &self.total]), bar(self.done, self.total, 12)))
    }

    pub fn lines(&self, ink: &Ink) -> Vec<String> {
        let mut lines = vec![term::tinted(ink.program, &tr("Backing up drivers"))];
        lines.extend(self.copied.iter().map(|(name, bytes)| match bytes {
            Some(bytes) => format!("{} {} {}", term::tinted(ink.ok, "✓"), term::escape(name), term::tinted(ink.muted, &size(*bytes))),
            None => term::tinted(ink.fail, &format!("! {name} · {}", tr("not copied"))),
        }));
        match &self.ended {
            None => {
                if let Some(name) = &self.current {
                    lines.push(format!("{} {} {}", term::tinted(ink.program, "›"), term::escape(name), term::tinted(ink.muted, &tr("copying…"))));
                }
                lines.push(term::tinted(ink.program, &bar(self.done, self.total, BAR)));
                let count = trf("{} of {}", &[&self.done, &self.total]);
                lines.push(term::tinted(ink.muted, &format!("{count} · {} · {}", clock(self.seconds), size(self.bytes))));
            }
            Some(Ok(file)) => {
                let saved = self.copied.iter().filter(|c| c.1.is_some()).count();
                let drivers = trf(" {} drivers copied.", &[&saved]).trim().to_string();
                lines.push(term::tinted(ink.ok, &format!("✓ {drivers} {} · {}", size(self.bytes), clock(self.seconds))));
                lines.push(term::tinted(ink.muted, &trf("Saved to {}", &[file])));
            }
            Some(Err(error)) => lines.push(term::tinted(ink.fail, error)),
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::term::LIGHT;

    #[test]
    fn a_backup_is_followed_driver_by_driver() {
        assert_eq!((bar(0, 4, 4), bar(1, 4, 4), bar(9, 4, 4), bar(0, 0, 2)), ("░░░░".into(), "█░░░".into(), "████".into(), "░░".into()));
        let mut log = Log::new(2);
        log.take(Progress::Start("Net - a".into()));
        assert_eq!(log.status().unwrap().0, "Backup 0/2");
        assert!(log.lines(&LIGHT).iter().any(|l| l.contains("copying")));
        log.take(Progress::Done("Net - a".into(), Some(1_048_576)));
        log.take(Progress::Done("b".into(), None));
        assert_eq!(log.status().unwrap().0, "Backup 2/2");
        log.ended = Some(Ok("x.json".into()));
        assert!(log.status().is_none() && log.file() == Some("x.json"));
        // As it reads, without the marks the terminal's escaping adds.
        let text = log.lines(&LIGHT).join("\n").replace('\u{a0}', " ");
        assert!(text.contains("1 drivers copied") && text.contains("not copied") && !text.contains("copying"));
        log.ended = Some(Err("Stopped. Nothing was saved.".into()));
        assert!(log.file().is_none());
    }
}
