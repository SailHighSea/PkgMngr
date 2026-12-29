use pkgmngr_core::{
    github::{Asset, Release},
    selfupdate::{asset, highest, highest_tag, is_self, newer},
};

#[test]
fn only_a_later_version_is_an_update() {
    for (current, tag) in [("0.0.1", "v0.0.2"), ("0.0.9", "v0.0.10"), ("0.9.0", "v1.0"), ("0.0.1-dev-101", "v0.0.1"), ("1.0.0-beta.9", "v1.0.0-beta.10")] {
        assert!(newer(current, tag), "{current} {tag}");
    }
    for (current, tag) in
        [("0.0.1", "v0.0.1"), ("0.0.2", "v0.0.1"), ("0.0.2-dev-3", "v0.0.1"), ("1.0.0", "v1.0.0-beta"), ("0.0.1", "nightly"), ("0.0.1", ""), ("demo", "v1.0.0")]
    {
        assert!(!newer(current, tag), "{current} {tag}");
    }
}

#[test]
fn the_releases_own_zip_is_taken() {
    let named = |name: &str| Asset { name: name.into(), url: String::new(), size: 1, sha256: None };
    let mut release = Release { tag: "v0.0.2".into(), assets: vec![named("PkgMngr_v0.0.2.zip.sha256"), named("other.zip"), named("PkgMngr_v0.0.2.zip")] };
    assert_eq!(asset(&release).unwrap().name, "PkgMngr_v0.0.2.zip");
    release.assets.pop();
    assert_eq!(asset(&release), None);
}

#[test]
fn the_highest_version_wins_whatever_the_order() {
    let tagged = |tag: &str| Release { tag: tag.into(), assets: Vec::new() };
    let best = |tags: &[&str]| highest(tags.iter().map(|t| tagged(t)).collect()).map(|r| r.tag);
    assert_eq!(best(&["v0.0.1-dev-2", "v0.0.1", "v0.0.1-dev-10"]).as_deref(), Some("v0.0.1"));
    assert_eq!(best(&["v0.0.1", "v0.0.2-dev-1"]).as_deref(), Some("v0.0.2-dev-1"));
    // No hyphen before the number, and GitHub lists dev9 first.
    assert_eq!(best(&["v0.6.8-dev9", "v0.6.8-dev11", "v0.6.8-dev10"]).as_deref(), Some("v0.6.8-dev11"));
    assert_eq!(best(&[]), None);
}

#[test]
fn the_repository_is_recognised_in_any_case() {
    assert!(is_self("sailhighsea/pkgmngr"));
    assert!(!is_self("owner/PkgMngr"));
}

// A later-dated fix of an older line must not win over a higher pre-release.
#[test]
fn the_highest_tag_is_stable_or_pre() {
    let best = |tags: &[&str]| highest_tag(&tags.iter().map(|t| t.to_string()).collect::<Vec<_>>()).cloned();
    assert_eq!(best(&["v1.0.1", "v2.0.0-dev1"]), Some("v2.0.0-dev1".into()));
    assert_eq!(best(&["v2.0.0-dev1", "v2.0.0"]), Some("v2.0.0".into()));
    assert_eq!(best(&["nightly", "older"]), Some("nightly".into()), "not versions: GitHub's order");
}
