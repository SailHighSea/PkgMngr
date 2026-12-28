//! The screen the terminal shows while nothing runs: the art, the facts beside it and the
//! graphs. No Slint here.

use pkgmngr_core::i18n::{tr, trf};
pub const LOGO: [&str; 5] = ["█▀█ █▄▀ █▀▀", "█▀▀ █ █ █▄█", "", "█▀▄▀█ █▄ █ █▀▀ █▀█", "█ ▀ █ █ ▀█ █▄█ █▀▄"];
pub const PARCEL: [&str; 8] = [
    " ▄▄▄▄▄▄▄▄▄▄▄▄▄▄",
    " ████████  █████",
    " ████████  █████",
    " ▀▀▀▀▀▀▀▀  ▀▀▀▀▀",
    " █▌   ▀▀▀▀    ▐█",
    " █▌           ▐█",
    " █▌           ▐█",
    " ▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀",
];
/// Characters in one graph.
pub const CELLS: usize = 16;

pub fn bytes(n: u64) -> String {
    if n >= 1 << 30 {
        format!("{:.1} GB", n as f64 / f64::from(1u32 << 30))
    } else if n >= 1 << 20 {
        format!("{:.1} MB", n as f64 / f64::from(1u32 << 20))
    } else {
        format!("{} KB", (n + 512) / 1024)
    }
}

/// The last readings of one graph.
#[derive(Default)]
pub struct Trace(Vec<u64>);

impl Trace {
    /// Adds a reading and draws them all. `top` 0 scales to the largest, so that a quiet
    /// line stays low.
    pub fn add(&mut self, value: u64, top: u64) -> String {
        self.0.push(value);
        if self.0.len() > CELLS {
            self.0.remove(0);
        }
        let most = if top > 0 { top } else { self.0.iter().copied().max().unwrap_or(0).max(64 * 1024) };
        let drawn = self.0.iter().map(|v| ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'][(v.saturating_mul(8) / most).min(7) as usize]);
        std::iter::repeat_n('▁', CELLS - self.0.len()).chain(drawn).collect()
    }
}

/// How full the memory is, as a bar.
pub fn fill(used: u64, total: u64) -> String {
    let full = if total == 0 { 0 } else { ((used as f64 / total as f64 * CELLS as f64).round() as usize).min(CELLS) };
    "█".repeat(full) + &"░".repeat(CELLS - full)
}

/// When the lists were last read.
pub fn since(seconds: u64) -> String {
    match seconds {
        0..60 => tr("just now"),
        60..3600 => trf("{} min ago", &[&(seconds / 60)]),
        _ => trf("{} h ago", &[&(seconds / 3600)]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graphs_are_always_as_wide() {
        let mut trace = Trace::default();
        for value in 0..40 {
            assert_eq!(trace.add(value * 1000, 0).chars().count(), CELLS);
        }
        assert!(Trace::default().add(100, 100).ends_with('█'));
        assert!(Trace::default().add(10, 0).ends_with('▁'), "a quiet line stays low");
        assert_eq!(fill(0, 0).chars().count(), CELLS);
        assert_eq!(fill(20, 10).chars().filter(|c| *c == '█').count(), CELLS);
    }

    #[test]
    fn amounts_and_ages_are_said_shortly() {
        assert_eq!(bytes(2048), "2 KB");
        assert_eq!(bytes(3 << 20), "3.0 MB");
        assert_eq!(bytes(5 << 30), "5.0 GB");
        assert_eq!(since(5), "just now");
        assert_eq!(since(600), "10 min ago");
    }
}
