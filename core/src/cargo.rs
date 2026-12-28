//! Programs installed with `cargo install`. Cargo has no "outdated" command, so the
//! shell asks `cargo search` about each installed crate.

use crate::{Action, Package, Query};

pub fn args(query: &Query) -> Option<Vec<String>> {
    let parts: Vec<&str> = match query {
        Query::Search(text) => vec!["search", "--limit", "20", crate::plain_name(text.trim())?],
        Query::Installed | Query::Updates => vec!["install", "--list"],
        Query::Machine => return None,
    };
    Some(parts.into_iter().map(String::from).collect())
}

/// For updates this gives the crates that can be looked up, with `available` still empty.
pub fn parse(query: &Query, output: &str) -> Vec<Package> {
    match query {
        // "name v1.2.3:", or "name v1.2.3 (path or git address):"; programs are indented.
        Query::Installed | Query::Updates => output
            .lines()
            .filter(|line| !line.starts_with(char::is_whitespace))
            .filter_map(|line| {
                let (name, rest) = line.trim_end().strip_suffix(':')?.split_once(" v")?;
                let (version, from) = rest.split_once(' ').unwrap_or((rest, ""));
                // One built from a folder or git is not the crates.io crate of that name.
                if *query == Query::Updates && !from.is_empty() {
                    return None;
                }
                package(name, version, "")
            })
            .collect(),
        Query::Search(_) => output.lines().filter_map(found).collect(),
        Query::Machine => Vec::new(),
    }
}

/// `name = "1.0.0"    # description`
fn found(line: &str) -> Option<Package> {
    let (name, rest) = line.split_once(" = \"")?;
    let (version, rest) = rest.split_once('"')?;
    let about = rest.trim_start().strip_prefix('#').unwrap_or("");
    package(name, version, about)
}

fn package(name: &str, version: &str, about: &str) -> Option<Package> {
    crate::plain_name(name)?;
    let version = Some(version).filter(|v| v.starts_with(|c: char| c.is_ascii_digit()))?;
    Some(Package { name: name.into(), id: name.into(), version: version.into(), available: None, source: "cargo".into(), about: crate::one_line(about) })
}

fn numbers(version: &str) -> Vec<u64> {
    let release = version.split(['-', '+']).next().unwrap_or("");
    release.split('.').map(|part| part.parse().unwrap_or(0)).collect()
}

/// The version in the search output that is newer than the installed one, if any.
pub fn newer(installed: &Package, search: &str) -> Option<String> {
    let latest = search.lines().filter_map(found).find(|p| p.name == installed.name)?.version;
    (numbers(&latest) > numbers(&installed.version)).then_some(latest)
}

pub fn action_args(action: Action, id: &str) -> Result<Vec<String>, String> {
    let id = crate::plain_name(id).ok_or_else(|| format!("This id cannot be used: {id:?}"))?;
    let verb = match action {
        // Installing again builds the newer version.
        Action::Install | Action::Upgrade => "install",
        Action::Uninstall => "uninstall",
        Action::Download => return Err(crate::i18n::tr(crate::NO_DOWNLOAD)),
    };
    Ok([verb, id].map(String::from).to_vec())
}
