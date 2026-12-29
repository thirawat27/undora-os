//! Brings files, bookmarks and similar programs over from Windows on the same computer.
//!
//! The disk of Windows is only read. Passwords that a browser has kept are left alone.

use crate::disk::Place;
use crate::run::{home, output};
use crate::words::Word;
use crate::{apt, asked, dialog, doctor, state};
use serde_json::Value;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use undora_shared::page::{Mark, Page, Row};
use undora_shared::readable;

/// The folder in Windows, and its name for `xdg-user-dir`.
const FOLDERS: [(&str, &str); 6] = [
    ("Desktop", "DESKTOP"),
    ("Documents", "DOCUMENTS"),
    ("Downloads", "DOWNLOAD"),
    ("Music", "MUSIC"),
    ("Pictures", "PICTURES"),
    ("Videos", "VIDEOS"),
];
/// Their drawings.
const ICONS: [&str; 6] = [
    "folder-desktop",
    "folder-documents",
    "folder-download",
    "folder-music",
    "folder-pictures",
    "folder-videos",
];

const BROWSERS: [(&str, &str); 3] = [
    ("Chrome", "AppData/Local/Google/Chrome/User Data"),
    ("Edge", "AppData/Local/Microsoft/Edge/User Data"),
    ("Brave", "AppData/Local/BraveSoftware/Brave-Browser/User Data"),
];

const OFFICE: &[&str] =
    &["libreoffice-writer", "libreoffice-calc", "libreoffice-impress", "libreoffice-gtk3"];

/// A part of the name of a program's folder in Windows, and what does the same here.
const PROGRAMS: [(&str, &str, &[&str]); 12] = [
    ("microsoft office", "LibreOffice", OFFICE),
    ("libreoffice", "LibreOffice", OFFICE),
    ("adobe photoshop", "GIMP", &["gimp"]),
    ("gimp", "GIMP", &["gimp"]),
    ("adobe illustrator", "Inkscape", &["inkscape"]),
    ("inkscape", "Inkscape", &["inkscape"]),
    ("videolan", "VLC", &["vlc"]),
    ("obs-studio", "OBS Studio", &["obs-studio"]),
    ("audacity", "Audacity", &["audacity"]),
    ("blender foundation", "Blender", &["blender"]),
    ("mozilla thunderbird", "Thunderbird", &["thunderbird"]),
    ("telegram desktop", "Telegram", &["telegram-desktop"]),
];

/// So much stays free for the system.
const ROOM: u64 = 1_000_000_000;
/// So many of the files that could not be read are named.
const NAMES_OF_LOST: usize = 12;

enum Found {
    Nothing,
    Encrypted,
    Disks(Vec<Place>),
}

/// The disks with Windows. Reading one that is part of this computer needs the password.
fn find() -> Result<Found, String> {
    let text = output("lsblk", &["--json", "--list", "--output", "PATH,FSTYPE,MOUNTPOINTS"])?;
    let all: Value = serde_json::from_str(&text).map_err(|error| format!("lsblk: {error}"))?;
    let (mut found, mut encrypted) = (Vec::new(), false);
    let mut problem = None;
    for disk in all["blockdevices"].as_array().into_iter().flatten() {
        let path = disk["path"].as_str().unwrap_or_default();
        match disk["fstype"].as_str() {
            Some("BitLocker") => encrypted = true,
            Some("ntfs") => {
                let places = disk["mountpoints"].as_array().into_iter().flatten();
                let place = match places.filter_map(Value::as_str).next() {
                    Some(place) => Ok(Place::there(place)),
                    None => Place::mount(path, &["--options", "ro"]),
                };
                let place = match place {
                    Ok(place) => place,
                    // Whoever does not give the password is not asked again for the next disk.
                    Err(error) if error.contains("NotAuthorized") => return Err(error),
                    // One that is broken or asleep does not hide the others.
                    Err(error) => {
                        problem = problem.or(Some(error));
                        continue;
                    }
                };
                if !people(&place.path).is_empty() {
                    found.push(place);
                }
            }
            _ => {}
        }
    }
    if let (true, Some(problem)) = (found.is_empty(), problem) {
        return Err(problem);
    }
    Ok(match (found.is_empty(), encrypted) {
        (false, _) => Found::Disks(found),
        (true, true) => Found::Encrypted,
        (true, false) => Found::Nothing,
    })
}

/// The people of a Windows, by their folders.
fn people(windows: &Path) -> Vec<String> {
    const OTHERS: [&str; 5] = ["public", "default", "all users", "default user", "defaultuser0"];
    let Ok(folder) = fs::read_dir(windows.join("Users")) else { return Vec::new() };
    let mut names: Vec<String> = folder
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| !OTHERS.contains(&name.to_lowercase().as_str()))
        .collect();
    names.sort_unstable();
    names
}

/// Where the files of one kind are. OneDrive moves some folders into its own.
fn sources(person: &Path, name: &str) -> Vec<(PathBuf, bool)> {
    let places = [(person.join(name), false), (person.join("OneDrive").join(name), true)];
    let filled = |path: &Path| match fs::read_dir(path) {
        Ok(folder) => folder.flatten().any(|entry| entry.file_name() != "desktop.ini"),
        // One that is there and cannot be read is not empty: the copy says so.
        Err(error) => !matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory),
    };
    places.into_iter().filter(|(path, _)| !path.is_symlink() && filled(path)).collect()
}

fn size(paths: &[(PathBuf, bool)]) -> u64 {
    let sizes = paths.iter().filter_map(|(path, _)| {
        // It also counts what it could, when some files cannot be read.
        let output = std::process::Command::new("du").args(["-sb", "--"]).arg(path).output().ok()?;
        String::from_utf8_lossy(&output.stdout).split('\t').next()?.parse::<u64>().ok()
    });
    sizes.sum()
}

/// Where files of one kind go. Two people of Windows can have files with the same names, so each has a
/// folder with the name then.
fn place(kind: &str, whose: Option<&str>) -> Result<PathBuf, String> {
    let folder = Path::new(&output("xdg-user-dir", &[kind])?).join(Word::WindowsFolder.say());
    Ok(whose.map_or(folder.clone(), |name| folder.join(name)))
}

/// What a copy has left out.
#[derive(Debug, Default, PartialEq)]
struct Left {
    /// It could not be read.
    lost: Vec<String>,
    /// Something else with this name was there, for example from a copy that was cut off.
    stayed: Vec<String>,
}

impl Left {
    /// One sentence for each kind, and the names.
    fn said(&self) -> impl Iterator<Item = (String, String)> {
        [(Word::SomeLeft, &self.lost), (Word::SomeStayed, &self.stayed)]
            .into_iter()
            .filter(|(_, names)| !names.is_empty())
            .map(|(word, names)| (word.with(&names.len().to_string()), asked::few(names, NAMES_OF_LOST)))
    }
}

fn rsync(words: &[&str], from: &Path, to: &Path) -> Result<std::process::Output, String> {
    let mut command = std::process::Command::new("rsync");
    command.args(["-rt", "--exclude=desktop.ini", "--exclude=Thumbs.db"]).args(words).arg("--");
    command.arg(from.join("")).arg(to.join("")).env("LC_ALL", "C.UTF-8");
    command.output().map_err(|error| format!("cannot run rsync: {error}"))
}

/// The files that are there with another size or time: a copy leaves them alone.
fn others(from: &Path, to: &Path) -> Result<Vec<String>, String> {
    let answer = rsync(&["--dry-run", "--existing", "--out-format=%n"], from, to)?;
    let names = String::from_utf8_lossy(&answer.stdout).into_owned();
    // A folder ends with a slash, and only has another time.
    Ok(names.lines().filter(|name| !name.ends_with('/')).map(str::to_string).collect())
}

/// Copies one kind of files. What is there stays.
fn copy(from: &[(PathBuf, bool)], place: &Path, left: &mut Left) -> Result<(), String> {
    for (source, one_drive) in from {
        let target = if *one_drive { place.join("OneDrive") } else { place.to_path_buf() };
        fs::create_dir_all(&target).map_err(|error| format!("{}: {error}", target.display()))?;
        left.stayed.extend(others(source, &target)?);
        let answer = rsync(&["--ignore-existing"], source, &target)?;
        let errors = String::from_utf8_lossy(&answer.stderr).into_owned();
        let lost = unread(&(String::from_utf8_lossy(&answer.stdout).into_owned() + &errors));
        // 23 and 24: some files could not be read. Anything else ended the copy, and so does something
        // that is missing without a name: nobody may believe that all is here.
        let is_told = matches!(answer.status.code(), Some(23 | 24)) && !lost.is_empty();
        if !answer.status.success() && !is_told {
            return Err(errors.trim().lines().last().unwrap_or("rsync failed").to_string());
        }
        left.lost.extend(lost);
    }
    Ok(())
}

/// What rsync has left out: links of Windows, files that are only in OneDrive, and folders that it could
/// not open. The last line of all, `rsync error:`, only counts them.
fn unread(text: &str) -> Vec<String> {
    let starts = ["skipping non-regular file", "file has vanished: ", "rsync: ["];
    let lines = text.lines().filter(|line| starts.iter().any(|start| line.starts_with(start)));
    // The name stands in quotation marks, sometimes with the folders before it.
    let name = |line: &str| {
        let path = line.split_once('"').and_then(|(_, rest)| Some(rest.rsplit_once('"')?.0)).unwrap_or(line);
        path.rsplit('/').next().unwrap_or(path).to_string()
    };
    lines.map(name).collect()
}

/// The bookmarks of one browser as a page that every browser can read, or nothing.
fn bookmarks(text: &str) -> Option<String> {
    let all: Value = serde_json::from_str(text).ok()?;
    let mut page = String::from(
        "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n\
         <TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n",
    );
    let start = page.len();
    for root in ["bookmark_bar", "other", "synced"] {
        add(&all["roots"][root], &mut page, 0);
    }
    (page.len() > start).then(|| page + "</DL><p>\n")
}

fn add(entry: &Value, page: &mut String, depth: usize) {
    let safe = |name: &str| {
        let text = entry[name].as_str().unwrap_or_default();
        text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
    };
    if entry["type"] == "url" {
        // A bookmark can also hold a program, which nobody expects to bring along.
        let url = safe("url");
        if ["http://", "https://", "ftp://"].iter().any(|start| url.starts_with(start)) {
            *page += &format!("<DT><A HREF=\"{url}\">{}</A>\n", safe("name"));
        }
        return;
    }
    let children = entry["children"].as_array().map_or(&[][..], Vec::as_slice);
    if children.is_empty() || depth > 50 {
        return;
    }
    *page += &format!("<DT><H3>{}</H3>\n<DL><p>\n", safe("name"));
    for child in children {
        add(child, page, depth + 1);
    }
    *page += "</DL><p>\n";
}

/// Every profile of every browser that has bookmarks: a name for the file, and the page.
fn all_bookmarks(person: &Path) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for (browser, folder) in BROWSERS {
        let Ok(profiles) = fs::read_dir(person.join(folder)) else { continue };
        let mut profiles: Vec<PathBuf> = profiles.flatten().map(|entry| entry.path()).collect();
        profiles.sort_unstable();
        for profile in profiles {
            let page = fs::read_to_string(profile.join("Bookmarks")).ok().and_then(|text| bookmarks(&text));
            if let Some(page) = page {
                let name = profile.file_name().unwrap_or_default().to_string_lossy().into_owned();
                found.push((format!("{browser} - {name}.html"), page));
            }
        }
    }
    found
}

/// Programs like those in Windows that this computer does not have.
fn programs(windows: &Path, person: &Path) -> Vec<(&'static str, &'static [&'static str])> {
    let mut names = Vec::new();
    for place in [
        windows.join("Program Files"),
        windows.join("Program Files (x86)"),
        person.join("AppData/Local/Programs"),
        person.join("AppData/Roaming"),
    ] {
        for entry in fs::read_dir(place).into_iter().flatten().flatten() {
            names.push(entry.file_name().to_string_lossy().to_lowercase());
            // Adobe keeps its programs in a folder of its own.
            if names.last().is_some_and(|name| name == "adobe") {
                let inside = fs::read_dir(entry.path()).into_iter().flatten().flatten();
                names.extend(inside.map(|entry| entry.file_name().to_string_lossy().to_lowercase()));
            }
        }
    }
    similar(&names).into_iter().filter(|(_, packages)| !apt::has(packages[0])).collect()
}

fn similar(names: &[String]) -> Vec<(&'static str, &'static [&'static str])> {
    let mut found: Vec<(&str, &[&str])> = Vec::new();
    for (part, name, packages) in PROGRAMS {
        if names.iter().any(|there| there.contains(part)) && !found.iter().any(|(known, _)| *known == name) {
            found.push((name, packages));
        }
    }
    found
}

pub fn window() -> Result<String, String> {
    let title = Word::FromWindows.say();
    let disks = match find()? {
        Found::Disks(disks) => disks,
        Found::Encrypted => {
            dialog::tell(title, Word::BitLocker.say());
            return Ok(String::new());
        }
        Found::Nothing => {
            dialog::tell(title, Word::NoWindows.say());
            return Ok(String::new());
        }
    };
    let Some((windows, name, is_only)) = whose(&disks) else { return Ok(String::new()) };
    let of_whom = (!is_only).then_some(name.as_str());
    let person = windows.join("Users").join(&name);

    let mut wait = dialog::wait(title, &name);
    let kinds: Vec<Kind> = FOLDERS
        .iter()
        .map(|(name, kind)| (*name, *kind, sources(&person, name)))
        .filter(|(_, _, from)| !from.is_empty())
        .collect();
    let sizes: Vec<u64> = kinds.iter().map(|(_, _, from)| size(from)).collect();
    let pages = all_bookmarks(&person);
    dialog::done(&mut wait);
    let rows = rows(&kinds, &sizes, pages.len());
    if rows.is_empty() {
        dialog::tell(title, Word::NoWindows.say());
        return Ok(String::new());
    }
    let Some(chosen) = dialog::check(title, Word::WhichFolders.say(), Word::CopyFiles.say(), rows.clone())
    else {
        return Ok(String::new());
    };
    let wanted: u64 = kinds
        .iter()
        .zip(&sizes)
        .filter(|((_, kind, _), _)| chosen.iter().any(|one| one == kind))
        .map(|(_, size)| size)
        .sum();
    let free = doctor::space(&home()?.to_string_lossy()).map_or(0, |(_, free)| free);
    if wanted.saturating_add(ROOM) > free {
        return Err(Word::NoSpace.with(&readable(wanted)));
    }
    let done: Vec<Row> = rows.iter().filter(|row| chosen.contains(&row.id)).cloned().collect();
    let mut left = Left::default();
    for (_, kind, from) in kinds.iter().filter(|(_, kind, _)| chosen.iter().any(|one| one == kind)) {
        let here = output("xdg-user-dir", &[kind])?;
        let mut wait = dialog::wait(title, &Word::Copying.with(&here));
        let result = place(kind, of_whom).and_then(|place| copy(from, &place, &mut left));
        dialog::done(&mut wait);
        result?;
    }
    let mut text = vec![Word::CopiedAll.with(Word::WindowsFolder.say())];
    if chosen.iter().any(|one| one == "bookmarks") {
        write_bookmarks(&place("DOCUMENTS", of_whom)?, &pages)?;
        text.push(Word::ImportHint.say().to_string());
    }
    // Whoever is told that it is done may delete Windows.
    output("sync", &["-f", &home()?.to_string_lossy()])?;
    text.extend(left.said().map(|(what, names)| format!("{what}\n{names}")));
    if dialog::show(&result(&done, &left)).is_none() {
        dialog::tell(title, &text.join("\n\n"));
    }

    offer(&programs(windows, &person))?;
    Ok(String::new())
}

/// The name of a folder in Windows, its name for `xdg-user-dir`, and where its files are.
type Kind = (&'static str, &'static str, Vec<(PathBuf, bool)>);

/// What can be brought along, for the person to choose from.
fn rows(kinds: &[Kind], sizes: &[u64], pages: usize) -> Vec<Row> {
    let mut rows: Vec<Row> = kinds
        .iter()
        .zip(sizes)
        .map(|((name, kind, _), size)| {
            // The name that this folder has here, in the language of the person.
            let here = output("xdg-user-dir", &[kind]).unwrap_or_default();
            let here = Path::new(&here)
                .file_name()
                .map_or(name.to_string(), |here| here.to_string_lossy().into_owned());
            let icon =
                FOLDERS.iter().zip(ICONS).find(|((_, known), _)| known == kind).map_or("folder", |it| it.1);
            Row { value: readable(*size), ..Row::new(kind, icon, &here) }
        })
        .collect();
    if pages > 0 {
        let value = pages.to_string();
        rows.push(Row { value, ..Row::new("bookmarks", "book", Word::Bookmarks.say()) });
    }
    rows
}

fn write_bookmarks(folder: &Path, pages: &[(String, String)]) -> Result<(), String> {
    fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    for (name, page) in pages {
        let file = folder.join(name);
        fs::write(&file, page).map_err(|error| format!("{}: {error}", file.display()))?;
    }
    Ok(())
}

/// What was copied, what was left out, and what is left to do.
fn result(done: &[Row], left: &Left) -> Page {
    // The first sentence says that it is done, and the rest where the files are.
    let said = Word::CopiedAll.with(Word::WindowsFolder.say());
    let (head, text) = said.split_once(['.', '。', '।', '။', '។']).unwrap_or((&said, ""));
    let (head, text) = (head.to_string(), text.trim().to_string());
    let row =
        |(what, text): (String, String)| Row { mark: Mark::Care, text, ..Row::new("", "file-text", &what) };
    let mut rows: Vec<Row> = left.said().map(row).collect();
    rows.extend(done.iter().map(|row| match row.id.as_str() {
        "bookmarks" => Row { text: Word::ImportHint.say().to_string(), ..row.clone() },
        _ => row.clone(),
    }));
    Page { mark: Mark::Good, head, text, rows, ..dialog::page(Word::FromWindows.say(), "") }
}

/// Asks whose files to bring, unless there is only one person, and returns the disk with the name, and
/// whether it is the only one.
fn whose(disks: &[Place]) -> Option<(&Path, String, bool)> {
    let mut all: Vec<(&Path, String)> = disks
        .iter()
        .flat_map(|disk| people(&disk.path).into_iter().map(|name| (disk.path.as_path(), name)))
        .collect();
    let is_only = all.len() == 1;
    let chosen = if is_only {
        0
    } else {
        let row = |(index, (_, name)): (usize, &(&Path, String))| Row::new(&index.to_string(), "guest", name);
        let rows = all.iter().enumerate().map(row).collect();
        let yes = Word::Show.say().to_string();
        let page = dialog::page(Word::FromWindows.say(), Word::WhosePerson.say());
        let answer = dialog::choose(Page { rows, yes, ..page })?;
        answer.rows[0].parse::<usize>().unwrap_or(0)
    };
    let (disk, name) = all.swap_remove(chosen);
    Some((disk, name, is_only))
}

/// Installs those of these programs that the person ticks.
fn offer(programs: &[(&str, &[&str])]) -> Result<(), String> {
    let title = Word::FromWindows.say();
    if programs.is_empty() {
        return Ok(());
    }
    let row = |(name, _): &(&str, &[&str])| Row::new(name, "program", name);
    let rows = programs.iter().map(row).collect();
    let Some(chosen) = dialog::check(title, Word::SimilarPrograms.say(), Word::Install.say(), rows) else {
        return Ok(());
    };
    let packages: Vec<String> = programs
        .iter()
        .filter(|(name, _)| chosen.iter().any(|one| one == name))
        .flat_map(|(_, packages)| packages.iter().map(|package| package.to_string()))
        .collect();
    if !packages.is_empty() {
        state::install(&packages, title, &chosen.join(", "))?;
        dialog::notify_as("install", title, &Word::Installed.with(&chosen.join(", ")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmarks_become_a_page() {
        let text = r#"{"roots":{"bookmark_bar":{"type":"folder","name":"Bar","children":[
            {"type":"url","name":"ข่าว <b>","url":"https://example.org/?a=1&b=\"2\""},
            {"type":"url","name":"bad","url":"javascript:alert(1)"},
            {"type":"folder","name":"Empty","children":[]}]},"other":{"type":"folder","name":"Other","children":[]}}}"#;
        let page = bookmarks(text).unwrap();
        assert!(
            page.contains("<A HREF=\"https://example.org/?a=1&amp;b=&quot;2&quot;\">ข่าว &lt;b&gt;</A>"),
            "{page}"
        );
        assert!(!page.contains("javascript") && !page.contains("Empty") && !page.contains("Other"));
        assert_eq!(bookmarks("{}"), None);
        assert_eq!(bookmarks("no JSON"), None);
    }

    #[test]
    fn similar_programs_are_named_once() {
        let names = ["microsoft office 15", "libreoffice", "videolan", "windows nt"].map(str::to_string);
        assert_eq!(similar(&names).iter().map(|(name, _)| *name).collect::<Vec<_>>(), ["LibreOffice", "VLC"]);
    }

    #[test]
    fn files_that_were_left_out_are_counted() {
        let text = "skipping non-regular file \"a\"\nrsync: [sender] send_files failed to open \"/b\": x\nrsync error: some files\n";
        assert_eq!(unread(text), ["a", "b"]);
        let folder = "rsync: [sender] opendir \"/a/Photos\" failed: Permission denied (13)\n";
        let late = "file has vanished: \"/a/b.txt\"\n";
        assert_eq!(unread(&format!("{folder}{late}")), ["Photos", "b.txt"]);
        assert_eq!(unread("skipping non-regular file \"My \"own\" file.txt\""), ["My \"own\" file.txt"]);
    }
}
