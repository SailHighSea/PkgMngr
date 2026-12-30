//! Updates downloaded to be installed later, without the network: what a winget manifest
//! says about its installer, and the command that runs it unattended.

/// What is kept of the manifest `winget download` saves beside an installer.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Manifest {
    pub version: String,
    pub kind: String,
    /// The unattended switches the manifest names, and the ones it always adds.
    pub silent: String,
    pub custom: String,
}

/// Reads the few fields needed. The manifest holds one installer, so depth does not matter.
pub fn manifest(text: &str) -> Manifest {
    let mut found = Manifest::default();
    for line in text.lines() {
        let line = line.trim_start().trim_start_matches("- ");
        let Some((key, value)) = line.split_once(':') else { continue };
        let value = value.trim().trim_matches(['\'', '"']).to_string();
        let field = match key {
            "PackageVersion" => &mut found.version,
            "InstallerType" => &mut found.kind,
            "Silent" => &mut found.silent,
            "Custom" => &mut found.custom,
            _ => continue,
        };
        if field.is_empty() {
            *field = value;
        }
    }
    found
}

/// The program and arguments that install `file` unattended; `msiexec` stands for Windows'
/// own. `None` for a kind PkgMngr cannot run by itself: archives, Store packages, or an
/// `.exe` whose manifest names no silent switch.
pub fn command(manifest: &Manifest, file: &str) -> Option<(String, Vec<String>)> {
    let kind = manifest.kind.to_ascii_lowercase();
    let usual: &[&str] = match kind.as_str() {
        "msi" | "wix" => &["/qn", "/norestart"],
        "nullsoft" => &["/S"],
        "inno" => &["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-"],
        "burn" => &["/quiet", "/norestart"],
        "exe" if !manifest.silent.is_empty() => &[],
        _ => return None,
    };
    // Splitting at spaces would break a quoted value, and running it wrongly is worse.
    if manifest.silent.contains('"') || manifest.custom.contains('"') {
        return None;
    }
    let words = |text: &str| text.split_whitespace().map(String::from).collect::<Vec<_>>();
    let mut args = if manifest.silent.is_empty() { usual.iter().map(|a| a.to_string()).collect() } else { words(&manifest.silent) };
    args.extend(words(&manifest.custom));
    if matches!(kind.as_str(), "msi" | "wix") {
        args.splice(0..0, ["/i".to_string(), file.to_string()]);
        return Some(("msiexec".into(), args));
    }
    Some((file.to_string(), args))
}

/// Whether an installer's exit code means it worked; 3010 and 1641 ask for a restart.
pub fn installed(code: i32) -> bool {
    matches!(code, 0 | 1641 | 3010)
}
