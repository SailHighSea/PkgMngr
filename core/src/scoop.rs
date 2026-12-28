//! Scoop. `export` prints JSON; `status` and `search` print PowerShell tables.

use std::path::Path;

use serde::Deserialize;

use crate::{Action, Package, Query};

/// Scoop's own documented installer. It is not in winget.
pub const SETUP: &str = "irm https://get.scoop.sh | iex";

pub fn args(query: &Query) -> Option<Vec<String>> {
    let parts: Vec<&str> = match query {
        Query::Search(text) => vec!["search", crate::plain_name(text.trim())?],
        Query::Installed => vec!["export"],
        Query::Updates => vec!["status"],
        Query::Machine => return None,
    };
    Some(parts.into_iter().map(String::from).collect())
}

#[derive(Deserialize)]
struct Export {
    #[serde(default)]
    apps: Vec<App>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct App {
    name: String,
    #[serde(default)]
    version: String,
}

/// Whether `scoop export` printed a list at all. An empty one is a list; an error or a
/// half-written answer is not, and must not be taken for "no apps installed".
pub fn export_readable(output: &str) -> bool {
    output.find('{').is_some_and(|start| serde_json::from_str::<Export>(&output[start..]).is_ok())
}

pub fn parse(query: &Query, output: &str) -> Vec<Package> {
    match query {
        Query::Installed => {
            let json = output.find('{').map_or("", |start| &output[start..]);
            let export: Export = serde_json::from_str(json).unwrap_or(Export { apps: Vec::new() });
            export.apps.into_iter().filter_map(|a| package(&a.name, &a.name, &a.version, None)).collect()
        }
        // Name, Installed Version, Latest Version, ...
        Query::Updates => table(output)
            .into_iter()
            .filter_map(|row| {
                let [name, version, latest, ..] = row.as_slice() else { return None };
                if latest.is_empty() || latest == version {
                    return None;
                }
                package(name, name, version, Some(latest.clone()))
            })
            .collect(),
        // Name, Version, Source (the bucket), ...
        Query::Search(_) => table(output)
            .into_iter()
            .filter_map(|row| {
                let [name, version, bucket, ..] = row.as_slice() else { return None };
                let id = if bucket.is_empty() { name.clone() } else { format!("{bucket}/{name}") };
                package(name, &id, version, None)
            })
            .collect(),
        Query::Machine => Vec::new(),
    }
}

fn package(name: &str, id: &str, version: &str, available: Option<String>) -> Option<Package> {
    crate::plain_name(name)?;
    valid_id(id)?;
    Some(Package { name: name.into(), id: id.into(), version: version.into(), available, source: "scoop".into(), about: String::new() })
}

/// Fills in each found app's description from its manifest, which Scoop keeps on this PC
/// (`<root>\buckets\<bucket>\bucket\<name>.json`). An app whose manifest cannot be read
/// keeps an empty one. Ids were checked by `valid_id`, so they hold no path parts.
pub fn describe(root: &Path, found: &mut [Package]) {
    for app in found.iter_mut() {
        let Some((bucket, name)) = app.id.split_once('/') else { continue };
        let manifest = root.join("buckets").join(bucket).join("bucket").join(format!("{name}.json"));
        let Ok(bytes) = std::fs::read(manifest) else { continue };
        let Ok(json) = serde_json::from_slice::<serde_json::Value>(&bytes) else { continue };
        if let Some(text) = json.get("description").and_then(serde_json::Value::as_str) {
            app.about = crate::one_line(text);
        }
    }
}

/// Rows under each line of dashes; the dash groups give the columns.
fn table(output: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut columns: Vec<usize> = Vec::new();
    for line in output.lines().map(str::trim_end) {
        if line.starts_with("--") && line.chars().all(|c| c == '-' || c == ' ') {
            let bytes = line.as_bytes();
            columns = (0..bytes.len()).filter(|&i| bytes[i] == b'-' && (i == 0 || bytes[i - 1] == b' ')).collect();
        } else if line.is_empty() {
            columns.clear();
        } else if !columns.is_empty() {
            let chars: Vec<char> = line.chars().collect();
            let cell = |i: usize| {
                let start = columns[i].min(chars.len());
                let end = columns.get(i + 1).map_or(chars.len(), |&next| next.min(chars.len()));
                chars[start..end].iter().collect::<String>().trim().to_string()
            };
            rows.push((0..columns.len()).map(cell).collect());
        }
    }
    rows
}

/// `name` or `bucket/name`.
fn valid_id(id: &str) -> Option<&str> {
    let mut parts = id.split('/');
    let (first, second) = (parts.next()?, parts.next());
    crate::plain_name(first)?;
    if let Some(second) = second {
        crate::plain_name(second)?;
    }
    parts.next().is_none().then_some(id)
}

pub fn action_args(action: Action, id: &str) -> Result<Vec<String>, String> {
    let id = valid_id(id).ok_or_else(|| format!("This id cannot be used: {id:?}"))?;
    let verb = match action {
        Action::Install => "install",
        Action::Upgrade => "update",
        Action::Uninstall => "uninstall",
        Action::Download => return Err(crate::i18n::tr(crate::NO_DOWNLOAD)),
    };
    Ok([verb, id].map(String::from).to_vec())
}

/// Scoop often exits with 0 after failing, so its messages are checked too.
pub fn succeeded(code: i32, output: &str) -> bool {
    code == 0
        && !output.lines().any(|line| {
            let line = line.trim_start();
            line.starts_with("ERROR") || line.starts_with("Couldn't find")
        })
}
