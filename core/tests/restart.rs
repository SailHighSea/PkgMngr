use pkgmngr_core::restart::{app_id, belongs, package_name, register_script, Target};

#[test]
fn a_running_program_is_matched_to_its_package() {
    let store = r"C:\Program Files\WindowsApps\Example.Terminal_1.0.0.0_x64__abc123\Terminal.exe";
    let family = Some(Target::Store("Example.Terminal_abc123".into()));
    assert_eq!(belongs(store, "Example.Terminal", &[]), family);
    assert_eq!(belongs(store, r"MSIX\Example.Terminal_0.9_x64__abc123", &[]), family);
    assert_eq!(belongs(store, "Example.Term", &[]), None);
    let folders = [r"C:\Program Files\Sample\".to_string()];
    assert_eq!(belongs(r"C:\Program Files\Sample\app.exe", "Example.Sample", &folders), Some(Target::Program));
    assert_eq!(belongs(r"C:\Program Files\SampleTwo\app.exe", "Example.Sample", &folders), None);
    assert_eq!(belongs(r"C:\x\app.exe", "a", &[String::new()]), None);
}

#[test]
fn the_application_id_is_read_and_junk_is_not() {
    let manifest = "<Applications>\n <Application\n Id=\"App\" Executable=\"a.exe\">";
    assert_eq!(app_id(&manifest.replace("\n Id", " Id")), Some("App"));
    for junk in ["", "<Application", "<Application Id=\"", "<Application Id=\"a b\">", "<Applications Id=\"x\">"] {
        assert_eq!(app_id(junk), None, "{junk}");
    }
}

#[test]
fn only_a_safe_package_name_reaches_the_script() {
    assert_eq!(package_name("Example.Terminal"), Some("Example.Terminal"));
    assert_eq!(package_name(r"MSIX\Example.Terminal_1.0_x64__abc123"), Some("Example.Terminal"));
    for junk in ["", "a'; calc '", "a b", r"ARP\Machine\X64\Thing", r"MSIX\_1.0", "é"] {
        assert_eq!(package_name(junk), None, "{junk}");
    }
    let script = register_script("Example.Terminal");
    assert!(script.contains("-RegisterByFamilyName"));
    assert!(script.contains("Get-Process dllhost"), "a menu helper would block the update");
    assert!(script.contains(r"$p.InstallLocation + '\*'"), "only this package's helper is ended");
}
