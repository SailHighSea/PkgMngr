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
