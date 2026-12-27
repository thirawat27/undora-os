//! What has changed on this computer, when, and by whom, and the way back to before it.

use crate::restore::{self, Info};
use crate::run::output;
use crate::words::Word;
use crate::{asked, dialog, files};
use std::fs;
use undora_shared::page::{Mark, Page, Row};

/// apt writes this down by itself.
const HISTORY: &str = "/var/log/apt/history.log";
/// The service for an AI gives this to apt, which writes it down with the command.
pub const BY_AI: &str = "Undora::By=AI";
/// A list that nobody would read to its end.
const MOST: usize = 200;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Kind {
    Installed,
    Removed,
    Updated,
    WentBack,
}

#[derive(Debug, PartialEq)]
struct Event {
    /// As `2026-12-26 13:37`.
    time: String,
    kind: Kind,
    what: String,
    /// The name of a person, `AI`, or nothing if the system did it by itself.
    who: String,
    /// The restore point from right before it.
    before: Option<u32>,
}

/// All that is known, the newest first.
fn events() -> Result<Vec<Event>, String> {
    // apt starts a new file each month.
    let old = output("zcat", &["-f", &format!("{HISTORY}.1.gz")]).unwrap_or_default();
    let new = fs::read_to_string(HISTORY).unwrap_or_default();
    let points = restore::list()?;
    let mut events = read_history(&format!("{old}\n\n{new}"), &points);
    events.extend(points.iter().filter_map(|point| {
        let what = point.reason.strip_prefix(restore::WENT_BACK)?;
        Some(Event {
            time: point.created.clone(),
            kind: Kind::WentBack,
            what: what.to_string(),
            who: String::new(),
            before: Some(point.number),
        })
    }));
    events.sort_by(|a, b| b.time.cmp(&a.time));
    events.truncate(MOST);
    Ok(events)
}

fn read_history(text: &str, points: &[Info]) -> Vec<Event> {
    let mut events = Vec::new();
    for block in text.split("\n\n") {
        let field = |name: &str| block.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(": "));
        let Some(start) = field("Start-Date") else { continue };
        let Some(time) = start.split_whitespace().collect::<Vec<_>>().join(" ").get(..16).map(str::to_string)
        else {
            continue;
        };
        let who = if field("Commandline").is_some_and(|line| line.contains(BY_AI)) {
            "AI".to_string()
        } else {
            field("Requested-By").and_then(|by| by.split(' ').next()).unwrap_or_default().to_string()
        };
        // Names with (version), or (version, automatic) for what another package needs.
        let names = |name: &str| -> Vec<(String, bool)> {
            let list = field(name).unwrap_or_default().split("), ").filter(|item| !item.is_empty());
            list.map(|item| {
                let name = item.split([':', ' ']).next().unwrap_or_default();
                (name.to_string(), item.contains(", automatic"))
            })
            .collect()
        };
        let before = before(&time, points);
        for (kind, fields) in [
            (Kind::Installed, &["Install", "Reinstall"][..]),
            (Kind::Updated, &["Upgrade", "Downgrade"]),
            (Kind::Removed, &["Remove", "Purge"]),
        ] {
            let all: Vec<(String, bool)> = fields.iter().flat_map(|field| names(field)).collect();
            if !all.is_empty() {
                let (time, who) = (time.clone(), who.clone());
                events.push(Event { time, kind, what: summary(&all), who, before });
            }
        }
    }
    events
}

/// The names that were asked for, and how many came with them.
fn summary(all: &[(String, bool)]) -> String {
    let asked = all.iter().filter(|(_, automatic)| !automatic);
    let mut names: Vec<&str> = asked.map(|(name, _)| name.as_str()).collect();
    if names.is_empty() {
        names = all.iter().map(|(name, _)| name.as_str()).collect();
    }
    names.truncate(4);
    let more = all.len() - names.len();
    names.join(", ") + &if more > 0 { format!(" +{more}") } else { String::new() }
}

/// What a restore point is from, for people: the hook of apt writes down the command.
pub fn in_words(reason: &str) -> String {
    let mut words = reason.split_whitespace();
    if !words.next().is_some_and(|program| matches!(program, "apt" | "apt-get")) {
        return reason.to_string();
    }
    let words: Vec<&str> = words.filter(|word| !word.starts_with('-') && !word.contains("::")).collect();
    let Some((verb, names)) = words.split_first() else { return reason.to_string() };
    let names: Vec<String> = names.iter().map(|name| name.to_string()).collect();
    match *verb {
        "install" | "reinstall" if !names.is_empty() => Word::DoInstall.with(&asked::few(&names, 3)),
        "remove" | "purge" if !names.is_empty() => Word::DoRemove.with(&asked::few(&names, 3)),
        "upgrade" | "full-upgrade" | "dist-upgrade" => Word::DoUpdate.say().to_string(),
        "autoremove" | "autopurge" => Word::DoCleanUp.say().to_string(),
        _ => reason.to_string(),
    }
}

/// The restore point that the hook of apt made just before: at most a few minutes earlier.
fn before(time: &str, points: &[Info]) -> Option<u32> {
    let minutes = |time: &str| -> Option<i64> {
        let mut parts = time.split(['-', ' ', ':']).map(|part| part.parse::<i64>().ok());
        let mut next = || parts.next().flatten();
        let (year, month, day) = (next()?, next()?, next()?);
        Some((((year * 12 + month) * 31 + day) * 24 + next()?) * 60 + next()?)
    };
    let then = minutes(time)?;
    let near = |point: &&Info| {
        point.automatic && minutes(&point.created).is_some_and(|made| (0..=5).contains(&(then - made)))
    };
    points.iter().rfind(near).map(|point| point.number)
}

/// For a terminal.
pub fn list() -> Result<String, String> {
    let lines = events()?.into_iter().map(|event| {
        let kind = match event.kind {
            Kind::Installed => "installed",
            Kind::Removed => "removed",
            Kind::Updated => "updated",
            Kind::WentBack => "went back to",
        };
        let who = if event.who.is_empty() { String::new() } else { format!("  by {}", event.who) };
        let back = event.before.map_or(String::new(), |number| format!("  [restore point {number}]"));
        format!("{}  {kind} {}{who}{back}", event.time, event.what)
    });
    let lines: Vec<String> = lines.collect();
    Ok(if lines.is_empty() { "nothing has changed yet".to_string() } else { lines.join("\n") })
}

pub fn window() -> Result<String, String> {
    let title = Word::Diary.say();
    let events = events()?;
    if events.is_empty() {
        dialog::tell(title, Word::DiaryNothing.say());
        return Ok(String::new());
    }
    loop {
        let Some(answer) = dialog::choose(page(&events)) else { return Ok(String::new()) };
        let chosen = answer.rows.first().and_then(|index| index.parse::<usize>().ok());
        let Some(event) = chosen.and_then(|index| events.get(index)) else { return Ok(String::new()) };
        let Some(number) = event.before else {
            dialog::tell(title, Word::NoPoint.say());
            continue;
        };
        let plain = Word::GoBeforeAsk.with(&files::local_time(&event.time));
        let index = chosen.unwrap_or_default();
        if dialog::decide(question(&events[..=index], &plain), &plain) {
            let words = ["restore-point", "restore", &number.to_string()];
            if dialog::wait_for_admin(title, Word::Working.say(), &words)?.is_some() {
                dialog::tell(title, Word::RestartNow.say());
            }
            return Ok(String::new());
        }
    }
}

/// Asks whether to go back, and shows everything since then, because all of it is undone.
fn question(undone: &[Event], plain: &str) -> Page {
    let (head, text) = plain.split_once("\n\n").unwrap_or((plain, ""));
    let rows = undone.iter().map(|event| {
        let (icon, text) = shown(event);
        let (value, group) = (files::local_time(&event.time), Word::Undone.say().to_string());
        Row { value, group, ..Row::new("", icon, &text) }
    });
    Page {
        mark: Mark::Care,
        head: head.to_string(),
        text: text.to_string(),
        rows: rows.collect(),
        yes: Word::GoBefore.say().to_string(),
        no: Word::NotNow.say().to_string(),
        ..dialog::page(Word::Diary.say(), "")
    }
}

/// The picture of an event and what it was.
fn shown(event: &Event) -> (&'static str, String) {
    let (icon, word) = match event.kind {
        Kind::Installed => ("install", Word::DiaryInstalled),
        Kind::Removed => ("trash", Word::DiaryRemoved),
        Kind::Updated => ("update", Word::DiaryUpdated),
        Kind::WentBack => ("recent", Word::DiaryWentBack),
    };
    let what = match event.what.rsplit_once(" +") {
        _ if event.kind == Kind::WentBack => in_words(&event.what),
        Some((names, more)) => format!("{names} {}", Word::AndMore.with(more)),
        None => event.what.clone(),
    };
    (if event.who == "AI" { "ai" } else { icon }, word.with(&what))
}

fn page(events: &[Event]) -> Page {
    let days = files::days(events.iter().map(|event| event.time.clone()));
    let rows = events.iter().zip(days).enumerate().map(|(index, (event, (day, time)))| {
        let (icon, name) = shown(event);
        let who = if event.who.is_empty() { "Undora OS" } else { &event.who };
        // Without a restore point the button below would only say no.
        let text = match event.before {
            Some(_) => who.to_string(),
            None => format!("{who} · {}", Word::NoPoint.say()),
        };
        Row { text, value: time, group: day, ..Row::new(&index.to_string(), icon, &name) }
    });
    let yes = Word::GoBefore.say().to_string();
    Page { rows: rows.collect(), yes, ..dialog::page(Word::Diary.say(), Word::AboutDiary.say()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(number: u32, created: &str) -> Info {
        let text = format!("created={created}\nreason=apt\nkernel=6\nautomatic=true\nproven=true\ncopy=a\n");
        Info::from_text(number, &text).unwrap()
    }

    #[test]
    fn the_history_of_apt_is_read() {
        let text = "\nStart-Date: 2026-12-26  13:02:11\nCommandline: apt install gimp\nRequested-By: anna (1000)\n\
            Install: gimp:amd64 (3.0), libgegl:amd64 (1.2, automatic), libbabl:amd64 (1, automatic)\n\
            End-Date: 2026-12-26  13:02:40\n\n\
            Start-Date: 2026-12-26  14:00:00\nCommandline: apt-get -q -o Undora::By=AI -y remove -- vim\n\
            Upgrade: a:amd64 (1, 2), b:amd64 (1, 2)\nRemove: vim:amd64 (9)\n\nStart-Date: broken\n";
        let points =
            [point(3, "2026-12-26 12:00"), point(4, "2026-12-26 13:01"), point(5, "2026-12-26 13:30")];
        let events = read_history(text, &points);
        let seen: Vec<_> =
            events.iter().map(|event| (event.kind, &*event.what, &*event.who, event.before)).collect();
        assert_eq!(
            seen,
            [
                (Kind::Installed, "gimp +2", "anna", Some(4)),
                (Kind::Updated, "a, b", "AI", None),
                (Kind::Removed, "vim", "AI", None),
            ]
        );
        assert_eq!(events[0].time, "2026-12-26 13:02");
    }

    #[test]
    fn every_kind_of_change_has_a_picture() {
        let event = |kind, who: &str| Event {
            time: "2026-12-26 13:37".to_string(),
            kind,
            what: "gimp".to_string(),
            who: who.to_string(),
            before: Some(1),
        };
        let events = [event(Kind::Installed, ""), event(Kind::Removed, "anna"), event(Kind::Updated, "AI")];
        let page = page(&events);
        let rows: Vec<_> =
            page.rows.iter().map(|row| (&*row.id, &*row.icon, &*row.text, &*row.value)).collect();
        assert_eq!(
            rows,
            [
                ("0", "install", "Undora OS", "13:37"),
                ("1", "trash", "anna", "13:37"),
                ("2", "ai", "AI", "13:37")
            ]
        );
    }

    #[test]
    fn a_row_says_when_nobody_can_go_back() {
        let event = |before| Event {
            time: "2026-12-26 13:37".to_string(),
            kind: Kind::Updated,
            what: "a, b, c, d +80".to_string(),
            who: String::new(),
            before,
        };
        let page = page(&[event(Some(1)), event(None)]);
        assert_eq!(page.rows[0].text, "Undora OS");
        assert!(page.rows[1].text.contains(Word::NoPoint.say()), "{}", page.rows[1].text);
        assert!(page.rows[0].name.ends_with("a, b, c, d and 80 more"), "{}", page.rows[0].name);
    }

    #[test]
    fn everything_since_then_is_undone() {
        let event = |what: &str| Event {
            time: "2026-12-26 13:37".to_string(),
            kind: Kind::Installed,
            what: what.to_string(),
            who: String::new(),
            before: Some(1),
        };
        let page = question(&[event("gimp"), event("vlc")], "Go back?\n\nFiles stay.");
        assert_eq!((page.head.as_str(), page.text.as_str(), page.rows.len()), ("Go back?", "Files stay.", 2));
    }

    #[test]
    fn a_command_of_apt_becomes_words() {
        assert_eq!(in_words("apt-get install vlc"), Word::DoInstall.with("vlc"));
        assert_eq!(
            in_words("apt-get -q -o Undora::By=AI -y remove -- vim nano"),
            Word::DoRemove.with("vim, nano")
        );
        assert_eq!(in_words("apt-get -y upgrade"), Word::DoUpdate.say());
        for reason in ["before the test", "apt", "apt update", ""] {
            assert_eq!(in_words(reason), reason);
        }
    }

    #[test]
    fn a_point_over_midnight_is_near() {
        assert_eq!(before("2026-12-26 00:01", &[point(1, "2026-12-25 23:59")]), Some(1));
        assert_eq!(before("2026-12-26 00:01", &[point(1, "2026-12-26 00:02")]), None);
        assert_eq!(before("broken", &[point(1, "2026-12-26 00:02")]), None);
    }
}
