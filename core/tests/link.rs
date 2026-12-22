use pkgmngr_core::link::{is_link, repo};

#[test]
fn a_link_names_one_repository() {
    for link in ["pkgmngr://add/sharkdp/bat", "PkgMngr://add/sharkdp/bat/"] {
        assert_eq!(repo(link).as_deref(), Some("sharkdp/bat"), "{link}");
    }
}

#[test]
fn anything_else_is_refused() {
    let long = format!("pkgmngr://add/owner/{}", "a".repeat(300));
    let bad = [
        "",
        "pkgmngr:",
        "pkgmngr://add/",
        "pkgmngr://add/owner",
        "pkgmngr://add/a/b/c",
        "pkgmngr://run/owner/tool",
        "pkgmngr://add/owner/tool?install=1",
        "pkgmngr://add/owner/tool\" --x",
        "pkgmngr://add/owner%2Ftool",
        "pkgmngr://add/../tool",
        "pkgmngr://add/github.com/owner/tool",
        "https://add/owner/tool",
        long.as_str(),
    ];
    for link in bad {
        assert_eq!(repo(link), None, "{link}");
    }
    assert!(is_link("pkgmngr://nonsense") && !is_link("--flag") && !is_link(r"C:\file"));
}
