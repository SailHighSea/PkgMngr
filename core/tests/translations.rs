//! Every sentence the app can say has a translation in every language.

use std::{collections::HashMap, fs, path::Path};

use pkgmngr_core::{
    genres::GENRES,
    i18n::{fill, language_for, parse, LANGUAGES},
};

/// The first quoted string at the start of `text`, with its escapes undone.
fn literal(text: &str) -> Option<String> {
    let mut chars = text.trim_start().trim_start_matches('&').strip_prefix('"')?.chars();
    let mut found = String::new();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(found),
            '\\' => match chars.next()? {
                'n' => found.push('\n'),
                other => found.push(other),
            },
            c => found.push(c),
        }
    }
    None
}

/// The sentences written straight into `tr(…)`, `trf(…)` and `@tr(…)`.
fn said(folder: &str, found: &mut Vec<String>) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(folder);
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.ends_with("i18n.rs") || !path.extension().is_some_and(|e| e == "rs" || e == "slint") {
            continue;
        }
        let file = fs::read_to_string(&path).unwrap();
        let file = file.split("#[cfg(test)]").next().unwrap();
        for call in ["tr(", "trf("] {
            for (at, _) in file.match_indices(call) {
                // Not the end of a longer name, such as `attr(`.
                if file[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                found.extend(literal(&file[at + call.len()..]));
            }
        }
    }
}

#[test]
fn everything_said_is_translated() {
    let mut english = Vec::new();
    for folder in ["app/ui", "app/src", "backend/src", "core/src"] {
        said(folder, &mut english);
    }
    for genre in GENRES {
        english.push(genre.title.to_string());
        english.extend(genre.apps.iter().map(|&(_, _, about)| about.to_string()));
    }
    assert!(english.len() > 400, "the sentences were not found");
    for (code, file) in LANGUAGES {
        let translated = parse(file);
        let missing: Vec<&String> = english.iter().filter(|e| e.chars().any(char::is_alphabetic) && !translated.contains_key(*e)).collect();
        assert!(missing.is_empty(), "{code} has no translation of {missing:#?}");
    }
}

/// The places in a sentence that a value goes, whether written `{}` or `{1}`.
fn places(text: &str) -> usize {
    (0..4).filter(|i| text.contains(&format!("{{{i}}}"))).count() + text.matches("{}").count()
}

#[test]
fn translations_keep_every_value() {
    for (code, file) in LANGUAGES {
        let translated: HashMap<String, String> = parse(file);
        for (english, other) in &translated {
            assert_eq!(places(english), places(other), "{code}: {english:?} became {other:?}");
        }
    }
}

#[test]
fn values_can_change_order() {
    assert_eq!(fill("{} of {}", &[&1, &2]), "1 of 2");
    assert_eq!(fill("{1} / {0}", &[&1, &2]), "2 / 1");
    assert_eq!(fill("a { b {} {x}", &[&1]), "a { b 1 {x}");
    assert_eq!(fill("{} {}", &[&1]), "1 {}");
}

#[test]
fn a_broken_file_is_only_ignored() {
    assert!(parse("msgid \"a\nmsgstr \\\nmsgstr \"b\"\n\"").len() <= 1);
}

#[test]
fn windows_language_picks_a_translation() {
    assert_eq!(language_for("de-AT"), Some("de"));
    assert_eq!(language_for("pt-PT"), Some("pt_BR"));
    assert_eq!(language_for("zh-CN"), Some("zh_CN"));
    assert_eq!(language_for("zh-Hans-SG"), Some("zh_CN"));
    assert_eq!(language_for("zh-TW"), None);
    assert_eq!(language_for("en-GB"), None);
    assert_eq!(language_for(""), None);
}
