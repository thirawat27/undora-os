//! Earlier versions of the files in /home, as read-only Btrfs snapshots that a timer makes.
//!
//! Nothing here changes a file of a person: a version comes back under a new name. Only the
//! snapshots that this module made itself are removed when they are old.

use crate::dialog;
use crate::restore;
use crate::run::{self, output};
use crate::words::Word;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use undora_shared::page::{Page, Row, drawing_of};
use undora_shared::readable;

const HOME: &str = "/home";
const COPIES: &str = "/.snapshots/home";
const TIMER: &str = "undora-files.timer";

/// How many are kept: the newest ones, then the last one of so many days and months.
struct Limits {
    newest: usize,
    days: usize,
    months: usize,
}

const ENOUGH_SPACE: Limits = Limits { newest: 24, days: 14, months: 6 };
const LITTLE_SPACE: Limits = Limits { newest: 6, days: 3, months: 0 };

/// Makes a copy, unless nothing has changed since the last one, and removes old ones.
pub fn keep() -> Result<String, String> {
    if output("findmnt", &["-no", "FSROOT", HOME])? != "/@home" {
        return Err("/home is not a subvolume of its own".to_string());
    }
    fs::create_dir_all(COPIES).map_err(|error| format!("{COPIES}: {error}"))?;
    let before = copies()?;
    let now = output("date", &["+%Y-%m-%d_%H.%M.%S"])?;
    // One of a time when the clock was wrong can be later than now.
    let changed = match before.iter().rfind(|copy| **copy <= now) {
        Some(last) => has_changed(&format!("{COPIES}/{last}"))?,
        None => true,
    };
    // Two in one second would have the same name.
    let changed = changed && !before.contains(&now);
    if changed {
        let copy = || output("btrfs", &["subvolume", "snapshot", "-r", HOME, &format!("{COPIES}/{now}")]);
        if let Err(error) = copy() {
            // A full disk has no room for another one before the old ones have gone. They stay when
            // it is anything else, such as a swap file in /home.
            if !error.contains("No space left on device") && !is_almost_full()? {
                return Err(error);
            }
            remove_old(&now, &LITTLE_SPACE)?;
            copy()?;
        }
    }
    remove_old(&now, if is_almost_full()? { &LITTLE_SPACE } else { &ENOUGH_SPACE })?;
    Ok(if changed { format!("kept {now}") } else { "nothing has changed".to_string() })
}

fn remove_old(now: &str, limits: &Limits) -> Result<(), String> {
    for old in to_remove(&copies()?, now, limits) {
        output("btrfs", &["subvolume", "delete", &format!("{COPIES}/{old}")])?;
    }
    Ok(())
}

/// Btrfs counts its changes: what is newer than the copy was written after it.
fn has_changed(copy: &str) -> Result<bool, String> {
    let answer = output("btrfs", &["subvolume", "find-new", copy, "9999999999999"])?;
    let count = answer.rsplit(' ').next().and_then(|word| word.trim().parse::<u64>().ok());
    let count = count.ok_or_else(|| format!("btrfs said: {answer}"))?;
    let new = output("btrfs", &["subvolume", "find-new", HOME, &(count + 1).to_string()])?;
    // A removed or renamed file is no new content, but it moves the marker at the end.
    let marker = new.rsplit(' ').next().and_then(|word| word.trim().parse::<u64>().ok());
    Ok(new.lines().count() > 1 || marker.is_none_or(|marker| marker > count + 1))
}

fn is_almost_full() -> Result<bool, String> {
    let used = output("df", &["--output=pcent", HOME])?;
    let used = used.lines().last().and_then(|line| line.trim().trim_end_matches('%').parse::<u32>().ok());
    Ok(used.is_some_and(|used| used >= 90))
}

/// The names of the copies, oldest first. Their names begin with the date, so they sort by time.
fn copies() -> Result<Vec<String>, String> {
    let Ok(folder) = fs::read_dir(COPIES) else { return Ok(Vec::new()) };
    let names = folder.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned());
    let mut names: Vec<String> = names.filter(|name| is_copy(name)).collect();
    names.sort_unstable();
    Ok(names)
}

/// Whether a name is `2026-12-26_10.00.00`. Anything else in the folder is not ours.
fn is_copy(name: &str) -> bool {
    const SHAPE: &[u8] = b"0000-00-00_00.00.00";
    name.len() == SHAPE.len()
        && name
            .bytes()
            .zip(SHAPE)
            .all(|(c, shape)| if *shape == b'0' { c.is_ascii_digit() } else { c == *shape })
}

/// Copies from a time when the clock was wrong can be later than now. They would take the places of
/// the new ones, so they are counted for themselves.
fn to_remove<'a>(copies: &'a [String], now: &str, limits: &Limits) -> Vec<&'a String> {
    let (past, future) = copies.split_at(copies.partition_point(|copy| copy.as_str() <= now));
    [too_old(past, limits), too_old(future, limits)].concat()
}

fn too_old<'a>(copies: &'a [String], limits: &Limits) -> Vec<&'a String> {
    let newest_first: Vec<&String> = copies.iter().rev().collect();
    let mut kept: Vec<&String> = newest_first.iter().take(limits.newest).copied().collect();
    for (length, count) in [("2026-12-26".len(), limits.days), ("2026-12".len(), limits.months)] {
        let mut last: Vec<&String> = newest_first.clone();
        // The first one of each day is the newest one of it.
        last.dedup_by(|later, first| later[..length] == first[..length]);
        kept.extend(last.into_iter().take(count));
    }
    copies.iter().filter(|copy| !kept.contains(copy)).collect()
}

pub fn is_on() -> bool {
    run::output("systemctl", &["is-enabled", TIMER]).is_ok()
}

pub fn turn(on: bool) -> Result<String, String> {
    let verb = if on { "enable" } else { "disable" };
    output("systemctl", &[verb, "--now", TIMER])?;
    Ok(if on {
        "Earlier versions of files are kept from now on."
    } else {
        "No new versions are kept. Those that are there stay: undora files list"
    }
    .to_string())
}

pub fn list() -> Result<String, String> {
    let copies = copies()?;
    let lines = copies.iter().rev().map(|copy| format!("{COPIES}/{copy}"));
    Ok(if copies.is_empty() {
        "there are none yet".to_string()
    } else {
        lines.collect::<Vec<_>>().join("\n")
    })
}

/// A file or a folder as it was.
struct Version {
    copy: String,
    path: PathBuf,
    /// Seconds since 1970, of the last change.
    changed: i64,
    size: u64,
    is_folder: bool,
}

/// What a file was like, newest first; each content is there once.
fn versions(path: &Path) -> Result<Vec<Version>, String> {
    let inside = path.strip_prefix(HOME).map_err(|_| format!("{} is not in {HOME}", path.display()))?;
    let state =
        |path: &Path| fs::symlink_metadata(path).ok().map(|data| (data.mtime(), data.len(), data.is_dir()));
    let mut known = state(path);
    let mut found = Vec::new();
    for copy in copies()?.into_iter().rev() {
        let path = Path::new(COPIES).join(&copy).join(inside);
        let there = state(&path);
        let Some((changed, size, is_folder)) = there else { continue };
        // A folder does not know when something deep inside of it has changed.
        if there == known && !is_folder {
            continue;
        }
        known = there;
        found.push(Version { copy, path, changed, size, is_folder });
    }
    Ok(found)
}

/// Puts a version beside the present file, under a name that is free.
pub fn bring_back(path: &str, copy: &str) -> Result<PathBuf, String> {
    if !is_copy(copy) {
        return Err(format!("{copy} is not one of: undora files list"));
    }
    let path = std::path::absolute(path).map_err(|error| format!("{path}: {error}"))?;
    let inside = path.strip_prefix(HOME).map_err(|_| format!("{} is not in {HOME}", path.display()))?;
    let source = Path::new(COPIES).join(copy).join(inside);
    let data = fs::symlink_metadata(&source).map_err(|error| format!("{}: {error}", source.display()))?;
    let target = free_name(&path, &copy[..16].replace('_', " "), data.is_dir());
    let folder = path.parent().unwrap_or(Path::new(HOME));
    fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    copy_whole(&source, &target)?;
    Ok(target)
}

/// Copies to a name that nothing has. Whatever goes wrong, such as a full disk, nothing stands there that
/// looks like the whole.
fn copy_whole(from: &Path, to: &Path) -> Result<(), String> {
    let unready = to.with_file_name(format!(".undora-{}.part", std::process::id()));
    let (source, part) = (from.to_string_lossy(), unready.to_string_lossy());
    // One that an earlier try could not take away.
    output("rm", &["-rf", "--", &part])?;
    let done = output("cp", &["-a", "--reflink=auto", "-T", "--", &source, &part])
        .and_then(|_| restore::rename_new(&part, &to.to_string_lossy()));
    if done.is_err() {
        let _ = output("rm", &["-rf", "--", &part]);
    }
    done
}

/// `letter (2026-12-26 10.00).txt`, or with a number if that is taken.
fn free_name(path: &Path, time: &str, is_folder: bool) -> PathBuf {
    let name = |part: Option<&std::ffi::OsStr>| part.map(|part| part.to_string_lossy().into_owned());
    let end = name(path.extension()).filter(|_| !is_folder).map_or(String::new(), |end| format!(".{end}"));
    let whole = name(path.file_name()).unwrap_or_default();
    let start = whole.strip_suffix(&end).unwrap_or(&whole);
    (1..)
        .map(|number| {
            let number = if number == 1 { String::new() } else { format!(" {number}") };
            path.with_file_name(format!("{start} ({time}{number}){end}"))
        })
        .find(|path| fs::symlink_metadata(path).is_err())
        .unwrap_or_else(|| path.to_path_buf())
}

/// The window behind "Earlier versions" in the file manager.
pub fn window(path: &str) -> Result<String, String> {
    let title = Word::Versions.say();
    let path = std::path::absolute(path).map_err(|error| format!("{path}: {error}"))?;
    let name = path.file_name().map_or("/home".into(), |name| name.to_string_lossy());
    let versions = versions(&path)?;
    let Some(first) = versions.first() else {
        dialog::tell(title, &Word::NoVersion.with(&name));
        return Ok(String::new());
    };
    let page = page(&path, &versions, first.is_folder);
    let Some(answer) = dialog::choose(page) else { return Ok(String::new()) };
    let Some(version) = versions.iter().find(|version| answer.rows.contains(&version.copy)) else {
        return Ok(String::new());
    };
    if version.is_folder {
        run::start_alone("thunar", &[&version.path.to_string_lossy()])?;
    } else if answer.button == "show" {
        run::start_alone("xdg-open", &[&version.path.to_string_lossy()])?;
    } else {
        match bring_back(&path.to_string_lossy(), &version.copy) {
            Ok(target) => {
                let name = target.file_name().unwrap_or_default().to_string_lossy().into_owned();
                dialog::notify(title, &Word::BroughtBack.with(&name));
            }
            Err(error) => dialog::fail(title, &error),
        }
    }
    Ok(String::new())
}

fn page(path: &Path, versions: &[Version], is_folder: bool) -> Page {
    let name = path.file_name().map_or("/home".into(), |name| name.to_string_lossy());
    let icon = if is_folder { "folder" } else { drawing_of(&name) };
    // The time of a folder says little; that of the copy says how old its contents are.
    let time = |version: &Version| {
        if is_folder { time_of(&version.copy) } else { format!("@{}", version.changed) }
    };
    let rows = versions.iter().zip(days(versions.iter().map(time))).map(|(version, (day, time))| Row {
        value: if is_folder { String::new() } else { readable(version.size) },
        group: day,
        file: if is_folder { String::new() } else { version.path.to_string_lossy().into_owned() },
        ..Row::new(&version.copy, "", &time)
    });
    let button = if is_folder { Word::Show } else { Word::BringBack };
    let show = ("show".to_string(), Word::Show.say().to_string());
    Page {
        title: name.to_string(),
        icon: icon.to_string(),
        rows: rows.collect(),
        yes: button.say().to_string(),
        more: if is_folder { Vec::new() } else { vec![show] },
        beside: if is_folder { String::new() } else { path.to_string_lossy().into_owned() },
        ..dialog::page(Word::Versions.say(), Word::ChooseVersion.say())
    }
}

/// When a copy was made, as `date` reads it.
fn time_of(copy: &str) -> String {
    copy.replacen('_', " ", 1).replace('.', ":")
}

/// When the last copy was made.
pub fn newest() -> Option<String> {
    Some(local_time(&time_of(copies().ok()?.last()?)))
}

/// The time of day, as people in the language of the session write it.
pub fn clock_now() -> String {
    run::output_for_person("date", &["+%H:%M"]).unwrap_or_default()
}

/// Each time as a heading for its day and the time of that day.
pub fn days(times: impl Iterator<Item = String>) -> Vec<(String, String)> {
    let now = ["today", "yesterday"].map(str::to_string);
    // One program for all of them, so that midnight cannot come in between.
    let mut lines = printed(now.into_iter().chain(times), "+%F\t%A %x\t%H:%M").into_iter().map(|line| {
        let mut parts = line.split('\t').map(str::to_string);
        std::array::from_fn::<String, 3, _>(|_| parts.next().unwrap_or_default())
    });
    let mut next_day = || lines.next().unwrap_or_default()[0].clone();
    let (today, yesterday) = (next_day(), next_day());
    let named = lines.map(|[day, name, time]| {
        let name = match () {
            () if day == today => Word::Today.say().to_string(),
            () if day == yesterday => Word::Yesterday.say().to_string(),
            () => name,
        };
        (name, time)
    });
    named.collect()
}

/// A time as people in the language of the session write it.
pub fn local_time(time: &str) -> String {
    one_time(time, LOCAL_TIME)
}

fn one_time(time: &str, form: &str) -> String {
    run::output_for_person("date", &[&format!("--date={time}"), form]).unwrap_or(time.to_string())
}

const LOCAL_TIME: &str = "+%x %H:%M";

/// The same for a whole list.
pub fn local_times<T: AsRef<str>>(times: impl Iterator<Item = T>) -> Vec<String> {
    printed(times, LOCAL_TIME)
}

/// The seconds since 1970 of many times, whatever place their clocks belong to.
pub fn moments<T: AsRef<str>>(times: impl Iterator<Item = T>) -> Vec<u64> {
    printed(times, "+%s").iter().map(|time| time.parse().unwrap_or(0)).collect()
}

/// Prints many times with one program.
fn printed<T: AsRef<str>>(times: impl Iterator<Item = T>, form: &str) -> Vec<String> {
    let times: Vec<T> = times.collect();
    let lines: String = times.iter().map(|time| format!("{}\n", time.as_ref())).collect();
    let printed = run::give("date", &["--file=-", form], lines.as_bytes());
    let printed =
        printed.map_or(String::new(), |output| String::from_utf8_lossy(&output.stdout).into_owned());
    // It leaves out what is no time, and then the lines do not belong to the times any more.
    if printed.lines().count() == times.len() {
        printed.lines().map(str::to_string).collect()
    } else {
        times.iter().map(|time| one_time(time.as_ref(), form)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_earlier_version_comes_whole_or_not_at_all() {
        let folder = std::env::temp_dir().join(format!("undora-version-{}", std::process::id()));
        fs::create_dir_all(folder.join("from")).unwrap();
        fs::write(folder.join("from/a"), "one").unwrap();
        copy_whole(&folder.join("from"), &folder.join("to")).unwrap();
        assert_eq!(fs::read_to_string(folder.join("to/a")).unwrap(), "one");
        // The name was taken meanwhile, or there is nothing to copy.
        fs::write(folder.join("taken"), "mine").unwrap();
        assert!(copy_whole(&folder.join("from/a"), &folder.join("taken")).is_err());
        assert_eq!(fs::read_to_string(folder.join("taken")).unwrap(), "mine");
        assert!(copy_whole(&folder.join("none"), &folder.join("new")).is_err());
        let mut names: Vec<_> = fs::read_dir(&folder).unwrap().flatten().map(|it| it.file_name()).collect();
        names.sort();
        assert_eq!(names, ["from", "taken", "to"]);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn only_old_copies_go() {
        // Every hour for 40 days.
        let mut copies = Vec::new();
        for (month, days) in [("2026-11", 30), ("2026-12", 10)] {
            for day in 1..=days {
                copies.extend((0..24).map(|hour| format!("{month}-{day:02}_{hour:02}.00.00")));
            }
        }
        let old = too_old(&copies, &ENOUGH_SPACE);
        let kept: Vec<&String> = copies.iter().filter(|copy| !old.contains(copy)).collect();
        // 24 of the last day, the last one of 13 days before it; that of November is one of them.
        assert_eq!(kept.len(), 24 + 13);
        assert_eq!(*kept[0], "2026-11-27_23.00.00");
        assert!(kept.contains(&&"2026-11-30_23.00.00".to_string()));
        assert_eq!(too_old(&copies[..20], &ENOUGH_SPACE).len(), 0);
        assert_eq!(copies.len() - too_old(&copies, &LITTLE_SPACE).len(), 6 + 2);
        assert_eq!(too_old(&[], &LITTLE_SPACE).len(), 0);
    }

    #[test]
    fn copies_of_the_future_do_not_push_out_new_ones() {
        let day = |day: &str| (0..24).map(|hour| format!("{day}_{hour:02}.00.00")).collect::<Vec<_>>();
        let copies = [day("2026-12-26"), day("2031-01-01"), day("2031-01-02")].concat();
        let old = to_remove(&copies, "2026-12-26_23.00.00", &ENOUGH_SPACE);
        assert!(old.iter().all(|copy| copy.starts_with("2031-01-01")), "{old:?}");
        assert_eq!(old.len(), 23);
    }

    #[test]
    fn a_list_of_times_is_read_at_once() {
        let times = ["2026-12-26 13:37", "@0", "2026-12-26T10:00:00.123456789+07:00"];
        assert_eq!(local_times(times.iter()), times.map(local_time));
        let wrong = local_times(["2026-12-26 13:37", "nonsense"].iter());
        assert_eq!(wrong, [local_time("2026-12-26 13:37"), "nonsense".to_string()]);
    }

    #[test]
    fn times_stand_below_their_day() {
        let days =
            days(["today 13:37", "yesterday 00:00", "2020-02-03 04:05"].map(str::to_string).into_iter());
        assert_eq!(days[0], (Word::Today.say().to_string(), "13:37".to_string()));
        assert_eq!(days[1], (Word::Yesterday.say().to_string(), "00:00".to_string()));
        assert!(days[2].0.contains("20") && days[2].1 == "04:05", "{:?}", days[2]);
        assert_eq!(super::days(std::iter::empty()), []);
    }

    #[test]
    fn a_version_of_a_file_can_be_compared_and_one_of_a_folder_opened() {
        let version = |is_folder| Version {
            copy: "2026-12-26_10.00.00".to_string(),
            path: PathBuf::from("/copy/a.pdf"),
            changed: 0,
            size: 2000,
            is_folder,
        };
        let file = page(Path::new("/home/a.pdf"), &[version(false)], false);
        assert_eq!(
            (&*file.icon, &*file.beside, &*file.rows[0].file),
            ("file-pdf", "/home/a.pdf", "/copy/a.pdf")
        );
        assert_eq!((file.more.len(), &*file.rows[0].id), (1, "2026-12-26_10.00.00"));
        let folder = page(Path::new("/home/a"), &[version(true)], true);
        assert_eq!((&*folder.icon, &*folder.beside, &*folder.rows[0].file), ("folder", "", ""));
        assert_eq!((folder.more.len(), &*folder.rows[0].name), (0, "10:00"));
    }

    #[test]
    fn other_folders_are_not_ours() {
        assert!(is_copy("2026-12-26_10.00.00"));
        for name in
            ["", "1", "2026-12-26", "2026-12-26_10.00.0x", "../../../../etc/abc", "2026-12-26_10.00.00a"]
        {
            assert!(!is_copy(name), "{name}");
        }
    }

    #[test]
    fn a_version_never_takes_the_place_of_a_file() {
        let folder = std::env::temp_dir().join(format!("undora-files-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let name = |name: &str, is_folder| {
            let path = free_name(&folder.join(name), "2026-12-26 10.00", is_folder);
            path.file_name().unwrap().to_string_lossy().into_owned()
        };
        assert_eq!(name("จดหมาย.txt", false), "จดหมาย (2026-12-26 10.00).txt");
        fs::write(folder.join("จดหมาย (2026-12-26 10.00).txt"), "").unwrap();
        assert_eq!(name("จดหมาย.txt", false), "จดหมาย (2026-12-26 10.00 2).txt");
        assert_eq!(
            [name(".bashrc", false), name("a.b", true)],
            [".bashrc (2026-12-26 10.00)", "a.b (2026-12-26 10.00)"]
        );
        fs::remove_dir_all(folder).unwrap();
    }
}
