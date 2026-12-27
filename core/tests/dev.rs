use pkgmngr_core::{backup, cargo, developer, npm, pip, tools::Tool, Action, Package, Query};

fn ids(packages: &[Package]) -> Vec<(&str, &str, Option<&str>)> {
    packages.iter().map(|p| (p.id.as_str(), p.version.as_str(), p.available.as_deref())).collect()
}

#[test]
fn pip_lists_and_search_are_read() {
    let list = r#"[{"name": "openpyxl", "version": "3.1.5"}, {"name": "pillow", "version": "11.0.0"}]"#;
    assert_eq!(ids(&pip::parse(&Query::Installed, list)), [("openpyxl", "3.1.5", None), ("pillow", "11.0.0", None)]);
    let old = r#"[{"name": "pypdf", "version": "7.1.1", "latest_version": "7.4.2", "latest_filetype": "wheel"}]"#;
    assert_eq!(ids(&pip::parse(&Query::Updates, old)), [("pypdf", "7.1.1", Some("7.4.2"))]);
    let found = "requests (2.34.2)\nAvailable versions: 2.34.2, 2.34.1\n";
    assert_eq!(ids(&pip::parse(&Query::Search("requests".into()), found)), [("requests", "2.34.2", None)]);
}

#[test]
fn npm_lists_and_search_are_read() {
    let list = r#"{"name": "node", "dependencies": {"npm": {"version": "11.20.0"}, "@scope/tool": {"version": "1.0.0"}}}"#;
    assert_eq!(ids(&npm::parse(&Query::Installed, list)), [("@scope/tool", "1.0.0", None), ("npm", "11.20.0", None)]);
    let old = r#"{"npm": {"current": "11.20.0", "wanted": "12.2.3", "latest": "12.2.3"}}"#;
    assert_eq!(ids(&npm::parse(&Query::Updates, old)), [("npm", "11.20.0", Some("12.2.3"))]);
    let found = "\n[\n{\"name\":\"typescript\",\"version\":\"7.1.2\",\"maintainers\":[{}]}\n]\n";
    assert_eq!(ids(&npm::parse(&Query::Search("typescript".into()), found)), [("typescript", "7.1.2", None)]);
}

#[test]
fn cargo_lists_search_and_newer_versions() {
    let list = "ripgrep v14.1.0:\n    rg.exe\nmine v0.1.0 (D:\\code\\mine):\n    mine.exe\n";
    assert_eq!(ids(&cargo::parse(&Query::Installed, list)), [("ripgrep", "14.1.0", None), ("mine", "0.1.0", None)]);
    let checked = cargo::parse(&Query::Updates, list);
    assert_eq!(ids(&checked), [("ripgrep", "14.1.0", None)], "a local build is not looked up");
    let found = "ripgrep = \"16.0.0\"       # line-oriented search\ngist-search = \"1.3.2\"\n... and 939 crates more\n";
    assert_eq!(ids(&cargo::parse(&Query::Search("ripgrep".into()), found)).len(), 2);
    assert_eq!(cargo::newer(&checked[0], found).as_deref(), Some("16.0.0"));
    assert_eq!(cargo::newer(&checked[0], "ripgrep = \"14.1.0\""), None);
    assert_eq!(cargo::newer(&checked[0], "ripgrep = \"9.0.0\""), None);
}

#[test]
fn bad_output_gives_nothing() {
    for text in ["", "[", "{", "[1,2]", "{\"a\":[]}", " = \"", "x v:", "()", "\u{e9} (\u{e9})", "{\"error\":{\"code\":\"E\"}}"] {
        for tool in [Tool::Pip, Tool::Npm, Tool::Cargo] {
            for query in [Query::Search("x".into()), Query::Installed, Query::Updates] {
                assert!(tool.parse(&query, text).is_empty(), "{text:?}");
            }
        }
    }
}

#[test]
fn commands_and_unsafe_names() {
    let line = |tool: Tool, action, id| tool.action_args(action, id, "").map(|a| a.join(" "));
    assert_eq!(line(Tool::Pip, Action::Upgrade, "pypdf").unwrap(), "install --upgrade pypdf");
    assert_eq!(line(Tool::Pip, Action::Uninstall, "pypdf").unwrap(), "uninstall --yes pypdf");
    assert_eq!(line(Tool::Npm, Action::Upgrade, "@scope/tool").unwrap(), "install --global @scope/tool@latest");
    assert_eq!(line(Tool::Cargo, Action::Upgrade, "ripgrep").unwrap(), "install ripgrep");
    for bad in ["", "-r", "a b", "user/repo", "..\\x", "@scope", "https://x"] {
        for tool in [Tool::Pip, Tool::Npm, Tool::Cargo] {
            assert!(line(tool, Action::Install, bad).is_err(), "{bad}");
        }
    }
    assert!(line(Tool::Pip, Action::Uninstall, "PIP").is_err());
    assert!(line(Tool::Npm, Action::Uninstall, "npm").is_err());
    assert!(Tool::Npm.query_args(&Query::Search("--x".into())).is_none());
}

#[test]
fn developer_packages_are_kept_apart_from_apps() {
    assert!(developer("npm") && !developer("winget") && !developer(""));
    let package = |id: &str, name: &str, source: &str| Package {
        name: name.into(),
        id: id.into(),
        version: "1".into(),
        available: None,
        source: source.into(),
        about: String::new(),
    };
    let wanted = [backup::App { id: "Git.Git".into(), source: "winget".into(), name: "git".into() }];
    let installed = [package("git", "git", "pip"), package("copilot", "copilot", "npm")];
    let result = backup::compare(&wanted, &installed);
    assert_eq!(result.install.len(), 1, "a pip package is not the program");
    assert!(result.extras.is_empty());
    assert!(pkgmngr_core::leftovers::remember(Vec::new(), &installed).is_empty());
}

#[test]
fn pasted_commands_for_developer_tools() {
    let steps = backup::parse_commands("npm install -g @scope/tool@1.2.0 typescript; npm i left-pad; pip install -r list.txt openpyxl; cargo install ripgrep");
    let got: Vec<(&str, &str)> = steps.iter().map(|s| (s.app.source.as_str(), s.app.id.as_str())).collect();
    assert_eq!(got, [("npm", "@scope/tool"), ("npm", "typescript"), ("pip", "openpyxl"), ("cargo", "ripgrep")]);
}
