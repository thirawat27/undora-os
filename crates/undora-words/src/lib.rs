//! Translations that are files, so that anybody can add a language or better a word without building
//! anything. They have the form of gettext, for which there are many programs: the English text, and
//! below it that of the language. What a file lacks is said as if there were none.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

pub mod source;

/// Where they are: first what the person who runs the computer has put there, then those of the desktop
/// and of the rest of the system.
const FOLDERS: [&str; 3] =
    ["/usr/local/share/undora/words", "/usr/share/undora/words", "/usr/share/undora/system-words"];

/// The texts of one language, by the English ones.
#[derive(Debug, Default, PartialEq)]
pub struct Words(HashMap<String, String>);

impl Words {
    pub fn get(&self, english: &str) -> Option<&str> {
        self.0.get(english).map(String::as_str)
    }
}

/// The words for a locale such as `pl_PL.UTF-8`, if there are files with its name. They stay in the
/// memory, once for each language that was used.
pub fn of(locale: &str) -> Option<&'static Words> {
    static KNOWN: Mutex<Vec<(String, Option<&'static Words>)>> = Mutex::new(Vec::new());
    let mut known = KNOWN.lock().unwrap_or_else(|error| error.into_inner());
    if let Some((_, words)) = known.iter().find(|(name, _)| name == locale) {
        return *words;
    }
    let words = all(&FOLDERS.map(Path::new), locale);
    let words = words.map(|words| &*Box::leak(Box::new(words)));
    known.push((locale.to_string(), words));
    words
}

/// Of a text that is in more than one folder, the first one counts.
fn all(folders: &[&Path], locale: &str) -> Option<Words> {
    let found = folders.iter().rev().filter_map(|folder| read(folder, locale));
    found.reduce(|mut all, words| {
        all.0.extend(words.0);
        all
    })
}

/// `zh_TW.po` comes before `zh.po`.
fn read(folder: &Path, locale: &str) -> Option<Words> {
    names(locale).into_iter().find_map(|name| {
        let text = std::fs::read_to_string(folder.join(format!("{name}.po"))).ok()?;
        Some(Words(entries(&text).into_iter().filter(|(from, to)| fits(from, to)).collect()))
    })
}

fn names(locale: &str) -> Vec<String> {
    let place = locale.split(['.', '@']).next().unwrap_or_default();
    // It becomes the name of a file.
    if place.is_empty() || !place.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Vec::new();
    }
    let language = place.split('_').next().unwrap_or_default();
    let mut names = vec![place.to_string(), language.to_string()];
    names.dedup();
    names
}

/// Whether a translation can stand for the English text: a name or a number has a place in both.
pub fn fits(english: &str, text: &str) -> bool {
    !english.is_empty() && !text.is_empty() && english.matches("{}").count() == text.matches("{}").count()
}

/// The pairs of a file, in their order. One without a translation has an empty text.
pub fn entries(text: &str) -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = Vec::new();
    let mut is_english = true;
    for line in text.lines().map(str::trim) {
        let rest = if let Some(rest) = line.strip_prefix("msgid ") {
            all.push(Default::default());
            is_english = true;
            rest
        } else if let Some(rest) = line.strip_prefix("msgstr ") {
            is_english = false;
            rest
        } else {
            line
        };
        let part = rest.trim().strip_prefix('"').and_then(|rest| rest.strip_suffix('"'));
        if let (Some(part), Some((english, own))) = (part, all.last_mut()) {
            if is_english { english } else { own }.push_str(&plain(part));
        }
    }
    // The first one, without an English text, tells who has made the file.
    all.retain(|(english, _)| !english.is_empty());
    all
}

/// Without the signs that a line cannot have as they are.
fn plain(text: &str) -> String {
    let (mut plain, mut signs) = (String::new(), text.chars());
    while let Some(sign) = signs.next() {
        plain.push(match (sign, sign == '\\') {
            (_, true) => match signs.next() {
                Some('n') => '\n',
                Some('t') => '\t',
                Some(other) => other,
                None => '\\',
            },
            (sign, false) => sign,
        });
    }
    plain
}

/// The other way round, for what writes such files.
pub fn quoted(text: &str) -> String {
    format!(
        "\"{}\"",
        text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\t', "\\t")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = r#"
msgid ""
msgstr "Language: pl\n"

# A note for people.
msgid "Close"
msgstr "Zamknij"

msgid "Say \"{}\"?\n"
"Now"
msgstr ""
"Powiedzieć „{}”?\n"
"Teraz"

msgid "Never"
msgstr ""

msgid "{} files"
msgstr "pliki"
"#;

    #[test]
    fn a_file_is_read() {
        let entries = entries(FILE);
        assert_eq!(entries.len(), 4);
        assert_eq!(entries[1], ("Say \"{}\"?\nNow".to_string(), "Powiedzieć „{}”?\nTeraz".to_string()));
        assert_eq!(plain(quoted("a\\b \"c\"\n\td").trim_matches('"')), "a\\b \"c\"\n\td");
        // What is cut off does no harm.
        assert!(super::entries("msgstr \"x\"\n\"y").is_empty());
    }

    #[test]
    fn only_a_translation_that_fits_is_used() {
        let folder = std::env::temp_dir().join(format!("undora-words-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("pl.po"), FILE).unwrap();
        let words = read(&folder, "pl_PL.UTF-8").unwrap();
        assert_eq!(
            [words.get("Close"), words.get("Never"), words.get("{} files")],
            [Some("Zamknij"), None, None]
        );
        assert!(read(&folder, "de_DE.UTF-8").is_none() && read(&folder, "../pl").is_none());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_words_of_a_person_come_first() {
        let folder = std::env::temp_dir().join(format!("undora-all-words-{}", std::process::id()));
        let [own, usual, none] = ["own", "usual", "none"].map(|name| folder.join(name));
        for (folder, close) in [(&own, "A"), (&usual, "B")] {
            std::fs::create_dir_all(folder).unwrap();
            let text = format!("msgid \"Close\"\nmsgstr \"{close}\"\n\nmsgid \"{close}\"\nmsgstr \"x\"\n");
            std::fs::write(folder.join("pl.po"), text).unwrap();
        }
        let words = all(&[&none, &own, &usual], "pl_PL").unwrap();
        assert_eq!([words.get("Close"), words.get("A"), words.get("B")], [Some("A"), Some("x"), Some("x")]);
        assert!(all(&[&none], "pl_PL").is_none() && all(&[&own, &usual], "de_DE").is_none());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_country_comes_before_its_language() {
        assert_eq!(names("zh_TW.UTF-8"), ["zh_TW", "zh"]);
        assert_eq!(names("sr_RS@latin"), ["sr_RS", "sr"]);
        assert_eq!(names("he"), ["he"]);
        assert!(names("").is_empty() && names("a/b").is_empty());
    }
}
