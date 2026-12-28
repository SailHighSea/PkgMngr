//! Terminal text as Slint's markdown, coloured by what it is.

/// Colours of one theme, as `#rrggbb`.
pub struct Ink {
    pub program: &'static str,
    pub option: &'static str,
    pub value: &'static str,
    pub muted: &'static str,
    pub ok: &'static str,
    pub fail: &'static str,
}

pub const DARK: Ink = Ink { program: "#86a8ff", option: "#c3a9ff", value: "#e4e8f2", muted: "#8a93aa", ok: "#63d3bd", fail: "#ffc27a" };
const TERMINAL_DARK: Ink = Ink { program: "#ff8a1f", option: "#c9ccd3", value: "#e8e9ed", muted: "#8b909b", ok: "#7fd88f", fail: "#ff6b63" };
const TERMINAL_LIGHT: Ink = Ink { program: "#a84f00", option: "#35322b", value: "#1f1d18", muted: "#6b665a", ok: "#1c6b33", fail: "#b3261e" };

pub fn ink(dark: bool, terminal: bool) -> &'static Ink {
    match (terminal, dark) {
        (false, true) => &DARK,
        (false, false) => &LIGHT,
        (true, true) => &TERMINAL_DARK,
        (true, false) => &TERMINAL_LIGHT,
    }
}

pub const LIGHT: Ink = Ink { program: "#2b55d4", option: "#6b3fc4", value: "#1b2030", muted: "#545c72", ok: "#0b6b5a", fail: "#8a4b00" };

/// Makes any text show as typed: markup characters are escaped and spaces are kept.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            ' ' => out.push('\u{a0}'),
            '\t' => out.push_str("\u{a0}\u{a0}\u{a0}\u{a0}"),
            c if c.is_ascii_punctuation() => {
                out.push('\\');
                out.push(c);
            }
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

pub fn tinted(colour: &str, text: &str) -> String {
    format!("<font color=\"{colour}\">{}</font>", escape(text))
}

/// One command: program and verb, then options, then values. Spaces between stay ordinary,
/// so that a long command wraps.
pub fn command(line: &str, ink: &Ink) -> String {
    let parts: Vec<String> = line
        .split(' ')
        .enumerate()
        .map(|(i, word)| {
            let colour = if i < 2 {
                ink.program
            } else if word.starts_with('-') {
                ink.option
            } else {
                ink.value
            };
            tinted(colour, word)
        })
        .collect();
    parts.join(" ")
}

/// Lines under each other in one block, so that a selection can run across them. An empty
/// line holds a space, or the break around it would be lost.
pub fn block(lines: &[String]) -> String {
    lines.iter().map(|l| if l.is_empty() { "\u{a0}" } else { l }).collect::<Vec<_>>().join("\\\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use slint::StyledText;

    #[test]
    fn any_output_parses_as_styled_text() {
        let awkward =
            ["# not a heading", "    indented", "<b>not a tag</b>", "a_b *c* [d](e) `f` |g|", "- item", "1. one", "===", "██████▒▒ 64%", "", "ends with \\"];
        let mut lines: Vec<String> = awkward.iter().map(|l| escape(l)).collect();
        lines.push(command("winget upgrade --id Mozilla.Firefox --exact", &DARK));
        assert!(StyledText::from_markdown(&block(&lines)).is_ok());
    }

    #[test]
    fn a_command_is_coloured_by_part() {
        let text = command("winget upgrade --exact Git.Git", &LIGHT);
        assert!(text.starts_with("<font color=\"#2b55d4\">winget</font>"));
        assert!(text.contains("#6b3fc4") && text.contains("#1b2030"));
    }
}
