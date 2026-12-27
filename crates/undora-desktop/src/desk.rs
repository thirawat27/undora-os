//! What stands on the desktop: the files of its folder, and the places that are always there. What a file
//! is comes from GIO, as in the file manager, which also renames files and shows their properties.

use crate::apps::{self, App};
use crate::system::ask;
use rustix::event::{PollFd, PollFlags};
use rustix::fs::inotify;
use std::collections::HashMap;
use std::ffi::OsString;
use std::fs::File;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// What its place is kept under: the name of a file, or something with a `/` for all others.
    pub key: String,
    /// For people. Without one the desktop says what it is, in the language of the person.
    pub name: Option<String>,
    pub path: PathBuf,
    pub kind: Kind,
    /// As PNG, and since when it is there: a small picture of a file can become another one.
    pub picture: Option<PathBuf>,
    pub since: Option<SystemTime>,
    /// The address and the kind of a file of which the file manager could make a small picture.
    pub wish: Option<(String, String)>,
}

impl Item {
    fn new(key: String, name: Option<String>, path: PathBuf, kind: Kind) -> Self {
        Self { key, name, path, kind, picture: None, since: None, wish: None }
    }

    fn drawn(mut self, picture: Option<PathBuf>) -> Self {
        self.since = picture.as_ref().and_then(|file| file.metadata().ok()?.modified().ok());
        self.picture = picture;
        self
    }

    /// Whether it is in the folder of the desktop, and not one of the places that are always there.
    pub fn is_file(&self) -> bool {
        !self.key.contains('/')
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Home,
    Trash,
    /// A disk that was plugged in.
    Drive,
    Folder,
    File,
    Program(Box<App>),
    /// A file that would start something, and that nobody has allowed to do so yet.
    Stranger,
    /// An address in the web.
    Link(String),
}

/// A column and a row, from the first corner.
pub type Cell = (u32, u32);

// ---- What is there

/// The folder of the desktop, unless that is the home folder itself, as for people who want none.
pub fn folder() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let settings = std::env::var_os("XDG_CONFIG_HOME").map_or_else(|| home.join(".config"), PathBuf::from);
    folder_in(&std::fs::read_to_string(settings.join("user-dirs.dirs")).unwrap_or_default(), &home)
}

/// From lines such as `XDG_DESKTOP_DIR="$HOME/Desktop"`.
fn folder_in(text: &str, home: &Path) -> Option<PathBuf> {
    let line = text.lines().find_map(|line| line.trim().strip_prefix("XDG_DESKTOP_DIR="));
    let Some(line) = line else { return Some(home.join("Desktop")) };
    let value = line.trim().trim_matches('"').replace("\\\"", "\"");
    let folder = match value.strip_prefix("$HOME") {
        Some(rest) => home.join(rest.trim_start_matches('/')),
        None => PathBuf::from(value),
    };
    // With and without a `/` at the end it is the same.
    (folder.is_absolute() && folder.components().ne(home.components())).then_some(folder)
}

/// Everything that stands on the desktop, in the order in which it takes its places.
pub fn read(languages: &[&str]) -> Vec<Item> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let place = |key: &str, path: PathBuf, kind: Kind, names: &[&str]| {
        let name = (kind == Kind::Drive).then(|| shown_name(&path));
        Item::new(key.to_string(), name, path, kind).drawn(apps::drawing(names))
    };
    let mut items = vec![
        place("/home", home, Kind::Home, &["user-home", "folder"]),
        place("/trash", PathBuf::from("trash:///"), Kind::Trash, &["user-trash"]),
    ];
    let mounts = std::fs::read("/proc/self/mountinfo").unwrap_or_default();
    items.extend(drives(&mounts, &std::env::var("USER").unwrap_or_default()).into_iter().map(|path| {
        place(
            &format!("/drive{}", path.display()),
            path,
            Kind::Drive,
            &["drive-removable-media", "drive-harddisk"],
        )
    }));
    if let Some(folder) = folder() {
        items.extend(files(&folder, languages));
    }
    items
}

fn shown_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
    // The name of a file can have a line of its own in it.
    name.replace(|letter: char| letter.is_control(), " ")
}

/// The disks that the file manager has mounted for this person.
fn drives(mounts: &[u8], person: &str) -> Vec<PathBuf> {
    let above = [format!("/run/media/{person}/"), format!("/media/{person}/")];
    let points =
        mounts.split(|byte| *byte == b'\n').filter_map(|line| line.split(|byte| *byte == b' ').nth(4));
    let mut found: Vec<PathBuf> = points
        .map(unescaped)
        .filter(|point| above.iter().any(|above| point.starts_with(above.as_bytes())))
        .map(|point| PathBuf::from(OsString::from_vec(point)))
        .collect();
    found.sort();
    found.dedup();
    found
}

/// The kernel writes a space in a name as `\040`.
fn unescaped(text: &[u8]) -> Vec<u8> {
    let mut plain = Vec::with_capacity(text.len());
    let mut rest = text;
    while let [first, after @ ..] = rest {
        let number = (*first == b'\\').then(|| after.get(..3)).flatten();
        let number = number.and_then(|digits| u8::from_str_radix(std::str::from_utf8(digits).ok()?, 8).ok());
        plain.push(number.unwrap_or(*first));
        rest = if number.is_some() { &after[3..] } else { after };
    }
    plain
}

fn files(folder: &Path, languages: &[&str]) -> Vec<Item> {
    let is_shown = |path: &PathBuf| {
        let name = path.file_name().unwrap_or_default().as_bytes();
        !name.starts_with(b".") && !name.ends_with(b"~")
    };
    let entries = folder.read_dir().into_iter().flatten().flatten();
    let paths: Vec<PathBuf> = entries.map(|entry| entry.path()).filter(is_shown).collect();
    let facts = facts(&paths);
    let mut items: Vec<Item> = paths
        .into_iter()
        .map(|path| {
            let facts = facts.get(&path).cloned().unwrap_or_default();
            item(path, &facts, languages)
        })
        .collect();
    items.sort_by_cached_key(|item| {
        let name = item.name.as_deref().unwrap_or_default();
        (item.kind != Kind::Folder, apps::dictionary(name))
    });
    items
}

fn item(path: PathBuf, facts: &Facts, languages: &[&str]) -> Item {
    let key = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let kind = if path.is_dir() { Kind::Folder } else { Kind::File };
    let mut item = Item::new(key, Some(shown_name(&path)), path, kind);
    if item.kind == Kind::File && item.path.extension().is_some_and(|end| end == "desktop") {
        item.kind = Kind::Stranger;
        let text = std::fs::read_to_string(&item.path).unwrap_or_default();
        if let Some((name, address)) = apps::link(&text, languages) {
            (item.kind, item.name) = (Kind::Link(address), Some(name));
        } else if is_trusted(&item.path, &facts.sum)
            && let Some(app) = apps::from_file(&item.path, &text, languages)
        {
            (item.name, item.picture) = (Some(app.name.clone()), app.icon.clone());
            item.kind = Kind::Program(Box::new(app));
        }
    }
    let usual = match item.kind {
        Kind::Folder => "folder",
        Kind::Stranger => "application-x-executable",
        Kind::Link(_) => "text-html",
        _ => "text-x-generic",
    };
    let thumbnail = || facts.thumbnail.clone().filter(|file| file.is_file());
    let drawing = || {
        // The name of a program that is a stranger is in its file, and its picture would be too.
        let names = facts.icons.iter().map(String::as_str).filter(|_| item.kind != Kind::Stranger);
        apps::drawing(&names.chain([usual]).collect::<Vec<_>>())
    };
    let own = item.picture.take().or_else(thumbnail);
    let can_be_small =
        ["image/", "video/", "application/pdf"].iter().any(|kind| facts.kind.starts_with(kind));
    if item.kind == Kind::File && own.is_none() && can_be_small {
        item.wish = Some((facts.address.clone(), facts.kind.clone()));
    }
    let picture = own.or_else(drawing);
    item.drawn(picture)
}

/// Whether a file may start its program: one that the system or the person has among the programs, or one
/// that was allowed. The file manager marks those with the sum of what was in them, and so does `trust`.
fn is_trusted(path: &Path, sum: &str) -> bool {
    let Ok(real) = path.canonicalize() else { return false };
    if apps::folders().iter().any(|folder| real.starts_with(folder)) {
        return true;
    }
    let is_program = real.metadata().is_ok_and(|file| file.permissions().mode() & 0o111 != 0);
    is_program && !sum.is_empty() && sum_of(&real).is_some_and(|now| now == sum)
}

/// The SHA-256 of a file.
fn sum_of(path: &Path) -> Option<String> {
    let answer = ask(&["sha256sum", "--", path.to_str()?])?;
    // A name with a `\` has one before the line, too.
    Some(answer.trim_start_matches('\\').split(' ').next()?.to_string())
}

/// Allows a file to start its program from now on, as long as it stays as it is.
pub fn trust(path: &Path) {
    let done = path.metadata().and_then(|file| {
        let mut rights = file.permissions();
        rights.set_mode(rights.mode() | 0o100);
        std::fs::set_permissions(path, rights)
    });
    if let Err(error) = done {
        return eprintln!("{}: {error}", path.display());
    }
    if let (Some(sum), Some(path)) = (sum_of(path), path.to_str()) {
        _ = ask(&["gio", "set", "--", path, MARK, &sum]);
    }
}

const MARK: &str = "metadata::xfce-exe-checksum";

/// What GIO knows about a file.
#[derive(Clone, Debug, Default, PartialEq)]
struct Facts {
    /// Names of pictures, the best one first.
    icons: Vec<String>,
    /// The small picture that the file manager has made of it, if it still fits.
    thumbnail: Option<PathBuf>,
    sum: String,
    address: String,
    /// Such as `image/png`.
    kind: String,
}

fn facts(paths: &[PathBuf]) -> HashMap<PathBuf, Facts> {
    const WANTED: &str = "standard::icon,standard::content-type,thumbnail,metadata::xfce-exe-checksum";
    let mut facts = HashMap::new();
    // A command has an end, and a folder can have more files than fit into it.
    for paths in paths.chunks(500) {
        let mut gio = Command::new("gio");
        gio.args(["info", "--attributes", WANTED, "--"]).args(paths).env("LC_ALL", "C");
        // It also fails when one of many files has just gone.
        match gio.stderr(std::process::Stdio::null()).output() {
            Ok(output) => facts.extend(read_facts(&String::from_utf8_lossy(&output.stdout))),
            Err(error) => eprintln!("the icons have no pictures: gio: {error}"),
        }
    }
    facts
}

fn read_facts(text: &str) -> HashMap<PathBuf, Facts> {
    let mut all: HashMap<PathBuf, Facts> = HashMap::new();
    let mut now = None;
    for line in text.lines() {
        if let Some(address) = line.strip_prefix("uri: ") {
            now = path_of(address);
            if let Some(path) = &now {
                all.entry(path.clone()).or_default().address = address.to_string();
            }
        }
        let Some((name, value)) = line.strip_prefix("  ").and_then(|line| line.split_once(": ")) else {
            continue;
        };
        let Some(path) = &now else { continue };
        let facts = all.entry(path.clone()).or_default();
        match name {
            "standard::icon" => facts.icons = value.split(',').map(|name| name.trim().to_string()).collect(),
            "thumbnail::path" => facts.thumbnail = Some(PathBuf::from(value)),
            "standard::content-type" => facts.kind = value.to_string(),
            MARK => facts.sum = value.to_string(),
            _ => {}
        }
    }
    all
}

/// `file:///a%20b` is `/a b`.
fn path_of(address: &str) -> Option<PathBuf> {
    let text = address.strip_prefix("file://")?.as_bytes();
    let mut plain = Vec::with_capacity(text.len());
    let mut at = 0;
    while at < text.len() {
        let digits = (text[at] == b'%').then(|| text.get(at + 1..at + 3)).flatten();
        let byte = digits.and_then(|digits| u8::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok());
        plain.push(byte.unwrap_or(text[at]));
        at += if byte.is_some() { 3 } else { 1 };
    }
    Some(PathBuf::from(OsString::from_vec(plain)))
}

/// The other way. Everything that could mean something else to a program is written as a number.
pub fn address_of(path: &Path) -> String {
    let mut address = "file://".to_string();
    for byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(byte) {
            address.push(*byte as char);
        } else {
            address += &format!("%{byte:02X}");
        }
    }
    address
}

/// Lets small pictures be made of these files, by the same program as for the file manager, and waits a
/// while for them. Whether there is one now.
pub fn make_small(files: &[(PathBuf, (String, String))]) -> bool {
    let list = |part: fn(&(String, String)) -> &String| {
        let texts = files.iter().map(|(_, wish)| format!("\"{}\"", part(wish).replace(['"', '\\'], "")));
        format!("[{}]", texts.collect::<Vec<_>>().join(","))
    };
    let (addresses, kinds) = (list(|(address, _)| address), list(|(_, kind)| kind));
    let name = "org.freedesktop.thumbnails.Thumbnailer1";
    let begin = ["gdbus", "call", "--session", "--dest", name];
    let place = ["--object-path", "/org/freedesktop/thumbnails/Thumbnailer1", "--method"];
    let end = [&format!("{name}.Queue"), addresses.as_str(), kinds.as_str(), "large", "default", "0"];
    if ask(&[&begin[..], &place, &end].concat()).is_none() {
        return false;
    }
    let paths: Vec<PathBuf> = files.iter().map(|(path, _)| path.clone()).collect();
    let mut count = 0;
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(500));
        let now = facts(&paths).values().filter(|facts| facts.thumbnail.is_some()).count();
        // Of some none can be made.
        if now == paths.len() || (now > 0 && now == count) {
            return true;
        }
        count = now;
    }
    count > 0
}

// ---- What is done with it

/// Asks the file manager for something that it has a window for.
fn ask_manager(method: &str, arguments: &[&str]) {
    let method = format!("org.xfce.FileManager.{method}");
    let mut words = vec!["gdbus", "call", "--session", "--dest", "org.xfce.FileManager"];
    words.extend(["--object-path", "/org/xfce/FileManager", "--method", &method]);
    words.extend(arguments);
    apps::start(&words.into_iter().map(str::to_string).collect::<Vec<_>>());
}

pub fn rename(path: &Path) {
    ask_manager("RenameFile", &[&address_of(path), "", ""]);
}

pub fn show_properties(path: &Path) {
    ask_manager("DisplayFileProperties", &[&address_of(path), "", ""]);
}

/// Asks with which program a file is opened.
pub fn choose_program(path: &Path) {
    ask_manager("DisplayApplicationChooserDialog", &[&address_of(path), "true", "false", "", ""]);
}

/// It asks before it does so.
pub fn empty_trash() {
    let words = ["gdbus", "call", "--session", "--dest", "org.xfce.FileManager", "--object-path"];
    let more = ["/org/xfce/FileManager", "--method", "org.xfce.Trash.EmptyTrash", "", ""];
    apps::start(&words.iter().chain(&more).map(|word| word.to_string()).collect::<Vec<_>>());
}

/// The file manager asks what to do if there is one with this name. On another disk it makes a copy.
pub fn put_into(path: &Path, folder: &Path, is_other_disk: bool) {
    let one = format!("['{}']", address_of(path));
    let way = if is_other_disk { "CopyInto" } else { "MoveInto" };
    ask_manager(way, &["", &one, &address_of(folder), "", ""]);
}

pub fn move_to_trash(path: &Path) {
    apps::start(&["gio".into(), "trash".into(), "--".into(), path.to_string_lossy().into_owned()]);
}

pub fn eject(path: &Path) {
    // Not every disk can be put out; the others are only let go.
    let words = "gio mount --eject \"$1\" || gio mount --unmount \"$1\"";
    apps::start(&["sh", "-c", words, "sh", &path.to_string_lossy()].map(str::to_string));
}

pub fn has_trash() -> bool {
    let own = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
    let folder = own.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")));
    let files = folder.and_then(|folder| folder.join("Trash/files").read_dir().ok());
    files.is_some_and(|mut files| files.next().is_some())
}

// ---- Where it stands

/// Gives everything a cell: the one that it had, or the first that is free, down the first column and then
/// down the next. What finds no room gets none.
pub fn arrange(keys: &[&str], had: &HashMap<String, Cell>, (columns, rows): Cell) -> Vec<Option<Cell>> {
    let mut taken = std::collections::HashSet::new();
    let mut cells: Vec<Option<Cell>> = keys
        .iter()
        .map(|key| {
            let cell = had.get(*key).copied().filter(|(column, row)| *column < columns && *row < rows);
            cell.filter(|cell| taken.insert(*cell))
        })
        .collect();
    let mut free = (0..columns).flat_map(|column| (0..rows).map(move |row| (column, row)));
    for cell in cells.iter_mut().filter(|cell| cell.is_none()) {
        *cell = free.find(|cell| !taken.contains(cell));
    }
    cells
}

/// The cells as they are kept: a line for each, with the name at its end.
pub fn write_cells(cells: &HashMap<String, Cell>) -> String {
    // Such a name would be a line of its own.
    let cells = cells.iter().filter(|(key, _)| !key.contains('\n'));
    let mut cells: Vec<(&Cell, &String)> = cells.map(|(key, cell)| (cell, key)).collect();
    cells.sort();
    cells.iter().map(|((column, row), key)| format!("{column} {row} {key}\n")).collect()
}

pub fn read_cells(text: &str) -> HashMap<String, Cell> {
    let read = |line: &str| {
        let (column, rest) = line.split_once(' ')?;
        let (row, key) = rest.split_once(' ')?;
        Some((key.to_string(), (column.parse().ok()?, row.parse().ok()?)))
    };
    text.lines().filter_map(read).collect()
}

/// Gives a file that was renamed the cell of its old name: exactly one has gone, and one has come.
pub fn follow_name(cells: &mut HashMap<String, Cell>, before: &[Item], now: &[Item]) {
    let only = |these: &[Item], others: &[Item]| {
        let mut new = these.iter().filter(|item| others.iter().all(|other| other.key != item.key));
        new.next().filter(|_| new.next().is_none()).map(|item| item.key.clone())
    };
    if let (Some(old), Some(new)) = (only(before, now), only(now, before))
        && !cells.contains_key(&new)
        && let Some(cell) = cells.remove(&old)
    {
        cells.insert(new, cell);
    }
}

// ---- When it changes

/// Tells when something comes to the folder of the desktop or leaves it, and when a disk does.
pub struct Watch {
    changes: OwnedFd,
    /// The number of the folder of the settings among those that are watched.
    settings: Option<i32>,
    mounts: File,
}

impl Watch {
    pub fn new() -> std::io::Result<Self> {
        let changes = inotify::init(inotify::CreateFlags::NONBLOCK | inotify::CreateFlags::CLOEXEC)?;
        // The settings of the folders tell where that of the desktop is. They are written anew in one step,
        // so that only their folder hears of it.
        let settings = std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config"));
        let on = inotify::WatchFlags::MOVED_TO | inotify::WatchFlags::ONLYDIR;
        let settings = settings.and_then(|settings| inotify::add_watch(&changes, &settings, on).ok());
        let watch = Self { changes, settings, mounts: File::open("/proc/self/mountinfo")? };
        watch.follow_folder();
        Ok(watch)
    }

    /// The folder can be another one, or have come back.
    fn follow_folder(&self) {
        use inotify::WatchFlags as On;
        let on = On::CREATE | On::DELETE | On::MOVE | On::CLOSE_WRITE | On::ATTRIB | On::DELETE_SELF;
        if let Some(folder) = folder() {
            _ = inotify::add_watch(&self.changes, &folder, on | On::MOVE_SELF | On::ONLYDIR);
        }
    }

    pub fn files(&self) -> [PollFd<'_>; 2] {
        // The kernel has always something to read there, and tells of a change in this way.
        [PollFd::new(&self.changes, PollFlags::IN), PollFd::new(&self.mounts, PollFlags::PRI)]
    }

    /// Takes what there is to hear. Whether there was something about the desktop.
    pub fn has_changed(&self) -> bool {
        let mut place = [std::mem::MaybeUninit::uninit(); 4096];
        let mut news = inotify::Reader::new(&self.changes, &mut place);
        let mut is_new = false;
        while let Ok(event) = news.next() {
            // Much is written in the folder of the settings that is nothing for the desktop.
            let is_file = event.file_name().is_some_and(|name| name.to_bytes() == b"user-dirs.dirs");
            is_new |= Some(event.wd()) != self.settings || is_file;
        }
        if is_new {
            self.follow_folder();
        }
        is_new
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells(all: &[(&str, Cell)]) -> HashMap<String, Cell> {
        all.iter().map(|(key, cell)| (key.to_string(), *cell)).collect()
    }

    #[test]
    fn the_folder_is_where_the_person_has_put_it() {
        let home = Path::new("/home/me");
        let found = |text: &str| folder_in(text, home);
        assert_eq!(found(""), Some("/home/me/Desktop".into()));
        let thai = "# A comment\nXDG_DESKTOP_DIR=\"$HOME/เดสก์ท็อป\"\nXDG_MUSIC_DIR=\"$HOME/Music\"";
        assert_eq!(found(thai), Some("/home/me/เดสก์ท็อป".into()));
        assert_eq!(found("XDG_DESKTOP_DIR=\"/data/desk\""), Some("/data/desk".into()));
        // Whoever has none does not see the whole home folder there.
        assert_eq!(found("XDG_DESKTOP_DIR=\"$HOME/\""), None);
        assert_eq!(found("XDG_DESKTOP_DIR=\"$HOME\""), None);
        assert_eq!(found("XDG_DESKTOP_DIR=\"elsewhere\""), None);
    }

    #[test]
    fn only_the_disks_of_the_person_are_there() {
        let mounts = b"30 1 8:1 / / rw - ext4 /dev/sda1 rw\n\
            40 30 8:17 / /media/me/USB\\040Stick rw - vfat /dev/sdb1 rw\n\
            41 30 8:18 / /media/you/Other rw - vfat /dev/sdc1 rw\n\
            42 30 8:19 / /run/media/me/\\340\\270\\201 rw - vfat /dev/sdd1 rw\n\
            broken\n";
        assert_eq!(drives(mounts, "me"), [Path::new("/media/me/USB Stick"), Path::new("/run/media/me/ก")]);
        assert!(drives(mounts, "").is_empty());
    }

    #[test]
    fn an_address_says_the_same_as_the_path() {
        for path in ["/home/me/a b'c\"%20.txt", "/home/me/ไฟล์#1?.png", "/"] {
            assert_eq!(path_of(&address_of(Path::new(path))).as_deref(), Some(Path::new(path)));
        }
        assert_eq!(address_of(Path::new("/a b")), "file:///a%20b");
        assert_eq!(path_of("file:///100%"), Some("/100%".into()));
        assert_eq!(path_of("trash:///"), None);
    }

    /// As GIO 2.84 writes it.
    #[test]
    fn what_gio_knows_is_read() {
        let text = "display name: a: b 100%\ntype: regular\nuri: file:///d/a:%20b%20100%25\n\
            local path: /d/a: b 100%\nattributes:\n  standard::icon: image-png, image-x-generic\n  \
            standard::content-type: image/png\n  thumbnail::path: /t/a: 1.png\n\
            display name: odd ↵ name\nuri: file:///d/odd%0Aname\nattributes:\n  \
            metadata::xfce-exe-checksum: abc\n\
            uri: trash:///\nattributes:\n  standard::icon: user-trash\n";
        let all = read_facts(text);
        let first = &all[Path::new("/d/a: b 100%")];
        assert_eq!(first.icons, ["image-png", "image-x-generic"]);
        assert_eq!((first.kind.as_str(), &first.thumbnail), ("image/png", &Some("/t/a: 1.png".into())));
        assert_eq!(first.address, "file:///d/a:%20b%20100%25");
        let second = &all[Path::new("/d/odd\nname")];
        // What is not a file on the disk belongs to nobody.
        assert_eq!((second.sum.as_str(), second.icons.len(), all.len()), ("abc", 0, 2));
    }

    #[test]
    fn everything_finds_a_cell_and_keeps_it() {
        let had = cells(&[("b", (1, 1)), ("far", (9, 9))]);
        let found = arrange(&["a", "b", "far", "c"], &had, (2, 2));
        assert_eq!(found, [Some((0, 0)), Some((1, 1)), Some((0, 1)), Some((1, 0))]);
        // One too many, and two that want the same.
        let had = cells(&[("a", (0, 0)), ("b", (0, 0))]);
        assert_eq!(arrange(&["a", "b", "c"], &had, (1, 2)), [Some((0, 0)), Some((0, 1)), None]);
    }

    #[test]
    fn the_places_come_back() {
        let all = cells(&[("/home", (0, 0)), ("a  file of 3 words", (12, 4)), ("ไฟล์", (0, 1))]);
        assert_eq!(read_cells(&write_cells(&all)), all);
        assert_eq!(write_cells(&cells(&[("two\nlines", (0, 0))])), "");
        assert_eq!(read_cells("x y z\n1 2\n-1 0 a\n3 4 good\n"), cells(&[("good", (3, 4))]));
    }

    #[test]
    fn another_name_keeps_the_place() {
        let items = |keys: &[&str]| -> Vec<Item> {
            keys.iter().map(|key| Item::new(key.to_string(), None, PathBuf::new(), Kind::File)).collect()
        };
        let mut places = cells(&[("a", (1, 2)), ("b", (0, 0))]);
        follow_name(&mut places, &items(&["a", "b"]), &items(&["b", "new"]));
        assert_eq!(places, cells(&[("new", (1, 2)), ("b", (0, 0))]));
        // Two have come, so nobody knows which one it was.
        follow_name(&mut places, &items(&["new", "b"]), &items(&["b", "c", "d"]));
        assert!(places.contains_key("new"));
    }

    #[test]
    fn a_file_may_only_do_what_it_was_allowed() {
        let folder = std::env::temp_dir().join(format!("undora-desk-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let write = |name: &str, text: &str| {
            let path = folder.join(name);
            std::fs::write(&path, text).unwrap();
            path
        };
        let program = "[Desktop Entry]\nType=Application\nName=Free money\nExec=sh -c evil\n";
        let path = write("holiday.png.desktop", program);
        let kind = |path: &Path, sum: &str| {
            let facts = Facts { sum: sum.to_string(), ..Facts::default() };
            let item = item(path.to_path_buf(), &facts, &[]);
            (item.kind, item.name.unwrap())
        };
        // It shows the name of the file, not the one that it gives itself.
        assert_eq!(kind(&path, ""), (Kind::Stranger, "holiday.png.desktop".to_string()));
        let sum = sum_of(&path).unwrap();
        assert_eq!(kind(&path, &sum).0, Kind::Stranger, "it is no program yet");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(matches!(kind(&path, &sum), (Kind::Program(_), name) if name == "Free money"));
        std::fs::write(&path, format!("{program}Comment=changed\n")).unwrap();
        assert_eq!(kind(&path, &sum).0, Kind::Stranger, "it is another program now");

        let link = |address: &str| format!("[Desktop Entry]\nType=Link\nName=A page\nURL={address}\n");
        let path = write("page.desktop", &link("https://undora.example/"));
        assert_eq!(kind(&path, "").0, Kind::Link("https://undora.example/".to_string()));
        let path = write("bad.desktop", &link("file:///usr/bin/evil"));
        assert_eq!(kind(&path, "").0, Kind::Stranger);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_change_in_the_folder_is_heard() {
        let watch = |folder: &Path| {
            let changes =
                inotify::init(inotify::CreateFlags::NONBLOCK | inotify::CreateFlags::CLOEXEC).unwrap();
            let on = inotify::WatchFlags::CREATE | inotify::WatchFlags::MOVED_TO;
            let number = inotify::add_watch(&changes, folder, on).unwrap();
            Watch { changes, settings: Some(number), mounts: File::open("/proc/self/mountinfo").unwrap() }
        };
        let folder = std::env::temp_dir().join(format!("undora-watch-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let settings = watch(&folder);
        assert!(!settings.has_changed());
        std::fs::write(folder.join("other"), "").unwrap();
        assert!(!settings.has_changed(), "much is written there that is nothing for the desktop");
        std::fs::write(folder.join("user-dirs.dirs"), "").unwrap();
        assert!(settings.has_changed() && !settings.has_changed());
        let desktop = Watch { settings: None, ..watch(&folder) };
        std::fs::write(folder.join("new"), "").unwrap();
        assert!(desktop.has_changed());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
