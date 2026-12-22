//! Matches package names to the names Windows shows, which differ in version and edition text.

/// Lower case, without "Microsoft", version numbers or bracketed notes.
pub fn normalize(name: &str) -> String {
    let mut depth = 0u32;
    let plain: String = name
        .chars()
        .filter(|&c| match c {
            '(' => {
                depth += 1;
                false
            }
            ')' => {
                depth = depth.saturating_sub(1);
                false
            }
            _ => depth == 0,
        })
        .collect::<String>()
        .to_lowercase();
    let words: Vec<&str> = plain
        .split_whitespace()
        .enumerate()
        .filter(|&(i, word)| {
            let number = word.trim_start_matches('v');
            let version = number.contains('.') && number.chars().all(|c| c.is_ascii_digit() || c == '.');
            !(version || word == "-" || (i == 0 && word == "microsoft"))
        })
        .map(|(_, word)| word)
        .collect();
    words.join(" ")
}
