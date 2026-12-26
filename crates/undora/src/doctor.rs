//! Looks for what goes wrong most often, and says in plain words what helps.

use crate::files::{self, readable};
use crate::kernels::ROOM_FOR_NEXT;
use crate::run::output;
use crate::words::Word;
use crate::{dialog, restore};
use std::fs;
use std::path::Path;

/// What was found, and what helps.
type Finding = (String, String);

pub fn examine() -> Vec<Finding> {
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
    let errors = output("btrfs", &["device", "stats", "/"]).map_or(0, |text| disk_errors(&text));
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
    let found = examine();
    if found.is_empty() {
        return Word::AllWell.say().to_string();
    }
    found.iter().map(|(what, help)| format!("! {what}\n  {help}")).collect::<Vec<_>>().join("\n")
}

pub fn window() {
    let title = Word::Health.say();
    let found = examine();
    if found.is_empty() {
        return dialog::tell(title, Word::AllWell.say());
    }
    let text: Vec<String> = found.iter().map(|(what, help)| format!("• {what}\n    {help}")).collect();
    dialog::tell(title, &text.join("\n\n"));
}

/// The size of a file system and what is free, in bytes.
pub fn space(place: &str) -> Option<(u64, u64)> {
    let text = output("df", &["-B1", "--output=size,avail", place]).ok()?;
    let mut numbers = text.lines().last()?.split_whitespace().map(|word| word.parse().ok());
    Some((numbers.next()??, numbers.next()??))
}

/// The sum of lines such as `[/dev/vda2].write_io_errs    0`.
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
        let text = "[/dev/vda2].write_io_errs    0\n[/dev/vda2].read_io_errs     2\n[/dev/vda2].corruption_errs  1\n";
        assert_eq!([disk_errors(text), disk_errors("")], [3, 0]);
    }
}
