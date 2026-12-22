//! The settings page and the package list once shared the CSS class `row`,
//! so the list's grid, hover and corners leaked into Settings.

const APP: &str = include_str!("../../ui/app.js");
const STYLE: &str = include_str!("../../ui/style.css");

#[test]
fn settings_rows_have_their_own_class() {
    let line = APP.lines().find(|l| l.starts_with("const settingRow")).unwrap();
    assert!(line.contains("className: 'setrow'"), "{line}");
    assert!(STYLE.lines().any(|l| l.starts_with(".setrow {")));
}
