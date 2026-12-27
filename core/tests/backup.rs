use pkgmngr_core::{
    backup::{compare, describe, parse_commands, App},
    Package,
};

fn app(id: &str, source: &str, name: &str) -> App {
    App { id: id.into(), source: source.into(), name: name.into() }
}

fn package(id: &str, name: &str) -> Package {
    Package { name: name.into(), id: id.into(), version: "1".into(), available: None, source: String::new(), about: String::new() }
}

#[test]
fn apps_are_sorted_into_mine_system_needed_and_bloat() {
    assert_eq!(describe("Mozilla.Firefox", "Mozilla Firefox").group, "mine");
    assert!(describe(r"MSIX\Clipchamp.Clipchamp_2.0_x64__a", "Clipchamp").bloat);
    assert_eq!(describe(r"MSIX\Microsoft.VCLibs.140.00_14_x64__a", "VCLibs").needed, Some("windows"));
    assert_eq!(describe(r"ARP\Machine\X86\AMD_Chipset_IODrivers", "AMD Chipset Software").needed, Some("hardware"));
    assert_eq!(describe("JetBrains.IntelliJIDEA", "IntelliJ IDEA").needed, None);
}

#[test]
fn a_backup_is_matched_across_versions() {
    let backup = [
        app("Mozilla.Firefox", "winget", "Mozilla Firefox"),
        app(r"MSIX\Microsoft.Paint_1.0_x64__a", "", "Paint"),
        app(r"ARP\Machine\X64\Sample", "", "Sample CAD 2.0"),
    ];
    let installed = [
        package(r"MSIX\Microsoft.Paint_9.9_x64__a", "Paint"),
        package(r"MSIX\Clipchamp.Clipchamp_2.0_x64__a", "Clipchamp"),
        package("Some.Tool", "Some Tool"), // the user's own, so not offered for removal
    ];
    let result = compare(&backup, &installed);
    assert_eq!(result.install, [backup[0].clone()]);
    assert_eq!(result.by_hand, [backup[2].clone()]);
    assert_eq!(result.extras.len(), 1);
    assert_eq!(result.extras[0].0.name, "Clipchamp");
}

#[test]
fn pasted_commands_become_steps() {
    let text = "winget install Microsoft.VCRedist.2015+.x64; winget uninstall --id Microsoft.DevHome\n\
                PS> winget install -e --id RARLab.WinRAR --source winget; scoop install extras/sample-tool\n\
                winget install RARLab.WinRAR; echo hello; choco uninstall a b -y";
    let got: Vec<String> = parse_commands(text).iter().map(|s| format!("{} {} {}", s.action, s.app.source, s.app.id)).collect();
    assert_eq!(
        got,
        [
            "install winget Microsoft.VCRedist.2015+.x64",
            "uninstall winget Microsoft.DevHome",
            "install winget RARLab.WinRAR",
            "install scoop sample-tool",
            "uninstall choco a",
            "uninstall choco b",
        ]
    );
}

#[test]
fn junk_is_ignored() {
    for text in ["", ";;;", "winget", "winget install", "winget install \"", "winget install --id", "winget install $(x)", "\u{0}…--"] {
        assert!(parse_commands(text).is_empty(), "{text:?}");
    }
}

#[test]
fn menu_add_ons_and_repeats_are_left_out() {
    use pkgmngr_core::backup::add_on;
    let menu = r"MSIX\Sample.ShellExtension_1.0_neutral__a";
    assert!(add_on(menu));
    assert!(!add_on(r"MSIX\Microsoft.HEVCVideoExtension_1_x64__a"));
    assert!(!add_on("RARLab.WinRAR"));
    let twice = [app("A.B", "winget", "B"), app("A.B", "winget", "B"), app(menu, "", "Sample")];
    let result = compare(&twice, &[package(menu, "Sample")]);
    assert_eq!(result.install.len(), 1);
    assert!(result.by_hand.is_empty() && result.extras.is_empty());
}
