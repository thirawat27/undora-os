//! All languages of Debian. The desktop itself speaks some of them; in the others it speaks English,
//! and the programs, the dates and the keyboard follow the person.

use crate::run::{home, output, replace, start_alone};
use crate::words::Word;
use crate::{apt, dialog};
use std::path::Path;
use undora_shared::files;

const KNOWN: &str = "/usr/share/i18n/SUPPORTED";
const SOURCES: &str = "/usr/share/i18n/locales";
/// What the system builds.
const WANTED: &str = "/etc/locale.gen";

#[derive(Clone, Debug, PartialEq)]
struct Locale {
    /// Such as `th_TH.UTF-8`, `fa_IR` or `sr_RS@latin`.
    name: String,
    /// As its people call it, and in English.
    own: String,
    english: String,
    country: String,
}

/// The names in a list with lines such as `th_TH.UTF-8 UTF-8`. Those of old character sets are left
/// out: each has a newer brother.
fn names(text: &str) -> impl Iterator<Item = &str> {
    let lines = text.lines().filter_map(|line| line.split_once(' '));
    let new = lines.filter(|(name, set)| set.trim() == "UTF-8" && !name.starts_with("C."));
    new.map(|(name, _)| name).filter(|name| is_name(name))
}

/// These names become words of a command and lines of a file of the system.
fn is_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || "_.@-".contains(c))
}

/// The language and the country of a name, in small letters: `pt` and `br`.
fn parts(name: &str) -> (String, String) {
    let place = name.split(['.', '@']).next().unwrap_or_default().to_lowercase();
    let (language, country) = place.split_once('_').unwrap_or((&place, ""));
    (language.to_string(), country.to_string())
}

/// A value in the source of a locale: `lang_name    "ไทย"`.
fn value(text: &str, key: &str) -> Option<String> {
    let line = text.lines().find_map(|line| line.strip_prefix(key)?.trim().strip_prefix('"'))?;
    Some(line.split('"').next()?.to_string()).filter(|value| !value.is_empty() && !value.contains("<U"))
}

fn all() -> Result<Vec<Locale>, String> {
    let text = std::fs::read_to_string(KNOWN).map_err(|error| format!("{KNOWN}: {error}"))?;
    let locales = names(&text).map(|name| {
        let (place, kind) = name.split_once('@').map_or((name, ""), |(place, kind)| (place, kind));
        let file = place.split('.').next().unwrap_or(place);
        let file = if kind.is_empty() { file.to_string() } else { format!("{file}@{kind}") };
        let source = std::fs::read_to_string(Path::new(SOURCES).join(file)).unwrap_or_default();
        let english = value(&source, "language").unwrap_or_else(|| place.to_string());
        let (_, country) = parts(name);
        Locale {
            name: name.to_string(),
            own: value(&source, "lang_name").unwrap_or_else(|| english.clone()),
            country: value(&source, "country_name").unwrap_or_else(|| country.to_uppercase())
                + &if kind.is_empty() { String::new() } else { format!(", {kind}") },
            english,
        }
    });
    let mut locales: Vec<Locale> = locales.collect();
    locales.sort_by(|a, b| (&a.english, &a.name).cmp(&(&b.english, &b.name)));
    Ok(locales)
}

pub fn list() -> Result<String, String> {
    // Esperanto has no country.
    let place =
        |it: &Locale| if it.country.is_empty() { String::new() } else { format!(" ({})", it.country) };
    let line = |it: Locale| format!("{}\t{}{}\t{}", it.name, it.own, place(&it), it.english);
    Ok(all()?.into_iter().map(line).collect::<Vec<_>>().join("\n"))
}

/// The packages with the words of the programs and a dictionary, the nearest one of each kind.
fn packages(name: &str, there: &[&str]) -> Vec<String> {
    let (language, country) = parts(name);
    // Norwegian has one dictionary for both ways to write it, Serbian and others one for all.
    let nearest = |start: &str, others: &[&str]| {
        let mut ends = vec![format!("{language}-{country}"), language.clone()];
        ends.extend(others.iter().map(|other| other.to_string()));
        let mut found = ends.iter().map(|end| format!("{start}{end}"));
        found.find(|package| there.contains(&package.as_str()))
    };
    let others: &[&str] = match language.as_str() {
        "nb" | "nn" => &["no"],
        "zh" if country == "hk" => &["zh-tw"],
        "zh" => &["zh-cn"],
        // Firefox has no Spanish or English without a country.
        "es" => &["es-es"],
        "en" => &["en-gb"],
        _ => &[],
    };
    ["firefox-esr-l10n-", "hunspell-", "libreoffice-l10n-"]
        .iter()
        .filter_map(|start| nearest(start, others))
        .collect()
}

pub fn is_known(name: &str) -> Result<bool, String> {
    let known = std::fs::read_to_string(KNOWN).map_err(|error| format!("{KNOWN}: {error}"))?;
    Ok(names(&known).any(|it| it == name))
}

/// Builds a language and brings the words of the programs, as root. Without a network only the
/// words are missing, which is said. The options are for apt.
pub fn add(name: &str, options: &[&str]) -> Result<String, String> {
    if !is_known(name)? {
        return Err(format!("{name} is not in the list of: undora language"));
    }
    if !is_built(name) {
        build(name)?;
    }
    let words = || {
        // Else it only warns when there is no network. One source that does not answer is no reason to stop.
        let lists = apt::get(&["--error-on=any"], "update", &[]);
        let there = output("apt-cache", &["pkgnames"])?;
        let packages = packages(name, &there.lines().collect::<Vec<_>>());
        if packages.is_empty() {
            lists?;
        } else {
            let names: Vec<&str> = packages.iter().map(String::as_str).collect();
            apt::get(&[&["--no-remove"], options].concat(), "install", &names)?;
        }
        Ok::<_, String>(packages.join(" "))
    };
    match words() {
        Ok(packages) => Ok(format!("{name} is ready {packages}").trim_end().to_string()),
        Err(error) => Ok(format!("{name} is ready, but the words of the programs are missing: {error}")),
    }
}

/// Writes a language into the list of the system and builds it. If that fails the list is as before.
fn build(name: &str) -> Result<(), String> {
    let before = std::fs::read_to_string(WANTED).map_err(|error| format!("{WANTED}: {error}"))?;
    if let Some(text) = with_line(&before, &format!("{name} UTF-8")) {
        replace(WANTED, &text)?;
    }
    let result = output("locale-gen", &["--keep-existing"]);
    if is_built(name) {
        return Ok(());
    }
    replace(WANTED, &before)?;
    Err(result.err().unwrap_or_else(|| format!("{name} could not be built")))
}

/// The text with one more line, unless it has this one.
fn with_line(text: &str, line: &str) -> Option<String> {
    let end = if text.is_empty() || text.ends_with('\n') { "" } else { "\n" };
    (!text.lines().any(|it| it.trim() == line)).then(|| format!("{text}{end}{line}\n"))
}

/// Whether the system has a language. The list in the file only says what somebody wanted.
fn is_built(name: &str) -> bool {
    output("locale", &["-a"]).is_ok_and(|all| has(&all, name))
}

/// `locale` writes `th_TH.utf8` for `th_TH.UTF-8`.
fn has(all: &str, name: &str) -> bool {
    let name = name.replace(".UTF-8", ".utf8");
    all.lines().any(|line| line.trim() == name)
}

/// Whether a language is built, and there are words of it for the programs. The installer only builds it.
fn is_ready(name: &str) -> bool {
    let installed = output("dpkg-query", &["-W", "-f", "${Package}\n"]).unwrap_or_default();
    is_built(name)
        && (parts(name).0 == "en"
            || !packages(name, &installed.lines().collect::<Vec<_>>()).is_empty()
            || has_no_words(name))
}

/// Whether Debian has no words at all for a language. Only its lists of packages can tell, and a new system
/// has none yet.
fn has_no_words(name: &str) -> bool {
    let lists = std::fs::read_dir("/var/lib/apt/lists").into_iter().flatten().flatten();
    let has_lists = lists.into_iter().any(|list| list.file_name().to_string_lossy().contains("_Packages"));
    has_lists
        && output("apt-cache", &["pkgnames"])
            .is_ok_and(|there| packages(name, &there.lines().collect::<Vec<_>>()).is_empty())
}

/// Takes a language for the one who asks, and first gets what is missing of it.
pub fn choose(name: &str) -> Result<String, String> {
    let title = Word::Languages.say();
    let all = all()?;
    let it = all.iter().find(|it| it.name == name).ok_or("this language is not known")?;
    if !is_ready(name) {
        match dialog::wait_for_admin(title, &Word::Installing.with(&it.own), &["language", "add", name]) {
            Ok(Some(())) => {}
            Ok(None) => return Ok(String::new()),
            Err(error) => {
                dialog::fail(title, &error);
                return Err(error);
            }
        }
    }
    let file = home()?.join(".config/plumora/language");
    std::fs::create_dir_all(file.parent().unwrap_or(&file))
        .and_then(|()| files::write_whole(&file, format!("{name}\n").as_bytes()))
        .map_err(|error| format!("{}: {error}", file.display()))?;
    dialog::notify(title, &Word::LanguageLater.with(&it.own));
    // Chinese, Japanese and Korean need more than a keyboard.
    let _ = start_alone("undora", &["input", &parts(name).0]);
    let _ = output("undora", &["sound", "complete"]);
    Ok(String::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_names_of_debian_are_languages() {
        let text = "# all\nth_TH.UTF-8 UTF-8\nth_TH TIS-620\nfa_IR UTF-8\nsr_RS@latin UTF-8\nC.UTF-8 UTF-8\n\
                    a;b UTF-8\n-x UTF-8\neo UTF-8\n";
        assert_eq!(names(text).collect::<Vec<_>>(), ["th_TH.UTF-8", "fa_IR", "sr_RS@latin", "eo"]);
        assert_eq!(parts("pt_BR.UTF-8"), ("pt".to_string(), "br".to_string()));
        assert_eq!(parts("ca_ES@valencia"), ("ca".to_string(), "es".to_string()));
        assert_eq!(parts("eo"), ("eo".to_string(), String::new()));
    }

    #[test]
    fn a_language_is_there_when_it_is_built() {
        let all = "C\nC.utf8\nfa_IR\nsr_RS@latin\nth_TH.utf8\n";
        assert!(["th_TH.UTF-8", "fa_IR", "sr_RS@latin"].iter().all(|name| has(all, name)));
        assert!(!has(all, "he_IL.UTF-8") && !has(all, "th_TH") && !has("", "eo"));
        assert_eq!(with_line("a", "b UTF-8").as_deref(), Some("a\nb UTF-8\n"));
        assert_eq!(with_line("a\nb UTF-8\n", "b UTF-8"), None);
        assert!(with_line("# b UTF-8\n", "b UTF-8").is_some());
    }

    #[test]
    fn a_source_tells_the_name() {
        let text = "language   \"Hebrew\"\nlang_name\t\"עברית\"\nlang_ab \"he\"\ncountry_name \"<U0E44>\"\n";
        assert_eq!(value(text, "lang_name").as_deref(), Some("עברית"));
        assert_eq!(value(text, "language").as_deref(), Some("Hebrew"));
        assert_eq!([value(text, "country_name"), value(text, "none")], [None, None]);
    }

    #[test]
    fn the_nearest_words_are_taken() {
        let there = [
            "firefox-esr-l10n-pt-br",
            "firefox-esr-l10n-pt-pt",
            "firefox-esr-l10n-he",
            "firefox-esr-l10n-nb-no",
            "firefox-esr-l10n-zh-tw",
            "firefox-esr-l10n-zh-cn",
            "firefox-esr-l10n-es-es",
            "hunspell-he",
            "hunspell-no",
            "hunspell-pt-pt",
            "libreoffice-l10n-nb",
        ];
        let of = |name: &str| packages(name, &there).join(" ");
        assert_eq!(of("he_IL.UTF-8"), "firefox-esr-l10n-he hunspell-he");
        assert_eq!(of("pt_PT.UTF-8"), "firefox-esr-l10n-pt-pt hunspell-pt-pt");
        assert_eq!(of("nb_NO.UTF-8"), "firefox-esr-l10n-nb-no hunspell-no libreoffice-l10n-nb");
        assert_eq!(
            [of("zh_HK.UTF-8"), of("zh_SG.UTF-8")],
            ["firefox-esr-l10n-zh-tw", "firefox-esr-l10n-zh-cn"]
        );
        assert_eq!([of("es_PE.UTF-8"), of("wo_SN")], ["firefox-esr-l10n-es-es", ""]);
    }
}
