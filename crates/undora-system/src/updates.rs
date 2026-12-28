//! Says on the desktop that there are updates. Nothing is installed by itself: a timer of the person who works
//! asks what apt has found, and a click on the message opens the store.

use crate::run::{self, output};
use crate::words::Word;
use std::time::{Duration, SystemTime};
use undora_shared::apt;

/// The same updates are named again only after this time.
const REST: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// The packages with a new version, one in each line. The lists are those that apt got last.
pub fn list() -> Result<String, String> {
    let words = [&["-q", "--simulate"][..], &apt::UPGRADE.split(' ').collect::<Vec<_>>()].concat();
    let said = apt::when_idle(apt::PATIENCE, || output("apt-get", &words))??;
    Ok(read(&said))
}

/// What `apt-get --simulate` would install, such as `gimp 3.0.4-3`.
fn read(said: &str) -> String {
    let lines = said.lines().filter_map(|line| {
        let mut words = line.strip_prefix("Inst ")?.split_whitespace();
        let name = words.next()?;
        // The version of now stands before the new one, which begins with a bracket.
        let version = words.find_map(|word| word.strip_prefix('('))?;
        Some(format!("{name} {version}"))
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// Tells the person, if they do not know it yet, and waits for their click.
pub fn tell() -> Result<String, String> {
    let new = list()?;
    let file = run::cache().ok_or("there is no folder for what was told")?.join("undora-updates");
    let age = std::fs::metadata(&file).and_then(|about| about.modified()).ok();
    let age = age.and_then(|time| SystemTime::now().duration_since(time).ok());
    if !is_news(&std::fs::read_to_string(&file).unwrap_or_default(), &new, age) {
        return Ok(String::new());
    }
    std::fs::write(&file, &new).map_err(|error| format!("{}: {error}", file.display()))?;
    let show = format!("--action=default={}", Word::Show.say());
    let words = ["--app-name=Undora OS", "--icon=undora-update", &show, "--", Word::Updates.say()];
    let answer = output("notify-send", &[&words[..], &[Word::UpdatesReady.say()]].concat())?;
    if answer.trim() == "default" {
        // It goes on when this service ends.
        output("systemd-run", &["--user", "--collect", "--quiet", "gnome-software", "--mode=updates"])?;
    }
    Ok(String::new())
}

fn is_news(old: &str, new: &str, age: Option<Duration>) -> bool {
    !new.is_empty() && (old != new || age.is_none_or(|age| age >= REST))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_of_apt_becomes_a_list() {
        let said = "NOTE: This is only a simulation!\nReading package lists...\nInst gimp [3.0.4-2] (3.0.4-3 Debian:13.5/stable [amd64])\n\
                    Inst linux-image-7 (7.3.1-1 Debian-Backports [amd64])\nConf gimp (3.0.4-3 Debian:13.5/stable [amd64])";
        assert_eq!(read(said), "gimp 3.0.4-3\nlinux-image-7 7.3.1-1");
        assert_eq!(read("Reading package lists...\n0 upgraded, 0 newly installed"), "");
    }

    #[test]
    fn the_same_updates_are_told_once_a_week() {
        let day = Some(Duration::from_secs(24 * 60 * 60));
        assert!(is_news("", "gimp 2", None));
        assert!(!is_news("gimp 2", "gimp 2", day));
        assert!(is_news("gimp 2", "gimp 3", day));
        assert!(is_news("gimp 2", "gimp 2", Some(REST)));
        assert!(!is_news("gimp 2", "", Some(REST)));
    }
}
