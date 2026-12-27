//! Looks for what goes wrong most often, and says in plain words what helps.

use crate::files::{self, readable};
use crate::kernels::ROOM_FOR_NEXT;
use crate::run::output;
use crate::scrub::{self, Check};
use crate::words::Word;
use crate::{dialog, restore};
use std::fs;
use std::path::Path;

/// What was found, and what helps.
type Finding = (String, String);

fn examine(check: &Check) -> Vec<Finding> {
    let mut found = Vec::new();
    for user in [false, true] {
        let mut words = vec!["--failed", "--no-legend", "--plain", "--no-pager"];
        if user {
            words.insert(0, "--user");
        }
        let failed = output("systemctl", &words).unwrap_or_default();
        for unit in failed.lines().filter_map(|line| line.split_whitespace().next()) {
            found.push((Word::ServiceStopped.with(unit), Word::SeeLog.with(unit)));
        }
    }
    // /efi needs room for the next kernel, the rest a tenth of the disk.
    for (place, least) in [("/", None), ("/efi", Some(ROOM_FOR_NEXT))] {
        if let Some((size, free)) = space(place)
            && free < least.unwrap_or(size / 10)
        {
            let what = Word::DiskFull.with(&format!("{} ({place})", readable(free)));
            found.push((what, Word::MakeRoom.say().to_string()));
        }
    }
    let counted = disk_errors(&error_counts());
    // The same damage can be in both numbers.
    let errors = if let Check::Done { errors, .. } = check { counted.max(*errors) } else { counted };
    if errors > 0 {
        found.push((Word::DiskErrors.with(&errors.to_string()), Word::SaveFiles.say().to_string()));
    }
    // Programs that are half installed are listed there; the text itself is for experts.
    if output("dpkg", &["--audit"]).is_ok_and(|text| !text.is_empty()) {
        found.push((Word::HalfInstalled.say().to_string(), Word::RepairPackages.say().to_string()));
    }
    if let Ok(Some(number)) = restore::running() {
        let point = restore::list().unwrap_or_default().into_iter().find(|point| point.number == number);
        let time = point.map_or(String::new(), |point| files::local_time(&point.created));
        found.push((Word::OldSystem.with(&time), Word::KeepOld.with(&number.to_string())));
    }
    if !has_network() {
        found.push((Word::NoNetwork.say().to_string(), Word::OpenNetwork.say().to_string()));
    } else if output("timedatectl", &["show", "-P", "NTPSynchronized"]).is_ok_and(|answer| answer == "no") {
        found.push((Word::ClockWrong.say().to_string(), Word::WaitClock.say().to_string()));
    }
    if let Some(percent) = battery().filter(|percent| *percent < 60) {
        found.push((Word::BatteryWorn.with(&percent.to_string()), Word::ChangeBattery.say().to_string()));
    }
    if !files::is_on() {
        found.push((Word::NoFileCopies.say().to_string(), Word::TurnOnCopies.say().to_string()));
    }
    found
}

pub fn report() -> String {
    let check = scrub::last();
    let found = examine(&check);
    let mut lines: Vec<String> = found.iter().map(|(what, help)| format!("! {what}\n  {help}")).collect();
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
    let check = scrub::last();
    let found = examine(&check);
    let mut text: Vec<String> = found.iter().map(|(what, help)| format!("• {what}\n    {help}")).collect();
    if text.is_empty() {
        text.push(Word::AllWell.say().to_string());
    }
    text.push(about_disk(&check));
    dialog::tell(title, &text.join("\n\n"));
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
    fn errors_of_the_disk_are_added_up() {
        let text = "write_errs 0\nread_errs 2\nflush_errs 0\ncorruption_errs 1\ngeneration_errs 0\n";
        assert_eq!([disk_errors(text), disk_errors("")], [3, 0]);
    }
}
