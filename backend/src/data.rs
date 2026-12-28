//! The app is portable: what it keeps goes in `PkgMngrData` beside the exe.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        OnceLock,
    },
};

const NAME: &str = "PkgMngrData";

/// `None` when nothing can be written there, as under Program Files.
fn beside(exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?.join(NAME);
    fs::create_dir_all(&dir).ok()?;
    // A name of its own: one caller removing a shared probe made another's write fail.
    static ASKED: AtomicUsize = AtomicUsize::new(0);
    let probe = dir.join(format!("probe-{}-{}", std::process::id(), ASKED.fetch_add(1, Ordering::Relaxed)));
    fs::write(&probe, b"").ok()?;
    let _ = fs::remove_file(probe);
    Some(dir)
}

/// Asked once: nearly every command needs it, and each probe writes to disk.
pub fn portable_dir() -> Option<PathBuf> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| beside(&std::env::current_exe().ok()?)).clone()
}

/// What the data folder holds, for the About page.
#[derive(Debug, Default, PartialEq, serde::Serialize)]
pub struct Contents {
    pub path: String,
    pub settings_bytes: u64,
    pub backups: usize,
    pub registry_files: usize,
    pub logos: usize,
    pub logo_bytes: u64,
}

/// Names and sizes of the files directly in `dir`; none when it is missing.
fn files(dir: &Path) -> Vec<(String, u64)> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let size = e.metadata().ok().filter(fs::Metadata::is_file)?.len();
            Some((e.file_name().to_string_lossy().into_owned(), size))
        })
        .collect()
}

pub fn contents(dir: &Path) -> Contents {
    let top = files(dir);
    // An empty file only notes that an app has no logo.
    let logos: Vec<u64> = files(&dir.join("logos")).into_iter().map(|(_, size)| size).filter(|size| *size > 0).collect();
    Contents {
        path: dir.display().to_string(),
        settings_bytes: top.iter().find(|(name, _)| name == "settings.json").map_or(0, |(_, size)| *size),
        backups: top.iter().filter(|(name, _)| crate::collections::is_backup_name(name)).count(),
        registry_files: files(&dir.join("backups")).iter().filter(|(name, _)| name.ends_with(".reg")).count(),
        logos: logos.len(),
        logo_bytes: logos.iter().sum(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_data_folder_is_counted() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(r"..\test\contents");
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(contents(&dir), Contents { path: dir.display().to_string(), ..Contents::default() });
        fs::create_dir_all(dir.join("logos")).unwrap();
        fs::create_dir_all(dir.join("backups")).unwrap();
        for (file, bytes) in [
            ("settings.json", "{}"),
            ("backup-2000-01-01.json", "x"),
            ("installed.json", "x"),
            (r"logos\a.img", "1234"),
            (r"logos\none.img", ""),
            (r"backups\k.reg", "x"),
        ] {
            fs::write(dir.join(file), bytes).unwrap();
        }
        let found = contents(&dir);
        assert_eq!((found.settings_bytes, found.backups, found.registry_files, found.logos, found.logo_bytes), (2, 1, 1, 1, 4));
    }

    /// Commands ask for the folder from several threads at once.
    #[test]
    fn asking_at_once_finds_the_same_folder() {
        let root = std::env::temp_dir().join(format!("pkgmngr-probe-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let exe = root.join("app.exe");
        std::thread::scope(|scope| {
            let asked: Vec<_> = (0..8).map(|_| scope.spawn(|| (0..200).filter(|_| beside(&exe).is_none()).count())).collect();
            assert_eq!(asked.into_iter().map(|a| a.join().unwrap()).sum::<usize>(), 0);
        });
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn data_goes_beside_the_exe() {
        let root = std::env::temp_dir().join(format!("pkgmngr-data-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        assert_eq!(beside(&root.join("app.exe")), Some(root.join(NAME)));
        // A file where the folder should go: nothing can be written.
        fs::remove_dir(root.join(NAME)).unwrap();
        fs::write(root.join(NAME), b"").unwrap();
        assert_eq!(beside(&root.join("app.exe")), None);
        fs::remove_dir_all(root).unwrap();
    }
}
