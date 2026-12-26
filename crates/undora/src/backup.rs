//! A backup of the home folder on another disk, made by restic whenever that disk is plugged in.
//!
//! The disk keeps its format and everything that is on it: the backup is one folder there. Files
//! come back into a new folder, so nothing of a person is written over.

use crate::dialog;
use crate::files::{local_time, readable};
use crate::run::output;
use crate::words::Word;
use serde_json::Value;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const FOLDER: &str = "Undora backup";
/// Smaller sticks are not asked about: they hardly hold a home folder.
const SMALLEST: u64 = 8_000_000_000;

/// A partition of a disk that can be unplugged.
#[derive(Clone, Debug, PartialEq)]
struct Disk {
    path: String,
    id: String,
    name: String,
    size: u64,
    place: Option<PathBuf>,
}

/// What this person has chosen: the disk, the folder on it, and the password, which may be empty.
#[derive(Clone, Debug, PartialEq)]
struct Choice {
    id: String,
    folder: PathBuf,
    password: String,
}

fn home() -> Result<PathBuf, String> {
    std::env::var_os("HOME").map(PathBuf::from).ok_or("HOME is not set".to_string())
}

fn settings() -> Result<PathBuf, String> {
    Ok(home()?.join(".config/undora"))
}

fn choice() -> Option<Choice> {
    let text = fs::read_to_string(settings().ok()?.join("backup")).ok()?;
    read_choice(&text)
}

/// Three lines: the disk, the folder and the password.
fn read_choice(text: &str) -> Option<Choice> {
    let mut lines = text.split('\n');
    let mut next = || lines.next().map(str::to_string);
    let (id, folder, password) = (next()?, next()?, next()?);
    (!id.is_empty()).then(|| Choice { id, folder: folder.into(), password })
}

fn remember(choice: &Choice) -> Result<(), String> {
    let folder = settings()?;
    let fail = |error: std::io::Error| format!("{}: {error}", folder.display());
    fs::create_dir_all(&folder).map_err(fail)?;
    let unready = folder.join("backup.new");
    let _ = fs::remove_file(&unready);
    let mut file =
        OpenOptions::new().write(true).create_new(true).mode(0o600).open(&unready).map_err(fail)?;
    write!(file, "{}\n{}\n{}\n", choice.id, choice.folder.display(), choice.password).map_err(fail)?;
    fs::rename(unready, folder.join("backup")).map_err(fail)
}

pub fn is_on() -> bool {
    choice().is_some()
}

pub fn forget() -> Result<String, String> {
    let file = settings()?.join("backup");
    if file.exists() {
        fs::remove_file(&file).map_err(|error| format!("{}: {error}", file.display()))?;
    }
    Ok("no more backups are made; those that are there stay on the disk".to_string())
}

fn disks() -> Result<Vec<Disk>, String> {
    let columns = "PATH,UUID,LABEL,FSTYPE,SIZE,MOUNTPOINTS,HOTPLUG,SUBSYSTEMS";
    read_disks(&output("lsblk", &["--json", "--bytes", "--list", "--output", columns])?)
}

fn read_disks(text: &str) -> Result<Vec<Disk>, String> {
    let all: Value = serde_json::from_str(text).map_err(|error| format!("lsblk: {error}"))?;
    let word = |disk: &Value, name: &str| disk[name].as_str().unwrap_or_default().to_string();
    let found = all["blockdevices"].as_array().into_iter().flatten().filter_map(|disk| {
        let kind = word(disk, "fstype");
        let usable = ["vfat", "exfat", "ntfs", "ext4", "btrfs", "xfs"].contains(&kind.as_str());
        let id = word(disk, "uuid");
        // Many computers do not say of their USB ports that a disk there can be unplugged.
        let loose = disk["hotplug"].as_bool() == Some(true)
            || word(disk, "subsystems").split(':').any(|bus| bus == "usb");
        if !loose || !usable || id.is_empty() {
            return None;
        }
        let places = disk["mountpoints"].as_array().into_iter().flatten();
        let place = places.filter_map(Value::as_str).map(PathBuf::from).next();
        // A disk that holds this system can be on USB too.
        if place
            .as_ref()
            .is_some_and(|place| ["/", "/efi", "/home"].iter().any(|own| place == Path::new(own)))
        {
            return None;
        }
        let size = disk["size"].as_u64().unwrap_or(0);
        let label = word(disk, "label");
        let name = if label.is_empty() { readable(size) } else { format!("{label} ({})", readable(size)) };
        Some(Disk { path: word(disk, "path"), id, name, size, place })
    });
    Ok(found.collect())
}

/// Where a disk is, and whether it was put there now.
fn mount(disk: &Disk) -> Result<(PathBuf, bool), String> {
    if let Some(place) = &disk.place {
        return Ok((place.clone(), false));
    }
    output("udisksctl", &["mount", "--no-user-interaction", "--block-device", &disk.path])?;
    let place = output("findmnt", &["-rno", "TARGET", "--source", &disk.path])?;
    Ok((PathBuf::from(place.replace("\\x20", " ")), true))
}

/// The folder of the chosen disk, if it is plugged in, and the disk if it has to be put away again.
fn find(choice: &Choice) -> Result<Option<(PathBuf, Option<Disk>)>, String> {
    let mounted = output("findmnt", &["-no", "TARGET", "--source", &format!("UUID={}", choice.id)]);
    if let Some(place) = mounted.ok().and_then(|text| text.lines().next().map(str::to_string)) {
        return Ok(Some((Path::new(&place).join(&choice.folder), None)));
    }
    let Some(disk) = disks()?.into_iter().find(|disk| disk.id == choice.id) else { return Ok(None) };
    let (place, now) = mount(&disk)?;
    Ok(Some((place.join(&choice.folder), now.then_some(disk))))
}

fn put_away(disk: Option<Disk>) {
    if let Some(disk) = disk
        && let Err(error) =
            output("udisksctl", &["unmount", "--no-user-interaction", "--block-device", &disk.path])
    {
        eprintln!("undora: {error}");
    }
}

/// Runs restic. The password goes through the environment, which other people cannot read.
fn restic(folder: &Path, password: &str, words: &[&str]) -> Result<(String, i32), String> {
    let mut command = Command::new("restic");
    command.env_remove("RESTIC_PASSWORD").env_remove("RESTIC_REPOSITORY").env("LC_ALL", "C.UTF-8");
    if password.is_empty() {
        command.arg("--insecure-no-password");
    } else {
        command.env("RESTIC_PASSWORD", password);
    }
    let output = command
        .args(["--quiet", "--repo"])
        .arg(folder)
        .args(words)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("cannot run restic: {error}"))?;
    let code = output.status.code().unwrap_or(1);
    // 3: the backup is made, but some files could not be read.
    if code == 0 || code == 3 {
        return Ok((String::from_utf8_lossy(&output.stdout).into_owned(), code));
    }
    Err(match code {
        11 => "another backup is running".to_string(),
        12 => Word::WrongPassword.say().to_string(),
        _ => String::from_utf8_lossy(&output.stderr).trim().to_string(),
    })
}

/// Chooses a folder of a mounted disk. An earlier backup there is used on, if the password fits.
pub fn choose(folder: &str, password: &str) -> Result<String, String> {
    let place = fs::canonicalize(folder).map_err(|error| format!("{folder}: {error}"))?;
    let text = place.to_string_lossy();
    let all = output("findmnt", &["--json", "--output", "UUID,TARGET", "--target", &text])?;
    let all: Value = serde_json::from_str(&all).map_err(|error| error.to_string())?;
    let word = |name: &str| all["filesystems"][0][name].as_str().unwrap_or_default().to_string();
    let (id, target) = (word("uuid"), word("target"));
    if id.is_empty() || output("findmnt", &["-no", "UUID", "--target", &home()?.to_string_lossy()])? == id {
        return Err("this is the disk of your files; a backup belongs on another one".to_string());
    }
    if password.contains('\n') {
        return Err("a password is one line".to_string());
    }
    let inside = place.strip_prefix(&target).map_err(|error| error.to_string())?.join(FOLDER);
    let folder = Path::new(&target).join(&inside);
    if folder.join("config").exists() {
        restic(&folder, password, &["cat", "config"])?;
    } else {
        restic(&folder, password, &["init"])?;
    }
    remember(&Choice { id, folder: inside, password: password.to_string() })?;
    Ok(format!("backups go to {}", folder.display()))
}

/// Makes a backup now. Old ones of this computer go: 14 days, 8 weeks and 12 months stay.
pub fn now() -> Result<String, String> {
    let choice = choice().ok_or("no disk is chosen yet: undora backup use <folder>")?;
    let (folder, disk) = find(&choice)?.ok_or("the disk for the backup is not plugged in")?;
    let result = make(&folder, &choice.password);
    let _ = output("sync", &["-f", &folder.to_string_lossy()]);
    put_away(disk);
    result
}

fn make(folder: &Path, password: &str) -> Result<String, String> {
    if !folder.join("config").exists() {
        return Err(format!("the backup is gone from {}", folder.display()));
    }
    let home = home()?;
    let home = home.to_string_lossy();
    let exclude = |inside: &str| format!("--exclude={home}/{inside}");
    // Only what a computer that lost its power has left behind.
    restic(folder, password, &["unlock"])?;
    let words = [&exclude(".cache"), &exclude(".local/share/Trash"), "--exclude-caches", "--one-file-system"];
    let (_, code) =
        restic(folder, password, &[&["backup", "--tag=undora"], &words[..], &["--", &home]].concat())?;
    let keep = ["--keep-daily=14", "--keep-weekly=8", "--keep-monthly=12", "--group-by=host,paths"];
    let host = fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
    let (host, path) = (format!("--host={}", host.trim()), format!("--path={home}"));
    let own = ["--tag=undora", host.as_str(), path.as_str(), "--prune"];
    restic(folder, password, &[&["forget"], &keep[..], &own[..]].concat())?;
    let file = settings()?.join("backup-time");
    fs::write(&file, output("date", &["+%s"])?).map_err(|error| format!("{}: {error}", file.display()))?;
    Ok(if code == 3 { "done; some files could not be read" } else { "done" }.to_string())
}

struct Backup {
    id: String,
    time: String,
    host: String,
    path: String,
}

fn backups(folder: &Path, password: &str) -> Result<Vec<Backup>, String> {
    let (text, _) = restic(folder, password, &["snapshots", "--json", "--no-lock"])?;
    read_backups(&text)
}

fn read_backups(text: &str) -> Result<Vec<Backup>, String> {
    let all: Value = serde_json::from_str(text).map_err(|error| format!("restic: {error}"))?;
    let mut found: Vec<Backup> = all
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| {
            let word = |name: &str| one[name].as_str().map(str::to_string);
            let path = one["paths"][0].as_str()?.to_string();
            // Down to the second, without the part behind it.
            let time = word("time")?;
            Some(Backup { id: word("short_id")?, time, host: word("hostname")?, path })
        })
        .collect();
    found.sort_by(|one, other| other.time.cmp(&one.time));
    Ok(found)
}

pub fn list() -> Result<String, String> {
    let choice = choice().ok_or("no disk is chosen yet: undora backup use <folder>")?;
    let (folder, disk) = find(&choice)?.ok_or("the disk for the backup is not plugged in")?;
    let result = backups(&folder, &choice.password);
    put_away(disk);
    let lines = result?
        .iter()
        .map(|one| format!("{}  {}  {}:{}", one.id, local_time(&one.time), one.host, one.path))
        .collect::<Vec<_>>();
    Ok(if lines.is_empty() { "there are none yet".to_string() } else { lines.join("\n") })
}

/// Brings a backup, or a part of it, back into a new folder of the home folder.
pub fn restore(id: &str, part: &str) -> Result<PathBuf, String> {
    let choice = choice().ok_or("no disk is chosen yet: undora backup use <folder>")?;
    let (folder, disk) = find(&choice)?.ok_or("the disk for the backup is not plugged in")?;
    let result = bring_back(&folder, &choice.password, id, part);
    put_away(disk);
    result
}

fn bring_back(folder: &Path, password: &str, id: &str, part: &str) -> Result<PathBuf, String> {
    let all = backups(folder, password)?;
    let one = all
        .iter()
        .find(|one| one.id == id)
        .ok_or_else(|| format!("{id} is not one of: undora backup list"))?;
    let ordinary =
        |part: &str| Path::new(part).components().all(|part| matches!(part, std::path::Component::Normal(_)));
    if !ordinary(part) {
        return Err(format!("{part} is not a name in the home folder"));
    }
    let time = output("date", &[&format!("--date={}", one.time), "+%Y-%m-%d %H.%M"])?;
    let name = format!("{} {time}", Word::BackupFolder.say());
    let home = home()?;
    let target = (1..)
        .map(|number| home.join(if number == 1 { name.clone() } else { format!("{name} ({number})") }))
        .find(|path| fs::symlink_metadata(path).is_err())
        .ok_or("there is no free name")?;
    let source = format!("{id}:{}", one.path);
    let (include, place) = (format!("--include=/{}", literal(part)), target.to_string_lossy().into_owned());
    let mut words = vec!["restore", &source, "--no-lock", "--target", &place];
    if !part.is_empty() {
        words.push(&include);
    }
    restic(folder, password, &words)?;
    if target.is_dir() { Ok(target) } else { Err(format!("{part} is not in this backup")) }
}

/// A name for restic, which would take these characters for a pattern.
fn literal(name: &str) -> String {
    name.chars().flat_map(|c| if "*?[]\\".contains(c) { vec!['\\', c] } else { vec![c] }).collect()
}

/// When a disk is plugged in: makes the backup, or asks once whether this disk may hold it.
pub fn plugged_in() -> Result<String, String> {
    let title = Word::Backup.say();
    let Some(choice) = choice() else {
        let file = settings()?.join("backup-asked");
        let asked = fs::read_to_string(&file).unwrap_or_default();
        let new =
            disks()?.into_iter().find(|disk| disk.size >= SMALLEST && !asked.lines().any(|id| id == disk.id));
        let Some(disk) = new else { return Ok(String::new()) };
        fs::create_dir_all(settings()?).map_err(|error| error.to_string())?;
        fs::write(&file, format!("{asked}{}\n", disk.id))
            .map_err(|error| format!("{}: {error}", file.display()))?;
        if dialog::ask(title, &Word::BackupAsk.with(&disk.name), Word::TurnOn.say(), Word::NotNow.say()) {
            set_up(&disk)?;
        }
        return Ok(String::new());
    };
    if !disks()?.iter().any(|disk| disk.id == choice.id) {
        return Ok(String::new());
    }
    // A disk that stays plugged in is seen at every login.
    let last = fs::read_to_string(settings()?.join("backup-time"))
        .ok()
        .and_then(|text| text.trim().parse::<u64>().ok());
    let time = output("date", &["+%s"])?.parse::<u64>().unwrap_or(0);
    if last.is_some_and(|last| time.saturating_sub(last) < 3600) {
        return Ok(String::new());
    }
    now_with_messages();
    Ok(String::new())
}

pub fn now_with_messages() {
    let title = Word::Backup.say();
    dialog::notify(title, Word::BackingUp.say());
    match now() {
        Ok(_) => dialog::notify(title, Word::BackedUp.say()),
        Err(error) => dialog::fail(title, &error),
    }
}

/// Asks for the password and makes the first backup.
fn set_up(disk: &Disk) -> Result<(), String> {
    let title = Word::Backup.say();
    let (place, now) = mount(disk)?;
    let there = place.join(FOLDER).join("config").exists();
    let result = loop {
        let text = if there { Word::BackupThere } else { Word::BackupPassword }.say();
        let Some(password) = dialog::password(title, text, !there) else { break Ok(false) };
        let Some(password) = password else {
            dialog::tell(title, Word::NotTheSame.say());
            continue;
        };
        match choose(&place.to_string_lossy(), &password) {
            Ok(_) => break Ok(true),
            Err(error) if error == Word::WrongPassword.say() => dialog::tell(title, &error),
            Err(error) => break Err(error),
        }
    };
    let result = match result {
        Ok(true) => {
            now_with_messages();
            Ok(())
        }
        other => other.map(|_| ()),
    };
    put_away(now.then(|| disk.clone()));
    result
}

/// The part of the tools window.
pub fn window() -> Result<(), String> {
    let title = Word::Backup.say();
    if !is_on() {
        let disks = disks()?;
        if disks.is_empty() {
            dialog::tell(title, Word::PlugIn.say());
            return Ok(());
        }
        let rows: Vec<_> = disks.iter().map(|disk| vec![disk.id.clone(), disk.name.clone()]).collect();
        let Some(id) = dialog::choose(title, Word::WhichDisk.say(), Word::TurnOn.say(), &[""], &rows) else {
            return Ok(());
        };
        return disks.iter().find(|disk| disk.id == id).map_or(Ok(()), set_up);
    }
    let row = |key: &str, word: Word| vec![key.to_string(), word.say().to_string()];
    let rows = [row("now", Word::BackUpNow), row("restore", Word::FilesBack), row("off", Word::StopBackup)];
    match dialog::choose(title, "", Word::Show.say(), &[""], &rows).as_deref() {
        Some("now") => now_with_messages(),
        Some("restore") => return restore_window(),
        Some("off") if dialog::ask(title, Word::StopBackup.say(), Word::TurnOff.say(), Word::Close.say()) => {
            forget()?;
        }
        _ => {}
    }
    Ok(())
}

fn restore_window() -> Result<(), String> {
    let title = Word::FilesBack.say();
    let choice = choice().ok_or(Word::PlugIn.say())?;
    let (folder, disk) = find(&choice)?.ok_or(Word::PlugIn.say())?;
    let result = (|| {
        let all = backups(&folder, &choice.password)?;
        let rows: Vec<_> =
            all.iter().map(|one| vec![one.id.clone(), local_time(&one.time), one.host.clone()]).collect();
        let Some(id) = dialog::choose(title, "", Word::Show.say(), &[Word::Time.say(), ""], &rows) else {
            return Ok(());
        };
        let Some(one) = all.iter().find(|one| one.id == id) else { return Ok(()) };
        let (text, _) = restic(&folder, &choice.password, &["ls", "--no-lock", "--json", &id, &one.path])?;
        let mut rows = vec![vec!["/".to_string(), Word::Everything.say().to_string()]];
        rows.extend(names(&text, &one.path).into_iter().map(|name| vec![name.clone(), name]));
        let Some(part) = dialog::choose(title, "", Word::BringBack.say(), &[""], &rows) else {
            return Ok(());
        };
        let mut window = dialog::wait(title, &part);
        let result = bring_back(&folder, &choice.password, &id, part.trim_start_matches('/'));
        dialog::done(&mut window);
        let target = result?;
        let name = target.file_name().unwrap_or_default().to_string_lossy().into_owned();
        dialog::notify(title, &Word::BroughtBack.with(&name));
        crate::run::start("thunar", &[&target.to_string_lossy()]).map(|_| ())
    })();
    put_away(disk);
    result
}

/// What is directly in a folder, from the JSON lines of `restic ls`.
fn names(text: &str, folder: &str) -> Vec<String> {
    let entries = text.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok());
    let paths = entries.filter_map(|entry| Some(entry["path"].as_str()?.to_string()));
    let mut names: Vec<String> = paths
        .filter_map(|path| Some(path.strip_prefix(folder)?.strip_prefix('/')?.to_string()))
        .filter(|name| !name.is_empty() && !name.contains('/'))
        .collect();
    // Settings, which few people look for, come last.
    names.sort_by_key(|name| (name.starts_with('.'), name.to_lowercase()));
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_disks_that_can_be_unplugged_count() {
        let text = r#"{"blockdevices":[
            {"path":"/dev/sda1","uuid":"A","label":"Work","fstype":"exfat","size":64000000000,"mountpoints":[null],"hotplug":true},
            {"path":"/dev/sdb1","uuid":"B","label":null,"fstype":"ntfs","size":9000000000,"mountpoints":["/media/a/B C"],"hotplug":false,"subsystems":"block:scsi:usb:pci"},
            {"path":"/dev/sdc1","uuid":"C","label":"live","fstype":"btrfs","size":9000000000,"mountpoints":["/"],"hotplug":true},
            {"path":"/dev/vda2","uuid":"D","label":"in","fstype":"ntfs","size":9000000000,"mountpoints":[null],"hotplug":false,"subsystems":"block:virtio:pci"},
            {"path":"/dev/sdd","uuid":null,"label":null,"fstype":null,"size":1,"mountpoints":[null],"hotplug":true}]}"#;
        let disks = read_disks(text).unwrap();
        assert_eq!(disks.iter().map(|disk| disk.id.as_str()).collect::<Vec<_>>(), ["A", "B"]);
        assert_eq!([disks[0].name.as_str(), disks[1].name.as_str()], ["Work (64.0 GB)", "9.0 GB"]);
        assert_eq!(disks[1].place, Some(PathBuf::from("/media/a/B C")));
    }

    #[test]
    fn a_choice_needs_a_disk_but_no_password() {
        let choice = read_choice("A-1\nUndora backup\n\n").unwrap();
        assert_eq!((choice.id.as_str(), choice.password.as_str()), ("A-1", ""));
        assert_eq!(read_choice("A\nb\n pass word \n").unwrap().password, " pass word ");
        assert_eq!(read_choice(""), None);
    }

    #[test]
    fn the_top_of_a_backup_is_listed() {
        let text = "{\"struct_type\":\"snapshot\"}\n{\"path\":\"/home/a\"}\n{\"path\":\"/home/a/.config\"}\n\
                    {\"path\":\"/home/a/เอกสาร\"}\n{\"path\":\"/home/a/B/c\"}\n{\"path\":\"/home/ab\"}\n{\"path\":\"/home/a/B\"}";
        assert_eq!(names(text, "/home/a"), ["B", "เอกสาร", ".config"]);
        assert_eq!(literal("a[1]*"), "a\\[1\\]\\*");
    }
}
