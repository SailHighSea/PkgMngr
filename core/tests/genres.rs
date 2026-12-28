use std::collections::HashSet;

use pkgmngr_core::{
    genres::{found, GENRES},
    winget::action_args,
    Action,
};

#[test]
fn every_category_has_tags_and_apps_that_can_be_installed() {
    let mut seen = HashSet::new();
    for genre in GENRES {
        assert!(seen.insert(genre.id), "{} twice", genre.id);
        assert!(!genre.tags.is_empty() && !genre.apps.is_empty(), "{}", genre.id);
        for tag in genre.tags {
            assert!(!tag.starts_with('-') && !tag.contains(' '), "{tag}");
        }
        for (id, name, about) in genre.apps {
            assert!(!name.is_empty() && !about.is_empty() && action_args(Action::Install, id, "winget").is_ok(), "{id}");
        }
    }
}

#[test]
fn tag_results_are_merged_by_name_and_listed_as_winget() {
    let table = |rows: &str| format!("Name    Id        Version Match\n-------------------------------\n{rows}");
    let first = table("Zed     a.Zed     1.0     Tag: x\nalpha   b.Alpha   2.0     Tag: x\n");
    let second = table("Zed     a.Zed     1.0     Tag: y\n");
    let all = found(&[first, second, "No package found.".into()]);
    let ids: Vec<_> = all.iter().map(|p| (p.id.as_str(), p.source.as_str())).collect();
    assert_eq!(ids, [("b.Alpha", "winget"), ("a.Zed", "winget")]);
}

#[test]
fn a_category_lists_its_picked_apps_in_order() {
    for genre in GENRES {
        let picked = genre.picked();
        assert_eq!(picked.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), genre.apps.iter().map(|a| a.0).collect::<Vec<_>>());
        assert!(picked.iter().all(|p| p.source == "winget" && !p.name.is_empty() && !p.about.is_empty()));
    }
}
