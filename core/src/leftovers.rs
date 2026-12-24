//! Rules for what an uninstalled program may have left behind. They decide what gets
//! offered for deletion, so they match whole names only and give up when in doubt.

use crate::{backup::App, names::normalize, Package};

/// Names that are never one program's own folder or registry key.
const PROTECTED: &[&str] = &[
    "amd",
    "app",
    "apps",
    "application",
    "applications",
    "bin",
    "cache",
    "classes",
    "clients",
    "cli",
    "client",
    "code",
    "commonfiles",
    "config",
    "data",
    "desktop",
    "documents",
    "downloads",
    "editor",
    "exe",
    "msi",
    "msix",
    "google",
    "intel",
    "java",
    "launcher",
    "lib",
    "local",
    "logs",
    "microsoft",
    "nodejs",
    "nvidia",
    "odbc",
    "packages",
    "pictures",
    "player",
    "plugins",
    "policies",
    "programs",
    "python",
    "registeredapplications",
    "runtime",
    "server",
    "settings",
    "setup",
    "software",
    "temp",
    "tools",
    "update",
    "user",
    "users",
    "viewer",
    "windows",
    "windowsapps",
    "windowsnt",
    "wow6432node",
];

/// A program that is still in Windows' uninstall list.
#[derive(Debug, Default, Clone)]
pub struct Installed {
    pub name: String,
    pub publisher: String,
    pub location: String,
}

/// `"Notepad++ (64-bit) 8.7"` → `notepad++`.
pub fn key(text: &str) -> String {
    normalize(text).chars().filter(|c| c.is_alphanumeric() || matches!(c, '+' | '#')).collect()
}

fn usable(key: &str) -> bool {
    key.chars().count() >= 3 && !PROTECTED.contains(&key) && !key.chars().all(|c| c.is_ascii_digit())
}

/// `CodeSector.TeraCopy` → (`codesector`, `teracopy`). Other kinds of id have no parts.
fn id_parts(id: &str) -> Option<(&str, &str)> {
    if id.contains('\\') {
        return None;
    }
    let (publisher, mut rest) = id.split_once('.')?;
    // `Google.Chrome.EXE`: the installer type is not part of the name.
    for kind in [".exe", ".msi", ".msix"] {
        if rest.len() > kind.len() && rest.to_ascii_lowercase().ends_with(kind) {
            rest = &rest[..rest.len() - kind.len()];
        }
    }
    Some((publisher, rest.rsplit('.').next()?))
}

/// The folder and key names that count as this program's own.
pub fn app_keys(name: &str, id: &str) -> Vec<String> {
    let mut keys = vec![key(name)];
    if let Some((_, last)) = id_parts(id) {
        keys.push(key(last));
    }
    keys.retain(|k| usable(k));
    keys.dedup();
    keys
}

/// An id for a name typed by hand, so `Google Chrome` is looked for in Google's folder too.
pub fn typed_id(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(".")
}

/// The maker's folder, inside which the program's own folder may sit.
pub fn publisher_key(id: &str) -> Option<String> {
    let publisher = key(id_parts(id)?.0);
    (publisher.len() >= 3).then_some(publisher)
}

fn path(text: &str) -> String {
    let mut path = text.trim().trim_matches('"').trim_end_matches('\\').to_lowercase();
    if !path.is_empty() {
        path.push('\\');
    }
    path
}

/// Whether a program of that name is still installed, perhaps as another version.
pub fn still_installed(keys: &[String], remaining: &[Installed]) -> bool {
    remaining.iter().any(|p| keys.contains(&key(&p.name)))
}

/// Whether something still installed may be using this folder or key.
pub fn shared(candidate: &str, name: &str, remaining: &[Installed]) -> bool {
    let (folder, name) = (path(candidate), key(name));
    remaining.iter().any(|p| {
        let location = path(&p.location);
        key(&p.name) == name || key(&p.publisher) == name || (!location.is_empty() && (location.starts_with(&folder) || folder.starts_with(&location)))
    })
}

/// Adds what is installed now to the apps seen before, so they are known once they go.
pub fn remember(mut seen: Vec<App>, now: &[Package]) -> Vec<App> {
    let mut known: std::collections::HashSet<String> = seen.iter().map(|a| a.id.to_lowercase()).collect();
    for p in now {
        // A cut-off id names nothing.
        if !crate::developer(&p.source) && !p.id.ends_with('…') && known.insert(p.id.to_lowercase()) {
            seen.push(App { id: p.id.clone(), source: p.source.clone(), name: p.name.clone() });
        }
    }
    seen
}

/// Apps seen before that are not in the list of what is installed now. An empty list
/// means it was not read, so nothing counts as gone.
pub fn gone<'a>(seen: &'a [App], now: &[Package]) -> Vec<&'a App> {
    if now.is_empty() {
        return Vec::new();
    }
    let ids: std::collections::HashSet<String> = now.iter().map(|p| p.id.to_lowercase()).collect();
    let names: std::collections::HashSet<String> = now.iter().map(|p| key(&p.name)).collect();
    seen.iter().filter(|a| !ids.contains(&a.id.to_lowercase()) && !names.contains(&key(&a.name))).collect()
}

/// Makers that keep a folder per program inside their own.
pub fn is_maker(folder: &str) -> bool {
    ["adobe", "amd", "autodesk", "google", "intel", "nvidia"].contains(&key(folder).as_str())
}

/// Whether a folder under Program Files may be offered for having no programs in it.
/// Windows' own and the shared ones never are.
pub fn may_be_left(folder: &str) -> bool {
    let lower = folder.to_lowercase();
    let shared =
        ["windows", "microsoft", "common", "reference", "uninstall", "msbuild", "dotnet", "modifiable", "internet explorer", "package", "installshield"];
    usable(&key(folder)) && !shared.iter().any(|start| lower.starts_with(start))
}

/// A file that shows a folder still holds a program.
pub fn is_program_file(name: &str) -> bool {
    let extension = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    extension.is_some_and(|e| ["bat", "cmd", "com", "dll", "exe", "jar", "msc", "msi", "ocx", "ps1", "py", "pyd", "sys"].contains(&e.as_str()))
}

/// The program a file belonged to, from its place under a program folder: its name, its
/// id (empty without a maker) and how many folders make up its own. `parts` are the path's
/// components below that folder, the file last.
pub fn program_of(parts: &[&str]) -> Option<(String, String, usize)> {
    let first = *parts.first()?;
    if parts.len() < 2 {
        return None;
    }
    if !is_maker(first) {
        return may_be_left(first).then(|| (first.into(), String::new(), 1));
    }
    let second = *parts.get(1).filter(|_| parts.len() > 2)?;
    if !may_be_left(second) {
        return None;
    }
    let name = if key(second).starts_with(&key(first)) { second.into() } else { format!("{first} {second}") };
    // Without spaces: an id's last word counts as a name of its own.
    Some((name, format!("{first}.{}", second.split_whitespace().collect::<String>()), 2))
}

/// Deletes a registry key from the bottom up, so that one entry Windows will not give up
/// does not keep the rest. Returns the keys it refused; their parents stay with them.
pub fn prune(key: &str, children: &dyn Fn(&str) -> Vec<String>, delete: &mut dyn FnMut(&str) -> bool) -> Vec<String> {
    let mut kept = Vec::new();
    for child in children(key) {
        kept.extend(prune(&format!(r"{key}\{child}"), children, delete));
    }
    if kept.is_empty() && !delete(key) {
        kept.push(key.into());
    }
    kept
}

/// Whether anything under a key, or the key itself, can still be deleted.
pub fn can_prune(key: &str, children: &dyn Fn(&str) -> Vec<String>, may: &dyn Fn(&str) -> bool) -> bool {
    let below = children(key);
    if below.is_empty() {
        return may(key);
    }
    below.iter().any(|child| can_prune(&format!(r"{key}\{child}"), children, may))
}
