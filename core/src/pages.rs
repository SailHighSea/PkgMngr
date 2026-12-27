//! The web pages for a package: its own site, and what is new in it.

use crate::{github, logo, plain_name};

/// For the sources whose page follows from the id. winget's has to be asked for.
pub fn page(source: &str, id: &str, news: bool) -> Option<String> {
    let name = || plain_name(id);
    let end = |text: &'static str| if news { text } else { "" };
    Some(match source {
        "github" => {
            github::folder(id)?;
            format!("https://github.com/{id}{}", end("/releases"))
        }
        "pip" => format!("https://pypi.org/project/{}/{}", name()?, end("#history")),
        "npm" => {
            // A scoped name is "@scope/name".
            let ok = match id.strip_prefix('@') {
                Some(scoped) => scoped.split_once('/').is_some_and(|(scope, rest)| plain_name(scope).is_some() && plain_name(rest).is_some()),
                None => name().is_some(),
            };
            ok.then(|| format!("https://www.npmjs.com/package/{id}{}", end("?activeTab=versions")))?
        }
        "cargo" => format!("https://crates.io/crates/{}{}", name()?, end("/versions")),
        "choco" => format!("https://community.chocolatey.org/packages/{}", name()?),
        // "bucket/name"; the site is searched by name.
        "scoop" => format!("https://scoop.sh/#/apps?q={}", plain_name(id.rsplit('/').next()?)?),
        _ => return None,
    })
}

/// The page `winget show` names, and whether it is the one asked for: without release
/// notes, the app's website has to do.
pub fn from_show(show: &str, news: bool) -> Option<(String, bool)> {
    let notes = || logo::web_url(show.lines().find_map(|l| l.trim().strip_prefix("Release Notes Url:"))?.trim());
    match news.then(notes).flatten() {
        Some(url) => Some((url, true)),
        None => logo::homepage(show).map(|url| (url, !news)),
    }
}
