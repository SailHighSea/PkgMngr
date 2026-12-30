//! The folder of updates downloaded to be installed later, one folder each with `info.json`.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Saved {
    pub source: String,
    pub id: String,
    pub name: String,
    /// The version, or GitHub's tag.
    pub version: String,
    /// The installer's or the release file's name, inside the folder.
    pub file: String,
    pub size: u64,
    /// Taken when it was saved, to notice a damaged file. It does not show that nobody
    /// changed it on purpose: whoever can write the file can write this too.
    pub sha256: String,
}

const INFO: &str = "info.json";

fn root(data: &Path) -> PathBuf {
    data.join("installers").join("later")
}

/// Where one package's download goes. Only safe characters of the id are kept.
pub fn folder(data: &Path, source: &str, id: &str) -> PathBuf {
    let safe = |text: &str| text.chars().map(|c| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '_' }).collect::<String>();
    root(data).join(format!("{}-{}", safe(source), safe(id)))
}

fn read(folder: &Path) -> Option<Saved> {
    let saved: Saved = serde_json::from_slice(&fs::read(folder.join(INFO)).ok()?).ok()?;
    // A name read from a file: only a plain one, of a file that is still whole.
    let plain = Path::new(&saved.file).file_name().is_some_and(|n| n == saved.file.as_str());
    (plain && fs::metadata(folder.join(&saved.file)).is_ok_and(|m| m.len() == saved.size)).then_some(saved)
}

pub fn list(data: &Path) -> Vec<Saved> {
    fs::read_dir(root(data)).into_iter().flatten().flatten().filter_map(|e| read(&e.path())).collect()
}

pub fn find(data: &Path, source: &str, id: &str) -> Option<Saved> {
    read(&folder(data, source, id)).filter(|s| s.source == source && s.id == id)
}

/// Written last, so a download cut short is never taken for a whole one.
pub fn note(folder: &Path, saved: &Saved) -> std::io::Result<()> {
    let part = folder.join("info.part");
    fs::write(&part, serde_json::to_vec(saved).map_err(std::io::Error::other)?)?;
    fs::rename(part, folder.join(INFO))
}

pub fn remove(data: &Path, source: &str, id: &str) {
    // One still in use is left for the next time.
    let _ = fs::remove_dir_all(folder(data, source, id));
}

pub fn clear(data: &Path) {
    let _ = fs::remove_dir_all(root(data));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_whole_download_is_listed() {
        let data = std::env::temp_dir().join(format!("pkgmngr-later-test-{}", std::process::id()));
        let dir = folder(&data, "winget", r"A\..\B");
        assert_eq!(dir.parent(), Some(root(&data).as_path()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.exe"), "abc").unwrap();
        let mut saved = Saved {
            source: "winget".into(),
            id: r"A\..\B".into(),
            name: "A".into(),
            version: "1".into(),
            file: "a.exe".into(),
            size: 3,
            sha256: String::new(),
        };
        assert!(list(&data).is_empty(), "no note yet");
        note(&dir, &saved).unwrap();
        assert_eq!(find(&data, "winget", r"A\..\B").unwrap().version, "1");
        saved.file = r"..\a.exe".into();
        note(&dir, &saved).unwrap();
        assert!(list(&data).is_empty());
        clear(&data);
        assert!(!dir.exists());
        fs::remove_dir_all(data).unwrap();
    }
}
