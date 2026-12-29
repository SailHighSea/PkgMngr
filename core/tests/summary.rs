use pkgmngr_core::summary::{progress_line, summarize};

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
fn our_own_download_line_is_read_back() {
    // The text above the bar is translated, so only the bar may be relied on.
    for (done, total, percent) in [(0, 344, 0), (183, 344, 53), (344, 344, 100), (400, 344, 100), (5, 0, 0)] {
        let screen = format!("Lade Sample.7z herunter\n{}", progress_line(done, total));
        assert_eq!(summarize(&screen).percent, Some(percent), "{done} of {total}");
    }
}

#[test]
fn every_source_that_draws_progress_is_read() {
    for (line, percent) in [
        ("Progress: 45% - Saving 12.5 MB of 27.8 MB", 45),
        ("Progress: Downloading sample.install 2.1.0... 37%", 37),
        ("   ━━━━━━━━━━╸━━━━━━━━━ 1.2/4.8 MB 5.0 MB/s eta 0:00:01", 25),
        ("---------------------------------------- 0.0/1.2 MB ?", 0),
        ("   ━━━━━━━━━━━━━━━━ 2/5 [sample]", 40),
        ("sample.zip (1.8 MB) [=========>          ]  45%", 45),
        ("    Building [=====>                    ] 30/120: serde", 25),
    ] {
        assert_eq!(summarize(line).percent, Some(percent), "{line}");
    }
    for line in ["----------", "[=] notes", "See [==] 4", "Progress: waiting", "━━━ x/y"] {
        assert_eq!(summarize(line).percent, None, "{line}");
    }
}

#[test]
fn a_finished_download_does_not_leave_its_bar_behind() {
    let pip = summarize("Downloading sample.whl (4.8 MB)\n   ━━━━ 4.8/4.8 MB\nInstalling collected packages: sample");
    assert_eq!((pip.detail.as_str(), pip.percent), ("installing", None));
    assert_eq!(summarize("Progress: 100% - Saving 3 MB of 3 MB\nDownload of sample.exe (3 MB) completed.").percent, None);
}

#[test]
fn a_failure_keeps_its_message() {
    assert_eq!(summarize("Found x\nInstaller hash does not match.\n").detail, "Installer hash does not match.");
}

#[test]
fn junk_never_panics() {
    for text in ["", "█", "█ %", "█ 999%", "█ 1 MB / 0 MB", "█ x / y", "é\n\t", "[=", "[=é]", "Progress: é%", "━ 1/0"] {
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
