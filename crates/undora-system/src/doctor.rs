//! Looks for what goes wrong most often, and says in plain words what helps.

use crate::kernels::ROOM_FOR_NEXT;
use crate::run::{home, output, start_alone};
use crate::scrub::{self, Check};
use crate::words::Word;
use crate::{boot, dialog, files, restore};
use std::fs;
use std::path::Path;
use undora_shared::page::{Mark, Page, Row};
use undora_shared::readable;

/// What a button beside a finding does.
#[derive(Clone, Debug, PartialEq)]
enum Fix {
    /// Shows why a part of the system has stopped.
    Log(Vec<String>),
    /// Shows the files, so that some can be deleted.
    Files,
    /// Keeps the restore point that runs.
    Keep(u32),
    /// Shows the networks.
    Networks,
    SetClock,
    Copies,
}

/// Something that somebody has to look at.
struct Finding {
    icon: &'static str,
    mark: Mark,
    what: String,
    help: String,
    fix: Option<Fix>,
}

/// What was found, and how the rest is.
struct Health {
    findings: Vec<Finding>,
    fine: Vec<Row>,
}

impl Health {
    fn bad(&mut self, icon: &'static str, mark: Mark, texts: (String, &str), fix: Option<Fix>) {
        let (what, help) = (texts.0, texts.1.to_string());
        self.findings.push(Finding { icon, mark, what, help, fix });
    }

    fn fine(&mut self, icon: &str, name: Word, text: String, value: String) -> &mut Row {
        let (icon, name) = (icon.to_string(), name.say().to_string());
        self.fine.push(Row { icon, name, text, value, mark: Mark::Good, ..Row::default() });
        self.fine.last_mut().expect("it was just added")
    }
}

fn examine(check: &Check) -> Health {
    let mut health = Health { findings: Vec::new(), fine: Vec::new() };
    disks(&mut health, check);
    services(&mut health);
    // Programs that are half installed are listed there; the text itself is for experts.
    if output("dpkg", &["--audit"]).is_ok_and(|text| !text.is_empty()) {
        let texts = (Word::HalfInstalled.say().to_string(), Word::RepairPackages.say());
        health.bad("program", Mark::Bad, texts, None);
    } else {
        health.fine("program", Word::Programs, Word::ProgramsWhole.say().to_string(), String::new());
    }
    network(&mut health);
    if let Some((used, whole)) = memory() {
        let text = format!("{} / {}", readable(used), readable(whole));
        let free = Word::FreeSpace.with(&readable(whole - used));
        health.fine("computer", Word::Memory, text, free).share = percent(used, whole);
    }
    if let Some(held) = battery() {
        let text = Word::BatteryWorn.with(&held.to_string());
        if held < 60 {
            health.bad("energy", Mark::Care, (text, Word::ChangeBattery.say()), None);
        } else {
            let share = held.min(100) as u8;
            health.fine("energy", Word::Battery, text, String::new()).share = Some(share);
        }
    }
    copies(&mut health);
    health
}

fn disks(health: &mut Health, check: &Check) {
    // /efi needs room for the next kernel, the rest a tenth of the disk.
    for (place, least) in [("/", None), ("/efi", Some(ROOM_FOR_NEXT))] {
        let Some((size, free)) = space(place) else { continue };
        let (room, whole) = (readable(free), readable(size));
        if free < least.unwrap_or(size / 10) {
            let what = Word::DiskFull.with(&format!("{room} ({place})"));
            health.bad("disk", Mark::Bad, (what, Word::MakeRoom.say()), Some(Fix::Files));
        } else if place == "/" {
            let used = size.saturating_sub(free);
            let text = format!("{} / {whole}", readable(used));
            health.fine("disk", Word::DiskSpace, text, Word::FreeSpace.with(&room)).share =
                percent(used, size);
        }
    }
    let counted = disk_errors(&error_counts());
    // The same damage can be in both numbers.
    let errors = if let Check::Done { errors, .. } = check { counted.max(*errors) } else { counted };
    if errors > 0 {
        let what = Word::DiskErrors.with(&errors.to_string());
        health.bad("disk", Mark::Bad, (what, Word::SaveFiles.say()), None);
    } else {
        health.fine("security", Word::DiskHealth, about_disk(check), String::new());
    }
}

fn services(health: &mut Health) {
    let mut all_run = true;
    for user in [false, true] {
        let mut words = vec!["--failed", "--no-legend", "--plain", "--no-pager"];
        if user {
            words.insert(0, "--user");
        }
        let failed = output("systemctl", &words).unwrap_or_default();
        for unit in failed.lines().filter_map(|line| line.split_whitespace().next()) {
            all_run = false;
            let log = if user { "--user-unit" } else { "--unit" };
            let log = ["journalctl", "--boot", log, unit].map(str::to_string).to_vec();
            let mut words = vec!["show", "-P", "Description", "--", unit];
            if user {
                words.insert(0, "--user");
            }
            // The name for people, and the one with which it can be searched for.
            let name = output("systemctl", &words).map_or(String::new(), |name| name.trim().to_string());
            let name =
                if name.is_empty() || name == unit { unit.to_string() } else { format!("{name} ({unit})") };
            let texts = (Word::ServiceStopped.with(&name), Word::SeeLog.say());
            health.bad("settings", Mark::Bad, texts, Some(Fix::Log(log)));
        }
    }
    if all_run {
        health.fine("settings", Word::Services, Word::ServicesRun.say().to_string(), String::new());
    }
}

fn network(health: &mut Health) {
    if !has_network() {
        let texts = (Word::NoNetwork.say().to_string(), Word::OpenNetwork.say());
        return health.bad("network", Mark::Care, texts, Some(Fix::Networks));
    }
    let known = output("nmcli", &["--terse", "--fields", "NAME", "connection", "show", "--active"]);
    let name = known.ok().and_then(|text| text.lines().next().map(|name| name.replace("\\:", ":")));
    health.fine("network", Word::Network, Word::Connected.say().to_string(), name.unwrap_or_default());
    let is = |name: &str| output("timedatectl", &["show", "-P", name]).unwrap_or_default();
    if is("NTPSynchronized") == "no" {
        let texts = (Word::ClockWrong.say().to_string(), Word::WaitClock.say());
        health.bad("clock", Mark::Care, texts, (is("NTP") == "no").then_some(Fix::SetClock));
    } else {
        health.fine("clock", Word::Clock, Word::ClockRight.say().to_string(), String::new());
    }
}

/// The earlier versions of files and of the system.
fn copies(health: &mut Health) {
    if files::is_on() {
        let newest = files::newest().map_or(Word::NoneYet.say().to_string(), |time| Word::Newest.with(&time));
        health.fine("recent", Word::Versions, newest, String::new());
    } else {
        let texts = (Word::NoFileCopies.say().to_string(), Word::AboutCopies.say());
        health.bad("recent", Mark::Care, texts, Some(Fix::Copies));
    }
    let points = restore::list().unwrap_or_default();
    let time = |point: &restore::Info| files::local_time(&point.created);
    let running = restore::running().ok().flatten();
    if running.is_some_and(restore::is_next) {
        health.fine("update", Word::RestorePoints, Word::KeptIt.say().to_string(), String::new());
    } else if let Some(number) = running {
        let made = points.iter().find(|point| point.number == number).map_or(String::new(), time);
        // Whoever chose it in the menu is back in the present system after a restart, but only them.
        let otherwise = if boot::went_back() { Word::KeepLater } else { Word::KeepOld };
        let texts = (Word::OldSystem.with(&made), otherwise.say());
        health.bad("update", Mark::Care, texts, Some(Fix::Keep(number)));
    } else {
        let newest = points.iter().max_by(|a, b| a.created.cmp(&b.created)).map(time);
        let text = newest.map_or(Word::NoneYet.say().to_string(), |time| Word::Newest.with(&time));
        let count = if points.is_empty() { String::new() } else { points.len().to_string() };
        health.fine("update", Word::RestorePoints, text, count);
    }
}

pub fn report() -> String {
    let check = scrub::last();
    let found = examine(&check).findings;
    let mut lines: Vec<String> =
        found.iter().map(|finding| format!("! {}\n  {}", finding.what, finding.help)).collect();
    if lines.is_empty() {
        lines.push(Word::AllWell.say().to_string());
    }
    lines.push(about_disk(&check));
    lines.join("\n")
}

/// When the disk was read for the last time, and whether it was whole.
fn about_disk(check: &Check) -> String {
    match check {
        Check::Never => Word::DiskNotChecked.say().to_string(),
        Check::Running => Word::DiskChecking.say().to_string(),
        Check::Done { time, errors } => {
            let word = if *errors == 0 { Word::DiskWhole } else { Word::DiskDamaged };
            word.with(&files::local_time(time))
        }
    }
}

pub fn window() {
    let title = Word::Health.say();
    loop {
        let check = scrub::last();
        let health = examine(&check);
        let Some(answer) = dialog::show(&page(&health)) else {
            // Without the desktop, as in the terminal.
            return dialog::tell(title, &report());
        };
        let Some(answer) = answer else { return };
        let chosen = answer.rows.first().and_then(|index| index.parse::<usize>().ok());
        let Some(finding) = chosen.and_then(|index| health.findings.get(index)) else { continue };
        if let Some(Err(error)) = finding.fix.as_ref().map(repair) {
            dialog::fail(title, &error);
        }
        // What was opened needs the screen for itself.
        if matches!(finding.fix, Some(Fix::Log(_) | Fix::Files | Fix::Networks)) {
            return;
        }
    }
}

fn page(health: &Health) -> Page {
    let count = health.findings.len();
    let worst = health.findings.iter().map(|finding| finding.mark);
    let mark = if count == 0 {
        Mark::Good
    } else if worst.clone().any(|mark| mark == Mark::Bad) {
        Mark::Bad
    } else {
        Mark::Care
    };
    let found = health.findings.iter().enumerate().map(|(index, finding)| Row {
        id: index.to_string(),
        icon: finding.icon.to_string(),
        mark: finding.mark,
        name: finding.what.clone(),
        text: finding.help.clone(),
        group: Word::ToLookAt.say().to_string(),
        action: finding.fix.as_ref().map_or("", |fix| fix.word().say()).to_string(),
        ..Row::default()
    });
    // With nothing to look at there is no need to say that the rest is in order.
    let group = if count == 0 { "" } else { Word::InOrder.say() };
    let fine = health.fine.iter().map(|row| Row { group: group.to_string(), ..row.clone() });
    let rows = found.chain(fine).collect();
    let head =
        if count == 0 { Word::AllWell.say().to_string() } else { Word::NeedsCare.with(&count.to_string()) };
    Page {
        mark,
        head,
        text: Word::CheckedAt.with(&files::clock_now()),
        rows,
        more: vec![("again".to_string(), Word::CheckAgain.say().to_string())],
        ..dialog::page(Word::Health.say(), "")
    }
}

impl Fix {
    fn word(&self) -> Word {
        match self {
            Self::Log(_) | Self::Files | Self::Networks => Word::Show,
            Self::Keep(_) => Word::KeepIt,
            Self::SetClock | Self::Copies => Word::TurnOn,
        }
    }
}

fn repair(fix: &Fix) -> Result<(), String> {
    let title = Word::Health.say();
    let as_admin = |words: &[&str]| dialog::wait_for_admin(title, Word::Working.say(), words).map(|_| ());
    match fix {
        Fix::Log(log) => start_alone("foot", &log.iter().map(String::as_str).collect::<Vec<_>>()),
        Fix::Files => start_alone("thunar", &[&home()?.to_string_lossy()]),
        Fix::Keep(number) => {
            as_admin(&["restore-point", "restore", &number.to_string()])?;
            // Nothing happened if the person did not give the password.
            if restore::is_next(*number) {
                dialog::tell(title, Word::KeptIt.say());
            }
            Ok(())
        }
        Fix::Networks => start_alone("plumora", &["panel"]),
        // The system asks for the password.
        Fix::SetClock => output("timedatectl", &["set-ntp", "true"]).map(|_| ()),
        Fix::Copies => as_admin(&["files", "on"]),
    }
}

fn percent(part: u64, whole: u64) -> Option<u8> {
    (whole > 0).then(|| (part as f64 * 100.0 / whole as f64).round() as u8)
}

/// The memory that is in use, and all of it, in bytes.
fn memory() -> Option<(u64, u64)> {
    let text = fs::read_to_string("/proc/meminfo").ok()?;
    let number = |name: &str| -> Option<u64> {
        let line = text.lines().find_map(|line| line.strip_prefix(name))?;
        Some(line.split_whitespace().next()?.parse::<u64>().ok()? * 1024)
    };
    let (whole, free) = (number("MemTotal:")?, number("MemAvailable:")?);
    Some((whole.saturating_sub(free), whole))
}

/// The size of a file system and what is free, in bytes.
pub fn space(place: &str) -> Option<(u64, u64)> {
    let text = output("df", &["-B1", "--output=size,avail", place]).ok()?;
    let mut numbers = text.lines().last()?.split_whitespace().map(|word| word.parse().ok());
    Some((numbers.next()??, numbers.next()??))
}

/// What the kernel has counted for the disks of the system. `btrfs device stats` says the same, but only
/// to root.
fn error_counts() -> String {
    let Ok(id) = output("findmnt", &["--noheadings", "--output", "UUID", "/"]) else { return String::new() };
    let disks = fs::read_dir(format!("/sys/fs/btrfs/{id}/devinfo")).into_iter().flatten().flatten();
    disks.filter_map(|disk| fs::read_to_string(disk.path().join("error_stats")).ok()).collect()
}

/// The sum of lines such as `write_errs 0`.
fn disk_errors(text: &str) -> u64 {
    text.lines().filter_map(|line| line.split_whitespace().last()?.parse::<u64>().ok()).sum()
}

/// Whether there is a way out: a route to everywhere, of IPv4 or IPv6.
pub fn has_network() -> bool {
    let read = |name: &str| fs::read_to_string(format!("/proc/net/{name}")).unwrap_or_default();
    read("route").lines().any(|line| line.split_whitespace().nth(1) == Some("00000000"))
        || read("ipv6_route").lines().any(|line| {
            let words: Vec<&str> = line.split_whitespace().collect();
            words.first().is_some_and(|to| to.bytes().all(|c| c == b'0'))
                && words.get(1) == Some(&"00")
                && words.last() != Some(&"lo")
        })
}

/// What the battery of the computer can hold, in percent of what it could when it was new.
fn battery() -> Option<u64> {
    let supplies = Path::new("/sys/class/power_supply").read_dir().ok()?.flatten();
    supplies.map(|supply| supply.path()).find_map(|supply| {
        let read = |name: &str| fs::read_to_string(supply.join(name)).ok();
        if read("type")?.trim() != "Battery" || read("scope").is_some() {
            return None;
        }
        let number = |name: &str| read(name)?.trim().parse::<u64>().ok();
        let (full, new) = number("energy_full")
            .zip(number("energy_full_design"))
            .or(number("charge_full").zip(number("charge_full_design")))?;
        (new > 0).then(|| full * 100 / new)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_needs_somebody_comes_first() {
        let mut health = Health { findings: Vec::new(), fine: Vec::new() };
        health.fine("disk", Word::DiskSpace, "1 GB / 2 GB".to_string(), String::new()).share = percent(1, 2);
        let fine = page(&health);
        assert_eq!((fine.mark, fine.rows[0].share, &*fine.rows[0].group), (Mark::Good, Some(50), ""));
        health.bad("recent", Mark::Care, ("what".to_string(), "help"), Some(Fix::Copies));
        assert_eq!(page(&health).mark, Mark::Care);
        health.bad("disk", Mark::Bad, ("disk".to_string(), "help"), None);
        let bad = page(&health);
        let rows: Vec<_> = bad.rows.iter().map(|row| (&*row.id, row.mark, !row.action.is_empty())).collect();
        assert_eq!(rows, [("0", Mark::Care, true), ("1", Mark::Bad, false), ("", Mark::Good, false)]);
        assert_eq!((bad.mark, bad.head), (Mark::Bad, Word::NeedsCare.with("2")));
    }

    #[test]
    fn a_part_is_a_percentage() {
        assert_eq!(
            [percent(1, 3), percent(5, 5), percent(0, 9), percent(1, 0)],
            [Some(33), Some(100), Some(0), None]
        );
        assert!(memory().is_some_and(|(used, whole)| used > 0 && used < whole));
    }

    #[test]
    fn errors_of_the_disk_are_added_up() {
        let text = "write_errs 0\nread_errs 2\nflush_errs 0\ncorruption_errs 1\ngeneration_errs 0\n";
        assert_eq!([disk_errors(text), disk_errors("")], [3, 0]);
    }
}
