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

#[test]
fn the_terminal_starts_tidy_and_short() {
    assert!(APP.contains("full: 'Full log' }, initial: 'tidy' },"));
    assert!(APP.contains("short: 'Short' }, initial: 'short' },"));
    assert!(APP.contains("return stored in options ? stored : initial ||"));
}

#[test]
fn close_to_tray_starts_off_and_the_first_close_asks() {
    assert!(APP.contains("options: { on: 'On', off: 'Off' }, initial: 'off' },"));
    assert!(APP.contains("ask: localStorage.getItem('tray') === null"));
    assert!(APP.contains("'Keep in tray'") && APP.contains("choose('tray', value);"));
}

#[test]
fn ticks_kept_over_a_restart_are_confirmed_before_they_run() {
    assert!(APP.contains("restored = picked.size > 0;"));
    assert!(APP.contains("if (!confirming && (restored || "));
    assert!(APP.contains("Confirm run ("));
    assert!(APP.contains("if (!picked.size) restored = false;"));
}
