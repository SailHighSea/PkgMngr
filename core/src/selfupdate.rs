//! PkgMngr's own releases: which one is newer than the running copy, and which file it is.

use crate::github::{Asset, Release};

/// Where PkgMngr is published.
pub const REPO: &str = "SailHighSea/PkgMngr";

pub fn is_self(id: &str) -> bool {
    id.eq_ignore_ascii_case(REPO)
}

/// The numbers of "v1.2.3-dev-4", and what follows the first "-".
fn parts(version: &str) -> Option<(Vec<u64>, Option<&str>)> {
    let version = version.strip_prefix(['v', 'V']).unwrap_or(version);
    let (numbers, pre) = match version.split_once('-') {
        Some((numbers, pre)) => (numbers, Some(pre)),
        None => (version, None),
    };
    let mut numbers = numbers.split('.').map(|n| n.parse().ok()).collect::<Option<Vec<u64>>>()?;
    numbers.resize(numbers.len().max(3), 0);
    Some((numbers, pre))
}

/// "beta.10" comes after "beta.9", and "dev11" after "dev9": numbers inside a word count as numbers.
fn pre_key(pre: &str) -> Vec<(u64, &str)> {
    pre.split(['.', '-'])
        .flat_map(|word| {
            let (text, number) = word.split_at(word.trim_end_matches(|c: char| c.is_ascii_digit()).len());
            [text, number]
        })
        .filter(|w| !w.is_empty())
        .map(|w| w.parse().map_or((u64::MAX, w), |n| (n, "")))
        .collect()
}

/// Whether `tag` is a later version than `current`. A finished version comes after its own
/// test builds. A tag that is not a version is never offered.
pub fn newer(current: &str, tag: &str) -> bool {
    let (Some((mine, my_pre)), Some((theirs, their_pre))) = (parts(current), parts(tag)) else { return false };
    if mine != theirs {
        return theirs > mine;
    }
    match (my_pre, their_pre) {
        (Some(_), None) => true,
        (Some(a), Some(b)) => pre_key(b) > pre_key(a),
        (None, _) => false,
    }
}

/// The highest version of them. GitHub's own order goes by date, which does not tell a
/// pre-release from the release made of the same commit.
pub fn highest(releases: Vec<Release>) -> Option<Release> {
    releases.into_iter().reduce(|best, next| if newer(&best.tag, &next.tag) { next } else { best })
}

/// The same choice among bare tags, newest first.
pub fn highest_tag(tags: &[String]) -> Option<&String> {
    tags.iter().reduce(|best, next| if newer(best, next) { next } else { best })
}

/// The release's `PkgMngr_<tag>.zip`, as the release workflow names it.
pub fn asset(release: &Release) -> Option<&Asset> {
    let name = format!("PkgMngr_{}.zip", release.tag);
    release.assets.iter().find(|a| a.name.eq_ignore_ascii_case(&name))
}
