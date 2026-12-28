//! The Debug setting: what was run and how it went, shown in the terminal and kept in
//! `debug.log` in the data folder.

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

/// A log this large is moved aside to `debug.old.log`, replacing the one before.
const LIMIT: u64 = 1 << 20;

type Show = Box<dyn Fn(&str) + Send>;

/// `None` while the setting is off.
static SINK: Mutex<Option<(Option<PathBuf>, Show)>> = Mutex::new(None);

pub fn on(file: Option<PathBuf>, show: impl Fn(&str) + Send + 'static) {
    *SINK.lock().unwrap_or_else(PoisonError::into_inner) = Some((file, Box::new(show)));
}

pub fn off() {
    *SINK.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

/// The text is only made while the setting is on.
pub fn note(text: impl FnOnce() -> String) {
    let sink = SINK.lock().unwrap_or_else(PoisonError::into_inner);
    let Some((file, show)) = sink.as_ref() else { return };
    let line = format!("[debug {}] {}", clock(SystemTime::now()), text());
    // A log that cannot be written still shows in the terminal.
    if let Some(file) = file {
        let _ = append(file, &line);
    }
    show(&line);
}

fn clock(time: SystemTime) -> String {
    let seconds = time.duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs());
    format!("{:02}:{:02}:{:02}Z", seconds / 3600 % 24, seconds / 60 % 60, seconds % 60)
}

fn append(file: &Path, line: &str) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    if fs::metadata(file).is_ok_and(|m| m.len() >= LIMIT) {
        fs::rename(file, file.with_extension("old.log"))?;
    }
    writeln!(fs::OpenOptions::new().create(true).append(true).open(file)?, "{line}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn lines_are_added_and_a_full_log_is_moved_aside() {
        let dir = std::env::temp_dir().join(format!("pkgmngr-debug-{}", std::process::id()));
        let file = dir.join("debug.log");
        append(&file, "one").unwrap();
        append(&file, "two").unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "one\ntwo\n");
        fs::write(&file, vec![b'x'; LIMIT as usize]).unwrap();
        append(&file, "new").unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "new\n");
        assert_eq!(fs::metadata(dir.join("debug.old.log")).unwrap().len(), LIMIT);
        assert_eq!(clock(UNIX_EPOCH + Duration::from_secs(90_061)), "01:01:01Z");
        fs::remove_dir_all(dir).unwrap();
    }
}
