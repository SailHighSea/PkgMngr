//! What a backup says about each app, how it compares with what is installed, and
//! reading a pasted list of commands.

use serde::{Deserialize, Serialize};

use crate::{names::normalize, plain_name, Package};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct App {
    pub id: String,
    /// Empty when no package manager can install it again.
    pub source: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Info {
    /// "mine", or "system" for what came with Windows or the PC.
    pub group: &'static str,
    /// "windows" (never offered for removal) or "hardware".
    pub needed: Option<&'static str>,
    /// Commonly removed after an install.
    pub bloat: bool,
}

/// Package names Windows or other programs stop working without.
const NEEDED: &[&str] = &[
    "microsoft.vclibs",
    "microsoft.vcredist",
    "microsoft.ui.xaml",
    "microsoft.net.",
    "microsoft.dotnet",
    "microsoft.windowsappruntime",
    "microsoft.winappruntime",
    "microsoftcorporationii.winappruntime",
    "microsoft.services.store",
    "microsoft.desktopappinstaller",
    "microsoft.appinstaller",
    "microsoft.windowsstore",
    "microsoft.storepurchaseapp",
    "microsoft.sechealthui",
    "microsoftwindows.",
    "windows.",
    "extension",
    "microsoft.edge",
    "webview2",
    "microsoft visual c++",
    "microsoft .net",
    "microsoft windows desktop runtime",
    "microsoft edge",
];
const HARDWARE: &[&str] =
    &["amd", "intel", "nvidia", "realtek", "dolby", "synaptics", "elan", "conexant", "qualcomm", "mediatek", "driver", "drivers", "chipset", "thunderbolt"];
/// The same, where the maker's name is run together.
const HARDWARE_MAKERS: &[&str] = &["advancedmicrodevices", "dolbylaboratories", "realteksemiconductor", "nvidiacorp"];
const BLOAT: &[&str] = &[
    "clipchamp",
    "solitairecollection",
    "bingnews",
    "bingweather",
    "bingsearch",
    "microsoft.gethelp",
    "microsoft.getstarted",
    "windowsfeedbackhub",
    "devhome",
    "3dbuilder",
    "3dviewer",
    "mixedreality",
    "microsoft.people",
    "microsoftofficehub",
    "skypeapp",
    "windowsmaps",
    "microsoft.gamingapp",
    "microsoft.xboxapp",
    "powerautomatedesktop",
    "microsoftteams",
    "outlookforwindows",
    "copilot",
    "mcafee",
    "norton",
    "candycrush",
];

/// A right-click menu piece that an app brings with it. It is not an app to back up or remove.
pub fn add_on(id: &str) -> bool {
    let id = id.to_lowercase();
    id.starts_with(r"msix\") && (id.contains("shellext") || id.contains("contextmenu"))
}

pub fn describe(id: &str, name: &str) -> Info {
    let (id, name) = (id.to_lowercase(), name.to_lowercase());
    let both = format!("{id} {name}");
    let needed = if NEEDED.iter().any(|n| both.contains(n)) {
        Some("windows")
    } else if HARDWARE_MAKERS.iter().any(|m| both.contains(m)) || both.split(|c: char| !c.is_alphanumeric()).any(|word| HARDWARE.contains(&word)) {
        Some("hardware")
    } else {
        None
    };
    let bloat = needed.is_none() && BLOAT.iter().any(|b| both.contains(b));
    // A Store package without a source came with the system, or cannot be reinstalled anyway.
    let system = needed.is_some() || bloat || id.starts_with(r"msix\") || id.starts_with("microsoft.onedrive") || id.starts_with("microsoft.teams");
    Info { group: if system { "system" } else { "mine" }, needed, bloat }
}

/// An id that stays the same over versions.
fn key(id: &str) -> String {
    let id = id.to_lowercase();
    match id.strip_prefix(r"msix\") {
        Some(full) => full.split('_').next().unwrap_or(full).to_string(),
        None => id,
    }
}

fn same(a: &App, p: &Package) -> bool {
    // pip's "git" and npm's "git" are not the program Git.
    if crate::developer(&a.source) || crate::developer(&p.source) {
        return a.source == p.source && key(&a.id) == key(&p.id);
    }
    key(&a.id) == key(&p.id) || (!normalize(&a.name).is_empty() && normalize(&a.name) == normalize(&p.name))
}

#[derive(Debug, Default, Serialize)]
pub struct Comparison {
    /// In the backup, not on this PC, and a package manager has it.
    pub install: Vec<App>,
    /// In the backup, not on this PC, to be installed by hand.
    pub by_hand: Vec<App>,
    /// System apps on this PC that the backup does not have.
    pub extras: Vec<(App, Info)>,
}

pub fn compare(backup: &[App], installed: &[Package]) -> Comparison {
    let mut result = Comparison::default();
    for (at, app) in backup.iter().enumerate() {
        // Listed once, though Windows may hold it twice (for 32 and 64 bit).
        if add_on(&app.id) || backup[..at].iter().any(|a| key(&a.id) == key(&app.id) && a.source == app.source) {
            continue;
        }
        if !installed.iter().any(|p| same(app, p)) {
            let list = if app.source.is_empty() { &mut result.by_hand } else { &mut result.install };
            list.push(app.clone());
        }
    }
    for p in installed.iter().filter(|p| !crate::developer(&p.source)) {
        let info = describe(&p.id, &p.name);
        // A shortened id cannot be acted on.
        let listed = result.extras.iter().any(|(a, _)| key(&a.id) == key(&p.id));
        if info.group == "system" && !listed && !add_on(&p.id) && !p.id.ends_with('…') && !backup.iter().any(|a| same(a, p)) {
            result.extras.push((App { id: p.id.clone(), source: p.source.clone(), name: p.name.clone() }, info));
        }
    }
    result
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    /// "install" or "uninstall".
    pub action: String,
    #[serde(flatten)]
    pub app: App,
}

/// Flags whose next word is their value, not a package.
const VALUED: &[&str] = &[
    "--source",
    "-s",
    "--version",
    "-v",
    "--scope",
    "--location",
    "-l",
    "--architecture",
    "-a",
    "--name",
    "--override",
    "--custom",
    "--log",
    "-o",
    "--params",
];

/// Reads `winget install A; scoop uninstall b` and the like. Anything else is ignored.
pub fn parse_commands(text: &str) -> Vec<Step> {
    let mut steps: Vec<Step> = Vec::new();
    for command in text.split([';', '\n', '&', '|']) {
        let mut words = command.split_whitespace().map(|w| w.trim_matches(['"', '\''])).skip_while(|w| *w == "PS>");
        let Some(tool) = words.next().map(str::to_lowercase) else { continue };
        if !["winget", "scoop", "choco", "pip", "npm", "cargo", "github"].contains(&tool.as_str()) {
            continue;
        }
        let action = match words.next().map(str::to_lowercase).as_deref() {
            Some("install" | "add") => "install",
            Some("i") if tool == "npm" => "install",
            Some("uninstall" | "remove" | "rm") => "uninstall",
            _ => continue,
        };
        let rest: Vec<&str> = words.collect();
        // Without it npm installs into one folder's project, which is not an app.
        if tool == "npm" && !rest.iter().any(|w| matches!(*w, "-g" | "--global")) {
            continue;
        }
        let mut source = tool.clone();
        let mut ids = Vec::new();
        let mut i = 0;
        while i < rest.len() {
            let flag = rest[i].to_lowercase();
            if flag == "--id" {
                ids.extend(rest.get(i + 1).copied());
                i += 1;
            } else if VALUED.contains(&flag.as_str())
                || (tool == "pip" && matches!(flag.as_str(), "-r" | "--requirement" | "-i" | "--index-url" | "-c" | "--constraint"))
                || (tool == "cargo" && matches!(flag.as_str(), "--features" | "--git" | "--path"))
            {
                if matches!(flag.as_str(), "--source" | "-s") && tool == "winget" {
                    source = rest.get(i + 1).map(|s| s.to_lowercase()).unwrap_or(source);
                }
                i += 1;
            } else if !flag.starts_with('-') {
                ids.push(rest[i]);
            }
            i += 1;
        }
        for id in ids {
            // `extras/name` is a Scoop bucket and a package.
            let id = match tool.as_str() {
                // The "@" that starts a scope is not the one before a version.
                "npm" => crate::npm::valid_id(id.rfind('@').filter(|&at| at > 0).map_or(id, |at| &id[..at])),
                "pip" | "cargo" => plain_name(id),
                "github" => crate::github::repo_id(id).map(|_| id),
                _ => plain_name(id.rsplit('/').next().unwrap_or(id)),
            };
            let Some(id) = id else { continue };
            let step = Step { action: action.into(), app: App { id: id.into(), source: source.clone(), name: id.into() } };
            if !steps.contains(&step) {
                steps.push(step);
            }
        }
    }
    steps
}
