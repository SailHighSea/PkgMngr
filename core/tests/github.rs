use pkgmngr_core::github::{all, feed_tags, folder, guesses, latest_tag, limit_message, pick, release, repo_id, repos, Asset};

#[test]
fn a_folder_says_what_to_search_for() {
    let programs = |list: &[(&str, u64)]| list.iter().map(|(n, s)| (n.to_string(), *s)).collect::<Vec<_>>();
    assert_eq!(guesses("Rufus", &programs(&[("rufus-4.16p.exe", 5)])), ["rufus"]);
    assert_eq!(guesses("mpv (2)", &programs(&[("updater.exe", 9), ("mpv.exe", 5), ("big.exe", 7)])), ["mpv"]);
    assert_eq!(guesses("ripgrep-14.1.0-x86_64", &programs(&[("rg.exe", 5), ("unins000.exe", 9)])), ["rg", "ripgrep"]);
    assert!(guesses("2.0", &programs(&[("setup.exe", 1)])).is_empty());
}

#[test]
fn pre_releases_are_listed_and_drafts_are_not() {
    let json = r#"[{"tag_name":"v3","draft":true,"assets":[]},{"tag_name":"v2-beta","prerelease":true,"assets":[]},{"tag_name":"v1","assets":[]}]"#;
    assert_eq!(all("owner/tool", json).iter().map(|r| r.tag.as_str()).collect::<Vec<_>>(), ["v2-beta", "v1"]);
    for bad in ["", "{}", "[]"] {
        assert!(all("owner/tool", bad).is_empty(), "{bad}");
    }
}

#[test]
fn search_answers_are_read() {
    let json = r#"{"items":[{"full_name":"owner/tool","stargazers_count":12,"description":null},{"full_name":"bad name","stargazers_count":1}]}"#;
    let found = repos(json);
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].id.as_str(), found[0].stars, found[0].about.as_str()), ("owner/tool", 12, ""));
    assert!(repos("{").is_empty() && repos("[]").is_empty());
}

#[test]
fn repositories_are_named_by_text_or_address() {
    for text in ["owner/tool", " https://github.com/owner/tool ", "github.com/owner/tool.git", "https://github.com/owner/tool/releases/latest"] {
        assert_eq!(repo_id(text).as_deref(), Some("owner/tool"), "{text}");
    }
    for text in ["", "tool", "a/b/c", "-a/b", "a/..", "a b/c", "owner/", "https://example.com/a/b"] {
        assert_eq!(repo_id(text), None, "{text}");
    }
    assert_eq!(folder("owner/tool").as_deref(), Some("owner_tool"));
    assert_eq!(folder(r"..\x/y"), None);
}

fn named(names: &[&str]) -> Vec<Asset> {
    names.iter().map(|n| Asset { name: n.to_string(), url: String::new(), size: 1, sha256: None }).collect()
}

#[test]
fn the_portable_windows_file_is_picked() {
    let best = |names: &[&str]| pick(&named(names)).map(|a| a.name.clone());
    let many = [
        "tool-linux-x86_64.zip",
        "tool-windows-arm64.zip",
        "tool-windows-i686.zip",
        "tool-windows-x86_64.zip",
        "tool-x86_64-apple-darwin.zip",
        "tool-setup-x64.exe",
        "tool-windows-x86_64.zip.sha256",
    ];
    assert_eq!(best(&many).as_deref(), Some("tool-windows-x86_64.zip"));
    assert_eq!(best(&["app.exe", "app.msi"]).as_deref(), Some("app.exe"));
    assert_eq!(best(&["app-win32.zip", "app-win64.7z"]).as_deref(), Some("app-win64.7z"));
    assert_eq!(best(&["app.tar.gz", "App-Installer.exe", "app.dmg"]), None);
}

#[test]
fn only_the_repositorys_own_files_are_taken() {
    let hash = "a".repeat(64);
    let json = format!(
        r#"{{"tag_name":"v2","assets":[
        {{"name":"a.zip","size":5,"digest":"sha256:{hash}","browser_download_url":"https://github.com/Owner/Tool/releases/download/v2/a.zip"}},
        {{"name":"b.zip","size":5,"digest":null,"browser_download_url":"https://example.com/b.zip"}},
        {{"name":"..\\c.zip","size":5,"browser_download_url":"https://github.com/owner/tool/releases/download/v2/c.zip"}}]}}"#
    );
    let found = release("owner/tool", &json).unwrap();
    assert_eq!(found.tag, "v2");
    assert_eq!(found.assets.len(), 1);
    assert_eq!(found.assets[0].sha256.as_deref(), Some(hash.as_str()));
    for bad in ["", "{", "[]", r#"{"message":"Not Found"}"#, r#"{"tag_name":"","assets":[]}"#] {
        assert_eq!(release("owner/tool", bad), None, "{bad}");
    }
}

#[test]
fn tags_are_read_from_public_pages() {
    assert_eq!(latest_tag("owner/tool", "https://github.com/Owner/Tool/releases/tag/v2").as_deref(), Some("v2"));
    for bad in ["", "https://github.com/owner/tool/releases", "https://github.com/other/tool/releases/tag/v2", "https://github.com/owner/tool/releases/tag/"] {
        assert_eq!(latest_tag("owner/tool", bad), None, "{bad}");
    }
    let feed = r#"<link href="https://github.com/owner/tool/releases"/>
        <entry><link href="https://github.com/owner/tool/releases/tag/v2-beta"/>
        <content>&lt;a href=&quot;https://github.com/owner/tool/releases/tag/v9&quot;&gt;</content></entry>
        <entry><link href="https://github.com/owner/tool/releases/tag/v1"/></entry>"#;
    assert_eq!(feed_tags("owner/tool", feed), ["v2-beta", "v1"]);
    for bad in ["", "href=\"", "<html>", "href=\"https://github.com/owner/tool/releases/tag/\u{e9}"] {
        assert!(feed_tags("owner/tool", bad).is_empty(), "{bad}");
    }
    assert_eq!(latest_tag("owner/tool", "\u{e9}\u{e9}"), None);
}

#[test]
fn the_limit_message_says_when_to_try_again() {
    assert!(limit_message(Some(700), 100).ends_with("in 10 minutes."));
    assert!(limit_message(Some(130), 100).ends_with("in 1 minute."));
    for reset in [None, Some(50), Some(100), Some(999_999)] {
        assert!(limit_message(reset, 100).ends_with("later."), "{reset:?}");
    }
}
