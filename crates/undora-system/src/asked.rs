//! The windows in which an AI asks for something: what it wants, what that changes, and its own reason.

use crate::requests::Action;
use crate::run::output;
use crate::words::Word;
use crate::{dialog, diary, files, firewall, restore};
use std::collections::HashMap;
use undora_shared::page::{Mark, Page, Row};
use undora_shared::words::without_place;

/// So many names of packages are read; the rest is only counted.
const NAMES: usize = 8;

/// What the window knows beside the request.
#[derive(Default)]
struct Known {
    /// How it is now, if one word says that.
    now: String,
    /// What the person calls it, such as the description of a service.
    name: String,
    /// A line about each package.
    about: HashMap<String, String>,
    can_go_back: bool,
}

/// The page for a request that waits, with the packages that come and go.
pub fn page(action: &Action, new: &[String], gone: &[String], why: &str) -> Page {
    build(action, new, gone, why, &know(action, new, gone))
}

/// The name of the window of an AI: the question without what it asks for.
pub fn heading() -> String {
    label(Word::AiAsks)
}

/// A word with a place for something, without that: `Its reason: {}` as `Its reason`.
fn label(word: Word) -> String {
    without_place(&word.with(""))
}

/// With a large first letter, for a line of its own.
pub fn begin(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or(String::new(), |first| first.to_uppercase().chain(letters).collect())
}

/// The first names, and how many there are beside them.
pub fn few(names: &[String], most: usize) -> String {
    let mut text = names.iter().take(most).cloned().collect::<Vec<_>>().join(", ");
    if names.len() > most {
        text += &format!(" {}", Word::AndMore.with(&(names.len() - most).to_string()));
    }
    text
}

fn know(action: &Action, new: &[String], gone: &[String]) -> Known {
    let show = |words: &[&str]| output(words[0], &words[1..]).unwrap_or_default();
    let on_or_off = |on: bool| if on { Word::On } else { Word::Off }.say().to_string();
    let mut known = Known::default();
    match action {
        Action::Install(asked) => {
            let asked: Vec<&String> = asked.iter().filter(|name| new.contains(name)).chain(gone).collect();
            known.about = descriptions(&asked);
        }
        Action::Remove(_) | Action::Update | Action::Repair | Action::CleanUp => {
            known.about = descriptions(&gone.iter().collect::<Vec<_>>());
        }
        Action::Service(name, way) => {
            known.name = show(&["systemctl", "show", "-P", "Description", "--", name]);
            // Whether it runs, or whether it starts with the computer.
            let (check, yes) = match *way {
                "enable" | "disable" => ("is-enabled", "enabled"),
                _ => ("is-active", "active"),
            };
            known.now = on_or_off(output("systemctl", &[check, "--", name]).is_ok_and(|text| text == yes));
        }
        Action::Restore(number) | Action::DeleteRestorePoint(number) => {
            if let Ok(point) = restore::find(*number) {
                known.now = files::local_time(&point.created);
                known.name = diary::in_words(&point.reason);
            }
        }
        Action::SetHostname(_) => known.now = show(&["uname", "-n"]),
        Action::SetTimezone(_) => known.now = show(&["timedatectl", "show", "-P", "Timezone"]),
        Action::SetNetworkTime(_) => {
            known.now = on_or_off(show(&["timedatectl", "show", "-P", "NTP"]) == "yes");
        }
        Action::Firewall(_) => known.now = on_or_off(firewall::is_on()),
        Action::CreateRestorePoint(_) | Action::Refresh | Action::Port(..) | Action::AddLanguage(_) => {}
    }
    known.can_go_back = show(&["findmnt", "-no", "FSTYPE", "/"]) == "btrfs";
    known
}

/// What each package is, in one line and in the language of the person where Debian has it.
fn descriptions(names: &[&String]) -> HashMap<String, String> {
    if names.is_empty() {
        return HashMap::new();
    }
    let mut words = vec!["show", "--no-all-versions", "--"];
    words.extend(names.iter().map(|name| name.as_str()));
    read_descriptions(&output("apt-cache", &words).unwrap_or_default())
}

fn read_descriptions(text: &str) -> HashMap<String, String> {
    let of = |block: &str| {
        let name = block.lines().find_map(|line| line.strip_prefix("Package: "))?;
        // `Description-md5` is a number.
        let about = block.lines().find(|line| {
            line.starts_with("Description") && !line.starts_with("Description-md5") && line.contains(": ")
        })?;
        Some((name.to_string(), begin(about.split_once(": ")?.1)))
    };
    text.split("\n\n").filter_map(of).collect()
}

fn build(action: &Action, new: &[String], gone: &[String], why: &str, known: &Known) -> Page {
    let mut page = question(action, known);
    if !gone.is_empty() {
        page.mark = Mark::Care;
    }
    page.rows.extend(packages(action, new, gone, known));
    if !why.is_empty() {
        let last = page.rows.last().map(|row| row.group.clone()).unwrap_or_default();
        // Its words are only what it says, so they stand apart from what the system knows.
        let group = if last.is_empty() { String::new() } else { label(Word::AiReason) };
        let name = if last.is_empty() { label(Word::AiReason) } else { String::new() };
        page.rows.push(Row { text: format!("“{why}”"), group, ..Row::new("", "ai", &name) });
    }
    page
}

/// What is asked, with what it is now and what it will be.
fn question(action: &Action, known: &Known) -> Page {
    let mut mark = Mark::None;
    let mut rows = Vec::new();
    let change = |icon: &str, name: Word, after: &str| Row {
        now: known.now.clone(),
        value: after.to_string(),
        ..Row::new("", icon, name.say())
    };
    let on_or_off = |on: bool| if on { Word::On } else { Word::Off }.say();
    let back = if known.can_go_back { Word::CanGoBack.say() } else { "" };
    let (head, text) = match action {
        Action::Install(names) => (Word::DoInstall.with(&few(names, 3)), back.to_string()),
        Action::Remove(names) => (Word::DoRemove.with(&few(names, 3)), back.to_string()),
        Action::Update => (Word::DoUpdate.say().to_string(), back.to_string()),
        Action::Repair => (Word::DoRepair.say().to_string(), back.to_string()),
        Action::CleanUp => (Word::DoCleanUp.say().to_string(), back.to_string()),
        Action::Refresh => (Word::DoRefresh.say().to_string(), String::new()),
        Action::CreateRestorePoint(reason) => (Word::DoKeep.with(reason), Word::WillKeep.say().to_string()),
        Action::Restore(number) => {
            mark = Mark::Care;
            rows.push(Row { text: known.name.clone(), ..Row::new("", "recent", &known.now) });
            (Word::DoRestore.with(&number.to_string()), Word::WillRestore.with(&known.now))
        }
        Action::DeleteRestorePoint(number) => {
            mark = Mark::Care;
            rows.push(Row { text: known.name.clone(), ..Row::new("", "recent", &known.now) });
            (Word::DoForget.with(&number.to_string()), Word::WillForget.say().to_string())
        }
        Action::SetTimezone(zone) => {
            rows.push(change("clock", Word::TimeZone, zone));
            (Word::DoZone.with(zone), String::new())
        }
        Action::SetHostname(name) => {
            rows.push(change("computer", Word::ThisComputer, name));
            (Word::DoName.with(name), String::new())
        }
        Action::AddLanguage(name) => (Word::DoLanguage.with(name), String::new()),
        Action::SetNetworkTime(on) => {
            rows.push(change("clock", Word::ClockRight, on_or_off(*on)));
            mark = if *on { Mark::None } else { Mark::Care };
            (if *on { Word::DoNetworkTime } else { Word::DoOwnTime }.say().to_string(), String::new())
        }
        Action::Firewall(on) => {
            rows.push(change("security", Word::Firewall, on_or_off(*on)));
            mark = if *on { Mark::Good } else { Mark::Care };
            let (head, text) = if *on {
                (Word::DoFirewallOn, Word::FirewallOn)
            } else {
                (Word::DoFirewallOff, Word::FirewallRisk)
            };
            (head.say().to_string(), text.say().to_string())
        }
        Action::Port(port, open) => {
            if *open {
                mark = Mark::Care;
                (Word::DoPortOpen.with(port), Word::FirewallRisk.say().to_string())
            } else {
                (Word::DoPortClose.with(port), String::new())
            }
        }
        Action::Service(name, way) => {
            let shown = if known.name.is_empty() { name } else { &known.name };
            let is_on = matches!(*way, "start" | "restart" | "enable");
            let after = if is_on { Word::On } else { Word::Off }.say();
            // A service that starts again is on before and after.
            let now = if *way == "restart" { String::new() } else { known.now.clone() };
            rows.push(Row {
                text: name.clone(),
                now,
                value: after.to_string(),
                ..Row::new("", "settings", shown)
            });
            mark = if is_on { Mark::None } else { Mark::Care };
            (Action::service_word(way).with(shown), String::new())
        }
    };
    for row in &mut rows {
        // It was so before.
        if row.now == row.value {
            row.now.clear();
        }
    }
    Page { mark, head: begin(&head), text, rows, ..dialog::page(&heading(), "") }
}

/// The packages that go, and those that come.
fn packages(action: &Action, new: &[String], gone: &[String], known: &Known) -> Vec<Row> {
    let mut rows = Vec::new();
    if !gone.is_empty() {
        let group = Word::WillRemove.with(&format!("({})", gone.len()));
        rows.extend(gone.iter().map(|name| Row {
            mark: Mark::Bad,
            group: group.clone(),
            ..package(name, known)
        }));
    }
    let asked = if let Action::Install(names) = action { &names[..] } else { &[] };
    let (own, parts): (Vec<&String>, Vec<&String>) = new.iter().partition(|name| asked.contains(name));
    // Below what goes, the rest needs a name of its own.
    let group =
        if gone.is_empty() { String::new() } else { Word::WillInstall.with(&format!("({})", new.len())) };
    rows.extend(own.iter().map(|name| Row { group: group.clone(), ..package(name, known) }));
    if !parts.is_empty() {
        let parts: Vec<String> = parts.into_iter().cloned().collect();
        let name = if own.is_empty() { label(Word::WillInstall) } else { Word::PartsToo.say().to_string() };
        rows.push(Row {
            text: few(&parts, NAMES),
            value: parts.len().to_string(),
            group: group.clone(),
            ..Row::new("", "file-package", &name)
        });
    }
    rows
}

fn package(name: &str, known: &Known) -> Row {
    Row { text: known.about.get(name).cloned().unwrap_or_default(), ..Row::new("", "program", name) }
}

/// The page on which an AI asks to work by itself for a while. `folder` is the one whose files it can use.
pub fn task(goal: &str, folder: Option<&str>, steps: &[String], minutes: &str) -> Page {
    let steps = steps.iter().enumerate().map(|(index, step)| format!("{}. {step}", index + 1));
    let steps = steps.collect::<Vec<_>>().join("\n");
    // What matters most is not below a long list.
    let mut rows: Vec<Row> = folder
        .map(|folder| Row {
            mark: Mark::Care,
            text: Word::TaskFolder.with(folder),
            ..Row::new("", "folder", folder)
        })
        .into_iter()
        .collect();
    rows.push(Row { text: steps, ..Row::new("", "logs", "") });
    rows.push(Row { text: Word::TaskEnds.with(minutes), ..Row::new("", "timer", "") });
    let text = begin(&label(Word::TaskAsks));
    Page { head: begin(goal), text, rows, ..dialog::page(&heading(), "") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(all: &[&str]) -> Vec<String> {
        all.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn what_makes_the_computer_less_safe_is_marked() {
        let known = Known { now: "On".to_string(), ..Known::default() };
        let off = build(&Action::Firewall(false), &[], &[], "A game needs it", &known);
        assert_eq!((off.mark, off.rows.len()), (Mark::Care, 2));
        assert_eq!(off.head, Word::DoFirewallOff.english("").replacen('t', "T", 1));
        assert_eq!((off.rows[0].now.as_str(), off.rows[0].value.as_str()), ("On", "Off"));
        assert_eq!(off.rows[1].text, "“A game needs it”");
        assert_eq!(build(&Action::Firewall(true), &[], &[], "", &known).mark, Mark::Good);
        let stop = Action::Service("cups.service".to_string(), "stop");
        assert_eq!(build(&stop, &[], &[], "", &known).mark, Mark::Care);
        // What stands still already does not change.
        let known = Known { now: "Off".to_string(), ..Known::default() };
        assert_eq!(build(&stop, &[], &[], "", &known).rows[0].now, "");
    }

    #[test]
    fn everything_that_goes_is_shown_by_its_name() {
        let action = Action::Install(names(&["gimp"]));
        let new: Vec<String> = (0..20).map(|number| format!("lib{number}")).chain(names(&["gimp"])).collect();
        let page = build(&action, &new, &names(&["vim", "nano"]), "", &Known::default());
        let shown: Vec<&str> = page.rows.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(shown, ["vim", "nano", "gimp", Word::PartsToo.english("").as_str()]);
        assert_eq!(
            (page.mark, page.rows[0].mark, page.rows[3].value.as_str()),
            (Mark::Care, Mark::Bad, "20")
        );
        assert!(page.rows[3].text.ends_with("and 12 more"), "{}", page.rows[3].text);
        // Without something that goes there is nothing to look out for.
        assert_eq!(build(&action, &new, &[], "", &Known::default()).mark, Mark::None);
    }

    #[test]
    fn a_package_has_a_line_about_it() {
        let text = "Package: gimp\nVersion: 3\nDescription-md5: 1a\nDescription-th: แก้ไขภาพ\n more\n\n\
                    Package: vim\nDescription-en: editor of text\nDescription-md5: 2b\n";
        let all = read_descriptions(text);
        assert_eq!((all["gimp"].as_str(), all["vim"].as_str()), ("แก้ไขภาพ", "Editor of text"));
    }
}
