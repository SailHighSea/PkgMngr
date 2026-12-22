//! winget has no machine-readable output for these commands, so the text table is parsed.
//! Columns are located from the header line, by display width (CJK names take two cells).

use unicode_width::UnicodeWidthChar;

use crate::{Action, Package, Query};

/// winget's exit code for "no package matched".
pub const NO_MATCH_EXIT: i32 = 0x8A15_0014_u32 as i32;
/// winget will not uninstall a per-user app while it has administrator rights.
pub const USER_SCOPE_AS_ADMIN_EXIT: i32 = 0x8A15_007D_u32 as i32;

/// Arguments for `winget`. Each is passed to the process separately, never through a shell.
pub fn args(query: &Query) -> Result<Vec<String>, String> {
    let mut args: Vec<String> = match query {
        Query::Search(text) => {
            let text = text.trim();
            if text.is_empty() || text.starts_with('-') {
                return Err("Enter a name that does not start with '-'.".into());
            }
            vec!["search".into(), "--query".into(), text.into()]
        }
        Query::Installed => vec!["list".into()],
        Query::Updates => vec!["upgrade".into()],
        Query::Machine => vec!["list".into(), "--scope".into(), "machine".into()],
    };
    args.push("--accept-source-agreements".into());
    args.push("--disable-interactivity".into());
    Ok(args)
}

/// Parses every table in the output. Lines that do not fit the columns are skipped.
pub fn parse(query: &Query, output: &str) -> Vec<Package> {
    // A progress spinner redraws with '\r'; only the last redraw of a line counts.
    let lines: Vec<&str> = output
        .lines()
        .map(|l| l.trim_end_matches('\r').rsplit('\r').next().unwrap_or(""))
        .collect();
    let mut packages = Vec::new();
    let mut columns: Vec<usize> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if is_rule(line) {
            columns = i.checked_sub(1).map_or_else(Vec::new, |h| starts(lines[h]));
        } else if lines.get(i + 1).is_some_and(|next| is_rule(next)) {
            columns.clear();
        } else if let Some(package) = row(query, line, &columns) {
            packages.push(package);
        }
    }
    packages
}

fn is_rule(line: &str) -> bool {
    line.len() >= 10 && line.bytes().all(|b| b == b'-')
}

/// Display column where each header word starts.
fn starts(header: &str) -> Vec<usize> {
    let mut found = Vec::new();
    let (mut col, mut in_word) = (0, false);
    for c in header.chars() {
        if c != ' ' && !in_word {
            found.push(col);
        }
        in_word = c != ' ';
        col += c.width().unwrap_or(0);
    }
    found
}

/// Splits a line at the column starts. `None` if text runs across a boundary.
fn cells(line: &str, columns: &[usize]) -> Option<Vec<String>> {
    let mut cells = vec![String::new(); columns.len()];
    let (mut col, mut index, mut previous) = (0, 0, ' ');
    for c in line.chars() {
        while index + 1 < columns.len() && col >= columns[index + 1] {
            if previous != ' ' {
                return None;
            }
            index += 1;
        }
        cells[index].push(c);
        previous = c;
        col += c.width().unwrap_or(0);
    }
    Some(cells.iter().map(|s| s.trim().to_string()).collect())
}

fn is_version(text: &str) -> bool {
    let text = text.strip_prefix("< ").or_else(|| text.strip_prefix("> ")).unwrap_or(text);
    !text.is_empty() && !text.contains(' ')
}

// Columns: search  = Name, Id, Version, [Match], [Source]
//          list    = Name, Id, Version, [Available], [Source]
//          upgrade = Name, Id, Version, Available, Source
fn row(query: &Query, line: &str, columns: &[usize]) -> Option<Package> {
    if columns.len() < 3 {
        return None;
    }
    let cells = cells(line, columns)?;
    let (name, id, version) = (&cells[0], &cells[1], &cells[2]);
    if name.is_empty() || id.is_empty() || !is_version(version) {
        return None;
    }
    let source = if cells.len() >= 4 { cells[cells.len() - 1].clone() } else { String::new() };
    let available = match query {
        Query::Search(_) => None,
        _ if cells.len() >= 5 => Some(cells[3].clone()).filter(|v| !v.is_empty()),
        _ => None,
    };
    Some(Package {
        name: name.clone(),
        id: id.clone(),
        version: version.clone(),
        available,
        source,
    })
}

/// Arguments for an install, upgrade or uninstall. The id and source come from parsed output.
pub fn action_args(action: Action, id: &str, source: &str) -> Result<Vec<String>, String> {
    // A trailing '…' means winget cut the id short, so it could match the wrong package.
    if id.is_empty() || id.starts_with('-') || id.ends_with('…') || id.chars().any(char::is_control) {
        return Err(format!("This id cannot be used: {id:?}"));
    }
    let verb = match action {
        Action::Install => "install",
        Action::Upgrade => "upgrade",
        Action::Uninstall => "uninstall",
    };
    let mut args: Vec<String> = [verb, "--exact", "--id", id].map(String::from).to_vec();
    if !source.is_empty() && source.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) {
        args.extend(["--source".into(), source.into()]);
    }
    if action != Action::Uninstall {
        args.push("--accept-package-agreements".into());
    }
    args.push("--accept-source-agreements".into());
    args.push("--disable-interactivity".into());
    Ok(args)
}

/// The command as PowerShell would accept it, so what is shown can be copied and run.
pub fn command_line(args: &[String]) -> String {
    command_line_for("winget", args)
}

pub fn command_line_for(program: &str, args: &[String]) -> String {
    let mut line = String::from(program);
    for arg in args {
        line.push(' ');
        if !arg.is_empty() && arg.chars().all(|c| c.is_ascii_alphanumeric() || "._-+".contains(c)) {
            line.push_str(arg);
        } else {
            line.push('\'');
            for c in arg.chars() {
                // PowerShell also ends a single-quoted string at these curly quotes.
                if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') {
                    line.push(c);
                }
                line.push(c);
            }
            line.push('\'');
        }
    }
    line
}
