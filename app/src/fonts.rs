//! Which fonts draw Chinese characters.
//!
//! Slint asks Windows for one font for the whole Han script, going by a single sample
//! character. That can be a Japanese font, which leaves simplified characters blank, so
//! the fonts are named here instead. They are tried in order, character by character.

use slint::fontique_012::fontique::{Collection, FallbackKey, FamilyId, Script};

/// All come with Windows: simplified, then traditional, then Japanese.
const HAN: [&str; 3] = ["Microsoft YaHei UI", "Microsoft JhengHei UI", "Yu Gothic UI"];

fn han() -> FallbackKey {
    FallbackKey::new(Script::from_bytes(*b"Hani"), None)
}

pub fn cover_han(fonts: &mut Collection, language: Option<&str>) {
    let mut wanted = HAN;
    // Japanese is drawn with its own shapes, the Chinese fonts filling any gap.
    if language == Some("ja") {
        wanted.rotate_right(1);
    }
    let found: Vec<FamilyId> = wanted.iter().filter_map(|name| fonts.family_id(name)).collect();
    // With none of them installed, Windows' own choice is better than nothing.
    if !found.is_empty() {
        fonts.set_fallbacks(han(), found.into_iter());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draws(fonts: &mut Collection, c: char) -> bool {
        let families: Vec<FamilyId> = fonts.fallback_families(han()).collect();
        families.into_iter().filter_map(|id| fonts.family(id)).any(|family| {
            family.default_font().is_some_and(|font| {
                font.load(None).is_some_and(|data| font.charmap_index().charmap(data.as_ref()).and_then(|map| map.map(c)).is_some_and(|glyph| glyph != 0))
            })
        })
    }

    #[test]
    fn chinese_names_have_every_character() {
        let mut fonts = Collection::new(Default::default());
        // A Windows without the Chinese font has nothing to test.
        if fonts.family_id(HAN[0]).is_none() {
            return;
        }
        cover_han(&mut fonts, None);
        for c in "浏览器游戏极速安全企業瀏覽".chars() {
            assert!(draws(&mut fonts, c), "no font draws {c}");
        }
    }
}
