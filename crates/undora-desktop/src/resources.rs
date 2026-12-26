//! Shares the computer between the programs by itself: the one in front goes first, those that are
//! out of sight go last and give memory back when it is short.
//!
//! Every program that the desktop starts is in a group of its own; the kernel divides the work
//! between the groups. Nothing is closed or stopped here: when the memory really ends,
//! systemd-oomd chooses.

use crate::apps::{App, start};
use crate::shell::Window;
use std::collections::HashMap;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The parts of the processor for the program in front, for others, and for those out of sight.
const FRONT: u32 = 400;
const USUAL: u32 = 100;
const HIDDEN: u32 = 30;
/// How long programs may wait for memory, in percent of the last ten seconds.
const SHORT: f32 = 5.0;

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
    /// What each program has now.
    given: HashMap<String, u32>,
    /// Those that are out of sight, for the one who watches the memory.
    hidden: Option<Arc<Mutex<Vec<String>>>>,
}

impl Sharing {
    /// Gives every program its part. Without `on` all are the same again.
    pub fn follow<'a>(&mut self, on: bool, windows: &[Window], owner: impl Fn(&Window) -> Option<&'a App>) {
        let wanted = if on { shares(windows, owner) } else { HashMap::new() };
        if on && self.hidden.is_none() {
            let hidden = Arc::new(Mutex::new(Vec::new()));
            self.hidden = Some(hidden.clone());
            std::thread::spawn(move || watch(&hidden));
        }
        if let Some(hidden) = &self.hidden {
            let names = wanted.iter().filter(|(_, share)| **share == HIDDEN).map(|(name, _)| name.clone());
            *hidden.lock().unwrap_or_else(|error| error.into_inner()) = names.collect();
        }
        let usual = self.given.keys().filter(|name| !wanted.contains_key(*name)).map(|name| (name, &USUAL));
        for (name, share) in wanted.iter().chain(usual) {
            if self.given.get(name).unwrap_or(&USUAL) == share {
                continue;
            }
            for (scope, _) in scopes().iter().filter(|(scope, _)| scope.starts_with(name)) {
                let weight = format!("CPUWeight={share}");
                let words = ["systemctl", "--user", "set-property", "--runtime", scope, &weight];
                start(&words.map(str::to_string));
            }
        }
        self.given = wanted;
    }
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
    loop {
        std::thread::sleep(Duration::from_secs(10));
        let text = std::fs::read_to_string("/proc/pressure/memory").unwrap_or_default();
        if waiting(&text) < SHORT {
            continue;
        }
        let names = hidden.lock().unwrap_or_else(|error| error.into_inner()).clone();
        for (scope, folder) in scopes() {
            if names.iter().any(|name| scope.starts_with(name)) {
                give_back(&folder);
            }
        }
    }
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
        let app = |id: &str| App::unknown(id, id);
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
    fn the_kernel_is_understood() {
        let text = "some avg10=12.50 avg60=0.00 avg300=0.00 total=11\nfull avg10=0.00 avg60=0.00\n";
        assert_eq!([waiting(text), waiting("")], [12.5, 0.0]);
        let text = "MemTotal:  2000 kB\nMemFree: 1 kB\nMemAvailable:  500 kB\n";
        assert_eq!(read_memory(text), Some((1500 * 1024, 2000 * 1024)));
        assert_eq!(read_memory("MemTotal: x\n"), None);
    }
}
