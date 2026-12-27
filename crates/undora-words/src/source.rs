//! Brings the files with translations up to date: they follow the texts in the code, which has the English
//! ones. Only the tool of a developer needs this.

use crate::{entries, fits, quoted};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Files that belong together.
pub struct Set {
    /// The code with the texts.
    pub sources: &'static [&'static str],
    /// The folder with a file for each language.
    pub folder: &'static str,
    /// For a new language: an empty file with all texts.
    pub template: &'static str,
}

impl Set {
    /// All texts, each once.
    fn texts(&self, root: &Path) -> Result<Vec<String>, String> {
        let mut all: Vec<String> = Vec::new();
        for source in self.sources {
            for text in texts(&read(&root.join(source))?) {
                if !all.contains(&text) {
                    all.push(text);
                }
            }
        }
        Ok(all)
    }

    fn files(&self, root: &Path) -> Result<Vec<PathBuf>, String> {
        let folder =
            std::fs::read_dir(root.join(self.folder)).map_err(|error| format!("{}: {error}", self.folder))?;
        let mut files: Vec<PathBuf> = folder.flatten().map(|file| file.path()).collect();
        files.retain(|file| file.extension().is_some_and(|end| end == "po"));
        files.push(root.join(self.template));
        files.sort();
        Ok(files)
    }

    /// Writes the files anew, and says how much of each is translated.
    pub fn update(&self, root: &Path) -> Result<(), String> {
        let texts = self.texts(root)?;
        for file in self.files(root)? {
            let new = renew(&read(&file)?, &texts);
            let done = entries(&new).iter().filter(|(_, own)| !own.is_empty()).count();
            std::fs::write(&file, new).map_err(|error| format!("{}: {error}", file.display()))?;
            println!("{}: {done} of {}", file.file_name().unwrap_or_default().display(), texts.len());
        }
        Ok(())
    }

    /// The files that do not follow the code, and how many texts there are.
    pub fn old(&self, root: &Path) -> Result<(Vec<PathBuf>, usize), String> {
        let texts = self.texts(root)?;
        let mut old = Vec::new();
        for file in self.files(root)? {
            let text = read(&file)?;
            if renew(&text, &texts) != text {
                old.push(file);
            }
        }
        Ok((old, texts.len()))
    }
}

/// With the ends of lines of Unix, whatever Git has made of them.
fn read(file: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    Ok(text.replace("\r\n", "\n"))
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
}
