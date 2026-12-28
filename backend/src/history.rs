//! `history.json` in the data folder.

use pkgmngr_core::i18n::trf;
use std::{fs, io, path::Path};

use pkgmngr_core::history::{self, Entry};

/// Oldest first; none when there is no file yet. A file that cannot be read is an error,
/// so that it is not written over.
pub fn load(file: &Path) -> Result<Vec<Entry>, String> {
    let unreadable = |why: String| trf("{} cannot be read, so it is left as it is. Fix or delete it. ({})", &[&file.display(), &why]);
    match fs::read(file) {
        Ok(bytes) => history::parse(&bytes).ok_or_else(|| unreadable("not a list".into())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(unreadable(e.to_string())),
    }
}

pub fn record(file: &Path, entry: Entry) -> Result<(), String> {
    let mut list = load(file)?;
    history::add(&mut list, entry);
    let save = || -> io::Result<()> {
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir)?;
        }
        let temp = file.with_extension("tmp");
        fs::write(&temp, serde_json::to_vec(&list)?)?;
        fs::rename(temp, file)
    };
    save().map_err(|e| trf("History not saved: {}", &[&e]))
}

pub fn clear(file: &Path) -> Result<(), String> {
    match fs::remove_file(file) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(trf("History not cleared: {}", &[&e])),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pkgmngr_core::Action;

    #[test]
    fn entries_are_kept_and_a_bad_file_is_left_alone() {
        let dir = std::env::temp_dir().join(format!("pkgmngr-history-{}", std::process::id()));
        let file = dir.join("history.json");
        assert_eq!(load(&file), Ok(Vec::new()));
        let entry = |time| Entry {
            time,
            action: Action::Install,
            id: "bat".into(),
            name: "bat".into(),
            source: "cargo".into(),
            from: String::new(),
            to: "1".into(),
            ok: true,
            note: String::new(),
        };
        record(&file, entry(1)).unwrap();
        record(&file, entry(2)).unwrap();
        assert_eq!(load(&file).unwrap(), [entry(1), entry(2)]);
        fs::write(&file, b"{").unwrap();
        assert!(record(&file, entry(3)).is_err());
        assert_eq!(fs::read(&file).unwrap(), b"{", "left as it was");
        clear(&file).unwrap();
        assert_eq!(load(&file), Ok(Vec::new()));
        clear(&file).unwrap();
        fs::remove_dir_all(dir).unwrap();
    }
}
