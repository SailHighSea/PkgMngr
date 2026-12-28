//! npm global packages. Every list is asked for as JSON.

use serde_json::Value;

use crate::{Action, Package, Query};

pub fn args(query: &Query) -> Option<Vec<String>> {
    let parts: Vec<&str> = match query {
        Query::Search(text) => {
            let text = text.trim();
            if text.is_empty() || text.starts_with('-') {
                return None;
            }
            vec!["search", "--json", "--searchlimit=20", text]
        }
        Query::Installed => vec!["ls", "--global", "--depth=0", "--json"],
        Query::Updates => vec!["outdated", "--global", "--json"],
        Query::Machine => return None,
    };
    Some(parts.into_iter().map(String::from).collect())
}

pub fn parse(query: &Query, output: &str) -> Vec<Package> {
    // A notice may come before the JSON.
    let start = output.find(if matches!(query, Query::Search(_)) { '[' } else { '{' });
    let Some(Ok(json)) = start.map(|s| serde_json::from_str::<Value>(&output[s..])) else { return Vec::new() };
    let text = |value: &Value, key: &str| value.get(key).and_then(Value::as_str).map(str::to_string);
    match query {
        Query::Search(_) => json
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| {
                let mut found = package(&text(e, "name")?, &text(e, "version")?, None)?;
                found.about = crate::one_line(&text(e, "description").unwrap_or_default());
                Some(found)
            })
            .collect(),
        Query::Installed => json
            .get("dependencies")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter_map(|(name, e)| package(name, &text(e, "version")?, None))
            .collect(),
        Query::Updates => json
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(name, e)| {
                let (current, latest) = (text(e, "current")?, text(e, "latest")?);
                if current == latest {
                    return None;
                }
                package(name, &current, Some(latest))
            })
            .collect(),
        Query::Machine => Vec::new(),
    }
}

/// `name` or `@scope/name`. Anything else with a slash would be read as a folder or a
/// GitHub address.
pub(crate) fn valid_id(id: &str) -> Option<&str> {
    let ok = match id.strip_prefix('@') {
        Some(scoped) => scoped.split_once('/').is_some_and(|(scope, name)| crate::plain_name(scope).is_some() && crate::plain_name(name).is_some()),
        None => crate::plain_name(id).is_some(),
    };
    ok.then_some(id)
}

fn package(name: &str, version: &str, available: Option<String>) -> Option<Package> {
    valid_id(name)?;
    Some(Package { name: name.into(), id: name.into(), version: version.into(), available, source: "npm".into(), about: String::new() })
}

pub fn action_args(action: Action, id: &str) -> Result<Vec<String>, String> {
    let id = valid_id(id).ok_or_else(|| format!("This id cannot be used: {id:?}"))?;
    let (verb, target) = match action {
        Action::Install => ("install", id.to_string()),
        // `npm update` stops at the newest version of the same major number.
        Action::Upgrade => ("install", format!("{id}@latest")),
        Action::Uninstall if id == "npm" => return Err("npm cannot remove itself here.".into()),
        Action::Uninstall => ("uninstall", id.to_string()),
        Action::Download => return Err(crate::i18n::tr(crate::NO_DOWNLOAD)),
    };
    Ok(vec![verb.into(), "--global".into(), target])
}
