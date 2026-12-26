//! Earlier versions of the files in /home, as read-only Btrfs snapshots that a timer makes.
//!
//! Nothing here changes a file of a person: a version comes back under a new name. Only the
//! snapshots that this module made itself are removed when they are old.

use crate::dialog;
use crate::run::{self, output};
use crate::words::Word;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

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
        output("btrfs", &["subvolume", "snapshot", "-r", HOME, &format!("{COPIES}/{now}")])?;
    }
    let limits = if is_almost_full()? { LITTLE_SPACE } else { ENOUGH_SPACE };
    for old in to_remove(&copies()?, &now, &limits) {
        output("btrfs", &["subvolume", "delete", &format!("{COPIES}/{old}")])?;
    }
    Ok(if changed { format!("kept {now}") } else { "nothing has changed".to_string() })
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
    let (from, to) = (source.to_string_lossy(), target.to_string_lossy());
    output("cp", &["-a", "--reflink=auto", "--update=none-fail", "-T", "--", &from, &to])?;
    Ok(target)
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
    let is_folder = first.is_folder;
    let times = versions.iter().map(|version| {
        // The time of a folder says little; that of the copy says how old its contents are.
        if is_folder {
            version.copy.replacen('_', " ", 1).replace('.', ":")
        } else {
            format!("@{}", version.changed)
        }
    });
    let rows: Vec<Vec<String>> = versions
        .iter()
        .zip(local_times(times))
        .map(|(version, time)| {
            let size = if is_folder { String::new() } else { readable(version.size) };
            vec![version.copy.clone(), time, size]
        })
        .collect();
    let button = if is_folder { Word::Show } else { Word::BringBack };
    let columns = [Word::Time.say(), Word::Size.say()];
    let Some(copy) = dialog::choose(title, Word::ChooseVersion.say(), button.say(), &columns, &rows) else {
        return Ok(String::new());
    };
    let Some(version) = versions.iter().find(|version| version.copy == copy) else {
        return Ok(String::new());
    };
    if is_folder {
        run::start_alone("thunar", &[&version.path.to_string_lossy()])?;
    } else {
        match bring_back(&path.to_string_lossy(), &copy) {
            Ok(target) => {
                let name = target.file_name().unwrap_or_default().to_string_lossy().into_owned();
                dialog::notify(title, &Word::BroughtBack.with(&name));
            }
            Err(error) => dialog::fail(title, &error),
        }
    }
    Ok(String::new())
}

/// A time as people in the language of the session write it.
pub fn local_time(time: &str) -> String {
    run::output_for_person("date", &[&format!("--date={time}"), LOCAL_TIME]).unwrap_or(time.to_string())
}

const LOCAL_TIME: &str = "+%x %H:%M";

/// The same for a whole list, with one program for all.
pub fn local_times<T: AsRef<str>>(times: impl Iterator<Item = T>) -> Vec<String> {
    let times: Vec<T> = times.collect();
    let lines: String = times.iter().map(|time| format!("{}\n", time.as_ref())).collect();
    let printed = run::give("date", &["--file=-", LOCAL_TIME], lines.as_bytes());
    let printed =
        printed.map_or(String::new(), |output| String::from_utf8_lossy(&output.stdout).into_owned());
    // It leaves out what is no time, and then the lines do not belong to the times any more.
    if printed.lines().count() == times.len() {
        printed.lines().map(str::to_string).collect()
    } else {
        times.iter().map(|time| local_time(time.as_ref())).collect()
    }
}

pub fn readable(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "kB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1000.0 && unit + 1 < UNITS.len() {
        size /= 1000.0;
        unit += 1;
    }
    if unit == 0 || size >= 100.0 {
        format!("{size:.0} {}", UNITS[unit])
    } else {
        format!("{size:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn sizes_are_readable() {
        assert_eq!([readable(0), readable(999), readable(1500)], ["0 B", "999 B", "1.5 kB"]);
        assert_eq!([readable(250_000_000), readable(u64::MAX)], ["250 MB", "18446744 TB"]);
    }
}
