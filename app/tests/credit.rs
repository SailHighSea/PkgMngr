//! Slint's Royalty-free licence asks for a credit: its `AboutSlint` block in the app, or its
//! badge on a public page. PkgMngr uses the badge, so the README must keep it.

#[test]
fn slint_is_credited() {
    let readme = include_str!("../../README.md");
    let about = include_str!("../ui/about.slint");
    assert!(about.contains("AboutSlint {") || readme.contains("logo/MadeWithSlint-logo"), "neither About nor the README credits Slint");
}
