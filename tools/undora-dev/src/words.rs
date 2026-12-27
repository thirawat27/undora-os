//! The files with translations: they follow the texts in the code, which has the English ones. Those of the
//! desktop are in its own repository.

use crate::image::project;
use undora_words::source::Set;

const WORDS: Set = Set {
    sources: &["crates/undora-system/src/words.rs"],
    folder: "image/mkosi.extra/usr/share/undora/system-words",
    template: "crates/undora-system/new-language.po",
};

pub fn update() -> Result<(), String> {
    WORDS.update(&project())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_follow_the_code() {
        let (old, texts) = WORDS.old(&project()).unwrap();
        assert!(texts > 150, "{texts}");
        assert!(old.is_empty(), "run `cargo undora words` for {old:?}");
    }
}
