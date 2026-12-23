//! Portable apps from a repository's latest GitHub release. A release has no manifest, so
//! which file to take is worked out from its name.

use serde_json::Value;

/// `owner/repo` from that text or from a github.com address.
pub fn repo_id(text: &str) -> Option<String> {
    let text = text.trim();
    let address = ["https://github.com/", "http://github.com/", "github.com/"].iter().find_map(|p| text.strip_prefix(p));
    let mut parts = address.unwrap_or(text).split('/');
    let (owner, repo) = (parts.next()?, parts.next()?);
    let repo = repo.strip_suffix(".git").unwrap_or(repo);
    // A pasted address may go on to a page inside the repository.
    if address.is_none() && parts.next().is_some() {
        return None;
    }
    let owner_ok = !owner.is_empty() && !owner.starts_with('-') && owner.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    (owner_ok && crate::plain_name(repo).is_some()).then(|| format!("{owner}/{repo}"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    /// Lower-case hex, when GitHub gives one.
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub tag: String,
    pub assets: Vec<Asset>,
}

/// What `api.github.com/repos/<id>/releases/latest` answers. Files that are not that
/// repository's own downloads, or whose name is not a plain file name, are left out.
pub fn release(id: &str, json: &str) -> Option<Release> {
    read(id, &serde_json::from_str(json).ok()?)
}

/// The newest of `.../releases`, a pre-release or not. Drafts are not published yet.
pub fn newest(id: &str, json: &str) -> Option<Release> {
    let list: Vec<Value> = serde_json::from_str(json).ok()?;
    read(id, list.iter().find(|r| r.get("draft").and_then(Value::as_bool) != Some(true))?)
}

/// Every published release of `.../releases`.
pub fn all(id: &str, json: &str) -> Vec<Release> {
    let list: Vec<Value> = serde_json::from_str(json).unwrap_or_default();
    list.iter().filter(|r| r.get("draft").and_then(Value::as_bool) != Some(true)).filter_map(|r| read(id, r)).collect()
}

fn read(id: &str, json: &Value) -> Option<Release> {
    let tag = json.get("tag_name")?.as_str()?;
    if tag.is_empty() || tag.len() > 100 || tag.chars().any(char::is_control) {
        return None;
    }
    let from = format!("https://github.com/{id}/releases/download/").to_lowercase();
    let assets = json
        .get("assets")?
        .as_array()?
        .iter()
        .filter_map(|a| {
            let name = a.get("name")?.as_str()?;
            let url = a.get("browser_download_url")?.as_str()?;
            let plain = !name.starts_with(['.', '-']) && !name.contains(['/', '\\', ':', '"']) && !name.chars().any(char::is_control);
            if !plain || !url.to_lowercase().starts_with(&from) {
                return None;
            }
            let sha256 = a
                .get("digest")
                .and_then(Value::as_str)
                .and_then(|d| d.strip_prefix("sha256:"))
                .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
                .map(str::to_ascii_lowercase);
            Some(Asset { name: name.into(), url: url.into(), size: a.get("size")?.as_u64()?, sha256 })
        })
        .collect();
    Some(Release { tag: tag.into(), assets })
}

/// The start of a release's page. Public pages do not count against the API's limit.
fn tag_pages(id: &str) -> String {
    format!("https://github.com/{id}/releases/tag/").to_lowercase()
}

/// The tag in the address that `github.com/<id>/releases/latest` redirects to.
pub fn latest_tag(id: &str, address: &str) -> Option<String> {
    let start = tag_pages(id);
    let tag = address.get(start.len()..).filter(|_| address.to_lowercase().starts_with(&start))?.trim_end();
    (!tag.is_empty() && !tag.contains(['"', '?', '#'])).then(|| tag.into())
}

/// The tags of `github.com/<id>/releases.atom`, newest first. Release notes come escaped
/// in the feed, so only its own links are found.
pub fn feed_tags(id: &str, feed: &str) -> Vec<String> {
    feed.split("href=\"").skip(1).filter_map(|link| latest_tag(id, link.split_once('"')?.0)).collect()
}

/// What to say when the API's hourly limit is used up. Both times are in Unix seconds.
pub fn limit_message(reset: Option<u64>, now: u64) -> String {
    let when = match reset.and_then(|reset| reset.checked_sub(now)).map(|s| s.div_ceil(60)) {
        Some(1) => "in 1 minute".into(),
        Some(minutes @ 2..=60) => format!("in {minutes} minutes"),
        _ => "later".into(),
    };
    format!("GitHub allows 60 questions an hour without an account. Try again {when}.")
}

/// The file that looks like the portable 64-bit Windows build. `None` when nothing does.
pub fn pick(assets: &[Asset]) -> Option<&Asset> {
    assets.iter().filter_map(|a| Some((score(&a.name)?, a))).max_by_key(|(score, a)| (*score, std::cmp::Reverse(a.name.len()))).map(|(_, a)| a)
}

fn score(name: &str) -> Option<i32> {
    let name = name.to_lowercase();
    let (stem, kind) = name.rsplit_once('.')?;
    let kind = match kind {
        "zip" => 3,
        "7z" => 2,
        "exe" => 1,
        _ => return None,
    };
    let words: Vec<&str> = stem.split(|c: char| !c.is_ascii_alphanumeric()).collect();
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    // "x86_64" splits into "x86" and "64".
    let x64 = has(&["x64", "amd64", "win64"]) || stem.contains("x86_64") || stem.contains("x86-64");
    let windows = x64 || stem.contains("win") && !stem.contains("darwin") || has(&["msvc", "mingw"]);
    let other = has(&[
        "linux", "mac", "macos", "osx", "darwin", "apple", "android", "freebsd", "arm", "arm64", "aarch64", "armv7", "symbols", "debug", "pdb", "src", "source",
    ]);
    let installer = stem.contains("setup") || stem.contains("install");
    if other || installer {
        return None;
    }
    let old = !x64 && has(&["x86", "i386", "i686", "win32", "ia32"]);
    Some(i32::from(x64) * 40 + i32::from(windows) * 20 + i32::from(stem.contains("portable")) * 10 - i32::from(old) * 30 + kind)
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Repo {
    pub id: String,
    pub stars: u64,
    pub about: String,
}

/// A file or folder name without version, architecture and the like: "rufus-4.16p" is "rufus".
fn bare(name: &str) -> String {
    const NOISE: &[&str] = &["x64", "x86", "x86_64", "amd64", "win", "win32", "win64", "windows", "portable", "64bit", "32bit", "bit", "release"];
    name.to_lowercase()
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty() && !NOISE.contains(w))
        // Versions: "4", "16p", "v2".
        .filter(|w| !w.trim_start_matches('v').starts_with(|c: char| c.is_ascii_digit()) || w.len() > 4 && w.ends_with("zip"))
        .collect::<Vec<_>>()
        .join("-")
}

/// What to search for, best first, from the folder's name and the programs in it (with
/// their sizes). At most two, so one folder costs at most two questions.
pub fn guesses(folder: &str, programs: &[(String, u64)]) -> Vec<String> {
    let folder = bare(folder);
    let mut found: Vec<(String, u64)> = programs
        .iter()
        .filter_map(|(name, size)| {
            let stem = bare(name.to_lowercase().strip_suffix(".exe")?);
            let helper = ["unins", "setup", "update", "install", "crash", "helper"].iter().any(|h| stem.starts_with(h));
            (!helper && !stem.is_empty()).then_some((stem, *size))
        })
        .collect();
    // The program named like the folder, then the largest.
    found.sort_by_key(|(stem, size)| (*stem != folder, std::cmp::Reverse(*size)));
    let mut guesses: Vec<String> = found.into_iter().map(|(stem, _)| stem).take(1).collect();
    if !folder.is_empty() && !guesses.contains(&folder) {
        guesses.push(folder);
    }
    guesses
}

/// What `api.github.com/search/repositories` answers.
pub fn repos(json: &str) -> Vec<Repo> {
    let json: Value = serde_json::from_str(json).unwrap_or(Value::Null);
    json.get("items")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let name = r.get("full_name")?.as_str()?;
            let id = repo_id(name).filter(|id| id == name)?;
            let about = r.get("description").and_then(Value::as_str).unwrap_or("").chars().filter(|c| !c.is_control()).take(100).collect();
            Some(Repo { id, stars: r.get("stargazers_count")?.as_u64()?, about })
        })
        .collect()
}

/// The folder an app is kept in. Owners cannot hold "_", so no two ids share one.
pub fn folder(id: &str) -> Option<String> {
    Some(repo_id(id).filter(|clean| clean == id)?.replace('/', "_"))
}
