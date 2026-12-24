//! Asks how big each update's download is. winget: the installer's address, asked with
//! `HEAD`. pip: PyPI. GitHub: noted when the release was read. The rest do not say.

use std::{os::windows::process::CommandExt, process::Command};

use pkgmngr_core::sizes::{content_length, installer_url, pypi_size};
use serde::Deserialize;

use crate::{
    github, logos,
    tools::{in_parallel, system32, winget_path, AT_ONCE, CREATE_NO_WINDOW},
};

#[derive(Deserialize)]
pub struct Row {
    id: String,
    source: String,
    /// The version that would be downloaded.
    version: String,
}

/// Safe to put in an address or after an option.
fn plain(text: &str) -> bool {
    !text.starts_with(['-', '.']) && !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c))
}

fn winget(row: &Row) -> Option<u64> {
    let shown = Command::new(winget_path()?)
        .args(["show", "--id", &row.id, "--exact", "--version", &row.version])
        .args(["--source", "winget", "--accept-source-agreements", "--disable-interactivity"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    // Redirects are followed as for logos: never to an address on this network.
    let headers = logos::follow(&installer_url(&String::from_utf8_lossy(&shown.stdout))?, |url| {
        let answer = system32("curl.exe")
            .ok()?
            .args(["-q", "-g", "-sI", "--proto", "=https", "--max-time", "10", "-A", "PkgMngr", "-w", "%{stderr}%{redirect_url}", "--", url])
            .output()
            .ok()?;
        answer.status.success().then(|| (answer.stdout, String::from_utf8_lossy(&answer.stderr).trim().to_string()))
    })?;
    content_length(&String::from_utf8_lossy(&headers))
}

fn pip(row: &Row) -> Option<u64> {
    let url = format!("https://pypi.org/pypi/{}/{}/json", row.id, row.version);
    let answer = system32("curl.exe").ok()?.args(["-q", "-g", "-sf", "--proto", "=https", "--max-time", "10", "--", &url]).output().ok()?;
    pypi_size(&String::from_utf8_lossy(&answer.stdout))
}

fn size(row: &Row) -> Option<u64> {
    if row.source == "github" {
        return github::size_of_release(&row.id, &row.version);
    }
    if !plain(&row.id) || !plain(&row.version) {
        return None;
    }
    match row.source.as_str() {
        "winget" => winget(row),
        "pip" => pip(row),
        _ => None,
    }
}

/// One answer for each row, in order. Blocks.
pub fn of(rows: &[Row]) -> Vec<Option<u64>> {
    in_parallel(rows, AT_ONCE, size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsafe_names_are_not_asked_about() {
        for (id, version) in [("--help", "1"), ("a b", "1"), ("a/../b", "1"), ("a", "> 1"), ("a", "")] {
            let row = Row { id: id.into(), source: "pip".into(), version: version.into() };
            assert_eq!(size(&row), None, "{id} {version}");
        }
    }

    /// Asks the real sources: `cargo test -p pkgmngr probe_sizes -- --ignored --nocapture`.
    #[test]
    #[ignore = "asks winget, PyPI and websites"]
    fn probe_sizes() {
        let rows: Vec<Row> =
            [("winget", "TrackerSoftware.PDF-XChangeEditor", "11.1.2.0"), ("winget", "HakanSeven.OpenCADStudio", "26.52.0"), ("pip", "reportlab", "5.2.0")]
                .into_iter()
                .map(|(source, id, version)| Row { id: id.into(), source: source.into(), version: version.into() })
                .collect();
        println!("{:?}", of(&rows));
    }
}
