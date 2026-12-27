//! Last installed and updates lists, so the app opens with data at once.

use std::{fs, io, path::Path};

use pkgmngr_core::Package;

/// `None` when the file is missing or unreadable.
pub fn load(file: &Path) -> Option<Vec<Package>> {
    serde_json::from_slice(&fs::read(file).ok()?).ok()
}

pub fn save(file: &Path, packages: &[Package]) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let temp = file.with_extension("tmp");
    fs::write(&temp, serde_json::to_vec(packages)?)?;
    fs::rename(temp, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_list_loads_again_and_bad_file_is_ignored() {
        let dir = std::env::temp_dir().join(format!("pkgmngr-cache-{}", std::process::id()));
        let file = dir.join("installed.json");
        let list = vec![Package {
            name: "Sample".into(),
            id: "Example.Sample".into(),
            version: "1".into(),
            available: None,
            source: "winget".into(),
            about: String::new(),
        }];
        save(&file, &list).unwrap();
        save(&file, &list).unwrap();
        assert_eq!(load(&file), Some(list));
        fs::write(&file, b"{broken").unwrap();
        assert_eq!(load(&file), None);
        fs::remove_dir_all(dir).unwrap();
    }
}
