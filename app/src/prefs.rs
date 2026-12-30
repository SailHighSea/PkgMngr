//! The choices on the Settings page: their names, values and defaults. The values are the
//! ones earlier versions saved, so an update keeps them. No Slint here.

use pkgmngr_backend::settings::Settings;

pub struct Pref {
    pub key: &'static str,
    pub title: &'static str,
    pub note: &'static str,
    /// (saved value, words shown)
    pub options: &'static [(&'static str, &'static str)],
    pub default: &'static str,
    /// The heading above it, on the first of a group.
    pub group: &'static str,
}

macro_rules! pref {
    ($group:literal, $key:literal, $title:literal, $note:literal, [$(($v:literal, $w:literal)),+], $default:literal) => {
        Pref { key: $key, title: $title, note: $note, options: &[$(($v, $w)),+], default: $default, group: $group }
    };
}

pub const ALL: &[Pref] = &[
    pref!("Appearance", "look", "Theme", "Shapes, type and accent", [("default", "Default"), ("terminal", "Terminal")], "default"),
    pref!("", "theme", "Mode", "Auto follows Windows", [("system", "Auto"), ("light", "Light"), ("dark", "Dark")], "system"),
    pref!(
        "",
        "material",
        "Material",
        "Mica needs Windows 11",
        [("acrylic", "Acrylic"), ("mica", "Mica"), ("micaalt", "Mica Alt"), ("solid", "Solid")],
        "acrylic"
    ),
    pref!(
        "",
        "rows",
        "Row height",
        "How tall each package is in a list",
        [("compact", "Compact"), ("normal", "Normal"), ("comfortable", "Comfortable")],
        "normal"
    ),
    pref!("", "logos", "Logos", "From app makers' websites, which see the request", [("on", "Download"), ("off", "Off")], "on"),
    pref!(
        "Terminal",
        "output",
        "While running",
        "How progress looks",
        [("cards", "Cards"), ("list", "Checklist"), ("tidy", "Tidy log"), ("full", "Full log")],
        "tidy"
    ),
    pref!("", "commands", "Commands", "Full, or without the options", [("full", "Full"), ("short", "Short")], "short"),
    pref!("Windows", "startup", "Start with Windows", "Waits in the tray", [("off", "Off"), ("on", "On")], "off"),
    pref!("", "tray", "Close to tray", "Closing keeps it running", [("on", "On"), ("off", "Off")], "off"),
    pref!("", "notify", "Notifications", "When updates appear", [("on", "On"), ("off", "Off")], "on"),
    pref!("Links", "links", "Add to PkgMngr", "Open such links from web pages", [("on", "On"), ("off", "Off")], "on"),
    pref!("Downloads", "keep-downloads", "Temporary downloads", "Installers winget leaves behind", [("week", "1 week"), ("forever", "Indefinitely")], "week"),
    pref!("Troubleshooting", "debug", "Debug", "Show each command; kept in debug.log", [("off", "Off"), ("on", "On")], "off"),
];

/// Set on a first ever start and emptied by "Get started" or "Skip", so that a restart in
/// between, as administrator say, comes back to the welcome screen.
pub const WELCOME: &str = "welcome";

pub fn welcoming(settings: &Settings) -> bool {
    settings.get(WELCOME).is_some_and(|v| !v.is_empty())
}

/// What leaving the welcome screen saves. "Get started" also keeps the shown answer to the
/// close-to-tray question; after "Skip" the first close still asks it.
pub fn welcomed(settings: &mut Settings, start: bool) {
    if start && !settings.contains_key("tray") {
        settings.insert("tray".into(), get(settings, "tray").to_string());
    }
    settings.insert(WELCOME.into(), String::new());
}

/// The saved value, or the default when there is none or it is not one of the choices.
pub fn get<'a>(settings: &'a Settings, key: &str) -> &'a str {
    let Some(pref) = ALL.iter().find(|p| p.key == key) else { return "" };
    match settings.get(key) {
        Some(value) if pref.options.iter().any(|(v, _)| v == value) => value,
        _ => pref.default,
    }
}

pub fn chosen(settings: &Settings, pref: &Pref) -> usize {
    let value = get(settings, pref.key);
    pref.options.iter().position(|(v, _)| *v == value).unwrap_or(0)
}

/// Turns a source on or off, as the saved list of the ones that are off.
pub fn set_source(off: &[String], name: &str, on: bool) -> String {
    let mut off: Vec<&str> = off.iter().map(String::as_str).filter(|o| *o != name).collect();
    if !on {
        off.push(name);
    }
    serde_json::to_string(&off).unwrap_or_else(|_| "[]".into())
}

/// How to get a missing source: the id, which tool installs it, and what that means.
pub fn setup(name: &str) -> Option<(&'static str, &'static str, &'static str)> {
    match name {
        "scoop" => Some(("scoop", "setup", "Runs the installer script from get.scoop.sh, for your user only")),
        "npm" => Some(("OpenJS.NodeJS.LTS", "winget", "Installs Node.js with winget")),
        "choco" => Some(("Chocolatey.Chocolatey", "winget", "Installed with winget; asks for admin rights")),
        _ => None,
    }
}

pub fn source_title(name: &str) -> &str {
    match name {
        "scoop" => "Scoop",
        "choco" => "Chocolatey",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_value_is_the_default() {
        let mut settings = Settings::new();
        assert_eq!(get(&settings, "output"), "tidy");
        settings.insert("output".into(), "cards".into());
        assert_eq!(get(&settings, "output"), "cards");
        settings.insert("output".into(), "rubbish".into());
        assert_eq!(get(&settings, "output"), "tidy");
        for pref in ALL {
            assert!(pref.options.iter().any(|(v, _)| *v == pref.default), "{}", pref.key);
        }
    }

    #[test]
    fn what_a_new_copy_starts_with() {
        let none = Settings::new();
        let expected =
            [("output", "tidy"), ("commands", "short"), ("tray", "off"), ("startup", "off"), ("links", "on"), ("rows", "normal"), ("keep-downloads", "week")];
        for (key, value) in expected {
            assert_eq!(get(&none, key), value, "{key}");
        }
    }

    #[test]
    fn the_welcome_screen_stays_until_left() {
        let mut settings = Settings::new();
        assert!(!welcoming(&settings));
        settings.insert(WELCOME.into(), "due".into());
        assert!(welcoming(&settings));
        let mut skipped = settings.clone();
        welcomed(&mut skipped, false);
        assert!(!welcoming(&skipped) && !skipped.contains_key("tray"));
        welcomed(&mut settings, true);
        assert!(!welcoming(&settings));
        assert_eq!(settings.get("tray").map(String::as_str), Some("off"));
        settings.insert("tray".into(), "on".into());
        welcomed(&mut settings, true);
        assert_eq!(get(&settings, "tray"), "on");
    }

    #[test]
    fn a_source_is_listed_once_while_off() {
        let off = vec!["pip".to_string()];
        assert_eq!(set_source(&off, "npm", false), r#"["pip","npm"]"#);
        assert_eq!(set_source(&off, "pip", false), r#"["pip"]"#);
        assert_eq!(set_source(&off, "pip", true), "[]");
    }
}
