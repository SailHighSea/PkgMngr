//! Chocolatey 2.x. With `--limit-output` each line is `name|version...`.

use crate::{Action, Package, Query};

/// Exit codes that mean success; 1641 and 3010 ask for a restart.
pub const SUCCESS: [i32; 3] = [0, 1641, 3010];

pub fn args(query: &Query) -> Option<Vec<String>> {
    let parts: Vec<&str> = match query {
        Query::Search(text) => vec!["search", crate::plain_name(text.trim())?],
        Query::Installed => vec!["list"],
        Query::Updates => vec!["outdated"],
        Query::Machine => return None,
    };
    Some(parts.into_iter().chain(["--limit-output"]).map(String::from).collect())
}

pub fn parse(query: &Query, output: &str) -> Vec<Package> {
    output
        .lines()
        .filter_map(|line| {
            let mut fields = line.trim().split('|');
            let name = crate::plain_name(fields.next()?)?;
            let version = fields.next()?;
            let available = match query {
                Query::Updates => Some(fields.next()?.to_string()).filter(|new| new != version),
                _ => None,
            };
            if version.is_empty() || version.contains(' ') || (*query == Query::Updates && available.is_none()) {
                return None;
            }
            Some(Package { name: name.into(), id: name.into(), version: version.into(), available, source: "choco".into(), about: String::new() })
        })
        .collect()
}

pub fn action_args(action: Action, id: &str) -> Result<Vec<String>, String> {
    let id = crate::plain_name(id).ok_or_else(|| format!("This id cannot be used: {id:?}"))?;
    let verb = match action {
        Action::Install => "install",
        Action::Upgrade => "upgrade",
        Action::Uninstall => "uninstall",
        Action::Download => return Err(crate::i18n::tr(crate::NO_DOWNLOAD)),
    };
    Ok([verb, id, "--yes"].map(String::from).to_vec())
}
