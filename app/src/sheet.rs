//! What the Cleanup and Collections tabs hand the window to draw. No Slint here.

/// One line. `kind` is as `types.slint` says.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Line {
    pub kind: i32,
    pub index: usize,
    pub text: String,
    pub sub: String,
    pub note: String,
    /// 0 clear, 1 ticked, 2 some of them.
    pub tick: i32,
    pub enabled: bool,
    pub open: bool,
    pub gone: bool,
    pub latest: bool,
    pub icon: &'static str,
    /// The package whose picture and letter go on the line.
    pub app: Option<String>,
    pub act: String,
    pub act_on: bool,
}

/// A button under the list.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Act {
    pub id: &'static str,
    pub text: String,
    pub icon: &'static str,
    pub primary: bool,
    pub enabled: bool,
    pub danger: bool,
}

/// How tall the lines are together, as `sheet.slint` draws them. A list cannot say so
/// itself, and the buttons under it sit where it ends.
pub fn height(lines: &[Line]) -> f32 {
    lines
        .iter()
        .map(|l| match l.kind {
            0 | 1 => 16.0 + 18.0 * l.text.chars().count().div_ceil(100).max(1) as f32,
            2 => 36.0,
            3 => 40.0,
            4 => 32.0,
            _ => 49.0,
        })
        .sum()
}

pub fn remark(text: impl Into<String>) -> Line {
    Line { kind: 0, text: text.into(), ..Line::default() }
}

pub fn error(text: impl Into<String>) -> Line {
    Line { kind: 1, text: text.into(), ..Line::default() }
}

pub fn act(id: &'static str, text: impl Into<String>, icon: &'static str, primary: bool, enabled: bool) -> Act {
    Act { id, text: text.into(), icon, primary, enabled, danger: false }
}

pub fn many(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}
