//! The files with translations: they follow the texts in the code, which has the English ones.

use crate::image::project;
use undora_words::source::Set;

const SETS: [Set; 2] = [
    Set {
        sources: &["crates/undora-desktop/src/words.rs", "crates/undora-shared/src/words.rs"],
        folder: "image/mkosi.extra/usr/share/undora/words",
        template: "crates/undora-words/new-language.po",
    },
    Set {
        sources: &["crates/undora-system/src/words.rs"],
        folder: "image/mkosi.extra/usr/share/undora/system-words",
        template: "crates/undora-system/new-language.po",
    },
];

pub fn update() -> Result<(), String> {
    SETS.iter().try_for_each(|set| set.update(&project()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_follow_the_code() {
        for set in SETS {
            let (old, texts) = set.old(&project()).unwrap();
            assert!(texts > 150, "{texts}");
            assert!(old.is_empty(), "run `cargo undora words` for {old:?}");
        }
    }
}
