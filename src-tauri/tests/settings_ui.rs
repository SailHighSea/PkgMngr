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

#[test]
fn a_folded_terminal_gives_up_its_height_and_opens_for_an_error() {
    // A dragged height is set inline, which only !important overrides.
    assert!(STYLE.contains(":not(:has(.output.busy, .output.previewing)) { height: auto !important;"));
    assert!(APP.contains("if (note) $('#idle').classList.add('picking');"));
}

#[test]
fn a_narrow_list_hides_the_arrow_and_not_the_button_icons() {
    assert!(STYLE.contains(".ver .old, .ver > svg { display: none; }"));
}

#[test]
fn a_removed_app_in_history_can_be_searched_for_leftovers() {
    let history = include_str!("../../ui/history.js");
    // Not developer packages: their names match folders that belong to something else.
    assert!(history.contains("entry.ok && entry.action === 'uninstall' && !developer(entry.source)"));
    assert!(history.contains("findLeftovers([appOf(entry)])"));
}

#[test]
fn row_height_has_three_sizes_and_is_kept() {
    assert!(APP.contains("compact: 'Compact', normal: 'Normal', comfortable: 'Comfortable' }, initial: 'normal' },"));
    assert!(APP.contains("const SHARED = ['rows', "));
    for size in ["compact", "comfortable"] {
        assert!(STYLE.contains(&format!(":root[data-rows=\"{size}\"] .row {{ min-height:")), "{size}");
    }
}
