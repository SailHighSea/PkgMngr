//! The installers winget leaves in the user's temporary folder, one folder for each app.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

/// winget's own folder there; `None` if it is a link, which could lead anywhere.
pub fn folder() -> Option<PathBuf> {
    let folder = std::env::temp_dir().join("WinGet");
    folder.symlink_metadata().is_ok_and(|m| m.is_dir()).then_some(folder)
}

/// The folders holding downloads, with their size and when the newest file arrived. winget's
/// source cache and logs are not downloads; links are never followed.
fn downloads(base: &Path) -> Vec<(PathBuf, u64, SystemTime)> {
    let Ok(entries) = fs::read_dir(base) else { return Vec::new() };
    entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter(|e| !["cache", "defaultState"].iter().any(|kept| e.file_name().eq_ignore_ascii_case(kept)))
        .map(|e| {
            let (size, newest) = measure(&e.path());
            (e.path(), size, newest)
        })
        .collect()
}

fn measure(folder: &Path) -> (u64, SystemTime) {
    let mut size = 0;
    let mut newest = SystemTime::UNIX_EPOCH;
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let Ok(data) = entry.metadata() else { continue };
        if data.is_dir() {
            let (inside, when) = measure(&entry.path());
            size += inside;
            newest = newest.max(when);
        } else {
            size += data.len();
            // A download keeps the server's date as modified; it arrived when it was created.
            newest = newest.max(data.created().or_else(|_| data.modified()).unwrap_or_else(|_| SystemTime::now()));
        }
    }
    (size, newest)
}

/// Bytes the downloads take.
pub fn size(base: &Path) -> u64 {
    downloads(base).iter().map(|d| d.1).sum()
}

/// Removes downloads older than `age`; all of them when it is zero. What is in use stays.
pub fn clear(base: &Path, age: Duration) {
    for (folder, _, newest) in downloads(base) {
        if age.is_zero() || newest.elapsed().is_ok_and(|old| old >= age) {
            // One a running installer holds is left for the next time.
            let _ = fs::remove_dir_all(folder);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_downloads_are_cleared_and_recent_ones_can_stay() {
        let base = std::env::temp_dir().join(format!("pkgmngr-temp-test-{}", std::process::id()));
        for name in ["App.One.1.0", "cache", "defaultState"] {
            fs::create_dir_all(base.join(name)).unwrap();
            fs::write(base.join(name).join("file"), "abc").unwrap();
        }
        assert_eq!(size(&base), 3);
        clear(&base, Duration::from_secs(3600));
        assert_eq!(size(&base), 3);
        clear(&base, Duration::ZERO);
        assert_eq!(size(&base), 0);
        assert!(base.join("cache/file").exists() && base.join("defaultState/file").exists());
        fs::remove_dir_all(base).unwrap();
    }
}
