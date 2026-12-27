use pkgmngr_core::{
    history::{add, parse, Entry, KEPT},
    Action,
};

fn entry(time: u64) -> Entry {
    Entry {
        time,
        action: Action::Upgrade,
        id: "Git.Git".into(),
        name: "Git".into(),
        source: "winget".into(),
        from: "1".into(),
        to: "2".into(),
        ok: false,
        note: "é".repeat(1000),
    }
}

#[test]
fn entries_are_read_back_and_the_oldest_go() {
    let mut list = Vec::new();
    for time in 0..KEPT as u64 + 3 {
        add(&mut list, entry(time));
    }
    assert_eq!((list.len(), list[0].time), (KEPT, 3));
    assert_eq!(list[0].note.chars().count(), 300);
    assert_eq!(parse(&serde_json::to_vec(&list).unwrap()), Some(list));
}

#[test]
fn bad_input_never_panics() {
    for junk in [&b""[..], b"{}", b"[", b"\xff\xfe"] {
        assert_eq!(parse(junk), None);
    }
    let mixed = br#"[1, {"time":"x"}, {"time":5,"action":"uninstall","id":"a","name":"A","source":"pip","ok":true}]"#;
    let read = parse(mixed).unwrap();
    assert_eq!((read.len(), read[0].action), (1, Action::Uninstall));
}

#[test]
fn an_app_removed_another_way_is_noticed_once() {
    use pkgmngr_core::{history::removed_outside, Action, Package};
    let app = |id: &str, name: &str, source: &str| Package {
        id: id.into(),
        name: name.into(),
        version: "1".into(),
        available: None,
        source: source.into(),
        about: String::new(),
    };
    let stays = app("A.Stays", "Stays", "winget");
    let before = [
        stays.clone(),
        app("B.Gone", "Gone", "winget"),
        app("ARP\\Old", "Renamed", ""),
        app("requests", "requests", "pip"),
        app("main/neovim", "neovim", "scoop"),
    ];
    let now = [stays, app("ARP\\New", "Renamed", "")];
    let found = removed_outside(&before, &now, &["winget"], &[], 100, 200);
    // Not the renamed one, not the developer package, and not Scoop's, which did not answer.
    assert_eq!(found.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["B.Gone"]);
    assert_eq!((found[0].action, found[0].ok, found[0].time), (Action::Uninstall, true, 200));
    // What PkgMngr removed itself since the last list is already there.
    let mut ours = found[0].clone();
    ours.time = 150;
    assert!(removed_outside(&before, &now, &["winget"], &[ours.clone()], 100, 200).is_empty());
    // An older removal does not hide a new one.
    ours.time = 50;
    assert_eq!(removed_outside(&before, &now, &["winget"], &[ours], 100, 200).len(), 1);
    assert!(removed_outside(&before, &[], &["winget"], &[], 100, 200).is_empty());
}
