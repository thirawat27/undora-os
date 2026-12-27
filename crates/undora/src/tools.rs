//! The small tools of the desktop: each one joins programs of Debian to one step for a person.

use crate::run::{self, copy, filter, home, output, replace, start, start_alone, with_rights};
use crate::words::{Word, of_request};
use crate::{apt, daemon, dialog, doctor, files, layout, reader, share, state};
use serde_json::Value;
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

const FLATHUB: &str = "https://dl.flathub.org/repo/flathub.flatpakrepo";

fn has_flathub() -> bool {
    output("flatpak", &["remotes", "--system", "--columns=name"])
        .is_ok_and(|text| text.lines().any(|line| line.trim() == "flathub"))
}

/// Shows the programs of Flathub in the store, or hides them; as root. What came from there stays.
pub fn flathub(on: bool) -> Result<String, String> {
    if on {
        output("flatpak", &["remote-add", "--system", "--if-not-exists", "flathub", FLATHUB])?;
        output("flatpak", &["remote-modify", "--system", "--enable", "flathub"])?;
    } else {
        output("flatpak", &["remote-modify", "--system", "--disable", "flathub"])?;
    }
    Ok(String::new())
}

/// The parts of Debian whose programs are not free, or need one that is not.
const NON_FREE: &str = "/etc/apt/sources.list.d/undora-non-free.sources";
const NON_FREE_SOURCES: &str = "\
Types: deb
URIs: http://deb.debian.org/debian
Suites: trixie trixie-updates
Components: contrib non-free
Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg

Types: deb
URIs: http://security.debian.org/debian-security
Suites: trixie-security
Components: contrib non-free
Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg
";

pub fn non_free(on: bool) -> Result<String, String> {
    let file = Path::new(NON_FREE);
    if !on {
        // What was installed stays, but gets no updates.
        return match std::fs::remove_file(file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(format!("{NON_FREE}: {error}")),
            _ => Ok(String::new()),
        };
    }
    let was_on = file.exists();
    replace(NON_FREE, NON_FREE_SOURCES)?;
    // Without the network apt only warns, and the lists would be missing without a word.
    if let Err(error) = apt::get(&["--error-on=any"], "update", &[]) {
        if !was_on {
            let _ = std::fs::remove_file(file);
        }
        return Err(error);
    }
    Ok(String::new())
}

/// Moves the programs and settings of a person to another computer, or takes them over.
fn move_computer() -> Result<(), String> {
    let title = Word::MoveComputer.say();
    let row = |key: &str, word: Word| vec![key.to_string(), word.say().to_string()];
    let rows = [row("write", Word::WriteDown), row("take", Word::TakeOver)];
    let Some(way) = dialog::choose(title, "", Word::Show.say(), &[""], &rows) else { return Ok(()) };
    let Some(folder) = dialog::folder(title) else { return Ok(()) };
    if way == "write" {
        let folder = Path::new(&folder).join("undora");
        state::export(&folder, &usual_dotfiles())?;
        dialog::tell(title, &Word::Wrote.with(&folder.to_string_lossy()));
        return Ok(());
    }
    take_over(&inside(&folder))
}

/// The person may choose the folder itself, or the one in which it was put.
fn inside(folder: &str) -> PathBuf {
    let inside = Path::new(folder).join("undora");
    if inside.join("undora.toml").exists() { inside } else { PathBuf::from(folder) }
}

fn take_over(folder: &Path) -> Result<(), String> {
    let title = Word::MoveComputer.say();
    let (rows, is_replaced) = state::changes_as_rows(folder)?;
    if rows.is_empty() {
        dialog::tell(title, Word::Same.say());
        return Ok(());
    }
    let mut text = Word::WillChange.say().to_string();
    if is_replaced {
        text = format!("{text}\n{}", Word::CopyKept.say());
    }
    let columns = [Word::What, Word::Now, Word::Afterwards].map(Word::say);
    if dialog::compare(title, &text, Word::MakeChanges.say(), &columns, &rows) {
        state::apply(folder, true)?;
        dialog::tell(title, Word::ChangesMade.say());
    }
    Ok(())
}

/// Before the installation: prints the folder of an earlier computer, if the person has one.
pub fn choose_state() -> Result<String, String> {
    let title = Word::MoveComputer.say();
    while dialog::ask(title, Word::StartFrom.say(), Word::TakeOver.say(), Word::NotNow.say()) {
        let Some(folder) = dialog::folder(title) else { continue };
        let folder = inside(&folder);
        match state::changes_as_text(&folder) {
            Ok(_) => return Ok(folder.to_string_lossy().into_owned()),
            Err(error) => dialog::fail(title, &error),
        }
    }
    Ok(String::new())
}

/// After it: the installer has put that folder into the home of the person. The question comes
/// back with the next session until it was answered, for example when there was no network.
pub fn first_session() -> Result<String, String> {
    let home = home()?;
    let marker = home.join(".config/undora/take-over");
    if marker.exists() {
        take_over(&home.join("undora"))?;
        std::fs::remove_file(&marker).map_err(|error| format!("{}: {error}", marker.display()))?;
    }
    Ok(String::new())
}

/// The settings that people change most often, as far as they are there.
fn usual_dotfiles() -> Vec<String> {
    const FILES: [&str; 15] = [
        ".bashrc",
        ".profile",
        ".gitconfig",
        ".config/foot/foot.ini",
        ".config/labwc/rc.xml",
        ".config/labwc/environment",
        ".config/undora/language",
        ".config/undora/style",
        ".config/undora/bar",
        ".config/undora/hands",
        ".config/undora/animations",
        ".config/undora/message-corner",
        ".config/undora/message-time",
        ".config/mimeapps.list",
        ".config/gtk-3.0/bookmarks",
    ];
    let Ok(home) = home() else { return Vec::new() };
    let files = FILES.iter().map(|file| home.join(file)).filter(|file| file.is_file());
    files.map(|file| file.to_string_lossy().into_owned()).collect()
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

/// At the beginning of the session of a guest.
pub fn guest_hello() -> Result<String, String> {
    if output("id", &["-un"])? == crate::guest::NAME {
        dialog::tell(Word::Guest.say(), Word::GuestHello.say());
    }
    Ok(String::new())
}

/// Turns something of the whole computer on or off, after a question.
fn switch(title: &str, command: &str, is_on: bool, text: Word) -> Result<(), String> {
    let (button, way) = if is_on { (Word::TurnOff, "off") } else { (Word::TurnOn, "on") };
    if dialog::ask(title, text.say(), button.say(), Word::Close.say()) {
        dialog::wait_for_admin(title, Word::Working.say(), &[command, way])?;
    }
    Ok(())
}

/// One place for the tools that have no button of their own.
pub fn center() -> Result<String, String> {
    let title = Word::Center.say();
    loop {
        let state = |on: bool| if on { Word::On } else { Word::Off }.say().to_string();
        let row = |icon: &str, key: &str, word: Word, state: String| {
            [icon.to_string(), key.to_string(), word.say().to_string(), state]
        };
        let (copies, flathub, apart) = (files::is_on(), has_flathub(), Path::new(NON_FREE).exists());
        let guest = crate::guest::is_on();
        let rows = [
            row("monitor", "health", Word::Health, String::new()),
            row("security", "security", Word::Security, String::new()),
            row("try", "try", Word::TryOut, String::new()),
            row("diary", "diary", Word::Diary, String::new()),
            row("move", "move", Word::MoveComputer, String::new()),
            row("backup", "backup", Word::Backup, state(crate::backup::is_on())),
            row("from-windows", "windows", Word::FromWindows, String::new()),
            row("recent", "copies", Word::FileCopies, state(copies)),
            row("guest", "guest", Word::Guest, state(guest)),
            row("store", "flathub", Word::Flathub, state(flathub)),
            row("program", "non-free", Word::NonFree, state(apart)),
            row("palette", "color", Word::PickColor, String::new()),
            row("editor", "draw", Word::DrawOnPicture, String::new()),
        ];
        let Some(chosen) = dialog::menu(title, Word::Show.say(), &rows) else {
            return Ok(String::new());
        };
        let result = match chosen.as_str() {
            // These need the screen, so the window does not come back after them.
            "color" => return color(),
            "draw" => return draw(),
            "health" => {
                doctor::window();
                Ok(())
            }
            "security" => {
                crate::security::window();
                Ok(())
            }
            "try" => crate::trial::window("").map(|_| ()),
            "diary" => crate::diary::window().map(|_| ()),
            "move" => move_computer(),
            "backup" => crate::backup::window(),
            "windows" => crate::windows::window().map(|_| ()),
            "guest" => switch(title, "guest", guest, Word::GuestAsk),
            "copies" => switch(title, "files", copies, Word::FileCopies),
            "non-free" => {
                switch(title, "non-free", apart, if apart { Word::NonFree } else { Word::NonFreeAsk })
            }
            _ => {
                switch("Flathub", "flathub", flathub, if flathub { Word::Flathub } else { Word::FlathubAsk })
            }
        };
        if let Err(error) = result {
            dialog::fail(title, &error);
        }
    }
}

/// Asks the person about each request of an AI that waits. A no only leaves it to expire; a yes
/// needs the password, which polkit asks for. Every new request starts this again, so what was
/// refused stands in a file of the session.
pub fn ai_window() -> Result<String, String> {
    let folder = std::env::var_os("XDG_RUNTIME_DIR").ok_or("there is no session")?;
    let file = Path::new(&folder).join("undora-ai-asked");
    let mut asked = std::fs::read_to_string(&file).unwrap_or_default();
    loop {
        // One of the requests may have come while the window was open.
        let Ok(text) = std::fs::read_to_string(daemon::WAITING) else { return Ok(String::new()) };
        let all: Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
        let (next, known) = next_request(&all, &asked);
        asked = known;
        std::fs::write(&file, &asked).map_err(|error| format!("{}: {error}", file.display()))?;
        let Some((number, request)) = next else { return Ok(String::new()) };
        let part = |name: &str| request[name].as_str().unwrap_or_default();
        // The reason is what the AI wrote; the rest comes from the service.
        let (action, effect) = (of_request(part("action")), of_request(part("effect")));
        let (heading, first) = dialog::ai_asks(&action);
        let mut text = vec![first];
        for (word, value) in [(Word::AiReason, part("why")), (Word::AiEffect, &effect)] {
            if !value.is_empty() {
                text.push(word.with(value));
            }
        }
        let _ = start_alone("undora", &["sound", "dialog-question"]);
        if !dialog::ask(&heading, &text.join("\n\n"), Word::Allow.say(), Word::NotNow.say()) {
            continue;
        }
        match dialog::wait_for_admin(&heading, Word::Working.say(), &["ai", "approve", &number.to_string()]) {
            Ok(None) => {}
            Ok(Some(())) => dialog::notify("Undora OS", &Word::AiDone.with(&action)),
            Err(error) => dialog::fail("Undora OS", &error),
        }
    }
}

/// The first request that the person was not asked about yet, and the list with it. Those that no
/// longer wait leave the list. The numbers begin again with the service, so the time belongs to them.
fn next_request<'a>(all: &'a Value, asked: &str) -> (Option<(u64, &'a Value)>, String) {
    let requests = all["requests"].as_array().into_iter().flatten();
    let (mut next, mut known) = (None, String::new());
    for request in requests {
        let Some(number) = request["number"].as_u64() else { continue };
        let line = format!("{number} {}", request["time"]);
        let is_new = !asked.lines().any(|it| it == line);
        if is_new && next.is_some() {
            continue;
        }
        if is_new {
            next = Some((number, request));
        }
        known += &format!("{line}\n");
    }
    (next, known)
}

/// Plays a sound of the system, unless the person has turned them off.
pub fn sound(name: &str) {
    let on = output("gsettings", &["get", "org.gnome.desktop.sound", "event-sounds"]);
    if on.is_ok_and(|on| on == "true") && name.bytes().all(|c| c.is_ascii_lowercase() || c == b'-') {
        let _ = output("pw-play", &[&format!("/usr/share/sounds/undora/stereo/{name}.wav")]);
    }
}

/// What the file manager calls with everything that is selected.
pub fn send(paths: &[&str]) -> Result<String, String> {
    share::send(paths)
}

/// Whether a tool was started by a click, where nobody sees a terminal.
fn is_clicked() -> bool {
    !std::io::IsTerminal::is_terminal(&std::io::stderr()) && std::env::var_os("WAYLAND_DISPLAY").is_some()
}

/// Says that a command needs more than the desktop, such as from the menu of the file manager.
pub fn without_system(verb: &str) -> Result<String, String> {
    if is_clicked() {
        dialog::notify_as("error", Word::Center.say(), Word::NeedsSystem.say());
    }
    Err(format!("{verb} needs the package `undora`, the whole Undora OS; only its desktop is installed here"))
}

/// Shows an error of a tool that was started by a click.
pub fn or_tell(result: Result<String, String>) -> Result<String, String> {
    if let Err(error) = &result
        && is_clicked()
    {
        dialog::notify_as("error", Word::Center.say(), &Word::Failed.with(error));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
    fn a_request_is_asked_about_once() {
        let all = |requests: &[(u64, u64)]| {
            let one = |(number, time): &(u64, u64)| json!({ "number": number, "time": time });
            json!({ "requests": requests.iter().map(one).collect::<Vec<_>>() })
        };
        let next = |all: &Value, asked: &str| {
            let (next, asked) = next_request(all, asked);
            (next.map(|(number, _)| number), asked)
        };
        let two = all(&[(1, 50), (2, 60)]);
        assert_eq!(next(&two, ""), (Some(1), "1 50\n".to_string()));
        assert_eq!(next(&two, "1 50\n"), (Some(2), "1 50\n2 60\n".to_string()));
        assert_eq!(next(&two, "1 50\n2 60\n").0, None);
        // The first one was answered, and later the service has begun again with the same number.
        assert_eq!(next(&all(&[(2, 60)]), "1 50\n2 60\n"), (None, "2 60\n".to_string()));
        assert_eq!(next(&all(&[(2, 99)]), "2 60\n"), (Some(2), "2 99\n".to_string()));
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
