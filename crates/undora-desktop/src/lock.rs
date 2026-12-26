//! The look of the lock screen, which is that of the login: gtklock reads it from these files.
//! It locks and asks for the password itself, and without these files it has the look of the system.

use crate::login::{face_of, people};
use crate::shell::Now;
use crate::style::{Style, to_hex, write_color};
use crate::words::{LANGUAGES, Language, Word};
use std::path::Path;

const SYSTEM: &str = "/etc/xdg/undora/gtklock";

/// Writes the settings, the layout and the colors into this folder, and tells where the settings are.
pub fn write_look(folder: &Path) -> Result<String, Box<dyn std::error::Error>> {
    let read = |name: &str| std::fs::read_to_string(Path::new(SYSTEM).join(name));
    let own = |end: &str| folder.join(format!("undora-lock.{end}"));
    let (style, language) = (Style::read(), Language::of_session());
    let user = std::env::var("USER").unwrap_or_default();
    let all = people(&std::fs::read_to_string("/etc/passwd")?);
    let person = all.iter().find(|person| person.name == user);
    let full = person.map_or("", |person| &person.full);
    let face = face_of(&user);

    let first = if face.is_some() { None } else { full.chars().next() };
    let texts = [
        ("greeting", language.say(Now::read().greeting()).to_string()),
        ("name", full.to_string()),
        ("letter", first.into_iter().flat_map(char::to_uppercase).collect()),
        ("password", language.say(Word::Password).to_string()),
        ("enter", language.say(Word::Unlock).to_string()),
    ];
    std::fs::write(own("ui"), fill(&read("undora.ui")?, &texts))?;
    let colors = colors(&style, crate::look::is_dark(), face.as_deref());
    std::fs::write(own("css"), read("style.css")? + &colors)?;

    let kept = |line: &&str| {
        !["layout=", "style=", "time-format=", "date-format="].iter().any(|own| line.starts_with(own))
    };
    let system = read("config.ini")?;
    let mut settings: String = system.lines().filter(kept).flat_map(|line| [line, "\n"]).collect();
    settings += &format!("layout={}\nstyle={}\n", own("ui").display(), own("css").display());
    settings += &crate::dates::for_lock();
    std::fs::write(own("ini"), settings)?;
    Ok(own("ini").display().to_string())
}

/// Puts texts into the places of the layout, each of which is a comment with its name.
fn fill(layout: &str, texts: &[(&str, String)]) -> String {
    texts.iter().fold(layout.to_string(), |layout, (name, text)| {
        let text = text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        // A name comes from outside. Of its control characters, none may be in such a file.
        let text: String = text.chars().filter(|letter| !letter.is_control()).collect();
        layout.replace(&format!("<!-- {name} -->"), &text)
    })
}

/// What differs from the colors of the system.
fn colors(style: &Style, dark: bool, face: Option<&Path>) -> String {
    let accent = write_color(to_hex(style.accent(dark)));
    let mut text = format!(
        "\n#face, #unlock-button {{ background-color: {accent}; }}\n\
         #input-field:focus {{ border-color: {accent}; box-shadow: inset 0 0 0 1px {accent}; }}\n"
    );
    if dark {
        text += "#clock-label, #date-label { color: #ffffff; }\n\
                 #card { background-color: #42434e; }\n\
                 #name { color: #ffffff; }\n\
                 #greeting, #warning-label { color: #c3c4d0; }\n\
                 #error-label { color: #ff9aa8; }\n\
                 #input-field { background-color: #33343d; color: #ffffff; border-color: #5d5e6b; }\n";
    }
    if let Some(face) = face {
        text +=
            &format!("#face {{ background-image: url(\"{}\"); background-size: cover; }}\n", address(face));
    }
    let usual = format!("/usr/share/backgrounds/undora/undora-{}.png", if dark { "dark" } else { "light" });
    let ground = write_color(style.ground.unwrap_or(0));
    text += &match &style.picture {
        Some(picture) => {
            let size = if style.whole { "contain" } else { "cover" };
            format!(
                "window {{ background-color: {ground}; background-image: url(\"{}\"); background-size: {size}; \
                 background-position: center; background-repeat: no-repeat; }}\n",
                address(picture)
            )
        }
        None if style.ground.is_some() => {
            format!("window {{ background-color: {ground}; background-image: none; }}\n")
        }
        None => format!("window {{ background-image: url(\"{}\"); }}\n", address(Path::new(&usual))),
    };
    text
}

/// gtklock itself has words in few languages. Writes a catalog of them for each of ours that has none.
pub fn write_words(folder: &Path) -> std::io::Result<()> {
    for (index, (locale, _)) in LANGUAGES.iter().enumerate().skip(1) {
        let locale = locale.split('.').next().unwrap_or(locale);
        let short = locale.split('_').next().unwrap_or(locale);
        let file = |name: &str| folder.join(name).join("LC_MESSAGES/gtklock.mo");
        // These two are different from country to country, so their folders have its name.
        let name = if ["pt", "zh"].contains(&short) { locale } else { short };
        if file(name).exists() {
            continue;
        }
        let word = |word: Word| word.all()[index];
        // In the order of the originals, among which it is searched.
        let words = [
            ("", "Content-Type: text/plain; charset=UTF-8\n"),
            ("Caps Lock is on", word(Word::CapsLockOn)),
            ("Login failed", word(Word::WrongPassword)),
        ];
        std::fs::create_dir_all(folder.join(name).join("LC_MESSAGES"))?;
        std::fs::write(file(name), catalog(&words))?;
    }
    Ok(())
}

/// The form in which gettext reads words: a head, where each original and each translation is, and
/// then all of them.
fn catalog(words: &[(&str, &str)]) -> Vec<u8> {
    const HEAD: usize = 28;
    let count = words.len();
    let mut numbers = vec![0x950412DE, 0, count, HEAD, HEAD + 8 * count, 0, HEAD + 16 * count];
    let mut texts = Vec::new();
    for text in words.iter().map(|(from, _)| from).chain(words.iter().map(|(_, to)| to)) {
        numbers.extend([text.len(), HEAD + 16 * count + texts.len()]);
        texts.extend(text.bytes().chain([0]));
    }
    let numbers = numbers.into_iter().flat_map(|number| (number as u32).to_le_bytes());
    numbers.chain(texts).collect()
}

/// The address of a file, in which no letter can end the text around it.
fn address(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut text = "file://".to_string();
    for byte in path.as_os_str().as_bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b'.' | b'-' | b'_' => text.push(*byte as char),
            _ => text += &format!("%{byte:02X}"),
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAYOUT: &str = include_str!("../../../image/mkosi.extra/etc/xdg/undora/gtklock/undora.ui");

    #[test]
    fn a_name_cannot_break_the_layout() {
        let name = [("name", "Mali <b>&\"Co\"\n</b>".to_string())];
        let text = fill("<property><!-- name --></property>", &name);
        assert_eq!(text, "<property>Mali &lt;b&gt;&amp;\"Co\"&lt;/b&gt;</property>");
    }

    #[test]
    fn the_layout_has_all_places() {
        for name in ["greeting", "name", "letter", "password", "enter"] {
            assert_eq!(LAYOUT.matches(&format!("<!-- {name} -->")).count(), 1, "{name}");
        }
    }

    #[test]
    fn a_catalog_has_the_form_of_gettext() {
        let file = catalog(&[("", "head"), ("Yes", "ใช่")]);
        let number = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap()) as usize;
        let text = |at: usize| std::str::from_utf8(&file[number(at + 4)..][..number(at)]).unwrap();
        assert_eq!((number(0), number(8)), (0x950412DE, 2));
        let (from, to) = (number(12), number(16));
        assert_eq!([text(from), text(from + 8), text(to), text(to + 8)], ["", "Yes", "head", "ใช่"]);
        assert_eq!(file.last(), Some(&0));
    }

    #[test]
    fn a_picture_cannot_end_its_text() {
        assert_eq!(address(Path::new("/home/a/my \"cat\".png")), "file:///home/a/my%20%22cat%22.png");
        let style = Style { picture: Some("/a\"b.png".into()), ..Default::default() };
        assert!(colors(&style, true, None).contains("url(\"file:///a%22b.png\")"));
    }
}
