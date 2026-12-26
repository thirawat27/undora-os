//! The people who use this computer: who they are, who comes in without being asked, and what the
//! keys of the computer do. The dialogs run as the person; what changes the system runs through
//! `pkexec`, which asks for the password.

use crate::dialog;
use crate::run::output;
use crate::words::Word;
use std::io::{BufRead, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

/// Printers, the network and Bluetooth without the password each time, as the installer does it.
const GROUPS: &str = "users,audio,video,lpadmin,netdev,bluetooth,plugdev";
const PICTURES: &str = "/var/lib/AccountsService/icons";
/// No picture of a face is larger than this.
const MOST: u64 = 2 << 20;

/// greetd reads this file in the place of its own while somebody comes in without being asked.
const GREETER: &str = "/etc/undora/greetd.toml";
const GREETER_SERVICE: &str = "/etc/systemd/system/greetd.service.d/undora-auto-login.conf";
const BUTTONS: &str = "/etc/systemd/logind.conf.d/undora-buttons.conf";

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
        (1000..60_000).contains(&number).then(|| Person {
            name: parts[0].to_string(),
            full: full.to_string(),
            manages: managers.contains(&parts[0]),
        })
    };
    passwd.lines().filter_map(person).collect()
}

fn all() -> Result<Vec<Person>, String> {
    let read = |file: &str| std::fs::read_to_string(file).map_err(|error| format!("{file}: {error}"));
    Ok(people(&read("/etc/passwd")?, &read("/etc/group")?))
}

pub fn list() -> Result<String, String> {
    let line = |person: Person| {
        format!("{}  {}{}", person.name, person.full, if person.manages { "  (administrator)" } else { "" })
    };
    Ok(all()?.into_iter().map(line).collect::<Vec<_>>().join("\n"))
}

// ---- With the rights of an administrator

fn need_root() -> Result<(), String> {
    match output("id", &["-u"])?.as_str() {
        "0" => Ok(()),
        _ => Err("this needs the rights of an administrator".to_string()),
    }
}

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
    let mut password = String::new();
    std::io::stdin().lock().read_line(&mut password).map_err(|error| error.to_string())?;
    let password = password.trim_end_matches('\n');
    if password.is_empty() {
        return Err("there is no password in the first line of the input".to_string());
    }
    let groups = if manages { format!("{GROUPS},sudo") } else { GROUPS.to_string() };
    output(
        "useradd",
        &["--create-home", "--shell", "/bin/bash", "--groups", &groups, "--comment", full, name],
    )?;
    if let Err(error) = set_password(name, password) {
        // An account that nobody can use helps nobody.
        let _ = output("userdel", &["--remove", name]);
        return Err(error);
    }
    Ok(format!("{name} can log in now"))
}

fn set_password(name: &str, password: &str) -> Result<(), String> {
    let mut child = Command::new("chpasswd")
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("chpasswd: {error}"))?;
    let written =
        child.stdin.take().map(|mut input| input.write_all(format!("{name}:{password}\n").as_bytes()));
    let result = child.wait_with_output().map_err(|error| format!("chpasswd: {error}"))?;
    match (written, result.status.success()) {
        (Some(Ok(())), true) => Ok(()),
        _ => Err(format!("chpasswd: {}", String::from_utf8_lossy(&result.stderr).trim())),
    }
}

/// Takes an account away. The files stay where they are.
pub fn remove(name: &str) -> Result<String, String> {
    need_root()?;
    let all = all()?;
    let person = all.iter().find(|person| person.name == name);
    let person = person.ok_or_else(|| format!("there is nobody with the name {name}"))?;
    if std::env::var("PKEXEC_UID").or_else(|_| std::env::var("SUDO_UID")).ok()
        == output("id", &["-u", name]).ok()
    {
        return Err("you cannot remove yourself".to_string());
    }
    if person.manages && all.iter().filter(|person| person.manages).count() == 1 {
        return Err(format!("{name} is the only administrator"));
    }
    if auto_login().as_deref() == Some(name) {
        set_auto_login(None)?;
    }
    output("userdel", &[name])?;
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
            write(
                GREETER,
                &format!("{usual}\n[initial_session]\ncommand = \"undora-session\"\nuser = \"{name}\"\n"),
            )?;
            write(GREETER_SERVICE, &format!("[Service]\nExecStart=\nExecStart=greetd --config {GREETER}\n"))?;
            format!("{name} comes in without a password after the start of the computer")
        }
    };
    output("systemctl", &["daemon-reload"])?;
    Ok(answer)
}

fn write(file: &str, text: &str) -> Result<(), String> {
    let folder = Path::new(file).parent().unwrap_or(Path::new("/"));
    std::fs::create_dir_all(folder)
        .and_then(|()| std::fs::write(file, text))
        .map_err(|error| format!("{file}: {error}"))
}

/// What the lid and the power button do, in the words of logind.
pub fn set_button(button: &str, action: &str) -> Result<String, String> {
    need_root()?;
    let now = std::fs::read_to_string(BUTTONS).unwrap_or_default();
    write(BUTTONS, &with_button(&now, button, action)?)?;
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

/// Takes the picture of the one who asks from the input.
pub fn set_face() -> Result<String, String> {
    need_root()?;
    let number = std::env::var("PKEXEC_UID").map_err(|_| "this is only for pkexec".to_string())?;
    let name = output("id", &["-un", &number])?;
    let mut picture = Vec::new();
    std::io::stdin().take(MOST + 1).read_to_end(&mut picture).map_err(|error| error.to_string())?;
    if picture.len() as u64 > MOST || !picture.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("this is not a small PNG picture".to_string());
    }
    std::fs::create_dir_all(PICTURES).map_err(|error| format!("{PICTURES}: {error}"))?;
    let file = Path::new(PICTURES).join(&name);
    std::fs::write(&file, picture).map_err(|error| format!("{}: {error}", file.display()))?;
    Ok(format!("{name} has a new picture"))
}

// ---- The dialogs

/// Runs `undora` again with the rights of an administrator. `None` is somebody who did not say who
/// they are.
fn with_rights(words: &[&str], input: &[u8]) -> Result<Option<()>, String> {
    let mut child = Command::new("pkexec")
        .arg("/usr/bin/undora")
        .args(words)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("pkexec: {error}"))?;
    // It fails when nobody reads it, and then the program says why.
    let _ = child.stdin.take().map(|mut pipe| pipe.write_all(input));
    let result = child.wait_with_output().map_err(|error| format!("pkexec: {error}"))?;
    match result.status.code() {
        Some(0) => Ok(Some(())),
        Some(126 | 127) => Ok(None),
        _ => Err(String::from_utf8_lossy(&result.stderr).trim().to_string()),
    }
}

/// Shows everybody, and adds or removes somebody.
pub fn window() -> Result<String, String> {
    let title = Word::People.say();
    let me = output("id", &["-un"])?;
    loop {
        let all = all()?;
        let row = |person: &Person| {
            let rights = if person.manages { Word::MayManage } else { Word::MayUse };
            [&person.name, &person.full, &person.name, rights.say()].map(ToString::to_string).to_vec()
        };
        let mut rows =
            vec![vec!["+".to_string(), Word::AddPerson.say().to_string(), String::new(), String::new()]];
        rows.extend(all.iter().map(row));
        let columns = ["", "", ""];
        let Some(chosen) = dialog::choose(title, "", Word::Choose.say(), &columns, &rows) else {
            return Ok(String::new());
        };
        if chosen == "+" {
            add_window(&all)?;
        } else if chosen == me {
            dialog::tell(title, Word::ThatIsYou.say());
        } else if let Some(person) = all.iter().find(|person| person.name == chosen) {
            let files = format!("/home/{}", person.name);
            let text =
                format!("{}\n\n{}", Word::RemovePerson.with(&person.full), Word::FilesStay.with(&files));
            if dialog::ask(title, &text, Word::Remove.say(), Word::NotNow.say()) {
                with_rights(&["people", "remove", &person.name], b"")?;
            }
        }
    }
}

fn add_window(there: &[Person]) -> Result<(), String> {
    let title = Word::AddPerson.say();
    loop {
        let entries = [Word::FullName, Word::LoginName];
        let choices = [Word::MayUse, Word::MayManage].map(Word::say);
        let Some(answers) = dialog::person(title, &entries, &choices) else { return Ok(()) };
        let [full, name, password, again, rights] = &answers;
        let name = if name.trim().is_empty() { login_name(full) } else { name.trim().to_string() };
        if !is_full_name(full) || !is_name(&name) || there.iter().any(|person| person.name == name) {
            dialog::tell(title, Word::BadName.say());
        } else if password.is_empty() || password != again {
            dialog::tell(title, Word::NotTheSame.say());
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

/// Lets the person choose a picture, and makes it as large as the login needs it.
pub fn face_window() -> Result<String, String> {
    let title = Word::MyPicture.say();
    let Some(file) = dialog::picture_file(title) else { return Ok(String::new()) };
    let bytes = std::fs::read(&file).map_err(|error| format!("{file}: {error}"))?;
    let kind = match &bytes[..] {
        [0x89, b'P', b'N', b'G', ..] => "png",
        [0xFF, 0xD8, ..] => "jpeg",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "webp",
        _ => return Err(format!("{file}: PNG, JPEG, WebP")),
    };
    let encoded = Command::new("base64")
        .args(["--wrap=0", "--", &file])
        .output()
        .map_err(|error| format!("base64: {error}"))?;
    let drawing = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"256\" height=\"256\"><image width=\"256\" \
         height=\"256\" preserveAspectRatio=\"xMidYMid slice\" href=\"data:image/{kind};base64,{}\"/></svg>",
        String::from_utf8_lossy(&encoded.stdout)
    );
    let mut child = Command::new("rsvg-convert")
        .arg("--unlimited")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| format!("rsvg-convert: {error}"))?;
    let _ = child.stdin.take().map(|mut input| input.write_all(drawing.as_bytes()));
    let picture = child.wait_with_output().map_err(|error| format!("rsvg-convert: {error}"))?;
    if !picture.status.success() {
        return Err(format!("{file}: rsvg-convert"));
    }
    with_rights(&["people", "face"], &picture.stdout)?;
    Ok(String::new())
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
        let text = "[default_session]\nuser = \"_greetd\"\n\n[initial_session]\ncommand = \"undora-session\"\nuser = \"mali\"\n";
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
