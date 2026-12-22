use pkgmngr_core::summary::summarize;

#[test]
fn a_finished_upgrade_keeps_only_the_facts() {
    let s = summarize(
        "Found Sample [Example.Sample] Version 2\nThis application is licensed to you by its owner.\nDownloading https://example.com/s.exe\n  ██████  3.56 MB / 3.56 MB\nSuccessfully verified installer hash\nStarting package install...\n  ████▒▒  95%\nSuccessfully installed. Restart the application to complete the upgrade.\n",
    );
    assert_eq!(s.steps, ["downloaded", "hash ok", "installed"]);
    assert_eq!(s.percent, None);
    assert!(s.restart);
}

#[test]
fn progress_and_stage_while_running() {
    let s = summarize("Downloading https://example.com/s.exe\n  ███▒▒▒  1.00 MB / 4.00 MB");
    assert_eq!((s.detail.as_str(), s.percent), ("downloading", Some(25)));
    let s = summarize("Starting package install...\n  ███▒▒▒  64%");
    assert_eq!((s.detail.as_str(), s.percent), ("installing", Some(64)));
}

#[test]
fn a_failure_keeps_its_message() {
    assert_eq!(summarize("Found x\nInstaller hash does not match.\n").detail, "Installer hash does not match.");
}

#[test]
fn junk_never_panics() {
    for text in ["", "█", "█ %", "█ 999%", "█ 1 MB / 0 MB", "█ x / y", "é\n\t"] {
        summarize(text);
    }
}

#[test]
fn restarting_windows_is_told_apart_from_restarting_the_app() {
    let app = summarize("Successfully installed. Restart the application to complete the upgrade.");
    assert!(app.restart && !app.reboot);
    let pc = summarize("Restart your PC to finish installation.");
    assert!(pc.restart && pc.reboot);
}
