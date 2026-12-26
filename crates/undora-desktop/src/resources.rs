//! Shares the computer between the programs by itself: the one in front goes first, those that are
//! out of sight go last and give memory back when it is short.
//!
//! Every program that the desktop starts is in a group of its own; the kernel divides the work
//! between the groups. Nothing is closed or stopped here: when the memory really ends,
//! systemd-oomd chooses.

use crate::apps::{App, call};
use crate::shell::Window;
use rustix::event::{PollFd, PollFlags, poll};
use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// The parts of the processor for the program in front, for others, and for those out of sight.
const FRONT: u32 = 400;
const USUAL: u32 = 100;
const HIDDEN: u32 = 30;
/// How long programs may wait for memory, in percent of the last ten seconds.
const SHORT: f32 = 5.0;
const PRESSURE: &str = "/proc/pressure/memory";
const WINDOW: Duration = Duration::from_secs(2);
/// Between two times that programs are asked for memory.
const PAUSE: Duration = Duration::from_secs(10);

/// The start of the names of the groups of a program.
pub fn group(id: &str) -> String {
    let name: String = id.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    format!("app-undora-{name}-")
}

/// The part of every program that has a window.
fn shares<'a>(windows: &[Window], owner: impl Fn(&Window) -> Option<&'a App>) -> HashMap<String, u32> {
    let mut shares = HashMap::new();
    for window in windows {
        let Some(app) = owner(window) else { continue };
        let share = if window.active {
            FRONT
        } else if window.hidden {
            HIDDEN
        } else {
            USUAL
        };
        let known = shares.entry(group(&app.id)).or_insert(share);
        *known = share.max(*known);
    }
    shares
}

#[derive(Default)]
pub struct Sharing {
    /// What each group has now.
    given: Arc<Mutex<HashMap<String, u32>>>,
    /// Those that are out of sight, for the one who watches the memory.
    hidden: Option<Arc<Mutex<Vec<String>>>>,
}

fn open<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(|error| error.into_inner())
}

impl Sharing {
    /// The work that gives every program its part. Without `on` all are the same again.
    pub fn follow<'a>(
        &mut self,
        on: bool,
        windows: &[Window],
        owner: impl Fn(&Window) -> Option<&'a App>,
    ) -> impl FnOnce() + Send + 'static {
        let wanted = if on { shares(windows, owner) } else { HashMap::new() };
        if on && self.hidden.is_none() {
            let hidden = Arc::new(Mutex::new(Vec::new()));
            self.hidden = Some(hidden.clone());
            std::thread::spawn(move || watch(&hidden));
        }
        if let Some(hidden) = &self.hidden {
            let names = wanted.iter().filter(|(_, share)| **share == HIDDEN).map(|(name, _)| name.clone());
            *open(hidden) = names.collect();
        }
        let given = self.given.clone();
        move || {
            let mut given = open(&given);
            let scopes: Vec<String> = scopes().into_iter().map(|(scope, _)| scope).collect();
            given.retain(|scope, _| scopes.contains(scope));
            for (scope, share) in changes(&given, &wanted, &scopes) {
                let weight = format!("CPUWeight={share}");
                if call(&["systemctl", "--user", "set-property", "--runtime", &scope, &weight]) {
                    given.insert(scope, share);
                }
            }
        }
    }
}

/// The groups that have another part than they should. A program that was started again has a new one,
/// which begins with the usual part.
fn changes(
    given: &HashMap<String, u32>,
    wanted: &HashMap<String, u32>,
    scopes: &[String],
) -> Vec<(String, u32)> {
    let share = |scope: &String| {
        let known = wanted.iter().find(|(name, _)| scope.starts_with(*name));
        let share = known.map_or(USUAL, |(_, share)| *share);
        (given.get(scope).unwrap_or(&USUAL) != &share).then(|| (scope.clone(), share))
    };
    scopes.iter().filter_map(share).collect()
}

/// The groups of the programs, and where the kernel shows them.
fn scopes() -> Vec<(String, PathBuf)> {
    let Ok(own) = std::fs::metadata("/proc/self") else { return Vec::new() };
    let user = own.uid();
    // The manager of the programs of a person, beside the session with the desktop.
    let folder = format!("/sys/fs/cgroup/user.slice/user-{user}.slice/user@{user}.service/app.slice");
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    entries
        .map(|entry| (entry.file_name().to_string_lossy().into_owned(), entry.path()))
        .filter(|(name, _)| name.starts_with("app-undora-"))
        .collect()
}

/// While programs wait for memory, asks for some of what those out of sight have.
fn watch(hidden: &Mutex<Vec<String>>) {
    let alarm = alarm().inspect_err(|error| eprintln!("the memory is looked at every now and then: {error}"));
    loop {
        // Until something waits there is nothing to do, and the processor can sleep.
        if let Ok(alarm) = &alarm {
            _ = poll(&mut [PollFd::new(alarm, PollFlags::PRI)], None);
        }
        let text = std::fs::read_to_string(PRESSURE).unwrap_or_default();
        if waiting(&text) >= SHORT {
            let names = open(hidden).clone();
            for (scope, folder) in scopes() {
                if names.iter().any(|name| scope.starts_with(name)) {
                    give_back(&folder);
                }
            }
            std::thread::sleep(PAUSE);
        } else {
            // The average follows a little later than the alarm.
            std::thread::sleep(if alarm.is_ok() { WINDOW } else { PAUSE });
        }
    }
}

/// A file that wakes who waits for it when programs have waited for memory in a part of `WINDOW`, which
/// is the shortest one that the kernel allows to everybody.
fn alarm() -> std::io::Result<File> {
    let mut file = File::options().read(true).write(true).open(PRESSURE)?;
    let window = WINDOW.as_micros() as u64;
    // The kernel reads a text of C, and all of it at once.
    let wish = format!("some {} {window}\0", (window as f32 * SHORT / 100.0) as u64);
    file.write_all(wish.as_bytes())?;
    Ok(file)
}

/// A quarter of what a group has. It is not lost: it moves to the compressed memory.
fn give_back(folder: &Path) {
    let part = memory_of(folder) / 4;
    // The kernel says so if it finds less than that.
    _ = std::fs::write(folder.join("memory.reclaim"), part.to_string());
}

fn memory_of(folder: &Path) -> u64 {
    let text = std::fs::read_to_string(folder.join("memory.current")).unwrap_or_default();
    text.trim().parse().unwrap_or(0)
}

fn waiting(text: &str) -> f32 {
    let some = text.lines().find_map(|line| line.strip_prefix("some avg10="));
    some.and_then(|rest| rest.split(' ').next()?.parse().ok()).unwrap_or(0.0)
}

/// The programs that use the most memory, in bytes.
pub fn largest(apps: &[App]) -> Vec<(String, u64)> {
    let scopes = scopes();
    let mut found: Vec<(String, u64)> = apps
        .iter()
        .map(|app| {
            let name = group(&app.id);
            let own = scopes.iter().filter(|(scope, _)| scope.starts_with(&name));
            (app.name.clone(), own.map(|(_, folder)| memory_of(folder)).sum())
        })
        .filter(|(_, memory)| *memory > 0)
        .collect();
    found.sort_by_key(|(_, memory)| std::cmp::Reverse(*memory));
    found.truncate(5);
    found
}

/// How much of the memory is in use, and all of it, in bytes.
pub fn memory() -> Option<(u64, u64)> {
    read_memory(&std::fs::read_to_string("/proc/meminfo").ok()?)
}

fn read_memory(text: &str) -> Option<(u64, u64)> {
    let value = |name: &str| -> Option<u64> {
        let line = text.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))?;
        Some(line.split_whitespace().next()?.parse::<u64>().ok()? * 1024)
    };
    let all = value("MemTotal")?;
    Some((all.saturating_sub(value("MemAvailable")?), all))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_program_in_front_goes_first() {
        let app = |id: &str| App::unknown(id, id, None);
        let apps = [app("foot"), app("org.a.Files")];
        let window =
            |app: &str, active, hidden| Window { app: app.to_string(), active, hidden, ..Default::default() };
        let owner = |window: &Window| apps.iter().find(|app| app.id == window.app);
        let windows = [
            window("foot", false, true),
            window("org.a.Files", false, true),
            window("foot", true, false),
            window("else", true, false),
        ];
        let shares = shares(&windows, owner);
        // The best of its windows counts, and a program that nobody knows is left alone.
        assert_eq!(shares.len(), 2);
        assert_eq!(shares["app-undora-foot-"], FRONT);
        assert_eq!(shares["app-undora-org_a_Files-"], HIDDEN);
    }

    #[test]
    fn a_program_that_starts_again_gets_its_part() {
        let map = |all: &[(&str, u32)]| -> HashMap<String, u32> {
            all.iter().map(|(name, share)| (name.to_string(), *share)).collect()
        };
        let scopes = ["app-undora-foot-1.scope", "app-undora-foot-2.scope", "app-undora-other-3.scope"];
        let scopes = scopes.map(str::to_string);
        let wanted = map(&[("app-undora-foot-", FRONT)]);
        let given = map(&[("app-undora-foot-1.scope", FRONT)]);
        assert_eq!(changes(&given, &wanted, &scopes), [("app-undora-foot-2.scope".to_string(), FRONT)]);
        // Without a window it is like all others again.
        let back = [("app-undora-foot-1.scope".to_string(), USUAL)];
        assert_eq!(changes(&given, &map(&[]), &scopes), back);
        assert!(changes(&map(&[]), &map(&[]), &scopes).is_empty());
    }

    #[test]
    fn the_kernel_takes_the_alarm() {
        // Some kernels do not count who waits.
        if !Path::new(PRESSURE).exists() {
            return eprintln!("no pressure here");
        }
        let alarm = alarm().unwrap();
        let now = rustix::event::Timespec { tv_sec: 0, tv_nsec: 0 };
        let mut files = [PollFd::new(&alarm, PollFlags::PRI)];
        assert!(poll(&mut files, Some(&now)).is_ok());
        assert!(!files[0].revents().contains(PollFlags::ERR));
    }

    #[test]
    fn the_kernel_is_understood() {
        let text = "some avg10=12.50 avg60=0.00 avg300=0.00 total=11\nfull avg10=0.00 avg60=0.00\n";
        assert_eq!([waiting(text), waiting("")], [12.5, 0.0]);
        let text = "MemTotal:  2000 kB\nMemFree: 1 kB\nMemAvailable:  500 kB\n";
        assert_eq!(read_memory(text), Some((1500 * 1024, 2000 * 1024)));
        assert_eq!(read_memory("MemTotal: x\n"), None);
    }
}
