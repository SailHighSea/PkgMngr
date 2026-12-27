use pkgmngr_core::pages::{from_show, page};

#[test]
fn pages_follow_from_the_id() {
    assert_eq!(page("github", "sharkdp/bat", true).unwrap(), "https://github.com/sharkdp/bat/releases");
    assert_eq!(page("pip", "requests", false).unwrap(), "https://pypi.org/project/requests/");
    assert_eq!(page("npm", "@angular/cli", false).unwrap(), "https://www.npmjs.com/package/@angular/cli");
    assert_eq!(page("scoop", "main/neovim", false).unwrap(), "https://scoop.sh/#/apps?q=neovim");
}

#[test]
fn a_name_that_could_change_the_address_is_refused() {
    for (source, id) in [("pip", "a/../b"), ("npm", "@a"), ("npm", "a b"), ("cargo", "a?x=1"), ("choco", "-x"), ("github", "a/b/c"), ("winget", "Git.Git")] {
        assert_eq!(page(source, id, false), None, "{source} {id}");
    }
}

#[test]
fn winget_names_the_notes_or_the_website() {
    let show = "Homepage: https://example.com/\r\n  Release Notes Url: https://example.com/notes\r\n";
    assert_eq!(from_show(show, true), Some(("https://example.com/notes".into(), true)));
    assert_eq!(from_show(show, false), Some(("https://example.com/".into(), true)));
    assert_eq!(from_show("Homepage: https://example.com/", true), Some(("https://example.com/".into(), false)));
    assert_eq!(from_show("Release Notes Url: file:///c:/x", true), None);
    assert_eq!(from_show("", false), None);
}
