//! Updates that cannot break the computer: after a change of packages the next starts are on
//! trial. If none of them reaches the desktop, the boot menu goes on to the restore point
//! from before the change.
//!
//! systemd-boot counts: `undora-6.12+2.conf` has two tries left, `undora-6.12+0-2.conf` has
//! none and goes to the end of the menu. A good start takes the count away again.

use crate::run::{output, with_rights};
use crate::words::Word;
use crate::{dialog, files, restore};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// The boot menu.
pub const ENTRIES: &str = "/efi/loader/entries";
const TRIES: u32 = 2;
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

/// After a change of packages: the next starts are on trial, if there is something to go back to.
pub fn after_change() -> Result<(), String> {
    if restore::running()?.is_some() || !restore::list()?.iter().any(|point| point.automatic) {
        return Ok(());
    }
    let entries = entries()?;
    let mut kernels: Vec<&String> = entries.iter().map(|entry| &entry.kernel).collect();
    kernels.sort_unstable();
    kernels.dedup();
    for kernel in kernels {
        // kernel-install writes an entry without a count beside one that has a count.
        let mut same: Vec<&Entry> = entries.iter().filter(|entry| entry.kernel == *kernel).collect();
        same.sort_by_key(|entry| entry.left.is_some());
        let target = PathBuf::from(ENTRIES).join(format!("undora-{kernel}+{TRIES}.conf"));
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
    if output("loginctl", &["list-sessions", "--no-legend"]).unwrap_or_default().trim().is_empty() {
        eprintln!("undora: neither the login nor the desktop has come up; the computer starts again");
        output("systemctl", &["reboot"]).or_else(|_| output("systemctl", &["reboot", "--force"]))?;
    }
    Err("neither the login nor the desktop has come up".to_string())
}

/// The program that a person sees: the desktop or the login, with its number.
fn usable() -> Option<String> {
    if output("systemctl", &["get-default"]).is_ok_and(|target| target != "graphical.target") {
        return output("systemctl", &["is-active", "multi-user.target"]).ok();
    }
    output("pgrep", &["-x", "undora-desktop"]).ok()
}

/// At the start: notes that the computer has gone back by itself, for the desktop to say so.
pub fn note_fallback() -> Result<String, String> {
    let Some(number) = restore::running()? else { return Ok(String::new()) };
    // A person who has chosen the restore point in the menu knows it.
    let entries = entries()?;
    if entries.is_empty() || !entries.iter().all(|entry| entry.left == Some(0)) {
        return Ok(String::new());
    }
    let point = restore::list()?.into_iter().find(|point| point.number == number);
    let point = point.ok_or_else(|| format!("restore point {number} is not listed"))?;
    fs::write(FALLBACK, format!("{number}\n{}\n{}\n", point.created, point.reason))
        .map_err(|error| format!("{FALLBACK}: {error}"))?;
    Ok(format!("the computer went back to restore point {number}"))
}

/// In the session: says what has happened, and makes the old system permanent if the person wants.
pub fn tell_fallback() -> Result<String, String> {
    let Ok(text) = fs::read_to_string(FALLBACK) else { return Ok(String::new()) };
    let mut lines = text.lines();
    let (number, time, reason) = (
        lines.next().unwrap_or_default(),
        lines.next().unwrap_or_default(),
        lines.next().unwrap_or_default(),
    );
    let title = "Undora OS";
    let text = Word::UpdateBroke.with(&format!("{}  {reason}", files::local_time(time)));
    if !dialog::ask(title, &text, Word::KeepIt.say(), Word::NotNow.say()) {
        return Ok(String::new());
    }
    match with_rights(&["restore-point", "restore", number], b"") {
        Ok(Some(())) => dialog::tell(title, Word::KeptIt.say()),
        Ok(None) => {}
        Err(error) => dialog::fail(title, &error),
    }
    Ok(String::new())
}

#[cfg(test)]
mod tests {
    use super::parse;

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
