use pkgmngr_core::later::{command, installed, manifest};

#[test]
fn a_manifest_gives_the_unattended_command() {
    let text = "PackageVersion: 1.2.0\nInstallers:\n- Architecture: x64\n  InstallerType: inno\n  InstallerSwitches:\n    Custom: /ALLUSERS\n";
    let found = manifest(text);
    assert_eq!((found.version.as_str(), found.kind.as_str()), ("1.2.0", "inno"));
    let (program, args) = command(&found, r"D:\a b\setup.exe").unwrap();
    assert_eq!(program, r"D:\a b\setup.exe");
    assert_eq!(args, ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-", "/ALLUSERS"]);
    let (program, args) = command(&manifest("InstallerType: wix"), "a.msi").unwrap();
    assert_eq!((program.as_str(), args), ("msiexec", ["/i", "a.msi", "/qn", "/norestart"].map(String::from).to_vec()));
}

#[test]
fn what_cannot_run_unattended_is_refused() {
    for text in ["InstallerType: zip", "InstallerType: msix", "InstallerType: exe", "", "rubbish: : :"] {
        assert_eq!(command(&manifest(text), "a.exe"), None, "{text}");
    }
    assert!(command(&manifest("InstallerType: exe\n  Silent: /quiet"), "a.exe").is_some());
    assert!(installed(0) && installed(3010) && !installed(1603));
}

#[test]
fn quoted_switches_are_refused() {
    assert_eq!(command(&manifest("InstallerType: exe\n  Silent: /S /v\"/qn REBOOT=ReallySuppress\""), "a.exe"), None);
}

/// Cut short, scrambled and random text: the readers of other programs' output must answer,
/// never stop the app.
#[test]
fn junk_never_crashes_a_reader() {
    let seeds = [
        "PackageVersion: 1.0\n- InstallerType: msi\n  Silent: /qn",
        r#"{"offers":[{"id":"ab-1","title":"T 1.2.3.4","size":5,"security":true,"kb":"1"}]}"#,
        "Name  Id  Version  Available  Source\n-----------------------------------\nApp   A.B  1.0  2.0  winget",
        "漢字 😀 ‘’ \r\n\t: - { } [ ] \" ' \\ ",
    ];
    let mut state = 0x2545_F491_4F6C_DD1Du64;
    let mut next = move |below: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % below.max(1) as u64) as usize
    };
    let pool: Vec<char> = seeds.concat().chars().chain(['\0', '\u{feff}', '…', '-']).collect();
    for round in 0..20_000 {
        let mut text: Vec<char> = seeds[round % seeds.len()].chars().collect();
        for _ in 0..next(12) + 1 {
            let at = next(text.len() + 1);
            match next(3) {
                0 => text.insert(at, pool[next(pool.len())]),
                1 if at < text.len() => drop(text.remove(at)),
                _ => text.truncate(at),
            }
        }
        let text: String = text.into_iter().collect();
        let found = manifest(&text);
        let _ = command(&found, &text);
        let _ = pkgmngr_core::drivers::offers(&text);
        let _ = pkgmngr_core::winget::parse(&pkgmngr_core::Query::Updates, &text);
        let _ = pkgmngr_core::failure::explain(next(usize::MAX) as i32, &text, &text);
        let _ = pkgmngr_core::pause::until(&text, round as u64);
    }
}
