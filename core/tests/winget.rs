//! Synthetic output in winget's table format.

use pkgmngr_core::{winget, Action, Query};

const SEARCH: &str = "\r   - \r   \\ \rName            Id               Version  Match        Source\r
--------------------------------------------------------------\r
Sample Editor   Example.Editor   1.2.3    Tag: sample  winget\r
示例应用        Example.Cjk      4.0                   winget\r
";

const UPGRADE: &str = "Name            Id               Version  Available  Source
------------------------------------------------------------
Sample Editor   Example.Editor   1.2.3    1.3.0      winget
Old Tool        Example.Old      < 2.0    2.1        winget
2 upgrades available.

The following packages have an upgrade available, but require explicit targeting for upgrade:
Name     Id            Version Available Source
------------------------------------------------
Pinned   Example.Pin   1.0     2.0       winget
";

const LIST: &str = "Name          Id                                  Version  Source
--------------------------------------------------------------------
Sample App    ARP\\Machine\\X64\\Sample App          2.0
Sample Tool   Example.Tool                        3.1      winget
";

#[test]
fn search_has_no_available_version() {
    let found = winget::parse(&Query::Search("sample".into()), SEARCH);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].id, "Example.Editor");
    assert_eq!(found[0].available, None);
    assert_eq!(found[0].source, "winget");
    assert_eq!(found[1].name, "示例应用");
    assert_eq!(found[1].id, "Example.Cjk");
    assert_eq!(found[1].version, "4.0");
}

#[test]
fn updates_reads_both_tables_and_skips_footers() {
    let found = winget::parse(&Query::Updates, UPGRADE);
    let ids: Vec<&str> = found.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["Example.Editor", "Example.Old", "Example.Pin"]);
    assert_eq!(found[0].available.as_deref(), Some("1.3.0"));
    assert_eq!(found[1].version, "< 2.0");
}

#[test]
fn installed_keeps_ids_with_spaces_and_missing_source() {
    let found = winget::parse(&Query::Installed, LIST);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].id, "ARP\\Machine\\X64\\Sample App");
    assert_eq!(found[0].source, "");
    assert_eq!(found[1].source, "winget");
}

#[test]
fn machine_wide_installs_are_listed_like_installed_ones() {
    let args = winget::args(&Query::Machine).unwrap();
    assert_eq!(args[..3], ["list", "--scope", "machine"]);
    assert_eq!(winget::parse(&Query::Machine, LIST), winget::parse(&Query::Installed, LIST));
}

#[test]
fn malformed_output_never_panics() {
    for text in ["", "----------", "\n----------\n", "a\n----------\nb", "示\n----------\n示示示示"] {
        assert!(winget::parse(&Query::Updates, text).is_empty());
    }
    for end in (0..UPGRADE.len()).filter(|&i| UPGRADE.is_char_boundary(i)) {
        winget::parse(&Query::Updates, &UPGRADE[end..]);
        winget::parse(&Query::Updates, &UPGRADE[..end]);
    }
}

#[test]
fn search_text_cannot_become_an_option() {
    assert!(winget::args(&Query::Search("--force".into())).is_err());
    assert!(winget::args(&Query::Search("  ".into())).is_err());
    let args = winget::args(&Query::Search("a & b".into())).unwrap();
    assert_eq!(args[..3], ["search", "--query", "a & b"]);
}

#[test]
fn action_commands_are_exact_and_safe_to_paste() {
    let args = winget::action_args(Action::Upgrade, "Example.Editor", "winget").unwrap();
    assert_eq!(
        winget::command_line(&args),
        "winget upgrade --exact --id Example.Editor --source winget --accept-package-agreements --accept-source-agreements --disable-interactivity"
    );
    let args = winget::action_args(Action::Uninstall, "ARP\\Machine\\It's; & Co", "").unwrap();
    assert_eq!(winget::command_line(&args), "winget uninstall --exact --id 'ARP\\Machine\\It''s; & Co' --accept-source-agreements --disable-interactivity");
    for bad in ["", "--all", "Cut.Off…", "a\nb"] {
        assert!(winget::action_args(Action::Install, bad, "winget").is_err(), "{bad:?}");
    }
}

#[test]
fn only_winget_downloads_an_installer() {
    use pkgmngr_core::{tools::Tool, Action};
    let args = Tool::Winget.action_args(Action::Download, "Git.Git", "winget").unwrap();
    assert_eq!(args[..4], ["download", "--exact", "--id", "Git.Git"]);
    assert!(args.iter().any(|a| a == "--accept-package-agreements"));
    for tool in [Tool::Scoop, Tool::Choco, Tool::Pip, Tool::Npm, Tool::Cargo] {
        assert!(tool.action_args(Action::Download, "x", tool.name()).is_err(), "{}", tool.name());
    }
}
