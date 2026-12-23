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
        } else if lower.starts_with("starting package") {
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

/// A progress bar line: block characters followed by "64%" or "1.5 MB / 3 MB".
fn percent(line: &str) -> Option<u8> {
    if !line.starts_with(|c| ('\u{2580}'..='\u{259f}').contains(&c)) {
        return None;
    }
    let rest = line.trim_start_matches(|c: char| ('\u{2580}'..='\u{259f}').contains(&c) || c == ' ');
    if let Some(number) = rest.strip_suffix('%') {
        return number.trim().parse().ok().filter(|&p| p <= 100);
    }
    let (done, total) = rest.split_once('/')?;
    let bytes = |text: &str| {
        let (number, unit) = text.trim().split_once(' ')?;
        let scale = match unit {
            "B" => 1.0,
            "KB" => 1024.0,
            "MB" => 1_048_576.0,
            "GB" => 1_073_741_824.0,
            _ => return None,
        };
        Some(number.parse::<f64>().ok()? * scale)
    };
    let (done, total) = (bytes(done)?, bytes(total)?);
    (total > 0.0).then(|| (done / total * 100.0).clamp(0.0, 100.0) as u8)
}
