//! Settings in a file, so the normal and the elevated copy share them.
//! Each copy has its own WebView2 profile, which keeps browser storage apart.

use std::{collections::BTreeMap, fs, io, path::Path};

pub type Settings = BTreeMap<String, String>;

/// `None` when there is no file yet. A file that cannot be read is an error, so that the
/// choices in it are not taken for none.
pub fn load(file: &Path) -> Result<Option<Settings>, String> {
    let unreadable = |why: String| format!("{} cannot be read, so it is left as it is. Fix or delete it. ({why})", file.display());
    match fs::read(file) {
        Ok(bytes) => serde_json::from_slice(&bytes).map(Some).map_err(|e| unreadable(e.to_string())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(unreadable(e.to_string())),
    }
}

pub fn save(file: &Path, settings: &Settings) -> io::Result<()> {
    load(file).map_err(io::Error::other)?; // never written over what could not be read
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
        assert_eq!(load(&file), Ok(Some(settings.clone())));
        assert_eq!(load(&dir.join("none.json")), Ok(None));
        fs::write(&file, b"[1]").unwrap();
        assert!(load(&file).is_err());
        assert!(save(&file, &settings).is_err());
        assert_eq!(fs::read(&file).unwrap(), b"[1]", "left as it was");
        fs::remove_dir_all(dir).unwrap();
    }
}
