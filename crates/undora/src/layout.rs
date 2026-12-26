//! Repairs text that was typed with the wrong keyboard layout: `l;ylfu` is `สวัสดี`,
//! and `ืฟะรอำ` is `native`.

/// The keys of a US keyboard, and what they type in the Kedmanee layout.
const LATIN: &str = "`1234567890-=qwertyuiop[]\\asdfghjkl;'zxcvbnm,./\
                     ~!@#$%^&*()_+QWERTYUIOP{}|ASDFGHJKL:\"ZXCVBNM<>?";
const THAI: &str = "_ๅ/-ภถุึคตจขชๆไำพะัีรนยบลฃฟหกดเ้่าสวงผปแอิืทมใฝ\
                    %+๑๒๓๔ู฿๕๖๗๘๙๐\"ฎฑธํ๊ณฯญฐ,ฅฤฆฏโฌ็๋ษศซ.()ฉฮฺ์?ฒฬฦ";

/// The text as it would be if the other layout had been on.
pub fn fix(text: &str) -> String {
    let thai = text.chars().any(|c| ('\u{0e00}'..='\u{0e7f}').contains(&c));
    if thai { convert(text, THAI, LATIN) } else { convert(text, LATIN, THAI) }
}

/// Every letter as the same key types it in the other layout. The two texts name the keys in
/// the same order; what is not a key stays.
pub fn convert(text: &str, from: &str, to: &str) -> String {
    text.chars()
        .map(|c| from.chars().zip(to.chars()).find(|(key, _)| *key == c).map_or(c, |(_, new)| new))
        .collect()
}

/// With which of the layouts a text was typed: the one that has the most of its letters.
/// Returns it and the one after it, which was meant.
pub fn meant<'a>(text: &str, layouts: &[&'a str]) -> Option<(&'a str, &'a str)> {
    let known = |layout: &str| text.chars().filter(|c| c.is_alphabetic() && layout.contains(*c)).count();
    let marks = |layout: &str| text.chars().filter(|c| layout.contains(*c)).count();
    // The first one wins a draw.
    let best =
        (0..layouts.len()).rev().max_by_key(|index| (known(layouts[*index]), marks(layouts[*index])))?;
    let other = (best + 1) % layouts.len();
    (other != best).then(|| (layouts[best], layouts[other]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_key_has_one_partner() {
        for layout in [LATIN, THAI] {
            assert_eq!(layout.chars().count(), 94);
            assert_eq!(layout.chars().collect::<HashSet<_>>().len(), 94);
        }
    }

    #[test]
    fn words_are_repaired_in_both_directions() {
        assert_eq!(fix("l;ylfu"), "สวัสดี");
        assert_eq!(fix("ืฟะรอำ"), "native");
        assert_eq!(fix("สวัสดี"), "l;ylfu");
        assert_eq!(fix("ดรพำดนป"), "firefox");
        assert_eq!(fix(""), "");
        assert_eq!(fix("😀 \n"), "😀 \n");
    }

    #[test]
    fn the_layout_that_was_on_is_found() {
        let layouts = [LATIN, THAI];
        assert_eq!(meant("l;ylfu", &layouts), Some((LATIN, THAI)));
        assert_eq!(meant("ืฟะรอำ", &layouts), Some((THAI, LATIN)));
        assert_eq!(meant("/-", &layouts), Some((LATIN, THAI)));
        assert_eq!(meant("a", &[LATIN]), None);
        assert_eq!(meant("a", &[]), None);
    }
}
