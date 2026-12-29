//! The few facts worth showing from a command's output, for the compact styles.

use serde::Serialize;

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct Summary {
    /// Stages passed, in order: "downloaded", "hash ok", "installed", ...
    pub steps: Vec<&'static str>,
    /// What is happening now, or the last thing said.
    pub detail: String,
    /// Progress of the download or install under way.
    pub percent: Option<u8>,
    /// The package asks for a restart.
    pub restart: bool,
    /// It is Windows that has to restart, not the app.
    pub reboot: bool,
}

pub fn summarize(screen: &str) -> Summary {
    let mut summary = Summary::default();
    let (mut downloading, mut installing) = (false, false);
    for line in screen.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(percent) = percent(line) {
            summary.percent = Some(percent);
            continue;
        }
        let lower = line.to_lowercase();
        if lower.starts_with("downloading") {
            downloading = true;
        } else if lower.contains("verified installer hash") {
            summary.steps.extend(downloading.then_some("downloaded"));
            downloading = false;
            summary.steps.push("hash ok");
            summary.percent = None;
        } else if lower.starts_with("download of ") && lower.ends_with("completed.") {
            downloading = false;
            summary.percent = None;
        } else if lower.starts_with("starting package") || lower.starts_with("installing ") {
            downloading = false;
            installing = true;
            summary.percent = None;
        } else if lower.starts_with("successfully installed") {
            installing = false;
            summary.steps.push("installed");
            summary.percent = None;
        } else if lower.starts_with("successfully uninstalled") {
            installing = false;
            summary.steps.push("uninstalled");
            summary.percent = None;
        }
        summary.restart |= lower.contains("restart") || lower.contains("reboot");
        summary.reboot |=
            ["reboot", "restart your pc", "restart your computer", "restart the computer", "restart windows to"].iter().any(|w| lower.contains(w));
        summary.detail = line.to_string();
    }
    if downloading {
        summary.detail = "downloading".into();
    } else if installing {
        summary.detail = "installing".into();
    }
    summary
}

/// The line a download of our own prints under its text, in the shape `percent` reads.
pub fn progress_line(done: u64, total: u64) -> String {
    const CELLS: u64 = 24;
    let percent = (done.min(total).saturating_mul(100)).checked_div(total).unwrap_or(0);
    let filled = (CELLS * percent / 100) as usize;
    format!("{}{}  {percent}%", "█".repeat(filled), "▒".repeat(CELLS as usize - filled))
}

/// How far a progress line says it is, in any of the shapes the sources draw.
fn percent(line: &str) -> Option<u8> {
    let block = |c: char| ('\u{2580}'..='\u{259f}').contains(&c);
    // Chocolatey: "Progress: 45% - Saving 12 MB of 27 MB".
    if let Some(rest) = line.strip_prefix("Progress:") {
        let before = &rest[..rest.find('%')?];
        return whole(before.rsplit(' ').next()?);
    }
    // winget, and our own downloads: block characters, then "64%" or "1.5 MB / 3 MB".
    if line.starts_with(block) {
        let rest = line.trim_start_matches(|c: char| block(c) || c == ' ');
        if let Some(number) = rest.strip_suffix('%') {
            return whole(number);
        }
        let (done, total) = rest.split_once('/')?;
        return share(bytes(done)?, bytes(total)?);
    }
    // pip: a ruled bar, then "1.2/3.4 MB" or "2/5".
    let rule = |c: char| matches!(c, '━' | '╸' | '╺' | '-');
    if line.starts_with("━") || line.starts_with("╸") || line.starts_with("╺") || line.starts_with("---") {
        return counted(line.trim_start_matches(|c: char| rule(c) || c == ' '));
    }
    // Scoop and cargo: "[====>    ]", then "45%" or "45/120".
    let (bar, rest) = line[line.find("[=")? + 1..].split_once(']')?;
    if !bar.chars().all(|c| matches!(c, '=' | '>' | '-' | ' ')) {
        return None;
    }
    let rest = rest.trim_start();
    match rest.split_whitespace().next()?.strip_suffix('%') {
        Some(number) => whole(number),
        None => counted(rest),
    }
}

fn whole(text: &str) -> Option<u8> {
    text.trim().parse().ok().filter(|&p| p <= 100)
}

fn share(done: f64, total: f64) -> Option<u8> {
    (total > 0.0).then(|| (done / total * 100.0).clamp(0.0, 100.0) as u8)
}

/// "45/120: ..." or "1.2/3.4 MB".
fn counted(text: &str) -> Option<u8> {
    let (done, total) = text.split_whitespace().next()?.split_once('/')?;
    let number = |t: &str| t.trim_end_matches(':').replace(',', "").parse::<f64>().ok();
    share(number(done)?, number(total)?)
}

/// "1.5 MB" in bytes.
fn bytes(text: &str) -> Option<f64> {
    let (number, unit) = text.trim().split_once(' ')?;
    let scale = match unit {
        "B" => 1.0,
        "KB" => 1024.0,
        "MB" => 1_048_576.0,
        "GB" => 1_073_741_824.0,
        _ => return None,
    };
    Some(number.parse::<f64>().ok()? * scale)
}
