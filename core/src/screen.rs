//! Enough of a VT terminal to turn a pseudoconsole's output back into text, so that
//! progress bars redraw in place instead of piling up.

use unicode_width::UnicodeWidthChar;

pub const WIDTH: usize = 250;
pub const HEIGHT: usize = 500;
/// Second cell of a two-cell character.
const FILLER: char = '\0';

#[derive(Default)]
enum State {
    #[default]
    Text,
    Escape,
    /// ESC ( and friends take one more character.
    Skip,
    Csi(String),
    Osc,
    OscEscape,
}

#[derive(Default)]
pub struct Screen {
    lines: Vec<Vec<char>>,
    row: usize,
    col: usize,
    /// Line shown at the top of the window; cursor positions count from it.
    top: usize,
    state: State,
    /// Bytes of a character split between two reads.
    partial: Vec<u8>,
}

impl Screen {
    pub fn feed(&mut self, bytes: &[u8]) {
        let mut data = std::mem::take(&mut self.partial);
        data.extend_from_slice(bytes);
        let mut rest = &data[..];
        while !rest.is_empty() {
            let (valid, bad) = match std::str::from_utf8(rest) {
                Ok(text) => (text.len(), Some(0)),
                Err(e) => (e.valid_up_to(), e.error_len()),
            };
            for c in String::from_utf8_lossy(&rest[..valid]).chars() {
                self.put(c);
            }
            rest = &rest[valid..];
            match bad {
                Some(0) => {}
                Some(n) => rest = &rest[n..],
                None => {
                    self.partial = rest.to_vec();
                    break;
                }
            }
        }
    }

    /// Everything printed so far, without trailing spaces or surrounding blank lines.
    pub fn text(&self) -> String {
        let lines: Vec<String> = self
            .lines
            .iter()
            .map(|l| l.iter().filter(|&&c| c != FILLER).collect::<String>().trim_end().to_string())
            .collect();
        lines.join("\n").trim_matches('\n').to_string()
    }

    fn put(&mut self, c: char) {
        match std::mem::take(&mut self.state) {
            State::Text => match c {
                '\x1b' => self.state = State::Escape,
                '\r' => self.col = 0,
                '\n' => self.move_to(self.row + 1, self.col),
                '\x08' => self.col = self.col.saturating_sub(1),
                c if c.is_control() => {}
                c => self.print(c),
            },
            State::Escape => match c {
                '[' => self.state = State::Csi(String::new()),
                ']' => self.state = State::Osc,
                '(' | ')' => self.state = State::Skip,
                _ => {}
            },
            State::Skip => {}
            State::Csi(mut params) => {
                if ('@'..='~').contains(&c) {
                    self.control(c, &params);
                } else {
                    if params.len() < 32 {
                        params.push(c);
                    }
                    self.state = State::Csi(params);
                }
            }
            State::Osc => match c {
                '\x07' => {}
                '\x1b' => self.state = State::OscEscape,
                _ => self.state = State::Osc,
            },
            State::OscEscape => {}
        }
    }

    fn print(&mut self, c: char) {
        let width = c.width().unwrap_or(0);
        if width == 0 {
            return;
        }
        if self.col + width > WIDTH {
            self.move_to(self.row + 1, 0);
        }
        let end = self.col + width;
        let line = self.line();
        if line.len() < end {
            line.resize(end, ' ');
        }
        let at = end - width;
        line[at] = c;
        if width == 2 {
            line[at + 1] = FILLER;
        }
        self.col = end;
    }

    fn line(&mut self) -> &mut Vec<char> {
        if self.lines.len() <= self.row {
            self.lines.resize(self.row + 1, Vec::new());
        }
        &mut self.lines[self.row]
    }

    fn move_to(&mut self, row: usize, col: usize) {
        self.row = row;
        self.col = col.min(WIDTH - 1);
        if self.row >= self.top + HEIGHT {
            self.top = self.row + 1 - HEIGHT;
        }
        // Old output is dropped so a runaway command cannot use up memory.
        if self.row > 4000 {
            let drop = 2000.min(self.lines.len());
            self.lines.drain(..drop);
            self.row -= 2000;
            self.top = self.top.saturating_sub(2000);
        }
    }

    fn control(&mut self, command: char, params: &str) {
        if params.starts_with(['?', '>', '=', '<']) {
            return; // private modes such as hiding the cursor
        }
        let mut numbers = params.split(';').map(|p| p.parse::<usize>().unwrap_or(0).min(HEIGHT));
        let first = numbers.next().unwrap_or(0);
        let second = numbers.next().unwrap_or(0);
        let n = first.max(1);
        match command {
            'H' | 'f' => self.move_to(self.top + n - 1, second.max(1) - 1),
            'A' => self.move_to(self.row.saturating_sub(n).max(self.top), self.col),
            'B' => self.move_to(self.row + n, self.col),
            'C' => self.move_to(self.row, self.col + n),
            'D' => self.col = self.col.saturating_sub(n),
            'G' => self.move_to(self.row, n - 1),
            'd' => self.move_to(self.top + n - 1, self.col),
            'K' => {
                let col = self.col;
                let line = self.line();
                match first {
                    0 => line.truncate(col),
                    1 => line.iter_mut().take(col + 1).for_each(|c| *c = ' '),
                    _ => line.clear(),
                }
            }
            'X' => {
                let col = self.col;
                self.line().iter_mut().skip(col).take(n).for_each(|c| *c = ' ');
            }
            'J' => {
                let from = if first == 0 { self.row } else { self.top };
                if first == 0 {
                    let col = self.col;
                    self.line().truncate(col);
                    self.lines.truncate(from + 1);
                } else {
                    self.lines.truncate(from);
                }
            }
            _ => {}
        }
    }
}
