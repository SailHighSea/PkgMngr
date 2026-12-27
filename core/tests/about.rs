//! What each app is for, as the sources that say it give it.

use pkgmngr_core::{one_line, scoop, tools::Tool, Query};

fn search() -> Query {
    Query::Search("x".into())
}

#[test]
fn cargo_search_keeps_the_description() {
    let found = Tool::Cargo.parse(&search(), "ripgrep = \"15.1.0\"    # ripgrep is a line-oriented search tool\nbare = \"1.0.0\"\n");
    assert_eq!(found[0].about, "ripgrep is a line-oriented search tool");
    assert_eq!(found[1].about, "");
}

#[test]
fn npm_search_keeps_the_description() {
    let json = r#"[{"name":"typescript","version":"5.9.3","description":"TypeScript is a language for application scale JavaScript development"},{"name":"bare","version":"1.0.0"}]"#;
    let found = Tool::Npm.parse(&search(), json);
    assert_eq!(found[0].about, "TypeScript is a language for application scale JavaScript development");
    assert_eq!(found[1].about, "");
}

#[test]
fn scoop_descriptions_come_from_the_manifests_on_this_pc() {
    let root = std::env::temp_dir().join(format!("pkgmngr-about-{}", std::process::id()));
    let bucket = root.join("buckets").join("main").join("bucket");
    std::fs::create_dir_all(&bucket).unwrap();
    std::fs::write(bucket.join("neovim.json"), r#"{"version":"0.11.5","description":"Vim-fork focused on extensibility and usability"}"#).unwrap();
    let mut found = Tool::Scoop.parse(&search(), "Name   Version Source Binaries\n----   ------- ------ --------\nneovim 0.11.5  main\nother  1.0     main\n");
    scoop::describe(&root, &mut found);
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(found[0].about, "Vim-fork focused on extensibility and usability");
    assert_eq!(found[1].about, "");
}

#[test]
fn a_description_is_one_short_line() {
    assert_eq!(one_line("  two\nlines\u{7}\tand  spaces "), "two lines and spaces");
    let long = one_line(&"word ".repeat(60));
    assert!(long.ends_with('…') && long.chars().count() <= 161, "{long}");
}
