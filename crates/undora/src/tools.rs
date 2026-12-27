//! The small tools of the desktop: each one joins programs of Debian to one step for a person.

use crate::run::{self, copy, filter, home, output, start, start_alone, with_rights};
use crate::words::Word;
use crate::{apt, dialog, layout, reader};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Types the selected text again, as it was meant. `layouts` are the letters of each keyboard
/// layout of the session, in the order of the keys.
pub fn fix_typing(layouts: &[&str]) -> Result<String, String> {
    let text = output("wl-paste", &["--primary", "--no-newline"]).unwrap_or_default();
    let meant = layout::meant(&text, layouts);
    let (Some((from, to)), false) = (meant, text.trim().is_empty()) else {
        dialog::notify(Word::Center.say(), Word::SelectFirst.say());
        return Ok(String::new());
    };
    let fixed = layout::convert(&text, from, to);
    // The keys of the shortcut are still held.
    std::thread::sleep(Duration::from_millis(250));
    output("wtype", &["--", &fixed])?;
    // The text that was selected is gone; pressing the keys again must not type it once more.
    let _ = output("wl-copy", &["--primary", "--clear"]);
    Ok(String::new())
}

/// A part of the screen that the person draws, or a whole screen that they click.
fn area() -> Option<String> {
    output("slurp", &["-o", "-b", "#26272c66", "-c", "#8576eaff", "-w", "2"])
        .ok()
        .filter(|area| !area.is_empty())
}

/// The text in a part of the screen, read on this computer.
pub fn copy_text() -> Result<String, String> {
    let Some(area) = area() else { return Ok(String::new()) };
    // Letters on a screen are smaller than Tesseract expects.
    let picture = filter("grim", &["-s", "3", "-t", "ppm", "-g", &area, "-"], b"")?;
    let text = read(&picture)?;
    if text.is_empty() {
        dialog::notify(Word::Center.say(), Word::NoText.say());
        return Ok(String::new());
    }
    copy("text/plain;charset=utf-8", text.as_bytes())?;
    let start: String = text.chars().take(120).collect();
    dialog::notify(Word::TextCopied.say(), &start);
    Ok(String::new())
}

/// The text of a picture in a file, for the terminal and for scripts.
pub fn read_file(name: &str) -> Result<String, String> {
    read(&std::fs::read(name).map_err(|error| format!("{name}: {error}"))?)
}

fn read(picture: &[u8]) -> Result<String, String> {
    let known = output("tesseract", &["--list-langs"])?;
    let languages = reading_languages(&std::env::var("LANG").unwrap_or_default(), &known);
    let ask = |languages: &str, more: &[&str]| {
        let mut words = vec!["stdin", "stdout", "-l", languages, "--psm", "6"];
        words.extend(more);
        Ok::<_, String>(String::from_utf8_lossy(&filter("tesseract", &words, picture)?).into_owned())
    };
    // Letters that English does not have, from left to right.
    let own =
        languages.strip_suffix("+eng").filter(|own| ["tha", "jpn", "kor", "chi_sim", "rus"].contains(own));
    let Some(own) = own else {
        return Ok(tidy(&ask(&languages, &["-c", "preserve_interword_spaces=1"])?));
    };
    std::thread::scope(|scope| {
        let english = scope.spawn(|| ask("eng", &["txt", "tsv"]));
        let own_text = ask(own, &["txt", "tsv"])?;
        let english = english.join().map_err(|_| "the reader has stopped")??;
        let text = reader::merge(&own_text, &english);
        // Thai has real spaces between its letters, which are right already.
        Ok(if own == "tha" { text } else { tidy(&text) })
    })
}

/// The language of the session first, and English, as Tesseract names them.
fn reading_languages(locale: &str, known: &str) -> String {
    const NAMES: [(&str, &str); 13] = [
        ("th", "tha"),
        ("ar", "ara"),
        ("de", "deu"),
        ("es", "spa"),
        ("fr", "fra"),
        ("id", "ind"),
        ("it", "ita"),
        ("ja", "jpn"),
        ("ko", "kor"),
        ("pt", "por"),
        ("ru", "rus"),
        ("vi", "vie"),
        ("zh", "chi_sim"),
    ];
    let own = NAMES.iter().find(|(code, _)| locale.starts_with(code)).map(|(_, name)| *name);
    let own = own.filter(|name| known.lines().any(|line| line == *name));
    own.map_or("eng".to_string(), |name| format!("{name}+eng"))
}

/// Tesseract puts spaces between the letters of languages that have none, and empty lines.
fn tidy(text: &str) -> String {
    let joined = |c: char| {
        ('\u{0e00}'..='\u{0e7f}').contains(&c)
            || ('\u{3040}'..='\u{30ff}').contains(&c)
            || ('\u{4e00}'..='\u{9fff}').contains(&c)
    };
    let lines = text.lines().map(|line| {
        let letters: Vec<char> = line.trim().chars().collect();
        let mut clean = String::new();
        for (index, letter) in letters.iter().enumerate() {
            let near = |place: Option<usize>| place.and_then(|place| letters.get(place)).copied();
            let between =
                near(index.checked_sub(1)).is_some_and(joined) && near(Some(index + 1)).is_some_and(joined);
            // Two spaces are a real one.
            if *letter != ' ' || !between {
                clean.push(*letter);
            }
        }
        clean
    });
    let lines: Vec<String> = lines.collect();
    let mut text = lines.join("\n");
    while text.contains("\n\n\n") {
        text = text.replace("\n\n\n", "\n\n");
    }
    text.trim().to_string()
}

/// A picture of what the person chooses, or of everything; it is kept and copied.
pub fn picture(everything: bool) -> Result<String, String> {
    let area = if everything { None } else { Some(area()) };
    let mut words = vec!["-t", "png"];
    match &area {
        Some(None) => return Ok(String::new()),
        Some(Some(area)) => words.extend(["-g", area]),
        None => {}
    }
    // A screen whose picture is held gives none before it goes on.
    let held = std::env::var_os("XDG_RUNTIME_DIR").map(|folder| Path::new(&folder).join("undora-messages"));
    let held = held.and_then(|file| std::fs::read_to_string(file).ok()).unwrap_or_default();
    if let (true, Some((screen, "frozen"))) = (everything, held.trim_end().split_once('\t')) {
        words.extend(["-o", screen]);
    }
    words.push("-");
    let contents = filter("grim", &words, b"")?;
    let file = new_file("PICTURES", "png")?;
    std::fs::write(&file, &contents).map_err(|error| format!("{}: {error}", file.display()))?;
    copy("image/png", &contents)?;
    dialog::notify_of_file(Word::PictureSaved.say(), &file.to_string_lossy());
    Ok(String::new())
}

/// Copies the color of a point on the screen, such as `#8576ea`.
pub fn color() -> Result<String, String> {
    // Without a veil over the screen, which would hide what the color really is.
    let Ok(point) = output("slurp", &["-p", "-b", "#00000000"]) else { return Ok(String::new()) };
    if point.is_empty() {
        return Ok(String::new());
    }
    let picture = filter("grim", &["-g", &point, "-t", "ppm", "-"], b"")?;
    let [red, green, blue] = first_point(&picture).ok_or("grim gave no picture")?;
    let code = format!("#{red:02x}{green:02x}{blue:02x}");
    copy("text/plain;charset=utf-8", code.as_bytes())?;
    dialog::notify(Word::ColorCopied.say(), &code);
    Ok(String::new())
}

/// The first point of a picture in the format PPM: `P6`, the width, the height and the brightest value
/// as text, and then three bytes for each point. A screen with small points gives more than one.
fn first_point(picture: &[u8]) -> Option<[u8; 3]> {
    let mut parts = picture.splitn(5, u8::is_ascii_whitespace);
    let (kind, _, _, most) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    let points = parts.next().filter(|_| kind == b"P6" && most == b"255")?;
    points.first_chunk().copied()
}

/// Opens a picture of a part of the screen in Swappy, to draw and write on it. Swappy saves and copies.
pub fn draw() -> Result<String, String> {
    run::need("swappy", "swappy")?;
    let Some(area) = area() else { return Ok(String::new()) };
    let picture = filter("grim", &["-t", "png", "-g", &area, "-"], b"")?;
    // It saves into this folder, unless the person has chosen another one in its settings.
    let folder = format!("XDG_DESKTOP_DIR={}", output("xdg-user-dir", &["PICTURES"])?);
    filter("env", &[&folder, "swappy", "-f", "-"], &picture)?;
    Ok(String::new())
}

/// `~/Pictures/2026-12-26 10.00.05.png`, wherever that folder is in the language of the person.
fn new_file(folder: &str, end: &str) -> Result<PathBuf, String> {
    let folder = PathBuf::from(output("xdg-user-dir", &[folder])?);
    std::fs::create_dir_all(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    Ok(folder.join(format!("{}.{end}", output("date", &["+%Y-%m-%d %H.%M.%S"])?)))
}

/// Starts to record a part of the screen, or ends the recording that runs. The file in the
/// runtime folder says that one runs; the panel looks there too.
pub fn record() -> Result<String, String> {
    let folder = std::env::var_os("XDG_RUNTIME_DIR").ok_or("there is no session")?;
    let mark = Path::new(&folder).join("undora-recording");
    if let Ok(text) = std::fs::read_to_string(&mark) {
        let (number, file) = text.split_once('\n').unwrap_or_default();
        let _ = std::fs::remove_file(&mark);
        if is_recorder(number) {
            output("kill", &["-INT", number])?;
            for _ in 0..100 {
                if !is_recorder(number) {
                    dialog::notify_of_file(Word::RecordingSaved.say(), file);
                    return Ok(String::new());
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            return Err("wf-recorder does not end".to_string());
        }
        // One of an earlier session: a new recording starts.
    }
    let Some(area) = area() else { return Ok(String::new()) };
    let file = new_file("VIDEOS", "mp4")?;
    let name = file.to_string_lossy();
    // The pixel format that every player knows; it needs an even width and height.
    let even = "crop=trunc(iw/2)*2:trunc(ih/2)*2";
    let words = ["-g", &area, "-c", "libx264", "-x", "yuv420p", "-F", even, "-f", &name];
    let mut child = start("wf-recorder", &words)?;
    std::fs::write(&mark, format!("{}\n{name}", child.id())).map_err(|error| error.to_string())?;
    let status = child.wait().map_err(|error| error.to_string())?;
    if mark.exists() {
        // It ended by itself, which is a failure.
        let _ = std::fs::remove_file(&mark);
        let error = Word::Failed.with(&format!("wf-recorder ({status})"));
        dialog::notify_as("error", Word::Center.say(), &error);
        return Err(error);
    }
    Ok(String::new())
}

fn is_recorder(number: &str) -> bool {
    number.bytes().all(|c| c.is_ascii_digit())
        && std::fs::read_to_string(format!("/proc/{number}/comm"))
            .is_ok_and(|name| name.trim() == "wf-recorder")
}

/// What was copied before; the choice is copied again.
pub fn clipboard() -> Result<String, String> {
    // Cliphist fails as long as it has no file, before anything was copied.
    let kept = run::cache().is_none_or(|cache| cache.join("cliphist/db").exists());
    let list = if kept { filter("cliphist", &["list"], b"")? } else { Vec::new() };
    if list.is_empty() {
        dialog::notify(Word::Center.say(), Word::NothingCopied.say());
        return Ok(String::new());
    }
    // Fuzzel fails when nothing was chosen.
    let look =
        output("gsettings", &["get", "org.gnome.desktop.interface", "color-scheme"]).unwrap_or_default();
    let look = if look.contains("dark") { "dark" } else { "light" };
    let config = format!("--config=/etc/xdg/fuzzel/undora-{look}.ini");
    let Ok(chosen) = filter("fuzzel", &["--dmenu", "--with-nth=2", &config], &list) else {
        return Ok(String::new());
    };
    let line = String::from_utf8_lossy(&chosen).trim().to_string();
    // Fuzzel returns the whole line, of which the number names the entry.
    let contents = filter("cliphist", &["decode"], line.as_bytes())?;
    let kind = if contents.starts_with(b"\x89PNG") { "image/png" } else { "text/plain;charset=utf-8" };
    copy(kind, &contents)?;
    Ok(String::new())
}

/// Sets of packages that a person can add with one click. Only these: root installs them.
const EXTRAS: [(&str, &str, &[&str]); 5] = [
    ("wine", "Wine", &["wine", "wine64"]),
    ("wine32", "Wine", &["wine", "wine64", "wine32:i386"]),
    ("ja", "Mozc", &["fcitx5", "fcitx5-mozc", "fcitx5-frontend-gtk3", "fcitx5-frontend-qt6"]),
    ("ko", "Hangul", &["fcitx5", "fcitx5-hangul", "fcitx5-frontend-gtk3", "fcitx5-frontend-qt6"]),
    ("zh", "Pinyin", &["fcitx5", "fcitx5-chinese-addons", "fcitx5-frontend-gtk3", "fcitx5-frontend-qt6"]),
];

/// Wine starts programs for Intel processors only on such a processor.
fn check_wine() -> Result<(), String> {
    if cfg!(target_arch = "x86_64") {
        return Ok(());
    }
    Err("Programs for Windows need a computer with an Intel or AMD processor".to_string())
}

/// Installs one of these sets, as root.
pub fn add(name: &str) -> Result<String, String> {
    if name.starts_with("wine") {
        check_wine()?;
    }
    let (_, title, packages) =
        EXTRAS.iter().find(|(known, ..)| *known == name).ok_or_else(|| format!("{name} is not known"))?;
    if packages.iter().any(|package| package.ends_with(":i386")) {
        output("dpkg", &["--add-architecture", "i386"])?;
    }
    apt::get(&[], "update", &[])?;
    apt::get(&["--no-install-recommends"], "install", packages)?;
    Ok(format!("{title} is ready"))
}

/// Installs a set for a person who has said yes, with a window meanwhile. Polkit asks who they are,
/// and `false` is somebody who did not say it.
fn add_with_window(name: &str) -> Result<bool, String> {
    let title = EXTRAS.iter().find(|(known, ..)| *known == name).map_or(name, |(_, title, _)| *title);
    match dialog::wait_for_admin(title, &Word::Installing.with(title), &["add", name]) {
        Ok(Some(())) => {
            dialog::notify_as("install", title, &Word::Installed.with(title));
            Ok(true)
        }
        Ok(None) => Ok(false),
        Err(error) => {
            dialog::fail(title, &error);
            Err(error)
        }
    }
}

/// Opens a program for Windows, after it was asked whether to install what that needs.
pub fn windows_program(path: &str) -> Result<String, String> {
    check_wine()?;
    let file = std::path::absolute(path).map_err(|error| format!("{path}: {error}"))?;
    let mut start_of_file = vec![0; 4096];
    let length = std::fs::File::open(&file)
        .and_then(|mut file| std::io::Read::read(&mut file, &mut start_of_file))
        .map_err(|error| format!("{}: {error}", file.display()))?;
    let is_installer = file.extension().is_some_and(|end| end.eq_ignore_ascii_case("msi"));
    // An installer may bring programs of either kind.
    let small = is_installer || needs_32_bit(&start_of_file[..length]);
    if !apt::has("wine") || small && !apt::has("wine32:i386") {
        let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let text = Word::NeedWine.with(&name);
        if !dialog::ask("Wine", &text, Word::Install.say(), Word::NotNow.say()) {
            return Ok(String::new());
        }
        if !add_with_window(if small { "wine32" } else { "wine" })? {
            return Ok(String::new());
        }
    }
    let mut command = std::process::Command::new("wine");
    if is_installer {
        command.args(["msiexec", "/i"]);
    }
    // Many of them look for their own files in the folder that they start in.
    command.arg(&file).current_dir(file.parent().unwrap_or(Path::new("/")));
    command.spawn().map_err(|error| format!("cannot run wine: {error}"))?;
    Ok(String::new())
}

/// Whether a program is for 32-bit Windows; its header says for which processor it is.
fn needs_32_bit(start: &[u8]) -> bool {
    let at = |place: usize, length: usize| start.get(place..place.checked_add(length)?);
    let header = at(0x3c, 4).and_then(|bytes| bytes.try_into().ok()).map(u32::from_le_bytes);
    let header = header.filter(|_| start.starts_with(b"MZ")).unwrap_or(0) as usize;
    at(header, 6).is_some_and(|bytes| bytes == b"PE\0\0\x4c\x01")
}

/// Offers what is needed to type in a language that a keyboard alone cannot write.
pub fn input(language: &str) -> Result<String, String> {
    let (method, name) = match language {
        "ja" => ("mozc", "日本語"),
        "ko" => ("hangul", "한국어"),
        "zh" => ("pinyin", "中文"),
        _ => return Ok(String::new()),
    };
    let library = format!("/usr/share/fcitx5/inputmethod/{method}.conf");
    if !Path::new(&library).exists() {
        let text = Word::NeedInput.with(name);
        if !dialog::ask(name, &text, Word::Install.say(), Word::NotNow.say()) {
            return Ok(String::new());
        }
        if !add_with_window(language)? {
            return Ok(String::new());
        }
    }
    let home = home()?;
    let folder = home.join(".config/fcitx5");
    let profile = folder.join("profile");
    // The choice of a person who has set it up already stays.
    if !profile.exists() {
        let text = format!(
            "[Groups/0]\nName=Default\nDefault Layout=us\nDefaultIM={method}\n\n[Groups/0/Items/0]\nName=keyboard-us\n\
             Layout=\n\n[Groups/0/Items/1]\nName={method}\nLayout=\n\n[GroupOrder]\n0=Default\n"
        );
        std::fs::create_dir_all(&folder)
            .and_then(|()| std::fs::write(&profile, text))
            .map_err(|error| format!("{}: {error}", profile.display()))?;
    }
    start_alone("fcitx5", &["-d", "-r"])?;
    Ok(String::new())
}

/// Changes the password of the person. The system itself asks whether they may do that.
pub fn change_password() -> Result<String, String> {
    let title = Word::ChangePassword.say();
    loop {
        let Some(password) = dialog::password(title, Word::NewPassword.say(), true) else {
            return Ok(String::new());
        };
        let Some(password) = password else {
            dialog::tell(title, Word::NotTheSame.say());
            continue;
        };
        if password.is_empty() {
            continue;
        }
        // The password goes through a pipe: everybody can read the words of a command.
        if with_rights(&["set-own", "password"], format!("{password}\n").as_bytes())?.is_some() {
            dialog::notify_as("password", title, Word::PasswordChanged.say());
        }
        return Ok(String::new());
    }
}

/// Plays a sound of the system, unless the person has turned them off.
pub fn sound(name: &str) {
    let on = output("gsettings", &["get", "org.gnome.desktop.sound", "event-sounds"]);
    if on.is_ok_and(|on| on == "true") && name.bytes().all(|c| c.is_ascii_lowercase() || c == b'-') {
        let _ = output("pw-play", &[&format!("/usr/share/sounds/undora/stereo/{name}.wav")]);
    }
}

/// Says that a command needs more than the desktop, such as from the menu of the file manager.
pub fn without_system(verb: &str) -> Result<String, String> {
    if dialog::is_clicked() {
        dialog::notify_as("error", Word::Center.say(), Word::NeedsSystem.say());
    }
    Err(format!("{verb} needs the package `undora`, the whole Undora OS; only its desktop is installed here"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spaces_between_thai_letters_go() {
        assert_eq!(tidy("ส วั ส ดี  ครับ hello world\n\n\n\n 你 好 \n"), "สวัสดี  ครับ hello world\n\n你好");
        assert_eq!(tidy(" \n \n"), "");
    }

    #[test]
    fn a_color_is_the_first_point_of_a_picture() {
        assert_eq!(first_point(b"P6\n1 1\n255\n\x85\x76\xea"), Some([0x85, 0x76, 0xea]));
        // The bytes of a color can look like the end of a line.
        assert_eq!(first_point(b"P6\n2 2\n255\n\n\x20\t123456789"), Some([10, 32, 9]));
        for wrong in [&b""[..], b"P6\n1 1\n255\n\x85", b"P5\n1 1\n255\nabc", b"P6\n1 1\n65535\nabcdef"] {
            assert_eq!(first_point(wrong), None);
        }
    }

    #[test]
    fn texts_are_read_in_the_language_of_the_session() {
        let known = "List of available languages (2):\neng\ntha\n";
        assert_eq!(reading_languages("th_TH.UTF-8", known), "tha+eng");
        assert_eq!(reading_languages("ja_JP.UTF-8", known), "eng");
        assert_eq!(reading_languages("", known), "eng");
    }

    #[test]
    fn programs_for_32_bit_are_known_by_their_header() {
        let program = |machine: u16| {
            let mut bytes = vec![0; 0x90];
            bytes[..2].copy_from_slice(b"MZ");
            bytes[0x3c] = 0x80;
            bytes[0x80..0x84].copy_from_slice(b"PE\0\0");
            bytes[0x84..0x86].copy_from_slice(&machine.to_le_bytes());
            bytes
        };
        assert!(needs_32_bit(&program(0x14c)) && !needs_32_bit(&program(0x8664)));
        let mut far = program(0x14c);
        far[0x3c..0x40].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(!needs_32_bit(&far) && !needs_32_bit(b"MZ") && !needs_32_bit(b""));
    }
}
