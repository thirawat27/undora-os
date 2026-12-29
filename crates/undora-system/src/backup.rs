//! A backup of the home folder on another disk, made by restic whenever that disk is plugged in.
//!
//! The disk keeps its format and everything that is on it: the backup is one folder there. Files
//! come back into a new folder, so nothing of a person is written over.

use crate::dialog;
use crate::disk::{self, Place};
use crate::files::{days, local_times, moments};
use crate::run::{home, now as seconds, output, start_alone};
use crate::words::Word;
use serde_json::Value;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use undora_shared::page::{Page, Row, drawing_of};
use undora_shared::readable;

const FOLDER: &str = "Undora backup";
/// Smaller sticks are not asked about: they hardly hold a home folder.
const SMALLEST: u64 = 8_000_000_000;
/// A disk that stays plugged in is seen at every login. It gets no new backup before this time, in
/// seconds.
const PAUSE: u64 = 3600;
/// The mark of our backups. Those in part have one of their own, so that they never take the place of a whole
/// one of the same day, which can have the only copy of a file that cannot be read any more.
const WHOLE: &str = "undora";
const IN_PART: &str = "undora-part";
/// Until it is known which of the two it is.
const NEW: &str = "undora-new";

/// A partition of a disk that can be unplugged.
#[derive(Clone, Debug, PartialEq)]
struct Disk {
    path: String,
    id: String,
    name: String,
    size: u64,
    place: Option<PathBuf>,
}

/// How much of the files a backup has.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Made {
    Whole,
    /// Some files could not be read.
    InPart,
}

impl Made {
    pub fn say(self) -> &'static str {
        match self {
            Self::Whole => "done",
            Self::InPart => "done; some files could not be read",
        }
    }
}

/// Why restic did not work. Only a wrong password is worth another try.
#[derive(Debug, PartialEq)]
enum Trouble {
    Password,
    Other(String),
}

impl From<String> for Trouble {
    fn from(error: String) -> Self {
        Self::Other(error)
    }
}

impl From<Trouble> for String {
    fn from(trouble: Trouble) -> Self {
        match trouble {
            Trouble::Password => Word::WrongPassword.say().to_string(),
            Trouble::Other(error) => error,
        }
    }
}

/// What this person has chosen: the disk, the folder on it, and the password, which may be empty.
#[derive(Clone, Debug, PartialEq)]
struct Choice {
    id: String,
    folder: PathBuf,
    password: String,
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
    // Else the new name can be on the disk before what is in it, and the power goes in between.
    file.sync_all().map_err(fail)?;
    fs::rename(unready, folder.join("backup")).map_err(fail)
}

pub fn is_on() -> bool {
    choice().is_some()
}

/// Whether nobody can read the backup without a password. `None` is no backup at all.
pub fn has_password() -> Option<bool> {
    choice().map(|choice| !choice.password.is_empty())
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
        let places = disk["mountpoints"].as_array().into_iter().flatten().filter_map(Value::as_str);
        let places: Vec<&str> = places.collect();
        // A disk that holds this system can be on USB too. Its parts are in no order.
        if places.iter().any(|place| ["/", "/efi", "/home"].contains(place)) {
            return None;
        }
        let place = places.first().map(PathBuf::from);
        let size = disk["size"].as_u64().unwrap_or(0);
        let label = word(disk, "label");
        let name = if label.is_empty() { readable(size) } else { format!("{label} ({})", readable(size)) };
        Some(Disk { path: word(disk, "path"), id, name, size, place })
    });
    Ok(found.collect())
}

fn mount(disk: &Disk) -> Result<Place, String> {
    match &disk.place {
        Some(place) => Ok(Place::there(place)),
        None => Place::mount(&disk.path, &["--no-user-interaction"]),
    }
}

/// The folder of the chosen disk, if it is plugged in.
fn find(choice: &Choice) -> Result<Option<Place>, String> {
    if let Some(place) = disk::target(&format!("UUID={}", choice.id))? {
        return Ok(Some(Place::there(place.join(&choice.folder))));
    }
    let Some(disk) = disks()?.into_iter().find(|disk| disk.id == choice.id) else { return Ok(None) };
    Ok(Some(mount(&disk)?.join(&choice.folder)))
}

/// What was chosen, and its folder, for a command.
fn open() -> Result<(Choice, Place), String> {
    let choice = choice().ok_or("no disk is chosen yet: undora backup use <folder>")?;
    let place = find(&choice)?.ok_or("the disk for the backup is not plugged in")?;
    Ok((choice, place))
}

/// Runs restic. The password goes through the environment, which other people cannot read.
fn restic(folder: &Path, password: &str, words: &[&str]) -> Result<(String, Made), Trouble> {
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
    match meaning(output.status.code()) {
        Ok(made) => Ok((String::from_utf8_lossy(&output.stdout).into_owned(), made)),
        Err(Trouble::Other(error)) if error.is_empty() => {
            Err(Trouble::Other(cause(&String::from_utf8_lossy(&output.stderr))))
        }
        Err(trouble) => Err(trouble),
    }
}

/// What a program says when a disk is full.
const FULL: &str = "no space left";

/// The line that says why. restic writes one for every try, and the last one often names only what followed.
fn cause(said: &str) -> String {
    const CAUSES: [&str; 3] = ["no such device", "input/output error", FULL];
    let is_cause = |line: &&str| CAUSES.iter().any(|cause| line.contains(cause));
    let end = || said.lines().rfind(|line| line.starts_with("Fatal:"));
    said.lines().find(is_cause).or_else(end).unwrap_or(said).trim().to_string()
}

/// How restic has ended, by its number. An empty error is one that it explains itself.
fn meaning(code: Option<i32>) -> Result<Made, Trouble> {
    match code {
        Some(0) => Ok(Made::Whole),
        Some(3) => Ok(Made::InPart),
        Some(11) => Err(Trouble::Other("another backup is running".to_string())),
        Some(12) => Err(Trouble::Password),
        _ => Err(Trouble::Other(String::new())),
    }
}

/// Chooses a folder of a mounted disk. An earlier backup there is used on, if the password fits.
pub fn choose(folder: &str, password: &str) -> Result<String, String> {
    take(folder, password).map_err(String::from)
}

fn take(folder: &str, password: &str) -> Result<String, Trouble> {
    let place = fs::canonicalize(folder).map_err(|error| format!("{folder}: {error}"))?;
    let text = place.to_string_lossy();
    let all = output("findmnt", &["--json", "--output", "UUID,TARGET", "--target", &text])?;
    let word = |name: &str| disk::field(&all, name).map(Option::unwrap_or_default);
    let (id, target) = (word("uuid")?, word("target")?);
    if id.is_empty() || output("findmnt", &["-no", "UUID", "--target", &home()?.to_string_lossy()])? == id {
        return Err("this is the disk of your files; a backup belongs on another one".to_string().into());
    }
    if password.contains('\n') {
        return Err("a password is one line".to_string().into());
    }
    // The choice is kept in lines.
    if text.contains('\n') {
        return Err(format!("{text:?}: the name of the folder is more than one line").into());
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
pub fn now() -> Result<Made, String> {
    let (choice, place) = open()?;
    let result = make(&place.path, &choice.password);
    let _ = output("sync", &["-f", &place.path.to_string_lossy()]);
    result
}

fn make(folder: &Path, password: &str) -> Result<Made, String> {
    if !folder.join("config").exists() {
        return Err(format!("the backup is gone from {}", folder.display()));
    }
    let home = home()?;
    let home = home.to_string_lossy();
    let exclude = |inside: &str| format!("--exclude={home}/{inside}");
    // Only what a computer that lost its power has left behind.
    restic(folder, password, &["unlock"])?;
    let words = [&exclude(".cache"), &exclude(".local/share/Trash"), "--exclude-caches", "--one-file-system"];
    let host = fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
    let (host, path) = (format!("--host={}", host.trim()), format!("--path={home}"));
    let own = [host.as_str(), path.as_str(), "--tag", WHOLE];
    let back_up =
        || restic(folder, password, &[&["backup", "--tag", NEW], &words[..], &["--", &home]].concat());
    let name = |mark| restic(folder, password, &["tag", "--set", mark, &host, &path, "--tag", NEW]);
    // One that was cut off before it had its mark. Nobody knows whether it is whole.
    name(IN_PART)?;
    let made = match back_up() {
        // Old ones go only after a new one. If that has failed the last time, or this try has left something
        // behind, there can be room now. What the rules keep stays, also if there is no new backup then.
        Err(Trouble::Other(error)) if error.contains(FULL) => {
            // Without room even for that, the first error says what is wrong.
            tidy_up(folder, password, &own, &["--max-repack-size=0"]).map_err(|_| error)?;
            back_up()?.1
        }
        result => result?.1,
    };
    name(if made == Made::InPart { IN_PART } else { WHOLE })?;
    let file = settings()?.join("backup-time");
    fs::write(&file, seconds().to_string()).map_err(|error| format!("{}: {error}", file.display()))?;
    // The new backup is there, whatever becomes of the old ones.
    if let Err(trouble) = tidy_up(folder, password, &own, &[]) {
        eprintln!("undora: old backups stay: {}", String::from(trouble));
    }
    Ok(made)
}

/// Takes away what is too old, of the whole backups and of those in part, each for itself.
fn tidy_up(folder: &Path, password: &str, own: &[&str], more: &[&str]) -> Result<(), Trouble> {
    let keep = ["forget", "--prune", "--keep-daily=14", "--keep-weekly=8", "--keep-monthly=12"];
    let each = ["--tag", IN_PART, "--group-by=host,paths,tags"];
    restic(folder, password, &[&keep[..], own, &each[..], more].concat()).map(|_| ())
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
    let found: Vec<Backup> = all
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
    // Each has the time of the place where it was made, so the texts do not tell what came first.
    let times = moments(found.iter().map(|one| one.time.as_str()));
    let mut all: Vec<_> = times.into_iter().zip(found).collect();
    all.sort_by_key(|(time, _)| std::cmp::Reverse(*time));
    Ok(all.into_iter().map(|(_, one)| one).collect())
}

pub fn list() -> Result<String, String> {
    let (choice, place) = open()?;
    let all = backups(&place.path, &choice.password)?;
    let times = local_times(all.iter().map(|one| one.time.as_str()));
    let lines = all.iter().zip(times);
    let lines: Vec<String> =
        lines.map(|(one, time)| format!("{}  {time}  {}:{}", one.id, one.host, one.path)).collect();
    Ok(if lines.is_empty() { "there are none yet".to_string() } else { lines.join("\n") })
}

/// Brings a backup, or a part of it, back into a new folder of the home folder.
pub fn restore(id: &str, part: &str) -> Result<PathBuf, String> {
    let (choice, place) = open()?;
    bring_back(&place.path, &choice.password, id, part)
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
    if target.join(part).symlink_metadata().is_ok() {
        return Ok(target);
    }
    // restic makes the folder also when it finds nothing to put there.
    let _ = fs::remove_dir(&target);
    Err(format!("{part} is not in this backup"))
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
    let last = fs::read_to_string(settings()?.join("backup-time"));
    if !is_just_made(&last.unwrap_or_default(), seconds()) {
        now_with_messages();
    }
    Ok(String::new())
}

/// Whether the last backup is only a moment old. One in the future is from a clock that was wrong.
fn is_just_made(last: &str, now: u64) -> bool {
    let last = last.trim().parse::<u64>().ok();
    last.and_then(|last| now.checked_sub(last)).is_some_and(|passed| passed < PAUSE)
}

pub fn now_with_messages() {
    let title = Word::Backup.say();
    dialog::notify(title, Word::BackingUp.say());
    match now() {
        Ok(Made::Whole) => dialog::notify(title, Word::BackedUp.say()),
        Ok(Made::InPart) => dialog::notify(title, Word::BackedUpPart.say()),
        Err(error) => dialog::fail(title, &error),
    }
}

/// Asks for the password and makes the first backup.
fn set_up(disk: &Disk) -> Result<(), String> {
    let title = Word::Backup.say();
    let place = mount(disk)?;
    let there = place.path.join(FOLDER).join("config").exists();
    let mut wrong = "";
    loop {
        let password = if there {
            dialog::password(title, Word::BackupThere.say(), wrong)
        } else {
            dialog::new_password(title, Word::BackupPassword.say(), true)
        };
        let Some(password) = password else { return Ok(()) };
        match take(&place.path.to_string_lossy(), &password) {
            Ok(_) => break,
            Err(Trouble::Password) if there => wrong = Word::WrongPassword.say(),
            Err(trouble) => return Err(trouble.into()),
        }
    }
    now_with_messages();
    Ok(())
}

/// The part of the tools window. Tells whether it opened the folder with the files that came back.
pub fn window() -> Result<bool, String> {
    let title = Word::Backup.say();
    if !is_on() {
        let disks = disks()?;
        if disks.is_empty() {
            dialog::tell(title, Word::PlugIn.say());
            return Ok(false);
        }
        let rows = disks.iter().map(|disk| Row::new(&disk.id, "usb", &disk.name)).collect();
        let yes = Word::TurnOn.say().to_string();
        let page = Page { rows, yes, ..dialog::page(title, Word::WhichDisk.say()) };
        let Some(answer) = dialog::choose(page) else { return Ok(false) };
        if let Some(disk) = disks.iter().find(|disk| answer.rows.contains(&disk.id)) {
            set_up(disk)?;
        }
        return Ok(false);
    }
    let row = |id: &str, icon: &str, word: Word| Row::new(id, icon, word.say());
    let rows = vec![
        row("now", "backup", Word::BackUpNow),
        row("restore", "recent", Word::FilesBack),
        row("off", "trash", Word::StopBackup),
    ];
    match dialog::menu(title, Word::Show.say(), rows).as_deref() {
        Some("now") => now_with_messages(),
        Some("restore") => return restore_window(),
        Some("off")
            if dialog::ask(title, Word::StopBackupAsk.say(), Word::TurnOff.say(), Word::NotNow.say()) =>
        {
            forget()?;
        }
        _ => {}
    }
    Ok(false)
}

fn restore_window() -> Result<bool, String> {
    let title = Word::FilesBack.say();
    let choice = choice().ok_or(Word::PlugIn.say())?;
    let place = find(&choice)?.ok_or(Word::PlugIn.say())?;
    let all = backups(&place.path, &choice.password)?;
    let rows = all.iter().zip(days(all.iter().map(|one| one.time.clone()))).map(|(one, (day, time))| Row {
        value: one.host.clone(),
        group: day,
        ..Row::new(&one.id, "backup", &time)
    });
    let page =
        |rows: Vec<Row>, yes: Word| Page { rows, yes: yes.say().to_string(), ..dialog::page(title, "") };
    let rows: Vec<Row> = rows.collect();
    // Without a choice of what to bring back the list of all backups comes again.
    let (one, part) = loop {
        let Some(answer) = dialog::choose(page(rows.clone(), Word::Show)) else { return Ok(false) };
        let Some(one) = all.iter().find(|one| answer.rows.contains(&one.id)) else { return Ok(false) };
        let (text, _) =
            restic(&place.path, &choice.password, &["ls", "--no-lock", "--json", &one.id, &one.path])?;
        let mut files = vec![Row::new("/", "home", Word::Everything.say())];
        files.extend(names(&text, &one.path).into_iter().map(|(name, is_folder)| {
            Row::new(&name, if is_folder { "folder" } else { drawing_of(&name) }, &name)
        }));
        let answer = dialog::choose(page(files, Word::BringBack));
        if let Some(part) = answer.and_then(|answer| answer.rows.into_iter().next()) {
            break (one, part);
        }
    };
    let mut window = dialog::wait(title, &part);
    let result = bring_back(&place.path, &choice.password, &one.id, part.trim_start_matches('/'));
    dialog::done(&mut window);
    let target = result?;
    let name = target.file_name().unwrap_or_default().to_string_lossy().into_owned();
    dialog::notify(title, &Word::BroughtBack.with(&name));
    start_alone("thunar", &[&target.to_string_lossy()]).map(|()| true)
}

/// What is directly in a folder, and whether it is one, from the JSON lines of `restic ls`.
fn names(text: &str, folder: &str) -> Vec<(String, bool)> {
    let entries = text.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok());
    let mut names: Vec<(String, bool)> = entries
        .filter_map(|entry| {
            let name = entry["path"].as_str()?.strip_prefix(folder)?.strip_prefix('/')?;
            Some((name.to_string(), entry["type"] == "dir"))
        })
        .filter(|(name, _)| !name.is_empty() && !name.contains('/'))
        .collect();
    // Settings, which few people look for, come last.
    names.sort_by_key(|(name, _)| (name.starts_with('.'), name.to_lowercase()));
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cause_is_told_and_not_every_try() {
        let end = "Fatal: unable to save snapshot: open /media/a/b: no such file or directory";
        let first = "Save(<data/a7>) returned error, retrying after 1s: sync /media/a/b: no such device";
        assert_eq!(cause(&format!("{first}\nSave(<data/a7>) failed\n{end}\n")), first);
        assert_eq!(cause(&format!("Save(<data/a7>) failed\n{end}\n")), end);
        assert_eq!(cause("something else\nof two lines\n"), "something else\nof two lines");
    }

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
    fn the_newest_backup_comes_first_wherever_it_was_made() {
        let one = |id: &str, time: &str| {
            format!(r#"{{"short_id":"{id}","time":"{time}","hostname":"h","paths":["/home/a"]}}"#)
        };
        let old = one("old", "2026-12-29T10:00:00.123456789+07:00");
        let new = one("new", "2026-12-29T05:00:00.5Z");
        let all = read_backups(&format!("[{old},{new}]")).unwrap();
        assert_eq!(all.iter().map(|one| one.id.as_str()).collect::<Vec<_>>(), ["new", "old"]);
    }

    #[test]
    fn a_clock_that_was_wrong_stops_no_backup() {
        assert!(is_just_made("1000\n", 1000) && is_just_made("1000", 1000 + PAUSE - 1));
        assert!(!is_just_made("1000", 1000 + PAUSE) && !is_just_made("", 1000));
        assert!(!is_just_made("99999999999", 1000), "the last one is in the future");
    }

    #[test]
    fn a_backup_in_part_is_not_a_whole_one() {
        assert_eq!([meaning(Some(0)), meaning(Some(3))], [Ok(Made::Whole), Ok(Made::InPart)]);
        assert_eq!(meaning(Some(12)), Err(Trouble::Password));
        assert!(meaning(Some(1)).is_err() && meaning(None).is_err());
    }

    #[test]
    fn the_top_of_a_backup_is_listed() {
        let text = "{\"struct_type\":\"snapshot\"}\n{\"path\":\"/home/a\"}\n{\"path\":\"/home/a/.config\",\"type\":\"dir\"}\n\
                    {\"path\":\"/home/a/เอกสาร\"}\n{\"path\":\"/home/a/B/c\"}\n{\"path\":\"/home/ab\"}\n{\"path\":\"/home/a/B\",\"type\":\"dir\"}";
        let names = names(text, "/home/a");
        let names: Vec<_> = names.iter().map(|(name, is_folder)| (&**name, *is_folder)).collect();
        assert_eq!(names, [("B", true), ("เอกสาร", false), (".config", true)]);
        assert_eq!(literal("a[1]*"), "a\\[1\\]\\*");
    }
}
