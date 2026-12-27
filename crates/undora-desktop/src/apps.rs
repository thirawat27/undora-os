//! The programs that are installed, from their .desktop files.

use crate::words::{Language, Word};
use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub id: String,
    pub name: String,
    /// The name without a language, by which many people search too.
    english: String,
    pub command: Vec<String>,
    pub terminal: bool,
    /// The picture of the program, as PNG.
    pub icon: Option<PathBuf>,
    pub group: Group,
    /// The name of its windows, if its file says so.
    window: String,
}

/// The groups of the start menu.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Group {
    Office,
    Media,
    Tools,
    System,
}

impl Group {
    pub fn name(self) -> Word {
        match self {
            Self::Office => Word::Office,
            Self::Media => Word::Media,
            Self::Tools => Word::Tools,
            Self::System => Word::System,
        }
    }

    fn of(categories: &str) -> Self {
        let has = |names: &[&str]| categories.split(';').any(|category| names.contains(&category));
        if has(&["PackageManager", "Settings", "TerminalEmulator", "Monitor", "Installer"]) {
            Self::System
        } else if has(&["AudioVideo", "Audio", "Video", "Graphics", "Player"]) {
            Self::Media
        } else if has(&["WebBrowser", "FileManager", "TextEditor", "Office", "Viewer"]) {
            Self::Office
        } else if has(&["System"]) {
            Self::System
        } else {
            Self::Tools
        }
    }
}

/// The later folder wins: Undora names and hides programs of Debian, a person has the last word.
pub fn folders() -> [String; 6] {
    let home = std::env::var("HOME").unwrap_or_default();
    [
        "/var/lib/flatpak/exports/share/applications".to_string(),
        format!("{home}/.local/share/flatpak/exports/share/applications"),
        "/usr/share/applications".to_string(),
        "/usr/share/undora/applications".to_string(),
        "/usr/local/share/applications".to_string(),
        format!("{home}/.local/share/applications"),
    ]
}

/// How deep the folders in these can be. Wine makes four for the menus of Windows.
const DEPTH: usize = 8;

/// The files of the programs in a folder, each with the name of its program: a file `a.desktop` in the
/// folder `wine` belongs to `wine-a`.
fn files_in(folder: &Path, before: &str, depth: usize) -> Vec<(String, PathBuf)> {
    let mut files = Vec::new();
    for file in folder.read_dir().into_iter().flatten().flatten() {
        let (path, name) = (file.path(), file.file_name());
        let Some(name) = name.to_str() else { continue };
        if let Some(name) = name.strip_suffix(".desktop") {
            files.push((format!("{before}{name}"), path));
        } else if depth > 0 && !name.starts_with('.') && path.is_dir() {
            files.append(&mut files_in(&path, &format!("{before}{name}-"), depth - 1));
        }
    }
    files
}

/// The other way: the file of a program. Not every `-` in its name is a folder.
fn file_of(folder: &Path, id: &str, depth: usize) -> Option<PathBuf> {
    let file = folder.join(format!("{id}.desktop"));
    if file.is_file() {
        return Some(file);
    }
    let parts = id.match_indices('-').map(|(at, _)| (&id[..at], &id[at + 1..]));
    // A name such as `..` would lead out of the folder.
    let mut parts = parts.filter(|(name, _)| depth > 0 && !name.is_empty() && !name.starts_with('.'));
    parts.find_map(|(name, rest)| {
        let inner = folder.join(name);
        inner.is_dir().then(|| file_of(&inner, rest, depth - 1))?
    })
}

/// The texts of the files of a program that is in the start menu. The first is the one that is shown;
/// it can say less than the one of the program itself, such as ours that has the name in every language.
fn texts_of(id: &str) -> Vec<String> {
    if id.contains('/') {
        return Vec::new();
    }
    let files = folders().into_iter().rev().filter_map(|folder| file_of(Path::new(&folder), id, DEPTH));
    let texts: Vec<String> = files.filter_map(|file| std::fs::read_to_string(file).ok()).collect();
    let is_shown = texts.first().is_some_and(|text| parse(id, text, &[]).is_some());
    if is_shown { texts } else { Vec::new() }
}

/// What a program can do right from its icon: a short name, the name for people, and the command.
pub fn actions(id: &str, language: &Language) -> Vec<(String, String, Vec<String>)> {
    let of = |text: &String| actions_in(text, &language.keys());
    texts_of(id).iter().map(of).find(|actions| !actions.is_empty()).unwrap_or_default()
}

fn actions_in(text: &str, languages: &[&str]) -> Vec<(String, String, Vec<String>)> {
    let names = values(text, "Desktop Entry").get("Actions").copied().unwrap_or_default();
    let read = |action: &str| {
        let values = values(text, &format!("Desktop Action {action}"));
        let own = languages.iter().find_map(|language| values.get(format!("Name[{language}]").as_str()));
        let command = split(values.get("Exec")?, None);
        let name = own.or(values.get("Name"))?.to_string();
        (!command.is_empty()).then(|| (action.to_string(), name, command))
    };
    names.split(';').filter(|name| !name.is_empty()).filter_map(read).collect()
}

/// The command that opens a file with a program, if it opens files at all.
pub fn opening(id: &str, file: &str) -> Option<Vec<String>> {
    texts_of(id).iter().find_map(|text| opening_in(text, file))
}

fn opening_in(text: &str, file: &str) -> Option<Vec<String>> {
    let command = *values(text, "Desktop Entry").get("Exec")?;
    ["%f", "%F", "%u", "%U"].iter().any(|field| command.contains(field)).then(|| split(command, Some(file)))
}

/// One part of a .desktop file.
fn values<'a>(text: &'a str, part: &str) -> BTreeMap<&'a str, &'a str> {
    let mut values = BTreeMap::new();
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line.strip_prefix('[').and_then(|line| line.strip_suffix(']')) == Some(part);
        } else if let Some((key, value)) = line.split_once('=').filter(|_| inside) {
            values.insert(key.trim(), value.trim());
        }
    }
    values
}

pub fn installed(language: &Language) -> Vec<App> {
    let mut found: BTreeMap<String, App> = BTreeMap::new();
    for folder in folders() {
        for (id, path) in files_in(Path::new(&folder), "", DEPTH) {
            match std::fs::read_to_string(&path).ok().and_then(|text| parse(&id, &text, &language.keys())) {
                Some(app) => found.insert(id, app),
                None => found.remove(&id),
            };
        }
    }
    let mut apps: Vec<App> = found.into_values().collect();
    apps.sort_by_cached_key(|app| dictionary(&app.name));
    apps
}

fn parse(id: &str, text: &str, languages: &[&str]) -> Option<App> {
    let values = values(text, "Desktop Entry");
    let is_hidden = ["NoDisplay", "Hidden"].iter().any(|key| values.get(key) == Some(&"true"));
    if is_hidden { None } else { program(id, &values, languages) }
}

/// The program of a file that stands somewhere else, such as on the desktop.
pub fn from_file(path: &Path, text: &str, languages: &[&str]) -> Option<App> {
    program(path.file_stem()?.to_str()?, &values(text, "Desktop Entry"), languages)
}

/// The name and the address of a file that leads into the web.
pub fn link(text: &str, languages: &[&str]) -> Option<(String, String)> {
    let values = values(text, "Desktop Entry");
    let address = values.get("URL").filter(|_| values.get("Type") == Some(&"Link"))?;
    let is_web = ["https://", "http://"].iter().any(|start| address.starts_with(start));
    is_web.then(|| Some((name_in(&values, languages)?.to_string(), address.to_string())))?
}

fn name_in<'a>(values: &BTreeMap<&'a str, &'a str>, languages: &[&str]) -> Option<&'a str> {
    let own = languages.iter().find_map(|language| values.get(format!("Name[{language}]").as_str()));
    own.or(values.get("Name")).copied()
}

fn program(id: &str, values: &BTreeMap<&str, &str>, languages: &[&str]) -> Option<App> {
    if values.get("Type") != Some(&"Application") {
        return None;
    }
    let yes = |key: &str| values.get(key) == Some(&"true");
    let name = name_in(values, languages)?;
    let command = split(values.get("Exec")?, None);
    if command.is_empty() {
        return None;
    }
    let categories = values.get("Categories").copied().unwrap_or_default();
    let group = Group::of(categories);
    Some(App {
        id: id.to_string(),
        name: name.to_string(),
        english: values.get("Name").unwrap_or(&name).to_string(),
        command,
        terminal: yes("Terminal"),
        icon: icon(values.get("Icon").copied().unwrap_or(id)),
        group,
        window: values.get("StartupWMClass").copied().unwrap_or_default().to_string(),
    })
}

/// The words of a command: quotes hold words together, and fields such as `%U` have the file that
/// is opened, or stay empty.
fn split(command: &str, file: Option<&str>) -> Vec<String> {
    let (mut words, mut word, mut quoted, mut any) = (Vec::new(), String::new(), false, false);
    let mut letters = command.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '"' => (quoted, any) = (!quoted, true),
            '\\' if quoted => word.extend(letters.next()),
            '%' => match (letters.next(), file) {
                (Some('%'), _) => word.push('%'),
                (Some('f' | 'F' | 'u' | 'U'), Some(file)) => word.push_str(file),
                _ => {}
            },
            ' ' if !quoted => {
                if any || !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
                any = false;
            }
            _ => word.push(letter),
        }
    }
    if any || !word.is_empty() {
        words.push(word);
    }
    words
}

/// The name as dictionaries sort it: Thai writes the vowels เ แ โ ใ ไ before the consonant
/// under which a word stands.
pub fn dictionary(name: &str) -> String {
    let mut letters: Vec<char> = name.to_lowercase().chars().collect();
    let mut place = 0;
    while place + 1 < letters.len() {
        if ('เ'..='ไ').contains(&letters[place]) {
            letters.swap(place, place + 1);
            place += 1;
        }
        place += 1;
    }
    letters.into_iter().collect()
}

/// Finds the picture of a program. The basic tools that Undora names by what they do have one
/// of the system; every other program keeps its own.
pub fn icon(name: &str) -> Option<PathBuf> {
    icon_or(name, "undora-program")
}

/// The same for a window whose program is unknown. Its frame shows this logo, too.
pub fn icon_of_window(name: &str) -> Option<PathBuf> {
    icon_or(name, "/usr/share/undora/logo/undora.svg")
}

fn icon_or(name: &str, other: &str) -> Option<PathBuf> {
    find_icon(name).or_else(|| find_icon(other)).and_then(|file| as_png(&file))
}

fn find_icon(name: &str) -> Option<PathBuf> {
    if name.starts_with('/') {
        return Some(PathBuf::from(name)).filter(|path| path.is_file());
    }
    let home = std::env::var("HOME").unwrap_or_default();
    let system = PathBuf::from("/usr/share/icons/Undora/scalable/apps").join(format!("{name}.svg"));
    let own = [
        format!("{home}/.local/share/icons"),
        "/usr/share/icons".to_string(),
        "/var/lib/flatpak/exports/share/icons".to_string(),
        format!("{home}/.local/share/flatpak/exports/share/icons"),
    ];
    let sizes = ["scalable", "64x64", "128x128", "256x256", "96x96", "48x48", "512x512", "32x32"];
    let of_program = own.iter().flat_map(|folder| {
        sizes.iter().map(move |size| Path::new(folder).join("hicolor").join(size).join("apps"))
    });
    let others = ["/usr/share/pixmaps", "/usr/share/icons/Papirus/64x64/apps"].map(PathBuf::from);
    let files = of_program.chain(others).flat_map(|folder| {
        // Some names end in the kind of the file already.
        ["", ".svg", ".png"].map(|end| folder.join(format!("{name}{end}")))
    });
    let shown =
        |path: &PathBuf| path.extension().is_some_and(|end| end == "svg" || end == "png") && path.is_file();
    std::iter::once(system).chain(files).find(shown)
}

/// The picture of what is no program, such as a folder, a disk or a kind of file: the first of these
/// names that has one.
pub fn drawing(names: &[&str]) -> Option<PathBuf> {
    const THEMES: [&str; 2] = ["/usr/share/icons/Undora/scalable", "/usr/share/icons/Papirus/64x64"];
    let is_name = |name: &&&str| !name.is_empty() && !name.contains('/');
    // The better name counts more than the theme.
    let files = names.iter().filter(is_name).flat_map(|name| {
        THEMES.iter().flat_map(move |theme| {
            ["places", "mimetypes", "devices", "apps"]
                .map(|part| Path::new(theme).join(part).join(format!("{name}.svg")))
        })
    });
    files.into_iter().find(|file| file.is_file()).and_then(|file| as_png(&file))
}

/// Drawings become pictures once, and again after the program has brought a new one.
fn as_png(file: &Path) -> Option<PathBuf> {
    if file.extension().is_some_and(|end| end == "png") {
        return Some(file.to_path_buf());
    }
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut key = DefaultHasher::new();
    (file, file.metadata().ok()?.modified().ok()?).hash(&mut key);
    let folder = PathBuf::from(std::env::var_os("HOME")?).join(".cache/undora/icons");
    let picture = folder.join(format!("{:016x}.png", key.finish()));
    // A computer that lost its power while it drew can leave an empty picture.
    if !picture.metadata().is_ok_and(|picture| picture.len() > 0) {
        let new = picture.with_extension("new");
        std::fs::create_dir_all(&folder).ok()?;
        let made = Command::new("rsvg-convert")
            .args(["--width", "96", "--height", "96", "--keep-aspect-ratio", "--output"])
            .args([&new, file])
            .status();
        if !made.is_ok_and(|status| status.success()) || std::fs::rename(&new, &picture).is_err() {
            eprintln!("{} cannot be drawn", file.display());
            _ = std::fs::remove_file(&new);
            return None;
        }
    }
    Some(picture)
}

impl App {
    /// A window whose program has no file.
    pub fn unknown(id: &str, title: &str, icon: Option<PathBuf>) -> Self {
        Self {
            id: id.to_string(),
            name: title.to_string(),
            english: String::new(),
            command: Vec::new(),
            terminal: false,
            icon,
            group: Group::Tools,
            window: String::new(),
        }
    }

    /// Whether a window with this name belongs to it. Some programs give the short name
    /// `mousepad` to a window, although their file is `org.xfce.mousepad`, or the other way.
    pub fn owns(&self, window: &str) -> bool {
        if !window.is_empty() && window.eq_ignore_ascii_case(&self.window) {
            return true;
        }
        let short = |name: &str| name.rsplit('.').next().unwrap_or_default().to_lowercase();
        // Two long names must be the same: `org.a.Files` is not `org.b.Files`.
        let long = window.contains('.') && self.id.contains('.');
        if long { window.eq_ignore_ascii_case(&self.id) } else { short(window) == short(&self.id) }
    }

    /// Whether a window has the name of its command, as `code` of Visual Studio Code does. Several
    /// programs can start with the same command: this is only for windows that nobody owns.
    pub fn runs_as(&self, window: &str) -> bool {
        let file = self.command.first().and_then(|command| command.rsplit('/').next());
        file.is_some_and(|file| file.eq_ignore_ascii_case(window))
    }

    /// Whether a search, in small letters, finds one of its names.
    pub fn fits(&self, wanted: &str) -> bool {
        [&self.name, &self.english, &self.id].iter().any(|name| name.to_lowercase().contains(wanted))
    }

    pub fn start(&self) {
        let mut words = self.command.clone();
        if self.terminal {
            words.insert(0, "foot".to_string());
        }
        // `systemd-run` starts all the same, and only it would know that there is nothing to start.
        if !is_there(&words[0]) {
            return tell_missing(&words[0]);
        }
        // In a group of its own: a program that uses up the memory is ended without the desktop.
        // Its name tells `resources` whose it is.
        let since = std::time::UNIX_EPOCH.elapsed().unwrap_or_default().as_nanos();
        let name = format!("--unit={}{since}", crate::resources::group(&self.id));
        let group =
            ["systemd-run", "--user", "--scope", "--slice=app.slice", "--collect", "--quiet", &name, "--"];
        start(&group.map(str::to_string).into_iter().chain(words).collect::<Vec<_>>());
    }
}

/// Starts a program and forgets it; the thread only waits so that no dead process stays.
pub fn start(words: &[String]) {
    let mut command = Command::new(&words[0]);
    command.args(&words[1..]);
    // Meant for the desktop only; other programs keep the usual ways of the C library.
    for name in ["MALLOC_ARENA_MAX", "MALLOC_TRIM_THRESHOLD_", "MALLOC_MMAP_THRESHOLD_"] {
        command.env_remove(name);
    }
    if let Some(home) = std::env::var_os("HOME") {
        command.current_dir(home);
    }
    // What it prints does not belong into the journal of the desktop.
    command.stdout(std::process::Stdio::null());
    match command.spawn() {
        Ok(mut child) => _ = std::thread::spawn(move || child.wait()),
        Err(error) => {
            eprintln!("cannot start {}: {error}", words[0]);
            tell_missing(&words[0]);
        }
    }
}

/// Starts a program and waits until it ends, away from the thread that draws. Whether it could do it.
pub fn call(words: &[&str]) -> bool {
    match Command::new(words[0]).args(&words[1..]).stdout(std::process::Stdio::null()).status() {
        Ok(status) => status.success(),
        Err(error) => {
            eprintln!("cannot start {}: {error}", words[0]);
            tell_missing(words[0]);
            false
        }
    }
}

/// Whether there is a program with this name, or at this place.
fn is_there(program: &str) -> bool {
    let is_program = |path: &Path| {
        path.metadata().is_ok_and(|file| file.is_file() && file.permissions().mode() & 0o111 != 0)
    };
    if program.contains('/') {
        return is_program(Path::new(program));
    }
    let folders = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&folders).any(|folder| is_program(&folder.join(program)))
}

/// A button that does nothing tells nobody why. The message says which program is not there.
fn tell_missing(program: &str) {
    /// A slider would say it at every step.
    const AGAIN: Duration = Duration::from_secs(5);
    static LAST: Mutex<Option<(String, Instant)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|error| error.into_inner());
    if last.as_ref().is_some_and(|(name, since)| name == program && since.elapsed() < AGAIN) {
        return;
    }
    *last = Some((program.to_string(), Instant::now()));
    let name = program.rsplit('/').next().unwrap_or(program).to_string();
    // Not by `start`: if this one is missing too, nobody can be told.
    std::thread::spawn(move || {
        let text = Language::of_session().say(Word::Missing);
        let words = ["--app-name=undora", "--icon=dialog-warning", "--", &name, text];
        if let Err(error) = Command::new("notify-send").args(words).status() {
            eprintln!("cannot tell that {name} is missing: {error}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_in_folders_have_the_folder_in_their_name() {
        let folder = std::env::temp_dir().join(format!("undora-apps-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("wine/My-Tools")).unwrap();
        for file in ["foot.desktop", "wine/a.desktop", "wine/My-Tools/b-c.desktop", "wine/readme.txt"] {
            std::fs::write(folder.join(file), "").unwrap();
        }
        let mut files = files_in(&folder, "", DEPTH);
        files.sort();
        let names: Vec<&str> = files.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(names, ["foot", "wine-My-Tools-b-c", "wine-a"]);
        for (id, path) in &files {
            assert_eq!(file_of(&folder, id, DEPTH).as_ref(), Some(path));
        }
        let inner = folder.join("wine");
        for id in ["..-foot", "-foot", "wine", "wine-", "a"] {
            assert_eq!(file_of(if id == "a" { &folder } else { &inner }, id, DEPTH), None, "{id}");
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_program_that_is_not_there_is_known_before_it_starts() {
        assert_eq!(["sh", "/bin/sh"].map(is_there), [true; 2]);
        assert_eq!(["undora-no-such-program", "/etc/passwd", "/etc", ""].map(is_there), [false; 4]);
    }

    #[test]
    fn thai_names_are_sorted_like_in_a_dictionary() {
        let mut names = ["ไฟล์", "Firefox", "ร้านแอป", "เครือข่าย", "จับภาพ", "เ"];
        names.sort_by_key(|name| dictionary(name));
        assert_eq!(names, ["Firefox", "เครือข่าย", "จับภาพ", "ไฟล์", "ร้านแอป", "เ"]);
    }

    #[test]
    fn commands_are_split_like_the_standard_says() {
        assert_eq!(split("foot --title \"a b\" %U", None), ["foot", "--title", "a b"]);
        assert_eq!(split(r#"sh -c "echo \"x\" 100%%""#, None), ["sh", "-c", "echo \"x\" 100%"]);
        assert!(split("  %f ", None).is_empty());
    }

    #[test]
    fn names_follow_the_language_and_hidden_programs_stay_hidden() {
        let text =
            "[Desktop Entry]\nType=Application\nName=Files\nName[th]=ไฟล์\nExec=files\n[Other]\nName=No\n";
        assert_eq!(parse("a", text, &["th_TH", "th"]).unwrap().name, "ไฟล์");
        assert_eq!(parse("a", text, &["de_DE", "de"]).unwrap().name, "Files");
        assert!(parse("a", &format!("{text}[Desktop Entry]\nNoDisplay=true\n"), &["th"]).is_none());
        let brazil = "[Desktop Entry]\nType=Application\nName=a\nName[pt]=b\nName[pt_BR]=c\nExec=x\n";
        assert_eq!(parse("a", brazil, &["pt_BR", "pt"]).unwrap().name, "c");
        assert!(parse("a", brazil, &["pt"]).unwrap().fits("a"));
        let editor = parse("org.xfce.mousepad", brazil, &[]).unwrap();
        assert_eq!(
            ["Mousepad", "org.xfce.mousepad", "org.other.mousepad", ""].map(|name| editor.owns(name)),
            [true, true, false, false]
        );
        let code = text.replace("Exec=files", "Exec=/usr/share/code/code %F\nStartupWMClass=VS-Code");
        let code = parse("com.microsoft.VSCode", &code, &[]).unwrap();
        assert_eq!(["vs-code", "code", ""].map(|name| code.owns(name)), [true, false, false]);
        assert_eq!(["Code", "files", ""].map(|name| code.runs_as(name)), [true, false, false]);
        assert!(parse("Mousepad", text, &["th"]).unwrap().fits("mouse"));
        let actions = format!(
            "{text}Actions=new;gone;\n[Desktop Action new]\nName=New\nName[th]=ใหม่\nExec=files --new %U\n"
        )
        .replace("[Other]\nName=No\n", "");
        let command = vec!["files".to_string(), "--new".to_string()];
        assert_eq!(actions_in(&actions, &["th"]), [("new".to_string(), "ใหม่".to_string(), command)]);
        assert_eq!(opening_in(text, "/a b"), None);
        let opening = opening_in(&text.replace("Exec=files", "Exec=files -- %U"), "/a b");
        assert_eq!(opening.unwrap(), ["files", "--", "/a b"]);
        assert_eq!(Group::of("Graphics;Viewer;"), Group::Media);
        assert_eq!(Group::of("Office;Viewer;"), Group::Office);
        assert_eq!(Group::of("System;TerminalEmulator;"), Group::System);
        assert_eq!(Group::of(""), Group::Tools);
        assert!(parse("a", "[Desktop Entry]\nType=Application\nName=x\n", &["th"]).is_none());
    }
}
