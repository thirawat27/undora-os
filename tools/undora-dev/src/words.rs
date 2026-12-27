//! The files with translations: they follow the texts in the code, which has the English ones.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use undora_words::{entries, fits, quoted};

const SOURCES: [&str; 2] = ["crates/undora-desktop/src/words.rs", "crates/undora-shared/src/words.rs"];
const FOLDER: &str = "image/mkosi.extra/usr/share/undora/words";
/// For a new language: an empty file with all texts.
const TEMPLATE: &str = "crates/undora-words/new-language.po";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The first text of each line such as `Self::Close => ["Close", "ปิดหน้าต่าง", …]`. Those that are the
/// same in every language, such as commands, stand there only once and are not for translation.
fn texts(source: &str) -> Vec<String> {
    let rows =
        source.split("Self::").filter_map(|row| row.split_once("=> [").map(|(_, row)| row.trim_start()));
    rows.filter_map(|row| {
        let mut end = None;
        let mut is_kept = false;
        for (at, sign) in row.char_indices().skip(1) {
            match sign {
                _ if is_kept => is_kept = false,
                '\\' => is_kept = true,
                '"' => {
                    end = Some(at);
                    break;
                }
                _ => {}
            }
        }
        let text = row.strip_prefix('"')?.get(..end? - 1)?;
        let is_translated = row[end? + 1..].trim_start().starts_with(',');
        // The signs of Rust that these texts have are those of gettext too.
        is_translated.then(|| entries(&format!("msgid \"{text}\"")).remove(0).0)
    })
    .collect()
}

/// All texts, each once.
fn all() -> Result<Vec<String>, String> {
    let mut all: Vec<String> = Vec::new();
    for source in SOURCES {
        let source =
            std::fs::read_to_string(root().join(source)).map_err(|error| format!("{source}: {error}"))?;
        for text in texts(&source) {
            if !all.contains(&text) {
                all.push(text);
            }
        }
    }
    Ok(all)
}

/// The file anew, with what it had before its first text.
fn renew(old: &str, texts: &[String]) -> String {
    let known: HashMap<String, String> = entries(old).into_iter().collect();
    let head = old.find("\n\n").map_or(old, |end| &old[..end]).trim_end();
    let mut file = format!("{head}\n");
    for text in texts {
        let own = known.get(text).filter(|own| fits(text, own)).map_or("", String::as_str);
        file += &format!("\nmsgid {}\nmsgstr {}\n", quoted(text), quoted(own));
    }
    file
}

fn files() -> Result<Vec<PathBuf>, String> {
    let folder = std::fs::read_dir(root().join(FOLDER)).map_err(|error| format!("{FOLDER}: {error}"))?;
    let mut files: Vec<PathBuf> = folder.flatten().map(|file| file.path()).collect();
    files.retain(|file| file.extension().is_some_and(|end| end == "po"));
    files.push(root().join(TEMPLATE));
    files.sort();
    Ok(files)
}

pub fn update() -> Result<(), String> {
    let texts = all()?;
    for file in files()? {
        let failed = |error| format!("{}: {error}", file.display());
        let new = renew(&std::fs::read_to_string(&file).map_err(failed)?, &texts);
        let done = entries(&new).iter().filter(|(_, own)| !own.is_empty()).count();
        std::fs::write(&file, new).map_err(failed)?;
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        println!("{name}: {done} of {}", texts.len());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_are_found_in_the_code() {
        let code = r#"Self::A => ["Say \"a\"", "x"],
            Self::B => [
                "b\nc",
                "y",
            ],
            Self::C => ["sudo x"; LANGUAGES.len()], [Self::A, Self::B]"#;
        assert_eq!(texts(code), ["Say \"a\"", "b\nc"]);
    }

    #[test]
    fn a_file_keeps_what_was_translated() {
        let old = "msgid \"\"\nmsgstr \"Language: pl\\n\"\n\nmsgid \"Old\"\nmsgstr \"Stary\"\n\nmsgid \"Close\"\nmsgstr \"Zamknij\"\n";
        let new = renew(old, &["Open".to_string(), "Close".to_string()]);
        let entries = entries(&new);
        assert_eq!(entries, [("Open".into(), String::new()), ("Close".into(), "Zamknij".into())]);
        assert!(new.starts_with("msgid \"\"\nmsgstr \"Language: pl\\n\"\n\nmsgid \"Open\"\n"));
        assert_eq!(renew(&new, &["Open".to_string(), "Close".to_string()]), new);
    }

    #[test]
    fn the_files_follow_the_code() {
        let texts = all().unwrap();
        assert!(texts.len() > 400, "{}", texts.len());
        for file in files().unwrap() {
            let text = std::fs::read_to_string(&file).unwrap().replace("\r\n", "\n");
            assert!(renew(&text, &texts) == text, "run `cargo undora words` for {}", file.display());
        }
    }
}
