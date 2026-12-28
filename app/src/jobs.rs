//! One command being run, and what each output style says about it. No Slint.

use std::time::Instant;

use pkgmngr_core::{failure::Advice, summary::Summary, Action};

/// A command's last output is kept to this many lines.
const KEPT: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Wait,
    Run,
    Ok,
    Fail,
}

pub struct Job {
    pub key: String,
    pub id: String,
    pub source: String,
    pub name: String,
    pub action: Action,
    pub from: String,
    pub to: String,
    pub line: String,
    pub screen: String,
    pub stage: Stage,
    pub said: String,
    pub summary: Option<Summary>,
    pub advice: Option<Advice>,
    pub started: Option<Instant>,
    pub ended: Option<Instant>,
    /// Its full output is shown.
    pub open: bool,
}

impl Job {
    pub fn new(id: &str, source: &str, name: &str, action: Action, from: &str, to: &str, line: String) -> Self {
        Job {
            key: format!("{source}\n{id}"),
            id: id.into(),
            source: source.into(),
            name: name.into(),
            action,
            from: from.into(),
            to: to.into(),
            line,
            screen: String::new(),
            stage: Stage::Wait,
            said: String::new(),
            summary: None,
            advice: None,
            started: None,
            ended: None,
            open: false,
        }
    }

    /// Takes in one thing the run said.
    pub fn take(&mut self, kind: &str, text: String, summary: Option<Summary>, advice: Option<Advice>) {
        match kind {
            "command" => {
                self.stage = Stage::Run;
                self.line = text;
                self.started = Some(Instant::now());
            }
            "screen" => {
                let lines: Vec<&str> = text.lines().collect();
                self.screen = lines[lines.len().saturating_sub(KEPT)..].join("\n");
                self.summary = summary;
            }
            "ok" | "fail" => {
                self.stage = if kind == "ok" { Stage::Ok } else { Stage::Fail };
                self.said = text;
                self.advice = advice;
                self.ended = Some(Instant::now());
            }
            _ => {}
        }
    }

    pub fn duration(&self) -> String {
        let Some(started) = self.started else { return String::new() };
        took(self.ended.unwrap_or_else(Instant::now).duration_since(started).as_secs())
    }

    pub fn percent(&self) -> Option<u8> {
        self.summary.as_ref().filter(|_| self.stage == Stage::Run)?.percent
    }

    /// What one line of a compact style says.
    pub fn describe(&self) -> String {
        let detail = self.summary.as_ref().map(|s| s.detail.as_str());
        let joined = |parts: [&str; 2]| parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ");
        match self.stage {
            Stage::Wait => "waiting".into(),
            Stage::Fail => joined([detail.unwrap_or_default(), &self.said]),
            Stage::Ok => joined([&self.to, &self.duration()]),
            Stage::Run => detail.unwrap_or("starting").into(),
        }
    }

    pub fn versions(&self) -> String {
        match (self.from.is_empty(), self.to.is_empty()) {
            (false, false) => format!("{} → {}", self.from, self.to),
            (true, false) => self.to.clone(),
            _ => self.from.clone(),
        }
    }

    pub fn verb(&self) -> &'static str {
        match self.action {
            Action::Install => "install",
            Action::Upgrade => "upgrade",
            Action::Uninstall => "uninstall",
            Action::Download => "download",
        }
    }

    /// The command, its output and how it ended.
    pub fn raw(&self) -> String {
        [&self.line, &self.screen, &self.said].into_iter().filter(|p| !p.is_empty()).cloned().collect::<Vec<_>>().join("\n")
    }
}

pub fn took(seconds: u64) -> String {
    if seconds < 60 {
        format!("{seconds} s")
    } else {
        format!("{} m {} s", seconds / 60, seconds % 60)
    }
}

/// `[#####-----] 64%`, as package managers draw it.
pub fn bar(percent: u8, cells: usize) -> String {
    let percent = percent.min(100);
    let done = cells * usize::from(percent) / 100;
    format!("[{}{}] {percent}%", "#".repeat(done), "-".repeat(cells - done))
}

/// All of them as one: which is running, how far along, and for how long.
pub fn total(jobs: &[Job], seconds: u64) -> String {
    let finished = jobs.iter().filter(|j| matches!(j.stage, Stage::Ok | Stage::Fail)).count();
    let part = jobs.iter().find(|j| j.stage == Stage::Run).and_then(Job::percent).unwrap_or(0);
    let percent = ((100 * finished + usize::from(part)) / jobs.len().max(1)).min(100) as u8;
    format!("({}/{}) total {}  {}:{:02}", (finished + 1).min(jobs.len()), jobs.len(), bar(percent, 24), seconds / 60, seconds % 60)
}

/// Made-up commands, so a choice in Settings can be seen without running anything.
pub fn samples() -> Vec<Job> {
    let make = |name: &str, kind: &str, said: &str, detail: &str, steps: Vec<&'static str>, percent| {
        let id = format!("Sample.{}", name.replace(' ', ""));
        let line = format!("winget upgrade --exact --id {id} --source winget --accept-package-agreements --accept-source-agreements --disable-interactivity");
        let mut job = Job::new(&id, "winget", name, Action::Upgrade, "1.0", "1.1", line);
        let summary = Summary { steps, detail: detail.into(), percent, restart: false, reboot: false };
        if kind != "wait" {
            job.stage = Stage::Run;
            job.screen = format!("Found {name}\nSuccessfully verified installer hash");
            job.summary = Some(summary);
        }
        if kind == "ok" || kind == "fail" {
            job.stage = if kind == "ok" { Stage::Ok } else { Stage::Fail };
            job.said = said.into();
        }
        job
    };
    vec![
        make("Sample Editor", "ok", "Succeeded.", "Successfully installed", vec!["downloaded", "hash ok", "installed"], None),
        make("Sample Player", "run", "", "installing", vec!["downloaded", "hash ok"], Some(64)),
        make("Sample Archiver", "fail", "Failed (exit 0x8a150011).", "Installer hash does not match.", vec![], None),
        make("Sample Viewer", "wait", "", "", vec![], None),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_job_follows_the_run() {
        let mut job = Job::new("a", "winget", "A", Action::Upgrade, "1", "2", "winget upgrade a".into());
        assert_eq!((job.describe(), job.versions()), ("waiting".into(), "1 → 2".into()));
        job.take("command", "winget upgrade a".into(), None, None);
        assert_eq!(job.describe(), "starting");
        let many = (0..300).map(|i| i.to_string()).collect::<Vec<_>>().join("\n");
        job.take("screen", many, Some(Summary { steps: vec![], detail: "installing".into(), percent: Some(40), restart: false, reboot: false }), None);
        assert_eq!((job.percent(), job.screen.lines().count()), (Some(40), KEPT));
        job.take("fail", "Failed.".into(), None, None);
        assert_eq!(job.describe(), "installing · Failed.");
        assert_eq!(job.percent(), None);
    }

    #[test]
    fn bars_and_times() {
        assert_eq!(bar(50, 4), "[##--] 50%");
        assert_eq!(bar(250, 2), "[##] 100%");
        assert_eq!(took(75), "1 m 15 s");
        let jobs = samples();
        assert!(total(&jobs, 61).starts_with("(3/4) total ["));
        assert!(total(&jobs, 61).ends_with("1:01"));
        assert!(total(&[], 0).starts_with("(0/0)"));
    }
}
