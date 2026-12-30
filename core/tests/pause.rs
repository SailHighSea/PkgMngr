use pkgmngr_core::pause::{iso, names, resumed_elsewhere, until, values};

/// 2026-12-29T13:58:05Z.
const NOW: u64 = 1_798_552_685;

#[test]
fn a_pause_is_written_as_windows_writes_it() {
    assert_eq!(iso(0), "1970-01-01T00:00:00Z");
    assert_eq!(iso(NOW), "2026-12-29T13:58:05Z");
    assert_eq!(iso(1_835_395_200), "2028-02-29T00:00:00Z");
    let written = values(NOW);
    assert_eq!(written.iter().map(|v| v.0).collect::<Vec<_>>(), names().collect::<Vec<_>>());
    assert!(written.iter().any(|v| *v == ("PauseUpdatesStartTime", "2026-12-29T13:58:05Z".to_string())));
    assert!(written.iter().any(|v| *v == ("PauseQualityUpdatesEndTime", "2027-02-02T13:58:05Z".to_string())));
}

#[test]
fn only_a_pause_still_running_counts() {
    assert_eq!(until("2027-02-02T13:57:53Z", NOW), Some("2027-02-02"));
    for bad in ["2026-12-01T00:00:00Z", "", "tomorrow", "2027-02-02", "9999-99-99T99:99:99"] {
        assert_eq!(until(bad, NOW), None, "{bad}");
    }
}

#[test]
fn a_pause_resumed_in_windows_is_not_renewed() {
    assert!(resumed_elsewhere("2027-02-02T13:58:05Z", None, NOW));
    // Still held by Windows, or simply run out: ours to renew.
    assert!(!resumed_elsewhere("2027-02-02T13:58:05Z", Some("2027-01-18T00:00:00Z"), NOW));
    assert!(!resumed_elsewhere("2026-12-01T00:00:00Z", None, NOW));
}
