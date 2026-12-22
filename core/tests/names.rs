use pkgmngr_core::names::normalize;

#[test]
fn version_and_edition_text_is_ignored() {
    assert_eq!(normalize("WinRAR 7.23 (64-bit)"), "winrar");
    assert_eq!(normalize("Microsoft Teams"), "teams");
    assert_eq!(normalize("Microsoft ASP.NET Core Runtime - 10.0.15 (x64)"), "asp.net core runtime");
    assert_eq!(normalize("Visual Studio Build Tools 2022"), "visual studio build tools 2022");
    assert_eq!(normalize("7-Zip v26.01"), "7-zip");
    assert_eq!(normalize(")((("), "");
}
