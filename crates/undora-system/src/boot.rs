//! Updates that cannot break the computer: after a change of packages the next starts are on
//! trial. If none of them reaches the desktop, the boot menu goes on to the restore point
//! from before the change.
//!
//! systemd-boot counts: `undora-6.12+2.conf` has two tries left, `undora-6.12+0-2.conf` has
//! none and goes to the end of the menu. A good start takes the count away again.

use crate::kernels::version_key;
use crate::run::output;
use crate::words::Word;
use crate::{dialog, diary, files, restore};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use undora_shared::page::{Mark, Page, Row};

/// The boot menu.
pub const ENTRIES: &str = "/efi/loader/entries";
const TRIES: u32 = 2;
/// The same for the older kernels beside the newest one.
const TRIES_OF_SPARE: u32 = 1;
/// Written at the start of a restore point that the computer has chosen by itself.
const FALLBACK: &str = "/run/undora-fallback";
/// So long may a start take until the desktop or the login is there.
const PATIENCE: Duration = Duration::from_secs(180);

/// An entry of the boot menu for a kernel of the present system.
#[derive(Debug, PartialEq)]
pub struct Entry {
    pub file: PathBuf,
    pub kernel: String,
    /// How many tries are left, if they are counted.
    pub left: Option<u32>,
}

pub fn entries() -> Result<Vec<Entry>, String> {
    let folder = fs::read_dir(ENTRIES).map_err(|error| format!("{ENTRIES}: {error}"))?;
    Ok(folder
        .flatten()
        .filter_map(|entry| {
            let (kernel, left) = parse(&entry.file_name().to_string_lossy())?;
            Some(Entry { file: entry.path(), kernel, left })
        })
        .collect())
}

/// The kernel and the count in a name such as `undora-6.12.57+deb13-amd64+1-1.conf`. A kernel of
/// Debian has a plus in its own name.
fn parse(name: &str) -> Option<(String, Option<u32>)> {
    let name = name.strip_prefix("undora-")?.strip_suffix(".conf")?;
    if name.starts_with("restore-") {
        return None;
    }
    let count = name.rsplit_once('+').and_then(|(kernel, count)| {
        let (left, done) = count.split_once('-').unwrap_or((count, "0"));
        Some((kernel, left.parse().ok()?, done.parse::<u32>().ok()?))
    });
    Some(match count {
        Some((kernel, left, _)) => (kernel.to_string(), Some(left)),
        None => (name.to_string(), None),
    })
}

/// Whether the system has changed since its last good start, so that nobody knows yet if it starts.
pub fn is_on_trial() -> Result<bool, String> {
    Ok(is_counted(&entries()?, &output("uname", &["-r"])?))
}

/// The other kernels keep their count after a good start.
fn is_counted(entries: &[Entry], running: &str) -> bool {
    let has_own = entries.iter().any(|entry| entry.kernel == running);
    entries.iter().any(|entry| entry.left.is_some() && (!has_own || entry.kernel == running))
}

/// After a change of packages: the next starts are on trial, if there is something to go back to.
pub fn after_change() -> Result<(), String> {
    if restore::running()?.is_some()
        || !restore::list()?.iter().any(|point| point.automatic && point.is_proven)
    {
        return Ok(());
    }
    let entries = entries()?;
    let mut kernels: Vec<&String> = entries.iter().map(|entry| &entry.kernel).collect();
    kernels.sort_by_cached_key(|kernel| version_key(kernel));
    kernels.dedup();
    let newest = kernels.last().copied();
    for kernel in kernels {
        // kernel-install writes an entry without a count beside one that has a count.
        let mut same: Vec<&Entry> = entries.iter().filter(|entry| entry.kernel == *kernel).collect();
        same.sort_by_key(|entry| entry.left.is_some());
        let tries = if newest == Some(kernel) { TRIES } else { TRIES_OF_SPARE };
        let target = PathBuf::from(ENTRIES).join(format!("undora-{kernel}+{tries}.conf"));
        for old in &same[1..] {
            if old.file != target {
                fs::remove_file(&old.file).map_err(|error| format!("{}: {error}", old.file.display()))?;
            }
        }
        fs::rename(&same[0].file, &target).map_err(|error| format!("{}: {error}", target.display()))?;
    }
    output("sync", &["-f", ENTRIES]).map(|_| ())
}

/// Waits until a person could use the computer. Without that the start does not count as good,
/// and the computer tries again, unless somebody works on it.
pub fn check() -> Result<String, String> {
    let start = Instant::now();
    let mut before = None;
    let mut since = start;
    while start.elapsed() < PATIENCE {
        let now = usable();
        if now != before {
            (before, since) = (now, Instant::now());
        }
        // A program that ends at once and starts again each second is not there.
        if before.is_some() && since.elapsed() > Duration::from_secs(5) {
            return Ok("this start was good".to_string());
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    if !is_somebody_there(&output("loginctl", &["list-sessions", "--json=short"]).unwrap_or_default()) {
        eprintln!("undora: neither the login nor the desktop has come up; the computer starts again");
        output("systemctl", &["reboot"]).or_else(|_| output("systemctl", &["reboot", "--force"]))?;
    }
    Err("neither the login nor the desktop has come up".to_string())
}

/// Whether a person is logged in. The login screen that does not come up has a session too, and so
/// has the manager of each session.
fn is_somebody_there(sessions: &str) -> bool {
    let all: Value = serde_json::from_str(sessions).unwrap_or_default();
    let mut classes = all.as_array().into_iter().flatten().filter_map(|one| one["class"].as_str());
    classes.any(|class| class.starts_with("user"))
}

/// The program that a person sees: the desktop or the login, with its number.
fn usable() -> Option<String> {
    if output("systemctl", &["get-default"]).is_ok_and(|target| target != "graphical.target") {
        return output("systemctl", &["is-active", "multi-user.target"]).ok();
    }
    output("pgrep", &["-x", "plumora"]).ok()
}

/// At the start: notes that the computer has gone back by itself, for the desktop to say so.
pub fn note_fallback() -> Result<String, String> {
    let Some(number) = restore::running()? else { return Ok(String::new()) };
    // A person who has chosen the restore point in the menu knows it.
    let entries = entries()?;
    if entries.is_empty() || !entries.iter().all(|entry| entry.left == Some(0)) {
        return Ok(String::new());
    }
    let point = restore::find(number)?;
    fs::write(FALLBACK, format!("{number}\n{}\n{}\n", point.created, point.reason))
        .map_err(|error| format!("{FALLBACK}: {error}"))?;
    Ok(format!("the computer went back to restore point {number}"))
}

/// Whether the computer has gone back by itself. Then the other system does not start any more.
pub fn went_back() -> bool {
    fs::exists(FALLBACK).unwrap_or(false)
}

/// In the session: says what has happened, and makes the old system permanent if the person wants.
pub fn tell_fallback() -> Result<String, String> {
    let Ok(text) = fs::read_to_string(FALLBACK) else { return Ok(String::new()) };
    // It was decided in an earlier session since the start.
    if text.lines().next().and_then(|number| number.parse().ok()).is_some_and(restore::is_next) {
        return Ok(String::new());
    }
    let mut lines = text.lines();
    let (number, time, reason) = (
        lines.next().unwrap_or_default(),
        lines.next().unwrap_or_default(),
        lines.next().unwrap_or_default(),
    );
    let title = "Undora OS";
    let (time, reason) = (files::local_time(time), diary::in_words(reason));
    let plain = Word::UpdateBroke.with(&format!("{time}  {reason}"));
    // What happened, which system it is, and the question.
    let parts: Vec<&str> = plain.split("\n\n").collect();
    let mut page = dialog::page(title, &plain);
    if let [what, _, question] = parts[..] {
        page.mark = Mark::Care;
        page.head = question.to_string();
        page.text = format!("{what} {}", Word::KeepLater.say());
        page.rows = vec![Row { text: reason.clone(), ..Row::new("", "recent", &time) }];
    }
    let (yes, no) = (Word::KeepIt.say().to_string(), Word::NotNow.say().to_string());
    if !dialog::decide(Page { icon: "update".to_string(), yes, no, ..page }, &plain) {
        return Ok(String::new());
    }
    match dialog::wait_for_admin(title, Word::Working.say(), &["restore-point", "restore", number]) {
        Ok(Some(())) => dialog::tell(title, Word::KeptIt.say()),
        Ok(None) => {}
        Err(error) => dialog::fail(title, &error),
    }
    Ok(String::new())
}

#[cfg(test)]
mod tests {
    use super::{Entry, is_counted, is_somebody_there, parse};

    #[test]
    fn only_the_kernel_that_runs_says_whether_the_start_was_good() {
        let all = |counts: [Option<u32>; 2]| {
            ["6.12", "7.3"].iter().zip(counts).map(|(kernel, left)| Entry {
                file: "".into(),
                kernel: kernel.to_string(),
                left,
            })
        };
        let is = |counts, running| is_counted(&all(counts).collect::<Vec<_>>(), running);
        assert!(!is([None, None], "7.3"));
        assert!(!is([Some(1), None], "7.3"), "the spare one keeps its count");
        assert!(is([Some(1), Some(2)], "7.3"));
        assert!(!is([None, Some(0)], "6.12"), "the newest one does not start, but this one did");
        assert!(is([None, Some(2)], "5.10"), "one without an entry");
    }

    #[test]
    fn the_login_screen_is_nobody() {
        let sessions = |classes: &[&str]| {
            let all: Vec<_> =
                classes.iter().map(|class| format!(r#"{{"uid":0,"class":"{class}"}}"#)).collect();
            format!("[{}]", all.join(","))
        };
        assert!(!is_somebody_there(&sessions(&["greeter", "manager", "manager-early"])));
        assert!(is_somebody_there(&sessions(&["greeter", "user"])));
        assert!(is_somebody_there(&sessions(&["user-early"])), "root on a console");
        assert!(!is_somebody_there("") && !is_somebody_there("[]"));
    }

    #[test]
    fn kernels_and_counts_are_told_apart() {
        let kernel = |name: &str, left| Some((name.to_string(), left));
        assert_eq!(parse("undora-6.12.57+deb13-amd64.conf"), kernel("6.12.57+deb13-amd64", None));
        assert_eq!(parse("undora-6.12.57+deb13-amd64+2.conf"), kernel("6.12.57+deb13-amd64", Some(2)));
        assert_eq!(parse("undora-6.12.57+deb13-amd64+0-2.conf"), kernel("6.12.57+deb13-amd64", Some(0)));
        assert_eq!(
            [parse("undora-restore-3.conf"), parse("other.conf"), parse("undora-6.12")],
            [None, None, None]
        );
    }
}
