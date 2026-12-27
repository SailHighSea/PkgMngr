//! Synthetic output in the documented formats of Chocolatey and Scoop.

use pkgmngr_core::{tools::Tool, winget, Action, Query};

fn line(tool: Tool, action: Action, id: &str) -> String {
    winget::command_line_for(tool.name(), &tool.action_args(action, id, tool.name()).unwrap())
}

#[test]
fn chocolatey_lists() {
    let installed = Tool::Choco.parse(&Query::Installed, "git|2.55.0\r\n7zip|26.1\r\n2 packages installed.\r\n");
    assert_eq!(installed.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["git", "7zip"]);
    let updates = Tool::Choco.parse(&Query::Updates, "git|2.55.0|2.56.0|false\nsame|1|1|true\n");
    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0].available.as_deref(), Some("2.56.0"));
    assert_eq!(updates[0].source, "choco");
}

#[test]
fn scoop_lists() {
    let export = "WARN  old\r\n{\"buckets\":[],\"apps\":[{\"Name\":\"ripgrep\",\"Version\":\"15.1.0\",\"Source\":\"main\"}]}";
    let installed = Tool::Scoop.parse(&Query::Installed, export);
    assert_eq!((installed[0].id.as_str(), installed[0].version.as_str()), ("ripgrep", "15.1.0"));
    assert!(pkgmngr_core::scoop::export_readable(export));
    assert!(pkgmngr_core::scoop::export_readable("{\"buckets\":[],\"apps\":[]}"), "no apps is still a list");
    for broken in ["", "ERROR 'git' isn't installed.", "{\"apps\":[{\"Name\":", "WARN only\r\n"] {
        assert!(!pkgmngr_core::scoop::export_readable(broken), "{broken:?}");
    }

    let status = "WARN  Scoop out of date.\n\nName    Installed Version Latest Version Missing Dependencies Info\n----    ----------------- -------------- -------------------- ----\nripgrep 15.0.0            15.1.0\nheld    1.0                                                   Held\n\n";
    let updates = Tool::Scoop.parse(&Query::Updates, status);
    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0].available.as_deref(), Some("15.1.0"));

    let search = "Results from local buckets...\n\nName    Version Source Binaries\n----    ------- ------ --------\nripgrep 15.1.0  main\n";
    let found = Tool::Scoop.parse(&Query::Search("rip".into()), search);
    assert_eq!(found[0].id, "main/ripgrep");
}

#[test]
fn commands_per_tool() {
    assert_eq!(line(Tool::Choco, Action::Upgrade, "git"), "choco upgrade git --yes");
    assert_eq!(line(Tool::Scoop, Action::Upgrade, "ripgrep"), "scoop update ripgrep");
    assert_eq!(line(Tool::Scoop, Action::Install, "main/ripgrep"), "scoop install 'main/ripgrep'");
    for bad in ["", "-y", "a b", "a;b", "a/b/c", "..\\x"] {
        assert!(Tool::Scoop.action_args(Action::Install, bad, "scoop").is_err(), "{bad:?}");
        assert!(Tool::Choco.action_args(Action::Install, bad, "choco").is_err(), "{bad:?}");
    }
    assert!(Tool::Choco.query_args(&Query::Search("a & b".into())).is_none());
}

#[test]
fn failures_are_noticed() {
    assert!(Tool::Choco.succeeded(3010, ""));
    assert!(!Tool::Scoop.succeeded(0, "Installing...\nERROR hash check failed"));
}

#[test]
fn junk_never_panics() {
    for text in ["", "|", "a|", "{", "{\"apps\":3}", "--\nx", "----  --\né", "-- --\n\t"] {
        for tool in Tool::ALL {
            for query in [Query::Installed, Query::Updates, Query::Search("x".into())] {
                tool.parse(&query, text);
            }
        }
    }
}

#[test]
fn versions_are_picked_out() {
    assert_eq!(Tool::version_in("v1.30.320\r\n").as_deref(), Some("1.30.320"));
    assert_eq!(Tool::version_in("2.8.0").as_deref(), Some("2.8.0"));
    assert_eq!(Tool::version_in("Current Scoop version:\nv0.5.3 - Released at 2026-01-02").as_deref(), Some("0.5.3"));
    assert_eq!(Tool::version_in("no number. 3 ..").as_deref(), None);
}

#[test]
fn chrome_answering_19_has_been_uninstalled() {
    let output = "Found Google Chrome [Google.Chrome.EXE]\nUninstall failed with exit code: 19";
    assert!(Tool::Winget.succeeded(-1978335184, output));
    assert!(!Tool::Winget.succeeded(-1978335184, "Found Sample [A.Sample]\nUninstall failed with exit code: 19"));
}

#[test]
fn a_switched_off_source_is_not_searched_or_checked() {
    let off = ["pip".to_string()];
    assert!(Tool::Pip.skipped(&Query::Search("x".into()), &off));
    assert!(Tool::Pip.skipped(&Query::Updates, &off));
    assert!(!Tool::Npm.skipped(&Query::Updates, &off));
    assert!(!Tool::Pip.skipped(&Query::Installed, &off), "installed lists stay whole");
    assert!(!Tool::Pip.skipped(&Query::Machine, &off));
}
