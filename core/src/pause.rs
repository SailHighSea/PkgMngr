//! Pausing Windows Update: the values Windows' own Settings page writes, read from a PC that
//! page had paused. Microsoft does not document them.

/// Under `HKEY_LOCAL_MACHINE`.
pub const KEY: &str = r"SOFTWARE\Microsoft\WindowsUpdate\UX\Settings";
/// Where Windows says until when.
pub const EXPIRY: &str = "PauseUpdatesExpiryTime";
/// How far ahead each pause reaches, the most Windows' own page offers. PkgMngr moves it
/// forward at every start until the pause is resumed.
const AHEAD: u64 = 35 * 86400;

const STARTS: [&str; 3] = ["PauseUpdatesStartTime", "PauseFeatureUpdatesStartTime", "PauseQualityUpdatesStartTime"];
const ENDS: [&str; 3] = [EXPIRY, "PauseFeatureUpdatesEndTime", "PauseQualityUpdatesEndTime"];

/// Every value a pause consists of; resuming removes them all.
pub fn names() -> impl Iterator<Item = &'static str> {
    STARTS.into_iter().chain(ENDS)
}

/// `2026-12-29T13:58:05Z` for seconds since 1970.
pub fn iso(seconds: u64) -> String {
    // Howard Hinnant's civil_from_days, for dates after 1970.
    let z = seconds / 86400 + 719_468;
    let era = z / 146_097;
    let of_era = z - era * 146_097;
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 { shifted + 3 } else { shifted - 9 };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    let (hour, minute, second) = (seconds / 3600 % 24, seconds / 60 % 60, seconds % 60);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// What to write to pause from `now` until resumed.
pub fn values(now: u64) -> Vec<(&'static str, String)> {
    let (start, end) = (iso(now), iso(now + AHEAD));
    STARTS.into_iter().map(|n| (n, start.clone())).chain(ENDS.into_iter().map(|n| (n, end.clone()))).collect()
}

/// The day a pause ends, `2027-02-02`, while it still runs. `None` for anything else.
pub fn until(expiry: &str, now: u64) -> Option<&str> {
    let shape = expiry.len() == 20 && expiry.bytes().zip("0000-00-00T00:00:00Z".bytes()).all(|(c, s)| if s == b'0' { c.is_ascii_digit() } else { c == s });
    (shape && expiry > iso(now).as_str()).then(|| &expiry[..10])
}

/// Whether a pause kept until `kept` was resumed outside PkgMngr: Windows no longer holds
/// any pause, though ours has not run out.
pub fn resumed_elsewhere(kept: &str, expiry: Option<&str>, now: u64) -> bool {
    expiry.is_none() && kept > iso(now).as_str()
}
