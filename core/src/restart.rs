//! Which running program belongs to a package, so it can be closed and opened again.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A Store package, opened by its family name.
    Store(String),
    /// An ordinary program, opened by its file.
    Program,
}

/// Whether the program at `exe` is the package `id`. `folders` are where Windows says it is installed.
pub fn belongs(exe: &str, id: &str, folders: &[String]) -> Option<Target> {
    let lower = exe.to_lowercase();
    if let Some((_, rest)) = lower.split_once(r"\windowsapps\") {
        // Name_Version_Architecture_Resource_Publisher
        let at = exe.len().checked_sub(rest.len())?;
        let folder = exe.get(at..)?.split('\\').next()?;
        let mut parts = folder.split('_');
        let (name, publisher) = (parts.next()?, parts.next_back()?);
        let wanted = match id.to_lowercase().strip_prefix(r"msix\") {
            Some(full) => full.split('_').next().unwrap_or_default().to_string(),
            None => id.to_lowercase(),
        };
        return (name.to_lowercase() == wanted).then(|| Target::Store(format!("{name}_{publisher}")));
    }
    folders
        .iter()
        .map(|f| f.trim_end_matches('\\').to_lowercase())
        .any(|f| !f.is_empty() && lower.strip_prefix(&f).is_some_and(|rest| rest.starts_with('\\')))
        .then_some(Target::Program)
}

/// The Store package an id could stand for. Only characters safe inside a script.
pub fn package_name(id: &str) -> Option<&str> {
    let name = match (id.get(..5), id.get(5..)) {
        (Some(prefix), Some(rest)) if prefix.eq_ignore_ascii_case(r"msix\") => rest.split('_').next()?,
        _ => id,
    };
    (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')).then_some(name)
}

/// PowerShell that registers the newest version Windows has downloaded, which it puts
/// off while the app is open, and prints the version. Exits 2 when it is no Store package.
/// Only for use once the app is closed. The helper Windows starts for its right-click menu
/// keeps the package in use, and a package may refuse a forced shutdown, so that `dllhost`
/// is ended first. Windows starts it again when the menu is next opened.
pub fn register_script(name: &str) -> String {
    format!(
        "$ErrorActionPreference = 'Stop'; $p = Get-AppxPackage -Name '{name}' | Select-Object -First 1; \
         if (-not $p) {{ exit 2 }}; \
         Get-Process dllhost -ErrorAction SilentlyContinue | \
         Where-Object {{ $_.Modules.FileName -like ($p.InstallLocation + '\\*') }} | \
         Stop-Process -Force -ErrorAction SilentlyContinue; \
         Add-AppxPackage -RegisterByFamilyName -MainPackage $p.PackageFamilyName -ForceApplicationShutdown; \
         (Get-AppxPackage -Name '{name}' | Select-Object -First 1).Version"
    )
}

/// The first application a package manifest declares.
pub fn app_id(manifest: &str) -> Option<&str> {
    let tag = manifest.split("<Application").skip(1).find(|t| t.starts_with(char::is_whitespace))?;
    let tag = tag.split('>').next()?;
    let id = tag.split_once(" Id=\"")?.1.split('"').next()?;
    (!id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '.')).then_some(id)
}
