use pkgmngr_core::screen::Screen;

fn show(chunks: &[&[u8]]) -> String {
    let mut screen = Screen::default();
    chunks.iter().for_each(|c| screen.feed(c));
    screen.text()
}

#[test]
fn progress_redraws_in_place() {
    let text = show(&[b"Downloading x\r\n", "  ██▒▒  1 MB".as_bytes(), "\r  ████  2 MB\x1b[K\r\nDone".as_bytes()]);
    assert_eq!(text, "Downloading x\n  ████  2 MB\nDone");
}

#[test]
fn console_setup_and_cursor_moves_are_followed() {
    let text = show(&[b"\x1b[?25l\x1b[2J\x1b[H\x1b]0;title\x07one\r\ntwo long\x1b[2;1Hsix\x1b[K\x1b[?25h"]);
    assert_eq!(text, "one\nsix");
}

#[test]
fn characters_and_sequences_split_between_reads_survive() {
    let bytes = "a█\x1b[31mb".as_bytes();
    for cut in 0..=bytes.len() {
        assert_eq!(show(&[&bytes[..cut], &bytes[cut..]]), "a█b", "cut at {cut}");
    }
}

#[test]
fn junk_never_panics() {
    let junk: &[u8] = b"\xff\xfe\x1b[999999999999;5H\x1b[500Bx\x1b[1K\x1b[5000X\x1b[J\x1b(\x1b]";
    let mut screen = Screen::default();
    for _ in 0..50 {
        screen.feed(junk);
        screen.feed(&[b'\n'; 300]);
    }
    screen.text();
}
