//! Text in the language Windows is shown in.
//!
//! The English sentence is the key. The translations are the same `.po` files the window's
//! own text is built from, and anything missing from them stays in English. The language is
//! chosen once, before the first thing is said.

use std::{collections::HashMap, fmt::Display, sync::OnceLock};

/// The languages besides English, and their files.
pub const LANGUAGES: [(&str, &str); 8] = [
    ("de", include_str!("../../translations/de/LC_MESSAGES/pkgmngr.po")),
    ("es", include_str!("../../translations/es/LC_MESSAGES/pkgmngr.po")),
    ("fr", include_str!("../../translations/fr/LC_MESSAGES/pkgmngr.po")),
    ("ja", include_str!("../../translations/ja/LC_MESSAGES/pkgmngr.po")),
    ("ko", include_str!("../../translations/ko/LC_MESSAGES/pkgmngr.po")),
    ("pt_BR", include_str!("../../translations/pt_BR/LC_MESSAGES/pkgmngr.po")),
    ("ru", include_str!("../../translations/ru/LC_MESSAGES/pkgmngr.po")),
    ("zh_CN", include_str!("../../translations/zh_CN/LC_MESSAGES/pkgmngr.po")),
];

static CHOSEN: OnceLock<HashMap<String, String>> = OnceLock::new();

/// The language to show for a Windows locale name such as `pt-BR`; `None` is English.
pub fn language_for(locale: &str) -> Option<&'static str> {
    let mut parts = locale.split(['-', '_']);
    let language = parts.next().unwrap_or_default().to_ascii_lowercase();
    if language == "zh" {
        // Traditional Chinese readers are not handed simplified text.
        let traditional = parts.any(|p| ["hant", "tw", "hk", "mo"].iter().any(|t| p.eq_ignore_ascii_case(t)));
        return (!traditional).then_some("zh_CN");
    }
    LANGUAGES.iter().map(|&(code, _)| code).find(|code| code.split('_').next() == Some(language.as_str()))
}

/// Only the first call counts.
pub fn set_language(code: &str) {
    if let Some((_, file)) = LANGUAGES.iter().find(|(name, _)| *name == code) {
        let _ = CHOSEN.set(parse(file));
    }
}

fn unquote(quoted: &str) -> String {
    let inner = quoted.trim().strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or_default();
    let mut text = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('n') => text.push('\n'),
                Some('t') => text.push('\t'),
                Some(other) => text.push(other),
                None => {}
            },
            c => text.push(c),
        }
    }
    text
}

/// A `.po` file with one line to each `msgid` and `msgstr`, which is how ours are written.
pub fn parse(file: &str) -> HashMap<String, String> {
    let mut found = HashMap::new();
    let mut english = None;
    for line in file.lines() {
        if let Some(rest) = line.strip_prefix("msgid ") {
            english = Some(unquote(rest));
        } else if let (Some(rest), Some(key)) = (line.strip_prefix("msgstr "), english.take()) {
            let value = unquote(rest);
            if !key.is_empty() && !value.is_empty() {
                found.insert(key, value);
            }
        }
    }
    found
}

/// `english` in the chosen language.
pub fn tr(english: &str) -> String {
    CHOSEN.get().and_then(|map| map.get(english)).map_or_else(|| english.to_string(), String::clone)
}

/// Puts `args` where the text says `{}`, in order, or `{0}`, `{1}` where a translation
/// needs another order.
pub fn fill(text: &str, args: &[&dyn Display]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut next = 0;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let place = after.find('}').and_then(|end| {
            let inner = &after[..end];
            let index = if inner.is_empty() {
                next += 1;
                Some(next - 1)
            } else {
                inner.parse().ok()
            };
            index.and_then(|i: usize| args.get(i)).map(|arg| (arg, end))
        });
        match place {
            Some((arg, end)) => {
                out.push_str(&arg.to_string());
                rest = &after[end + 1..];
            }
            // A brace that is only a brace.
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// [`tr`], then [`fill`].
pub fn trf(english: &str, args: &[&dyn Display]) -> String {
    fill(&tr(english), args)
}
