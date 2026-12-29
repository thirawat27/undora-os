//! The people who use this computer: who they are, who comes in without being asked, and what the
//! keys of the computer do. The dialogs run as the person; what changes the system runs through
//! `pkexec`, which asks for the password.

use crate::dialog;
use crate::run::{need_root, output, replace, who_asks, with_rights};
use crate::words::Word;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use undora_shared::page::{Page, Row};
use undora_shared::people::{NUMBERS, PICTURES, read_password, set_password};

/// Printers, the network and Bluetooth without the password each time, as the installer does it.
const GROUPS: &str = "users,audio,video,lpadmin,netdev,bluetooth,plugdev";

/// greetd reads this file in the place of its own while somebody comes in without being asked.
const GREETER: &str = "/etc/undora/greetd.toml";
const GREETER_SERVICE: &str = "/etc/systemd/system/greetd.service.d/undora-auto-login.conf";
const BUTTONS: &str = "/etc/systemd/logind.conf.d/undora-buttons.conf";

const HOMES: &str = "/home";
/// The highest number that somebody had who was removed. Their files can be anywhere, also in the
/// earlier versions of /home, and belong to whoever has the number.
const LAST_NUMBER: &str = "/var/lib/undora/last-number";

#[derive(Debug, Eq, PartialEq)]
struct Person {
    name: String,
    full: String,
    manages: bool,
}

fn people(passwd: &str, group: &str) -> Vec<Person> {
    let managers = group.lines().find_map(|line| line.strip_prefix("sudo:")).unwrap_or_default();
    let managers: Vec<&str> = managers.rsplit(':').next().unwrap_or_default().split(',').collect();
    let person = |line: &str| {
        let parts: Vec<&str> = line.split(':').collect();
        let number: u32 = parts.get(2)?.parse().ok()?;
        let full = parts.get(4)?.split(',').next().filter(|full| !full.is_empty()).unwrap_or(parts[0]);
        NUMBERS.contains(&number).then(|| Person {
            name: parts[0].to_string(),
            full: full.to_string(),
            manages: managers.contains(&parts[0]),
        })
    };
    passwd.lines().filter_map(person).collect()
}

fn all() -> Result<Vec<Person>, String> {
    Ok(people(&read("/etc/passwd")?, &read("/etc/group")?))
}

fn read(file: &str) -> Result<String, String> {
    std::fs::read_to_string(file).map_err(|error| format!("{file}: {error}"))
}

pub fn list() -> Result<String, String> {
    let line = |person: Person| {
        format!("{}  {}{}", person.name, person.full, if person.manages { "  (administrator)" } else { "" })
    };
    Ok(all()?.into_iter().map(line).collect::<Vec<_>>().join("\n"))
}

// ---- With the rights of an administrator

/// Lowercase letters, digits and `-`, as every program can use it.
fn is_name(name: &str) -> bool {
    let is_part = |letter: char| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '-';
    name.len() <= 31 && name.starts_with(|c: char| c.is_ascii_lowercase()) && name.chars().all(is_part)
}

/// The file of the accounts has its own signs between its parts.
fn is_full_name(name: &str) -> bool {
    !name.trim().is_empty()
        && name.len() <= 120
        && !name.contains([':', ',', '='])
        && !name.contains(char::is_control)
}

/// Makes an account. The password is the first line of the input: everybody can read the words of
/// a command.
pub fn add(name: &str, full: &str, manages: bool) -> Result<String, String> {
    need_root()?;
    if !is_name(name) {
        return Err(format!("{name}: a name for the login has only small letters, digits and -"));
    }
    if !is_full_name(full) {
        return Err("a name cannot be empty or have : , or = in it".to_string());
    }
    let password = read_password()?;
    let home = Path::new(HOMES).join(name);
    if std::fs::symlink_metadata(&home).is_ok() {
        return Err(format!("{} is there already, from somebody else; move it away first", home.display()));
    }
    let passwd = read("/etc/passwd")?;
    let used = users(&passwd).chain(owners(HOMES)?).chain(last_number());
    let number = next_number(used).ok_or("every number for a person is taken")?.to_string();
    let groups = if manages { format!("{GROUPS},sudo") } else { GROUPS.to_string() };
    let words = ["--create-home", "--shell", "/bin/bash", "--uid", &number, "--groups", &groups];
    output("useradd", &[&words[..], &["--comment", full, name]].concat())?;
    if let Err(error) = set_password(name, &password) {
        // An account that nobody can use helps nobody.
        let _ = output("userdel", &["--remove", name]);
        return Err(error);
    }
    Ok(format!("{name} can log in now"))
}

/// The numbers in the text of /etc/passwd.
fn users(passwd: &str) -> impl Iterator<Item = u32> {
    passwd.lines().filter_map(|line| line.split(':').nth(2)?.parse().ok())
}

/// The numbers to which the folders in a folder belong.
fn owners(folder: &str) -> Result<impl Iterator<Item = u32>, String> {
    let homes = std::fs::read_dir(folder).map_err(|error| format!("{folder}: {error}"))?;
    Ok(homes.flatten().filter_map(|home| Some(home.metadata().ok()?.uid())))
}

fn last_number() -> Option<u32> {
    std::fs::read_to_string(LAST_NUMBER).ok()?.trim().parse().ok()
}

/// The number for a new person: one that nobody had before, because files may still belong to it.
fn next_number(used: impl Iterator<Item = u32>) -> Option<u32> {
    let last = used.filter(|number| NUMBERS.contains(number)).max();
    Some(last.map_or(NUMBERS.start, |last| last + 1)).filter(|number| NUMBERS.contains(number))
}

/// Takes an account away. The files stay where they are.
pub fn remove(name: &str) -> Result<String, String> {
    need_root()?;
    let all = all()?;
    let person = all.iter().find(|person| person.name == name);
    let person = person.ok_or_else(|| format!("there is nobody with the name {name}"))?;
    let number: u32 = output("id", &["-u", name])?.parse().map_err(|_| format!("{name} has no number"))?;
    if who_asks() == Some(number) {
        return Err("you cannot remove yourself".to_string());
    }
    if person.manages && all.iter().filter(|person| person.manages).count() == 1 {
        return Err(format!("{name} is the only administrator"));
    }
    let last = last_number().map_or(number, |last| last.max(number));
    replace(LAST_NUMBER, &format!("{last}\n"))?;
    // It refuses for somebody who is logged in, and then nothing else has changed.
    output("userdel", &[name])?;
    if auto_login().as_deref() == Some(name) {
        set_auto_login(None)?;
    }
    let _ = std::fs::remove_file(Path::new(PICTURES).join(name));
    Ok(format!("{name} cannot log in any more; the files are still in /home/{name}"))
}

/// Who comes in without being asked after the start of the computer.
fn auto_login() -> Option<String> {
    read_auto_login(&std::fs::read_to_string(GREETER).ok()?)
}

fn read_auto_login(text: &str) -> Option<String> {
    let after = text.split_once("[initial_session]")?.1;
    let line = after.lines().find_map(|line| line.trim().strip_prefix("user = "))?;
    Some(line.trim_matches('"').to_string())
}

/// Only the first login after the start is without a password: after a logout the system asks.
pub fn set_auto_login(name: Option<&str>) -> Result<String, String> {
    need_root()?;
    let gone = |file: &str| match std::fs::remove_file(file) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(format!("{file}: {error}")),
        _ => Ok(()),
    };
    let answer = match name {
        None => {
            gone(GREETER_SERVICE)?;
            gone(GREETER)?;
            "the computer asks for a password".to_string()
        }
        Some(name) => {
            if !all()?.iter().any(|person| person.name == name) {
                return Err(format!("there is nobody with the name {name}"));
            }
            let usual = std::fs::read_to_string("/etc/greetd/config.toml")
                .map_err(|error| format!("/etc/greetd/config.toml: {error}"))?;
            replace(
                GREETER,
                &format!("{usual}\n[initial_session]\ncommand = \"plumora-session\"\nuser = \"{name}\"\n"),
            )?;
            replace(
                GREETER_SERVICE,
                &format!("[Service]\nExecStart=\nExecStart=greetd --config {GREETER}\n"),
            )?;
            format!("{name} comes in without a password after the start of the computer")
        }
    };
    output("systemctl", &["daemon-reload"])?;
    Ok(answer)
}

/// What the lid and the power button do, in the words of logind.
pub fn set_button(button: &str, action: &str) -> Result<String, String> {
    need_root()?;
    let now = std::fs::read_to_string(BUTTONS).unwrap_or_default();
    replace(BUTTONS, &with_button(&now, button, action)?)?;
    output("systemctl", &["reload", "systemd-logind"])?;
    Ok(format!("{button}: {action}"))
}

fn with_button(text: &str, button: &str, action: &str) -> Result<String, String> {
    let key = match button {
        "lid" => "HandleLidSwitch",
        "power" => "HandlePowerKey",
        _ => return Err(format!("{button}: only the lid and power can be set")),
    };
    if !["suspend", "lock", "poweroff", "ignore"].contains(&action) {
        return Err(format!("{action}: use suspend, lock, poweroff or ignore"));
    }
    let others = text.lines().filter(|line| line.contains('=') && !line.starts_with(&format!("{key}=")));
    let mut lines: Vec<String> = others.map(str::to_string).collect();
    lines.push(format!("{key}={action}"));
    lines.sort();
    Ok(format!("[Login]\n{}\n", lines.join("\n")))
}

// ---- The dialogs

/// Shows everybody, and adds or removes somebody.
pub fn window() -> Result<String, String> {
    let title = Word::People.say();
    let me = output("id", &["-un"])?;
    loop {
        let all = all()?;
        let wish = match dialog::show(&page(&all, &me)) {
            Some(answer) => answer.map(|answer| match answer.rows.into_iter().next() {
                Some(name) if answer.button == "row" => name,
                _ => NEW.to_string(),
            }),
            None => choose(&all),
        };
        let Some(wish) = wish else { return Ok(String::new()) };
        if wish == NEW {
            add_window(&all)?;
        } else if wish == me {
            dialog::tell(title, Word::ThatIsYou.say());
        } else if let Some(person) = all.iter().find(|person| person.name == wish) {
            let files = format!("{HOMES}/{}", person.name);
            let text =
                format!("{}\n\n{}", Word::RemovePerson.with(&person.full), Word::FilesStay.with(&files));
            if dialog::ask(title, &text, Word::Remove.say(), Word::NotNow.say()) {
                with_rights(&["people", "remove", &person.name], b"")?;
            }
        }
    }
}

/// In place of a person: a new one. No login has such a name.
const NEW: &str = "+";

fn rights(person: &Person) -> &'static str {
    if person.manages { Word::MayManage } else { Word::MayUse }.say()
}

fn icon(person: &Person) -> &'static str {
    if person.manages { "contacts" } else { "guest" }
}

/// Everybody, with a button that removes them. Nobody can remove themselves.
fn page(all: &[Person], me: &str) -> Page {
    let row = |person: &Person| {
        // Many people have only one name.
        let login = if person.name == person.full { "" } else { &person.name };
        let parts: Vec<&str> = [login, rights(person)].into_iter().filter(|part| !part.is_empty()).collect();
        let action = if person.name == me { "" } else { Word::Remove.say() };
        Row {
            text: parts.join(" · "),
            action: action.to_string(),
            ..Row::new(&person.name, icon(person), &person.full)
        }
    };
    let yes = Word::AddPerson.say().to_string();
    Page { rows: all.iter().map(row).collect(), yes, ..dialog::page(Word::People.say(), "") }
}

/// The same where the desktop cannot show it.
fn choose(all: &[Person]) -> Option<String> {
    let row = |person: &Person| Row {
        text: if person.name == person.full { String::new() } else { person.name.clone() },
        value: rights(person).to_string(),
        ..Row::new(&person.name, icon(person), &person.full)
    };
    let mut rows: Vec<Row> = all.iter().map(row).collect();
    rows.push(Row::new(NEW, "users", Word::AddPerson.say()));
    let yes = Word::Choose.say().to_string();
    dialog::choose(Page { rows, yes, ..dialog::page(Word::People.say(), "") })?.rows.into_iter().next()
}

fn add_window(there: &[Person]) -> Result<(), String> {
    let title = Word::AddPerson.say();
    let entries = [Word::FullName, Word::LoginName].map(Word::say);
    let choices = [Word::MayUse, Word::MayManage].map(Word::say);
    // What was typed stays, with the reason why it was not taken.
    let (mut answers, mut wrong) = (<[String; 5]>::default(), "");
    loop {
        let rights = Word::Rights.say();
        let Some(typed) = dialog::person(title, &entries, rights, &choices, &answers, wrong) else {
            return Ok(());
        };
        answers = typed;
        let [full, name, password, again, rights] = &answers;
        let name = if name.trim().is_empty() { login_name(full) } else { name.trim().to_string() };
        if !is_full_name(full) || !is_name(&name) || there.iter().any(|person| person.name == name) {
            wrong = Word::BadName.say();
        } else if let Some(why) = dialog::why_not(password, again) {
            wrong = why.say();
        } else {
            let way = if rights == choices[1] { "add-administrator" } else { "add" };
            let done = with_rights(&["people", way, &name, full.trim()], format!("{password}\n").as_bytes())?;
            if done.is_some() {
                dialog::notify_as("users", title, Word::PersonAdded.with(full.trim()).as_str());
            }
            return Ok(());
        }
    }
}

/// `Mali Srisuk` as `mali`. Names in other letters have none.
fn login_name(full: &str) -> String {
    let first = full.split_whitespace().next().unwrap_or_default();
    first.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).take(31).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn people_are_told_from_services() {
        let passwd = "root:x:0:0:root:/root:/bin/bash\nmali:x:1000:1000:Mali Srisuk,,,:/home/mali:/bin/bash\n\
                      a:x:1001:1001::/home/a:/bin/sh\nundora-guest:x:60000:60000:Guest:/x:/bin/bash\n";
        let person =
            |name: &str, full: &str, manages| Person { name: name.into(), full: full.into(), manages };
        let found = people(passwd, "adm:x:4:a\nsudo:x:27:mali,other\n");
        assert_eq!(found, [person("mali", "Mali Srisuk", true), person("a", "a", false)]);
        assert!(!people(passwd, "").iter().any(|person| person.manages));
    }

    #[test]
    fn a_new_person_never_gets_the_number_of_another() {
        let passwd = "root:x:0:0::/root:/bin/sh\nmali:x:1000:1000:::\nundora-guest:x:60000:60000:::\nnobody:x:65534::::\n";
        let next = |others: &[u32]| next_number(users(passwd).chain(others.iter().copied()));
        assert_eq!(next(&[]), Some(1001));
        assert_eq!(next(&[1001, 0]), Some(1002), "the files of 1001 are still in /home");
        assert_eq!(next(&[1003, 1001]), Some(1004));
        assert_eq!((next(&[59_999]), next_number([0].into_iter())), (None, Some(1000)));
    }

    #[test]
    fn names_cannot_break_the_files_of_the_system() {
        assert!(["mali", "a1", "a-b"].iter().all(|name| is_name(name)));
        assert!(
            ["", "1a", "-a", "Mali", "a b", "a:b", "มะลิ", "a\"b", "a\nb"].iter().all(|name| !is_name(name))
        );
        assert!(is_full_name("มะลิ ศรีสุข") && is_full_name("Anne-Marie O'Neil"));
        assert!(["", "  ", "a:b", "a,b", "a\nb"].iter().all(|name| !is_full_name(name)));
        assert_eq!(
            [login_name("Mali Srisuk"), login_name("มะลิ"), login_name("O'Neil X")],
            ["mali", "", "oneil"]
        );
    }

    #[test]
    fn who_comes_in_is_read_from_the_file() {
        let text = "[default_session]\nuser = \"_greetd\"\n\n[initial_session]\ncommand = \"plumora-session\"\nuser = \"mali\"\n";
        assert_eq!(read_auto_login(text).as_deref(), Some("mali"));
        assert_eq!(read_auto_login("[default_session]\nuser = \"_greetd\"\n"), None);
    }

    #[test]
    fn each_button_has_one_line() {
        let first = with_button("", "lid", "lock").unwrap();
        assert_eq!(first, "[Login]\nHandleLidSwitch=lock\n");
        let both = with_button(&first, "power", "poweroff").unwrap();
        assert_eq!(both, "[Login]\nHandleLidSwitch=lock\nHandlePowerKey=poweroff\n");
        assert_eq!(with_button(&both, "lid", "ignore").unwrap(), both.replace("=lock", "=ignore"));
        assert!(with_button("", "lid", "reboot; rm").is_err() && with_button("", "fan", "lock").is_err());
    }
}
