use pkgmngr_core::failure::{explain, log_path, Fix};

const FAILED: &str = "Starting package install...\nInstaller failed with exit code: 1603\n";

#[test]
fn an_all_users_install_offers_to_update_for_everyone() {
    let log = "Product: Sample -- This app is already installed for everyone.\nMsiSystemRebootPending = 1";
    assert_eq!(explain(1, FAILED, log).unwrap().fix, Some(Fix::Everyone));
}

#[test]
fn the_installers_code_is_put_into_words() {
    assert!(explain(1, FAILED, "MsiSystemRebootPending = 1").unwrap().text.contains("restart"));
    assert_eq!(explain(1, FAILED, "").unwrap().fix, Some(Fix::Admin));
    assert!(explain(1, "exit code: 1618", "").unwrap().text.contains("Another installation"));
    for junk in ["", "exit code:", "exit code: x", "exit code: 99999999999999999999", "Failed (exit 0x8a150006)."] {
        assert_eq!(explain(1, junk, ""), None, "{junk}");
    }
}

#[test]
fn a_wrapped_log_path_is_put_back_together() {
    let screen = "Installer log is available at:\nC:\\Users\\x\\Diag\\Maker.App.1.0\n-26.log\nFailed";
    assert_eq!(log_path(screen).as_deref(), Some("C:\\Users\\x\\Diag\\Maker.App.1.0-26.log"));
    assert_eq!(log_path("no log here"), None);
    assert_eq!(log_path("Installer log is available at:\né"), None);
}

#[test]
fn wingets_in_use_codes_say_to_close_the_app() {
    for code in [0x8A15_0101_u32, 0x8A15_0103, 0x8A15_0111] {
        let advice = explain(code as i32, "", "").unwrap();
        assert_eq!((advice.text, advice.fix), ("The app is open. Close it, then press Run again.", None), "{code:#x}");
    }
    // "Another installation is in progress" is not the app being open.
    assert_eq!(explain(0x8A15_0102_u32 as i32, "", ""), None);
}
