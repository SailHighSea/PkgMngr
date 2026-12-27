//! The light theme once left the terminal dark, and hovering a job painted a white box over it.

const THEME: &str = include_str!("../../ui/theme.css");
const STYLE: &str = include_str!("../../ui/style.css");

#[test]
fn the_light_theme_recolours_the_whole_terminal() {
    let light = THEME.split(r#":root[data-theme="light"] {"#).nth(1).unwrap();
    let light = light.split('}').next().unwrap();
    for name in ["term", "term-text", "term-muted", "term-pane", "term-edge", "term-accent", "term-accent2", "term-ink", "flag", "ok", "fail"] {
        assert!(light.contains(&format!("--{name}:")), "light theme lacks --{name}");
    }
}

#[test]
fn the_idle_screen_has_one_style() {
    let app = include_str!("../../ui/app.js");
    assert!(app.contains("function fetchScreen()"));
    for gone in ["dashboard", "Login message", "setting('idle')"] {
        assert!(!app.contains(gone), "{gone}");
    }
}

#[test]
fn terminal_buttons_hover_in_the_terminal_tint() {
    assert!(STYLE.contains(".term { --hover: var(--term-pane); }"));
}

#[test]
fn only_installed_search_results_ask_for_an_icon() {
    let app = include_str!("../../ui/app.js");
    assert!(app.contains("here.has(p.id.toLowerCase())"));
}

#[test]
fn motion_stops_when_windows_turns_animations_off() {
    assert!(include_str!("../../ui/motion.js").contains("if (still.matches || !node) return;"));
    assert!(STYLE.contains("@media (prefers-reduced-motion: reduce) { * { transition: none !important; }"));
    assert!(include_str!("../../ui/index.html").contains("motion.js"));
}

#[test]
fn restore_is_one_list_and_hyper_glass_is_gone() {
    let app = include_str!("../../ui/app.js");
    let views = include_str!("../../ui/collections.js");
    assert!(views.contains("function restoreList(state, all)") && views.contains("'Tick the usual bloat'"));
    assert!(!app.contains("Restore layout") && !app.contains("Hyper Glass"));
    assert!(!include_str!("../../ui/theme.css").contains("glass\"]"));
}

#[test]
fn about_shows_the_data_folder() {
    let app = include_str!("../../ui/app.js");
    for part in ["invoke('data_info')", "invoke('open_data_folder')", "'App data folder'"] {
        assert!(app.contains(part), "{part}");
    }
}

#[test]
fn the_window_logo_has_no_box_and_the_grip_hides() {
    let style = include_str!("../../ui/style.css");
    assert!(!style.contains("var(--brand-bg)"));
    assert!(style.contains(".split:hover::after") && style.contains("background: var(--thumb); opacity: 0;"));
}

#[test]
fn scrollbars_float_over_the_content_in_the_theme() {
    let style = include_str!("../../ui/style.css");
    assert!(style.contains("::-webkit-scrollbar { width: 0;") && !style.contains("scrollbar-gutter"));
    assert!(style.lines().any(|l| l.starts_with(".scrollthumb {") && l.contains("var(--thumb)")));
    assert!(include_str!("../../ui/index.html").contains(r#"<script src="scroll.js"></script>"#));
    // Either of these would make WebView2 ignore the rules above.
    assert!(!style.contains("scrollbar-color") && !style.contains("scrollbar-width"));
}

#[test]
fn every_page_ends_the_same_distance_from_the_terminal() {
    let style = include_str!("../../ui/style.css");
    assert!(style.contains("padding: 0 12px 12px 12px;"));
    for page in [".about {", ".settings {", ".collections {"] {
        let rule = style.lines().find(|l| l.starts_with(page)).unwrap();
        assert!(rule.contains(" 0 12px 8px;") || rule.contains("padding: 0 0 0 8px;"), "{rule}");
    }
}

#[test]
fn cleanup_has_a_tab_and_removes_only_what_was_ticked() {
    let app = include_str!("../../ui/app.js");
    let tab = include_str!("../../ui/cleanup.js");
    assert!(app.contains("cleanup: 'Cleanup'") && app.contains("renderCleanup()"));
    assert!(include_str!("../../ui/index.html").contains("cleanup.js"));
    assert!(tab.contains("invoke('scan_cleanup')") && tab.contains("invoke('clean_leftovers', { picks })"));
    assert!(tab.contains("cleanup.ticked.clear()")); // a new scan starts with nothing ticked
}

#[test]
fn the_right_click_menu_is_ours_and_adds_to_collections() {
    let menu = include_str!("../../ui/menu.js");
    assert!(menu.contains("addEventListener('contextmenu'") && menu.contains("event.preventDefault()"));
    assert!(menu.contains("'Add to collection ›'") && menu.contains("keep((all) => all[i].items.push(step))"));
    assert!(include_str!("../../ui/index.html").contains("menu.js"));
    assert!(include_str!("../../ui/app.js").contains("row.pkg = p;"));
}

#[test]
fn lists_can_be_selected_and_unselected_at_once() {
    let views = include_str!("../../ui/collections.js");
    assert_eq!(views.matches("allOrNone(state.off,").count(), 2); // saved collection and back up
    assert!(views.contains("if (on && needed) continue;"));
    assert!(include_str!("../../ui/app.js").contains("choose('Select all', true), choose('Unselect all', false)"));
}

#[test]
fn a_backup_is_deleted_only_after_asking() {
    let views = include_str!("../../ui/collections.js");
    assert_eq!(views.matches("invoke('delete_backup'").count(), 1);
    assert!(views.contains("function confirmRow") && views.contains("It goes to the Recycle Bin."));
}

#[test]
fn a_cleanup_row_opens_its_folder_from_the_right_click_menu() {
    let menu = include_str!("../../ui/menu.js");
    let rows = include_str!("../../ui/cleanup.js");
    assert!(menu.contains("['Open folder',") && menu.contains("['Copy path',"));
    assert!(rows.contains("line.found = { path: item.path, open: open ? show : null };"));
}

#[test]
fn tooltips_are_drawn_in_the_theme() {
    assert!(include_str!("../../ui/index.html").contains(r#"<script src="tip.js"></script>"#));
    assert!(include_str!("../../ui/tip.js").contains("target.removeAttribute('title');"));
    assert!(include_str!("../../ui/style.css").contains(".tip { position: fixed;"));
}

#[test]
fn an_app_can_be_taken_out_of_a_collection_and_put_back() {
    let views = include_str!("../../ui/collections.js");
    assert!(views.contains("'Remove from this collection'") && views.contains("button('Undo'"));
    assert!(views.contains("missing: 'Not on this PC'") && views.contains("here: 'Installed'"));
}

#[test]
fn the_backup_list_has_no_box_around_its_cards() {
    let style = include_str!("../../ui/style.css");
    let rule = style.lines().find(|l| l.starts_with(".collections .checks.saved {")).unwrap();
    assert!(rule.contains("border: 0;"), "{rule}");
    assert!(include_str!("../../ui/collections.js").contains("function fromFileRow"));
}

#[test]
fn pages_share_one_layout() {
    let style = include_str!("../../ui/style.css");
    let list = style.lines().find(|l| l.starts_with(".collections .checks {")).unwrap();
    assert!(list.contains("flex: 0 1 auto;"), "a list card ends with its rows: {list}");
    let views = include_str!("../../ui/collections.js");
    assert!(
        views.matches("toolRow(").count() == 3
            && views.contains("return [toolRow(names, choosers), ...body];")
            && views.contains("$('#status').textContent = collectionsNote(state);")
    );
    let cleanup = include_str!("../../ui/cleanup.js");
    assert!(cleanup.contains("iconize(action, 'updates', 'Scan again');"));
}

#[test]
fn secondary_buttons_are_icons_that_still_have_a_name() {
    let app = include_str!("../../ui/app.js");
    let views = include_str!("../../ui/collections.js");
    assert!(app.contains("made.title = label;") && app.contains("made.ariaLabel = label;"));
    for name in ["'selectAll', 'Select all'", "'selectNone', 'Unselect all'", "'export', 'Export to a file'", "'trash', 'Delete this collection'"] {
        assert!(views.contains(name), "{name}");
    }
    assert!(views.contains("button('Add to terminal'") && !views.contains("Run collection"));
}

/// The scripts share one set of names; a name declared twice stops the second file.
#[test]
fn no_two_scripts_declare_the_same_name() {
    let scripts = [
        include_str!("../../ui/motion.js"),
        include_str!("../../ui/collections.js"),
        include_str!("../../ui/cleanup.js"),
        include_str!("../../ui/menu.js"),
        include_str!("../../ui/adding.js"),
        include_str!("../../ui/tip.js"),
        include_str!("../../ui/scroll.js"),
        include_str!("../../ui/app.js"),
    ];
    let mut seen = std::collections::HashSet::new();
    for line in scripts.iter().flat_map(|s| s.lines()) {
        let rest = ["const ", "let ", "function ", "async function "].iter().find_map(|k| line.strip_prefix(k));
        let Some(rest) = rest else { continue };
        let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '$').collect();
        assert!(name.is_empty() || seen.insert(name.clone()), "{name} is declared twice");
    }
}

// The Restore page's Install buttons have the class `install` too.
#[test]
fn the_install_popup_styles_only_the_popup() {
    let style = include_str!("../../ui/style.css");
    assert!(style.contains("dialog.install {"));
    assert!(!style.lines().any(|l| l.starts_with(".install")));
}

#[test]
fn the_status_bar_lists_every_found_source() {
    let app = include_str!("../../ui/app.js");
    assert!(app.contains("sourceNames().map((name) => el('span', {}, span('source', name), versionText(name)))"));
    assert!(include_str!("../../ui/index.html").contains(r#"<span id="versions"></span>"#));
    assert!(include_str!("../../ui/style.css").contains("#versions > span {"));
    // The empty spacer keeps the sources on the right.
    assert!(include_str!("../../ui/style.css").contains(".statusbar > span:empty:not(.grow)"));
}

#[test]
fn network_totals_fit_the_usage_column() {
    let app = include_str!("../../ui/app.js");
    assert!(app.contains("[['↓ total', u.received], ['↑ total', u.sent]]"));
    assert!(!app.contains("↓${bytes(u.received)} ↑"), "side by side they are wider than the graphs");
}

// A wide facts column wraps the graphs under the logo.
#[test]
fn an_update_notice_does_not_widen_the_facts() {
    let app = include_str!("../../ui/app.js");
    assert!(app.contains("fact('', own.detail, 'ok'), fact('', 'ready: restart', 'ok')"));
    assert!(app.contains("fact('', own.detail, 'flag'), fact('', 'available', 'flag')"));
    assert!(include_str!("../../ui/style.css").contains(".fetch-facts { max-width: 24ch; }"));
}

#[test]
fn every_usage_row_is_level_with_a_fact_row() {
    assert!(!include_str!("../../ui/app.js").contains("'─'.repeat"), "no divider under the user name");
    let style = include_str!("../../ui/style.css");
    assert!(style.contains(".meter { display: none; width: 16ch; white-space: nowrap; }"), "the facts' line height");
    assert!(style.contains(".meter .gauge { display: flex; justify-content: space-between; }"), "nothing between rows");
}

#[test]
fn no_leftover_starts_ticked_and_removal_names_the_path() {
    let app = include_str!("../../ui/app.js");
    assert!(!app.contains("l.sure ?"), "nothing starts ticked");
    assert!(app.contains("({ index, path: found.items[index].path })"));
    assert!(include_str!("../../ui/cleanup.js").contains("({ index, path: cleanup.items[index].path })"));
}

#[test]
fn leftovers_name_every_uninstalled_app() {
    let app = include_str!("../../ui/app.js");
    assert!(app.contains("apps: apps.map((a) => a.name)"));
    assert!(app.contains("for (const name of names) {") && app.contains("'Nothing found.'"));
}

#[test]
fn the_page_does_no_work_that_is_not_needed() {
    let app = include_str!("../../ui/app.js");
    assert!(app.contains("Promise.allSettled(loading).then(loadVersions)"), "versions wait for the lists");
    assert!(app.contains("if (kind === 'screen') renderJob(batch[index]);"));
    assert!(app.contains("meter.childElementCount && !meter.offsetParent"));
}

#[test]
fn a_hidden_window_asks_webview_for_less_memory() {
    let main = include_str!("../src/main.rs");
    assert_eq!(main.matches("save_memory(&app, true)").count() + main.matches("save_memory(window.app_handle(), true)").count(), 2);
    assert!(main.contains("save_memory(app, false);"), "and normal again when opened");
}

#[test]
fn the_page_is_closed_in_the_tray_and_keeps_what_it_held() {
    let app = include_str!("../../ui/app.js");
    assert!(app.contains("if (!tauri || !away || running || left || $('dialog[open]') || $('#open-apps').childElementCount) return;"));
    assert!(app.contains("session, tab, picked: [...picked], restored, jobs, lines, search: lists.search.filter"));
    let main = include_str!("../src/main.rs");
    assert!(main.contains("RunEvent::ExitRequested { code: None, api, .. }"), "the app stays in the tray");
    assert!(main.contains("ensure_window(&checking);"), "updates are still checked");
}

#[test]
fn an_open_app_is_asked_about_before_its_update() {
    let app = include_str!("../../ui/app.js");
    assert!(app.contains("asked = await askToClose(items, () => run(only));"));
    assert!(app.contains("if (running || starting) return;"), "a second click while asking does not start it twice");
    assert!(app.contains("'Close, update and reopen'") && app.contains("'Update anyway'"));
    assert!(include_str!("../../ui/index.html").contains(r#"<div id="open-apps"></div>"#));
}

#[test]
fn a_retry_starts_by_itself_and_runs_only_that_package() {
    let app = include_str!("../../ui/app.js");
    assert!(app.contains("else if (job.action !== 'uninstall') run([keyOf(job.action, item)]);"));
    assert!(app.contains("const keys = only || [...picked.keys()];"));
}

/// Inside the parcel, where the black box used to be, shows what is behind; an ICO starts 0, 0, 1, 0.
#[test]
fn the_app_icon_is_transparent() {
    let png = include_bytes!("../icons/icon.png");
    let mut reader = png::Decoder::new(std::io::Cursor::new(&png[..])).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut pixels).unwrap();
    assert_eq!((reader.info().color_type, pixels[(180 * 256 + 128) * 4 + 3]), (png::ColorType::Rgba, 0));
    assert_eq!(&include_bytes!("../icons/icon.ico")[..4], [0, 0, 1, 0]);
}

#[test]
fn an_open_github_app_is_asked_about_too() {
    let app = include_str!("../../ui/app.js");
    assert!(app.contains("i.action === 'upgrade' && (i.source === 'github' || !developer(i.source)) && i.reopen === undefined"));
}

#[test]
fn ignored_updates_are_left_out_everywhere_and_can_be_brought_back() {
    let app = include_str!("../../ui/app.js");
    let menu = include_str!("../../ui/menu.js");
    assert!(menu.contains("Skip version ${app.available}") && menu.contains("'Ignore all updates'"));
    for part in ["offered().length", "const rows = offered();", "'Stop ignoring'", "`Ignored ${hidden.length}`", "'notify', 'ignored'];"] {
        assert!(app.contains(part), "{part}");
    }
}

#[test]
fn update_sizes_sit_in_the_new_version_pill_and_are_totalled() {
    let app = include_str!("../../ui/app.js");
    assert!(app.contains("invoke('update_sizes'") && app.contains("versionCell(p, version)") && app.contains("pickedSize()"));
    assert!(app.contains("`${p.available} · ${bytes(size)}`"));
}

#[test]
fn the_terminal_buttons_are_rounded_squares() {
    let css = include_str!("../../ui/style.css");
    for rule in [".termbar .tools {", ".termbar button#run {"] {
        let line = css.lines().find(|line| line.starts_with(rule)).expect(rule);
        assert!(line.contains("border-radius: 10px;"), "{rule}");
    }
}

#[test]
fn search_offers_categories_before_anything_is_typed() {
    let app = include_str!("../../ui/app.js");
    for part in ["invoke('categories')", "invoke('browse', { genre: asked.id })", "'Show more from winget'", "main.append(categoryTiles())"] {
        assert!(app.contains(part), "{part}");
    }
    let main = include_str!("../src/main.rs");
    assert!(main.contains("categories,") && main.contains("tools::browse(genre)"));
}

#[test]
fn the_theme_and_light_or_dark_are_chosen_apart() {
    let app = include_str!("../../ui/app.js");
    assert!(app.contains("options: { default: 'Default', terminal: 'Terminal' }"));
    assert!(app.contains("options: { system: 'Auto', light: 'Light', dark: 'Dark' }"));
    assert!(app.contains("root.dataset.look = setting('look') === 'terminal' ? 'terminal' : '';"));
    assert!(app.contains("'look', 'theme', 'material'"), "both are shared with the elevated copy");
    assert!(app.contains("localStorage.setItem('look', 'terminal');"), "a saved Terminal choice is kept");
    assert!(app.contains("key === 'look' ? lookCards()"), "the theme is picked from pictures");
    // Both palettes, after the material rules they have to outrank.
    let material = THEME.find(r#"[data-material^="mica"]"#).unwrap();
    for rule in [r#":root[data-look="terminal"][data-theme] {"#, r#":root[data-look="terminal"][data-theme="light"] {"#] {
        assert!(THEME.find(rule).expect(rule) > material, "{rule}");
    }
    // One character for each tab on the rail.
    let tabs = app.lines().find(|l| l.starts_with("const TABS")).unwrap().matches(": '").count();
    assert_eq!(STYLE.matches(".tabs button:nth-child(").count(), tabs);
}

#[test]
fn a_new_github_app_is_asked_about_before_it_is_installed() {
    let app = include_str!("../../ui/app.js");
    let adding = include_str!("../../ui/adding.js");
    assert!(include_str!("../../ui/index.html").contains(r#"<script src="adding.js"></script>"#));
    assert!(adding.contains("Do you already have ${app.name}?") && adding.contains("'Is this the right folder?'"));
    assert!(app.contains("...(removable || fresh ? [] : [box]),"), "no tick box to install a second copy with");
    assert!(adding.contains("`Your folder · ${place.dir}`") && adding.contains("`Replaces files in ${place.dir} · backup first`"));
    for command in ["tracked_apps,", "forget_app,", "check_folder,"] {
        assert!(include_str!("../src/main.rs").contains(command), "{command}");
    }
}

#[test]
fn a_backup_with_apps_missing_is_asked_about_first() {
    let views = include_str!("../../ui/collections.js");
    assert!(views.contains("if (busy || !rows) return"), "not from a list still being read");
    assert!(views.contains("This backup may leave apps out.") && views.contains("anyway…"));
    assert!(views.contains("!chosen.length || held)"));
}

#[test]
fn a_partly_loaded_list_is_not_taken_for_the_whole_one() {
    let app = include_str!("../../ui/app.js");
    assert!(app.contains("list.partial = !list.rows;"));
    assert!(app.contains("if (list.partial) list.rows = null;"), "a failed load keeps no half list");
    let collections = include_str!("../../ui/collections.js");
    assert!(collections.contains("if (!installedKnown()) return 'all';"));
    assert!(collections.contains("!chosen.length || !installedKnown()"));
    assert!(collections.contains("if (!installedKnown() || !state.result)"));
}

/// With Logos off, or in the tray, workers took nothing from the queue and were started
/// again and again, which froze the window.
#[test]
fn no_logo_worker_is_started_when_logos_are_not_wanted() {
    let app = include_str!("../../ui/app.js");
    assert!(app.contains("while (logosWanted() && logoWorkers < 3 && logoWorkers < logoQueue.length) logoWorker();"));
    assert!(app.contains("while (logoQueue.length && logosWanted()) {"), "both loops ask the same question");
}

#[test]
fn the_terminal_theme_takes_a_material_too() {
    let app = include_str!("../../ui/app.js");
    assert!(!app.contains("key !== 'material'"), "the Material row shows under both themes");
    for light in ["", r#"="light""#] {
        let rule = format!(r#":root[data-look="terminal"][data-theme{light}][data-material^="mica"] {{ --window: rgba("#);
        assert!(THEME.contains(&rule), "{rule}");
    }
    // A solid colour would cover the backdrop.
    let terminal = &THEME[THEME.find(r#":root[data-look="terminal"][data-theme] {"#).unwrap()..THEME.find("/* Mica again").unwrap()];
    assert!(!terminal.contains("--window: #") && !terminal.contains("--term: #"));
}

#[test]
fn solid_is_a_material_under_both_themes() {
    assert!(include_str!("../../ui/app.js").contains("solid: 'Solid'"));
    assert!(include_str!("../src/main.rs").contains(r#""solid" => None,"#), "the backdrop is taken away");
    for start in ["", r#"[data-theme="light"]"#, r#"[data-look="terminal"][data-theme]"#, r#"[data-look="terminal"][data-theme="light"]"#] {
        let rule = format!(r#":root{start}[data-material="solid"] {{ --window: #"#);
        assert!(THEME.contains(&rule), "{rule}");
    }
}
