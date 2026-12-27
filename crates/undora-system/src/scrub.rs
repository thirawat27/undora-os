//! The check of the disk for damage. Once a month a timer lets Btrfs read everything on the disk and
//! compare it with its checksums, so that damage is found before somebody needs the file.

use crate::run::{self, output};
use std::fs;
use std::time::{Duration, SystemTime};

/// What Btrfs said about the last check. Only root may ask it, but everybody may know.
const RECORD: &str = "/var/lib/undora/disk-check";
const SERVICE: &str = "undora-scrub.service";
/// How old the last one has to be before the next.
const REST: Duration = Duration::from_secs(25 * 24 * 60 * 60);

/// What is known about the last check.
#[derive(Debug, PartialEq)]
pub enum Check {
    /// Never, or not to the end.
    Never,
    Running,
    Done {
        time: String,
        errors: u64,
    },
}

pub fn last() -> Check {
    let state = output("systemctl", &["show", "--property=ActiveState", "--value", SERVICE]);
    if state.is_ok_and(|state| state == "activating") {
        return Check::Running;
    }
    let text = status().or_else(|_| fs::read_to_string(RECORD));
    text.map_or(Check::Never, |text| read(&text))
}

fn status() -> Result<String, String> {
    output("btrfs", &["scrub", "status", "/"])
}

/// Writes down how the check has ended; the service calls this as root.
pub fn note() -> Result<String, String> {
    run::need_root()?;
    let new = format!("{}\n", status()?);
    // The age of the file is that of the check, also when the service ends without one.
    if fs::read_to_string(RECORD).is_ok_and(|old| old == new) {
        return Ok(String::new());
    }
    run::replace(RECORD, &new).map(|()| String::new())
}

/// Whether it is time for a check. The timer asks every week: one that was missed or stopped, because
/// the computer was off or without its power cable, comes a week later and not a month.
pub fn due() -> Result<String, String> {
    let text = fs::read_to_string(RECORD).unwrap_or_default();
    let changed = fs::metadata(RECORD).and_then(|about| about.modified()).ok();
    let age = changed.and_then(|changed| SystemTime::now().duration_since(changed).ok());
    if is_due(&read(&text), age) { Ok(String::new()) } else { Err("the last check is not old".to_string()) }
}

/// Without an age the clock was wrong then or is now, and one check too many does no harm.
fn is_due(last: &Check, age: Option<Duration>) -> bool {
    !matches!(last, Check::Done { .. }) || age.is_none_or(|age| age > REST)
}

/// Reads what `btrfs scrub status` says.
fn read(text: &str) -> Check {
    let value = |name: &str| text.lines().find_map(|line| line.trim().strip_prefix(name)).map(str::trim);
    // Without a check it says "no errors found" as well.
    let Some(time) = value("Scrub started:") else { return Check::Never };
    // Such as `read=1 csum=2`. Whether Btrfs could repair them stands below, but the disk made them.
    let errors = value("Error summary:").unwrap_or_default().split_whitespace();
    let errors = errors.filter_map(|word| word.split_once('=')?.1.parse::<u64>().ok()).sum();
    match value("Status:") {
        Some("running") => Check::Running,
        // One that was stopped has looked at a part only, but what it has found is there.
        Some(status) if status != "finished" && errors == 0 => Check::Never,
        _ => Check::Done { time: time.to_string(), errors },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words of btrfs-progs 6.14.
    fn said(status: &str, errors: &str) -> String {
        format!(
            "UUID:             6b82a345-7458-4800-b1c3-f7e479897b2c\n\
             Scrub started:    Sun Dec 27 13:27:10 2026\nStatus:           {status}\n\
             Duration:         0:00:02\nTotal to scrub:   57.64MiB\nRate:             28.81MiB/s\n\
             Error summary:    {errors}\n"
        )
    }

    fn done(errors: u64) -> Check {
        Check::Done { time: "Sun Dec 27 13:27:10 2026".to_string(), errors }
    }

    #[test]
    fn a_disk_that_was_never_checked_is_not_called_fine() {
        let never = "UUID:             6b82a345-7458-4800-b1c3-f7e479897b2c\n\tno stats available\n\
                     Total to scrub:   0.00B\nRate:             0.00B/s\nError summary:    no errors found\n";
        assert_eq!([read(never), read("")], [Check::Never, Check::Never]);
        assert_eq!(read(&said("aborted", "no errors found")), Check::Never);
        assert_eq!(read(&said("interrupted", "no errors found")), Check::Never);
    }

    #[test]
    fn a_check_tells_what_it_has_found() {
        assert_eq!(read(&said("finished", "no errors found")), done(0));
        let damage = "read=2 csum=1\n  Corrected:      2\n  Uncorrectable:  1\n  Unverified:     0";
        assert_eq!(read(&said("finished", damage)), done(3));
        assert_eq!(read(&said("aborted", damage)), done(3));
    }

    #[test]
    fn the_next_check_waits_for_a_month_only_after_a_whole_one() {
        let days = |days: u64| Some(Duration::from_secs(days * 24 * 60 * 60));
        assert!(!is_due(&done(0), days(7)) && !is_due(&done(3), days(21)));
        assert!(is_due(&done(0), days(28)) && is_due(&done(0), None));
        assert!(is_due(&Check::Never, days(1)));
    }

    #[test]
    fn a_check_that_goes_on_has_no_result_yet() {
        assert_eq!(read(&said("running", "no errors found")), Check::Running);
    }
}
