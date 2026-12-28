//! pip. Lists are JSON; PyPI has no search, so a search looks up one exact name.

use serde::Deserialize;

use crate::{Action, Package, Query};

pub fn args(query: &Query) -> Option<Vec<String>> {
    let parts: Vec<&str> = match query {
        Query::Search(text) => vec!["index", "versions", crate::plain_name(text.trim())?],
        Query::Installed => vec!["list", "--format=json"],
        Query::Updates => vec!["list", "--outdated", "--format=json"],
        Query::Machine => return None,
    };
    Some(parts.into_iter().map(String::from).collect())
}

#[derive(Deserialize)]
struct Entry {
    name: String,
    version: String,
    latest_version: Option<String>,
}

pub fn parse(query: &Query, output: &str) -> Vec<Package> {
    match query {
        Query::Installed | Query::Updates => {
            // A warning may come before the list.
            let json = output.lines().map(str::trim).find(|l| l.starts_with('[')).unwrap_or("");
            let entries: Vec<Entry> = serde_json::from_str(json).unwrap_or_default();
            entries
                .into_iter()
                .filter(|e| *query == Query::Installed || e.latest_version.is_some())
                .filter_map(|e| package(&e.name, &e.version, e.latest_version))
                .collect()
        }
        // "name (1.2.3)", then the other versions.
        Query::Search(_) => output
            .lines()
            .find_map(|line| {
                let (name, version) = line.trim().strip_suffix(')')?.split_once(" (")?;
                package(name, version, None)
            })
            .into_iter()
            .collect(),
        Query::Machine => Vec::new(),
    }
}

fn package(name: &str, version: &str, available: Option<String>) -> Option<Package> {
    crate::plain_name(name)?;
    Some(Package { name: name.into(), id: name.into(), version: version.into(), available, source: "pip".into(), about: String::new() })
}

pub fn action_args(action: Action, id: &str) -> Result<Vec<String>, String> {
    let id = crate::plain_name(id).ok_or_else(|| format!("This id cannot be used: {id:?}"))?;
    let parts: &[&str] = match action {
        Action::Install => &["install"],
        Action::Upgrade => &["install", "--upgrade"],
        // Without pip none of this works any more.
        Action::Uninstall if id.eq_ignore_ascii_case("pip") => return Err("pip cannot remove itself here.".into()),
        Action::Uninstall => &["uninstall", "--yes"],
        Action::Download => return Err(crate::i18n::tr(crate::NO_DOWNLOAD)),
    };
    Ok(parts.iter().copied().chain([id]).map(String::from).collect())
}
