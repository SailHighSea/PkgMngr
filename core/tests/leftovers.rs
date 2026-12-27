use pkgmngr_core::leftovers::{app_keys, key, publisher_key, shared, still_installed, Installed};

fn program(name: &str, publisher: &str, location: &str) -> Installed {
    Installed { name: name.into(), publisher: publisher.into(), location: location.into() }
}

#[test]
fn names_match_whole_and_keep_what_tells_them_apart() {
    assert_eq!(key("Sample Editor 2.1 (64-bit)"), key("SampleEditor"));
    assert_ne!(key("Notepad++"), key("Notepad"));
    assert_eq!(app_keys("TeraCopy RC 2", "CodeSector.TeraCopy"), ["teracopyrc2", "teracopy"]);
    assert_eq!(publisher_key("CodeSector.TeraCopy").as_deref(), Some("codesector"));
}

#[test]
fn the_installer_type_in_an_id_is_not_a_name() {
    assert_eq!(app_keys("Google Chrome", "Google.Chrome.EXE"), ["googlechrome", "chrome"]);
}

#[test]
fn generic_and_short_names_are_never_offered() {
    assert!(app_keys("Microsoft", "Some.App").is_empty());
    assert!(app_keys("Windows", "A.10").is_empty());
    assert!(app_keys("R", "RProject.R").is_empty());
    assert_eq!(app_keys("Sample", r"ARP\Machine\X64\{1.2}"), ["sample"]);
    assert_eq!(publisher_key(r"MSIX\A.B_1.0"), None);
}

#[test]
fn what_is_still_installed_is_left_alone() {
    let remaining = [program("Python 3.13.1 (64-bit)", "PSF", ""), program("Other Tool", "Sample Soft", r"C:\Program Files\Suite\Other")];
    assert!(still_installed(&["python".into()], &remaining));
    assert!(!still_installed(&["sampleeditor".into()], &remaining));
    assert!(shared(r"C:\Program Files\Suite", "Suite", &remaining)); // it holds another program
    assert!(shared(r"HKCU\Software\SampleSoft", "SampleSoft", &remaining)); // it is a maker's key
    assert!(!shared(r"C:\Program Files\Sample Editor", "Sample Editor", &remaining));
}

#[test]
fn a_typed_name_is_searched_like_an_id() {
    use pkgmngr_core::leftovers::{app_keys, publisher_key, typed_id};
    let id = typed_id("  Google   Chrome ");
    assert_eq!(id, "Google.Chrome");
    assert_eq!(app_keys("Google Chrome", &id), ["googlechrome", "chrome"]);
    assert_eq!(publisher_key(&id).as_deref(), Some("google"));
    assert_eq!(typed_id(" "), "");
}

#[test]
fn an_app_seen_before_and_not_installed_now_is_gone() {
    use pkgmngr_core::{
        leftovers::{gone, remember},
        Package,
    };
    let row = |id: &str, name: &str| Package {
        id: id.into(),
        name: name.into(),
        version: "1".into(),
        available: None,
        source: "winget".into(),
        about: String::new(),
    };
    let seen = remember(Vec::new(), &[row("A.One", "Sample One"), row("B.Two", "Sample Two"), row("C.Cut…", "Cut")]);
    assert_eq!(seen.len(), 2);
    assert_eq!(remember(seen.clone(), &[row("a.one", "Sample One")]).len(), 2);
    // Another id for the same name is the same app, still installed.
    let now = [row("ARP\\Machine\\X64\\1", "Sample One 2.0")];
    assert_eq!(gone(&seen, &now).iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["B.Two"]);
    assert!(gone(&seen, &[]).is_empty());
}

#[test]
fn only_an_apps_own_folder_without_programs_can_be_offered() {
    use pkgmngr_core::leftovers::{is_maker, is_program_file, may_be_left};
    assert!(may_be_left("Sample Editor"));
    for folder in ["Common Files", "Windows Defender", "Microsoft Office", "dotnet", "Google", "bin"] {
        assert!(!may_be_left(folder), "{folder}");
    }
    assert!(is_maker("Google") && !is_maker("Sample Editor"));
    assert!(is_program_file("a.EXE") && is_program_file("b.dll"));
    assert!(!is_program_file("settings.json") && !is_program_file("exe"));
}

#[test]
fn a_gone_programs_file_says_whose_it_was() {
    use pkgmngr_core::leftovers::{app_keys, program_of};
    let (name, id, depth) = program_of(&["Google", "Chrome", "Application", "chrome.exe"]).unwrap();
    assert_eq!((name.as_str(), id.as_str(), depth), ("Google Chrome", "Google.Chrome", 2));
    assert_eq!(app_keys(&name, &id), ["googlechrome", "chrome"]);
    // A long name must not leave its last word to be matched on its own.
    let (name, id, _) = program_of(&["Google", "Google Earth Pro", "client", "a.exe"]).unwrap();
    assert_eq!(app_keys(&name, &id), ["googleearthpro"]);
    assert_eq!(program_of(&["darktable", "unins000.exe"]).unwrap(), ("darktable".into(), String::new(), 1));
    // One Autodesk product must not offer everything of Autodesk's.
    let (name, id, _) = program_of(&["Autodesk", "AutoCAD LT 2026", "acadlt.exe"]).unwrap();
    assert!(!app_keys(&name, &id).contains(&"autodesk".to_string()));
    for parts in [&["WindowsApps", "x", "a.exe"][..], &["Google", "chrome.exe"], &["a.exe"], &[]] {
        assert_eq!(program_of(parts), None, "{parts:?}");
    }
}

#[test]
fn one_protected_entry_does_not_keep_the_rest_of_a_key() {
    use pkgmngr_core::leftovers::{can_prune, prune};
    let children = |key: &str| -> Vec<String> {
        match key {
            "app" => vec!["plain".into(), "hosts".into()],
            r"app\hosts" => vec!["windows".into()],
            _ => Vec::new(),
        }
    };
    let mut deleted = Vec::new();
    let kept = prune("app", &children, &mut |key| {
        let ok = !key.ends_with("windows");
        if ok {
            deleted.push(key.to_string());
        }
        ok
    });
    assert_eq!(kept, [r"app\hosts\windows"]);
    assert_eq!(deleted, [r"app\plain"]); // the parents of what is kept stay
    assert!(can_prune("app", &children, &|key| !key.ends_with("windows")));
    assert!(!can_prune(r"app\hosts", &children, &|key| !key.ends_with("windows")));
}
