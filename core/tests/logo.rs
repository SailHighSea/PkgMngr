use pkgmngr_core::logo::{cache_name, homepage, icon_links, image_mime, web_url};

#[test]
fn the_apps_page_is_preferred_over_the_publishers() {
    let show = "Publisher Url: https://maker.example/\nHomepage: http://maker.example/app/\n";
    assert_eq!(homepage(show).as_deref(), Some("https://maker.example/app/"));
    assert_eq!(homepage("Publisher Url: https://maker.example/").as_deref(), Some("https://maker.example/"));
    assert_eq!(homepage("Version: 1.0"), None);
}

#[test]
fn only_ordinary_websites_are_visited() {
    for junk in [
        "file:///c:/x",
        "https://localhost/",
        "https://127.0.0.1/",
        "https://[::1]/",
        "https://printer.local/",
        "https://router.lan/",
        "https://nas.home.arpa/",
        "https://build.corp.internal/",
        "https://user@maker.example/",
        "https://maker.example:8080/",
        "https://maker.example/a b",
        "-o",
        "",
    ] {
        assert_eq!(web_url(junk), None, "{junk}");
    }
}

#[test]
fn the_sharpest_icon_comes_first_and_favicon_last() {
    let html = r#"<head>
        <link rel="stylesheet" href="a.css">
        <link rel="icon" sizes="32x32" href="small.png">
        <LINK REL='apple-touch-icon' HREF='//cdn.example/big.png'>
        <link rel="icon" href="vector.svg"><link rel="mask-icon" href="/mask.png">
        <link rel="icon" href="data:image/png;base64,AA">"#;
    assert_eq!(
        icon_links(html, "https://maker.example/app/index.html"),
        ["https://cdn.example/big.png", "https://maker.example/app/small.png", "https://maker.example/favicon.ico"]
    );
    for junk in ["", "<link", "<link rel=", "<link rel=\"icon\" href=", "<link rel=icon href='é"] {
        icon_links(junk, "https://maker.example");
    }
}

#[test]
fn only_pictures_and_safe_file_names_are_kept() {
    assert_eq!(image_mime(b"\x89PNG\r\n"), Some("image/png"));
    assert_eq!(image_mime(b"<!DOCTYPE html>"), None);
    assert_eq!(image_mime(b""), None);
    assert_eq!(cache_name("Maker.App").as_deref(), Some("maker.app.img"));
    for junk in ["..\\x", "a/b", "-x", "", "Maker.Ap…"] {
        assert_eq!(cache_name(junk), None, "{junk}");
    }
}
