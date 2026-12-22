//! Settings in a file, so the normal and the elevated copy share them.
//! Each copy has its own WebView2 profile, which keeps browser storage apart.

use std::{collections::BTreeMap, fs, io, path::Path};

pub type Settings = BTreeMap<String, String>;

/// `None` when the file is missing or unreadable.
pub fn load(file: &Path) -> Option<Settings> {
    serde_json::from_slice(&fs::read(file).ok()?).ok()
}

pub fn save(file: &Path, settings: &Settings) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let temp = file.with_extension("tmp");
    fs::write(&temp, serde_json::to_vec(settings)?)?;
    fs::rename(temp, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_settings_load_again_and_bad_file_is_ignored() {
        let dir = std::env::temp_dir().join(format!("pkgmngr-settings-{}", std::process::id()));
        let file = dir.join("settings.json");
        let settings = Settings::from([("theme".into(), "dark".into())]);
        save(&file, &settings).unwrap();
        assert_eq!(load(&file), Some(settings));
        fs::write(&file, b"[1]").unwrap();
        assert_eq!(load(&file), None);
        fs::remove_dir_all(dir).unwrap();
    }
}
