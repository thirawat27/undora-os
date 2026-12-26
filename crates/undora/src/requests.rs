//! What an AI may ask the system to change, and how each change is made.
//!
//! There is no free command: every request is one of these actions, and its words are checked
//! before anything runs.

use crate::diary::BY_AI;
use crate::words::Word;
use crate::{firewall, language, restore, run::output};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Install(Vec<String>),
    Remove(Vec<String>),
    Update,
    CreateRestorePoint(String),
    Restore(u32),
    DeleteRestorePoint(u32),
    SetTimezone(String),
    /// Loads the lists of what the sources of apt have now.
    Refresh,
    /// Finishes what an interrupted installation has left.
    Repair,
    /// Removes what came with a package that is gone.
    CleanUp,
    Service(String, &'static str),
    SetHostname(String),
    Firewall(bool),
    /// A port, and whether the network may reach it.
    Port(String, bool),
    AddLanguage(String),
    SetNetworkTime(bool),
}

/// What can be done with a service, in the words of systemd.
pub const WAYS: [&str; 5] = ["start", "stop", "restart", "enable", "disable"];

impl Action {
    /// Reads an action such as `{"action": "install", "packages": ["gimp"]}`.
    pub fn from_json(value: &Value) -> Result<Action, String> {
        match value["action"].as_str() {
            Some("install") => Ok(Action::Install(packages(&value["packages"])?)),
            Some("remove") => Ok(Action::Remove(packages(&value["packages"])?)),
            Some("update") => Ok(Action::Update),
            Some("create_restore_point") => {
                let reason = value["reason"].as_str().ok_or("a reason is missing")?;
                Ok(Action::CreateRestorePoint(plain(reason, 80)))
            }
            Some("restore") => Ok(Action::Restore(point(value)?)),
            Some("delete_restore_point") => Ok(Action::DeleteRestorePoint(point(value)?)),
            Some("set_timezone") => {
                let zone = value["timezone"].as_str().ok_or("a time zone is missing")?;
                let allowed = |c: char| c.is_ascii_alphanumeric() || "/_+-".contains(c);
                if zone.is_empty() || zone.starts_with(['-', '/']) || !zone.chars().all(allowed) {
                    return Err(format!("{} is not a time zone", plain(zone, 40)));
                }
                Ok(Action::SetTimezone(zone.to_string()))
            }
            Some("refresh_packages") => Ok(Action::Refresh),
            Some("repair_packages") => Ok(Action::Repair),
            Some("clean_up") => Ok(Action::CleanUp),
            Some("service") => {
                let name = value["service"].as_str().unwrap_or_default();
                let way = WAYS.into_iter().find(|way| value["way"] == *way);
                let way = way.ok_or_else(|| format!("way can be: {}", WAYS.join(", ")))?;
                if !is_unit(name) {
                    return Err(format!("{:?} is not a service", plain(name, 40)));
                }
                let name = if name.contains('.') { name.to_string() } else { format!("{name}.service") };
                // It is the one that carries out this request.
                if name == "undorad.service" {
                    return Err("this service can only be changed by an administrator".to_string());
                }
                Ok(Action::Service(name, way))
            }
            Some("set_hostname") => {
                let name = value["hostname"].as_str().unwrap_or_default();
                if !is_hostname(name) {
                    return Err("a name of a computer has 1 to 63 letters, digits and hyphens".to_string());
                }
                Ok(Action::SetHostname(name.to_string()))
            }
            Some("firewall") => Ok(Action::Firewall(value["on"].as_bool().ok_or("on is true or false")?)),
            Some("port") => {
                let port = firewall::parse(value["port"].as_str().unwrap_or_default());
                let open = value["open"].as_bool().ok_or("open is true or false")?;
                Ok(Action::Port(port.ok_or("a port looks like 22/tcp or 5000-5010/udp")?, open))
            }
            Some("add_language") => {
                let name = value["language"].as_str().unwrap_or_default();
                let allowed = |c: char| c.is_ascii_alphanumeric() || "_.@-".contains(c);
                if name.is_empty() || name.starts_with('-') || !name.chars().all(allowed) {
                    return Err("a language looks like he_IL.UTF-8".to_string());
                }
                Ok(Action::AddLanguage(name.to_string()))
            }
            Some("set_network_time") => {
                Ok(Action::SetNetworkTime(value["on"].as_bool().ok_or("on is true or false")?))
            }
            _ => Err("this action does not exist".to_string()),
        }
    }

    /// What a person reads before the decision.
    pub fn title(&self) -> String {
        match self {
            Action::Install(packages) => Word::DoInstall.english(&packages.join(" ")),
            Action::Remove(packages) => Word::DoRemove.english(&packages.join(" ")),
            Action::Update => Word::DoUpdate.english(""),
            Action::CreateRestorePoint(reason) => Word::DoKeep.english(reason),
            Action::Restore(number) => Word::DoRestore.english(&number.to_string()),
            Action::DeleteRestorePoint(number) => Word::DoForget.english(&number.to_string()),
            Action::SetTimezone(zone) => Word::DoZone.english(zone),
            Action::Refresh => Word::DoRefresh.english(""),
            Action::Repair => Word::DoRepair.english(""),
            Action::CleanUp => Word::DoCleanUp.english(""),
            Action::Service(name, way) => Word::DoService.english(&format!("{name}: {way}")),
            Action::SetHostname(name) => Word::DoName.english(name),
            Action::Firewall(on) => Word::DoFirewall.english(on_or_off(*on)),
            Action::Port(port, open) => {
                Word::DoFirewall.english(&format!("{port} {}", if *open { "open" } else { "closed" }))
            }
            Action::AddLanguage(name) => Word::DoLanguage.english(name),
            Action::SetNetworkTime(on) => Word::DoSetting.english(&format!("NTP: {}", on_or_off(*on))),
        }
    }

    /// The effect, worked out without changing anything. Fails if the action cannot work.
    pub fn preview(&self) -> Result<String, String> {
        match self {
            Action::Install(packages) => simulate("install", packages),
            Action::Remove(packages) => simulate("remove", packages),
            Action::Update => simulate("upgrade", &[]),
            Action::CreateRestorePoint(_) => Ok(Word::WillKeep.english("")),
            Action::DeleteRestorePoint(number) => {
                let point = known(*number)?;
                let what = format!("{} ({})", point.created, point.reason);
                Ok(format!("{what}\n{}", Word::WillForget.english("")))
            }
            Action::Refresh => Ok(String::new()),
            Action::Repair => match simulate(FINISH, &[]) {
                // What is only unpacked is finished without a new package.
                Err(error) if error == NOTHING => Ok(String::new()),
                result => result,
            },
            Action::CleanUp => simulate("autoremove", &[]),
            Action::Service(name, _) => {
                let show = ["show", "--property=LoadState,Description,ActiveState,UnitFileState", "--", name];
                let state = output("systemctl", &show)?;
                if state.lines().any(|line| line == "LoadState=not-found") {
                    return Err(format!("there is no service {name}"));
                }
                Ok(state)
            }
            Action::SetHostname(_) => output("uname", &["-n"]),
            Action::Firewall(_) | Action::Port(..) => Ok(firewall::report()),
            Action::AddLanguage(name) => {
                if language::is_known(name)? {
                    Ok(String::new())
                } else {
                    Err(format!("Debian has no language {name}"))
                }
            }
            Action::SetNetworkTime(_) => output("timedatectl", &["show", "--property=NTP,NTPSynchronized"]),
            Action::Restore(number) => {
                let point = known(*number)?;
                Ok(Word::WillRestore.english(&format!("{} ({})", point.created, point.reason)))
            }
            Action::SetTimezone(zone) => {
                let zones = output("timedatectl", &["list-timezones"])?;
                if zones.lines().any(|line| line == zone) {
                    Ok(Word::NowZone.english(&output("timedatectl", &["show", "-P", "Timezone"])?))
                } else {
                    Err(format!("there is no time zone {zone}"))
                }
            }
        }
    }

    /// Whether other packages can come or go by it than those of the preview, once the lists are new.
    pub fn depends_on_lists(&self) -> bool {
        matches!(
            self,
            Action::Install(_) | Action::Remove(_) | Action::Update | Action::Repair | Action::CleanUp
        )
    }

    /// Whether an AI that works by itself may do this without a question. Whatever takes something
    /// away, or protects less, is for a person to decide.
    pub fn may_go_alone(&self, preview: &str) -> bool {
        match self {
            Action::Install(_) | Action::Update | Action::Repair => {
                let removes = Word::WillRemove.english("");
                !preview.lines().any(|line| line.starts_with(removes.trim_end()))
            }
            Action::CreateRestorePoint(_)
            | Action::SetTimezone(_)
            | Action::Refresh
            | Action::AddLanguage(_)
            | Action::SetHostname(_) => true,
            // Without the right time certificates cannot be checked.
            Action::Firewall(on) | Action::SetNetworkTime(on) => *on,
            Action::Port(_, open) => !open,
            // Nobody misses what a service that failed was doing.
            Action::Service(_, way) => {
                *way == "restart" && preview.lines().any(|line| line == "ActiveState=failed")
            }
            Action::Remove(_) | Action::Restore(_) | Action::DeleteRestorePoint(_) | Action::CleanUp => false,
        }
    }

    /// `alone` is without the decision of a person: apt then stops if it would have to remove
    /// something after all.
    pub fn perform(&self, alone: bool) -> Result<String, String> {
        let options = ["-y", "-o", BY_AI, "-o", "DPkg::Lock::Timeout=120", "--no-remove"];
        let options = &options[..if alone { 6 } else { 5 }];
        match self {
            // The hook of apt makes a restore point before these.
            Action::Install(packages) => apt("install", packages, options),
            Action::Update => apt("upgrade", &[], options),
            Action::Remove(packages) => apt("remove", packages, options),
            Action::CreateRestorePoint(reason) => {
                restore::create(reason, false).map(|point| format!("restore point {}", point.number))
            }
            Action::Restore(number) => restore::restore(*number).map(|before| {
                format!(
                    "done after a restart; restore point {} brings the present system back",
                    before.number
                )
            }),
            Action::DeleteRestorePoint(number) => {
                restore::delete(*number).map(|()| format!("restore point {number} is gone"))
            }
            Action::Refresh => output("apt-get", &["-q", "-o", "DPkg::Lock::Timeout=120", "update"])
                .map(|_| "done".to_string()),
            Action::Repair => {
                output(
                    "env",
                    &["DEBIAN_FRONTEND=noninteractive", "dpkg", "--force-confold", "--configure", "-a"],
                )?;
                apt(FINISH, &[], options)
            }
            Action::CleanUp => apt("autoremove", &[], options),
            Action::Service(name, way) => {
                output("systemctl", &[way, "--", name]).map(|_| format!("{name}: {way}"))
            }
            Action::SetHostname(name) => {
                output("hostnamectl", &["set-hostname", "--", name]).map(|_| format!("the name is {name}"))
            }
            Action::Firewall(on) => firewall::turn(*on),
            Action::Port(port, open) => firewall::change(port, *open),
            Action::AddLanguage(name) => language::add(name),
            Action::SetNetworkTime(on) => {
                let way = if *on { "true" } else { "false" };
                output("timedatectl", &["set-ntp", way]).map(|_| format!("NTP: {}", on_or_off(*on)))
            }
            Action::SetTimezone(zone) => {
                output("timedatectl", &["set-timezone", zone]).map(|_| format!("the time zone is {zone}"))
            }
        }
    }
}

const NOTHING: &str = "nothing would change";
/// For apt: brings what a half installed package still needs.
const FINISH: &str = "--fix-broken install";

fn on_or_off(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

/// The number of a restore point in a request.
fn point(value: &Value) -> Result<u32, String> {
    let number = value["number"].as_u64().and_then(|number| u32::try_from(number).ok());
    number.ok_or_else(|| "the number of a restore point is missing".to_string())
}

fn known(number: u32) -> Result<restore::Info, String> {
    let point = restore::list()?.into_iter().find(|point| point.number == number);
    point.ok_or_else(|| format!("there is no restore point {number}"))
}

/// The name of a service, a timer or a socket of systemd.
pub fn is_unit(name: &str) -> bool {
    let known = |end: &str| matches!(end, "service" | "timer" | "socket");
    name.len() <= 200
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || "@._:-".contains(c))
        && name.rsplit_once('.').is_none_or(|(_, end)| known(end))
}

fn is_hostname(name: &str) -> bool {
    (1..=63).contains(&name.len())
        && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        && !name.starts_with('-')
        && !name.ends_with('-')
}

fn simulate(verb: &str, packages: &[String]) -> Result<String, String> {
    // To apt a plus at the end says "install", unless a package has this name, such as g++.
    for name in packages.iter().filter(|name| name.ends_with('+')) {
        output("apt-cache", &["show", "--no-all-versions", "--", name])?;
    }
    let text = apt(verb, packages, &["-s"])?;
    let list = |start: &str| -> Vec<&str> {
        text.lines().filter_map(|line| line.strip_prefix(start)?.split(' ').next()).collect()
    };
    let (new, gone) = (list("Inst "), list("Remv "));
    let line = |word: Word, names: Vec<&str>| {
        if names.is_empty() {
            String::new()
        } else {
            word.english(&format!("({}): {}", names.len(), names.join(" "))) + "\n"
        }
    };
    let summary = line(Word::WillInstall, new) + &line(Word::WillRemove, gone);
    if summary.is_empty() { Err(NOTHING.to_string()) } else { Ok(summary.trim_end().to_string()) }
}

fn apt(verb: &str, packages: &[String], options: &[&str]) -> Result<String, String> {
    let mut arguments = vec!["DEBIAN_FRONTEND=noninteractive", "apt-get", "-q"];
    arguments.extend(options);
    arguments.extend(verb.split(' '));
    arguments.push("--");
    arguments.extend(packages.iter().map(String::as_str));
    output("env", &arguments)
}

fn packages(value: &Value) -> Result<Vec<String>, String> {
    let names = value.as_array().ok_or("a list of packages is missing")?;
    if names.is_empty() || names.len() > 50 {
        return Err("name between 1 and 50 packages".to_string());
    }
    names
        .iter()
        .map(|name| {
            let name = name.as_str().unwrap_or_default();
            if is_package(name) {
                Ok(name.to_string())
            } else {
                Err(format!("{:?} is not a package", plain(name, 40)))
            }
        })
        .collect()
}

/// The rules of Debian. A name at apt can also carry an operator at its end ("vim-" removes vim,
/// "vim+" installs it); a request must not say something else than it seems to.
pub fn is_package(name: &str) -> bool {
    name.len() >= 2
        && name.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "+-.".contains(c))
        && !name.ends_with('-')
}

/// A text for one line of a terminal: without control characters, and not longer than `limit`.
/// An AI writes these texts, and a person decides by them.
pub fn plain(text: &str, limit: usize) -> String {
    let hidden = |c: char| {
        c.is_control()
            || ('\u{200b}'..='\u{200f}').contains(&c)
            // Other ways to begin a line, and to turn the direction.
            || ('\u{2028}'..='\u{202e}').contains(&c)
            || ('\u{2060}'..='\u{206f}').contains(&c)
            || matches!(c, '\u{61c}' | '\u{feff}' | '\u{3164}')
    };
    text.chars().map(|c| if hidden(c) { ' ' } else { c }).take(limit).collect::<String>().trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn actions_are_read() {
        let action = Action::from_json(&json!({"action": "install", "packages": ["g++", "libc6"]})).unwrap();
        assert_eq!(action.title(), "install g++ libc6");
        let action = Action::from_json(&json!({"action": "restore", "number": 3})).unwrap();
        assert_eq!(action, Action::Restore(3));
    }

    #[test]
    fn only_a_person_takes_something_away() {
        let install = Action::Install(vec!["gimp".to_string()]);
        let [new, gone] = [Word::WillInstall, Word::WillRemove].map(|word| word.english("(1): x"));
        assert!(install.may_go_alone(&new) && Action::Update.may_go_alone(&new));
        assert!(!install.may_go_alone(&format!("{new}\n{gone}")) && !Action::Update.may_go_alone(&gone));
        assert!(!Action::Remove(vec!["gimp".to_string()]).may_go_alone(&new));
        assert!(!Action::Restore(1).may_go_alone("") && !Action::DeleteRestorePoint(1).may_go_alone(""));
        assert!(!Action::CleanUp.may_go_alone("") && !Action::Repair.may_go_alone(&gone));
    }

    #[test]
    fn only_a_person_makes_the_computer_less_safe() {
        assert!(Action::Firewall(true).may_go_alone("") && !Action::Firewall(false).may_go_alone(""));
        let port = |open| Action::Port("22/tcp".to_string(), open);
        assert!(port(false).may_go_alone("") && !port(true).may_go_alone(""));
        assert!(!Action::SetNetworkTime(false).may_go_alone(""));
        let service = |way| Action::Service("cups.service".to_string(), way);
        assert!(service("restart").may_go_alone("LoadState=loaded\nActiveState=failed"));
        assert!(!service("restart").may_go_alone("ActiveState=active"));
        assert!(
            WAYS.iter()
                .filter(|way| **way != "restart")
                .all(|way| { !service(way).may_go_alone("ActiveState=failed") })
        );
    }

    #[test]
    fn a_service_a_name_and_a_port_are_checked() {
        let read = |request: Value| Action::from_json(&request);
        let service = |name: &str| read(json!({"action": "service", "service": name, "way": "stop"}));
        assert_eq!(service("cups"), Ok(Action::Service("cups.service".to_string(), "stop")));
        for name in ["", "-H", "--root=/", "a b", "a.mount", "../a", "undorad", "undorad.service"] {
            assert!(service(name).is_err(), "{name}");
        }
        assert!(read(json!({"action": "service", "service": "cups", "way": "mask"})).is_err());
        for name in ["", "-a", "a-", "a.b", "a b", &"a".repeat(64)] {
            assert!(read(json!({"action": "set_hostname", "hostname": name})).is_err(), "{name}");
        }
        for port in ["", "0", "22 accept", "22/icmp"] {
            assert!(read(json!({"action": "port", "port": port, "open": true})).is_err(), "{port}");
        }
        assert!(read(json!({"action": "port", "port": "22"})).is_err());
        for name in ["", "-h", "he_IL.UTF-8\nx", "a b"] {
            assert!(read(json!({"action": "add_language", "language": name})).is_err(), "{name}");
        }
        assert!(read(json!({"action": "firewall", "on": "yes"})).is_err());
    }

    #[test]
    fn words_that_could_mean_something_else_are_refused() {
        for name in
            ["", "a", "-y", "vim-", "vim=1", "./x.deb", "vim;id", "Vim", "a b", "--allow-unauthenticated"]
        {
            let request = json!({"action": "install", "packages": [name]});
            assert!(Action::from_json(&request).is_err(), "{name}");
        }
        for zone in ["", "-h", "/etc/passwd", "a;b", "a b"] {
            assert!(
                Action::from_json(&json!({"action": "set_timezone", "timezone": zone})).is_err(),
                "{zone}"
            );
        }
        for request in [
            json!({}),
            json!({"action": "run", "command": "id"}),
            json!({"action": "install", "packages": []}),
            json!({"action": "install", "packages": "vim"}),
            json!({"action": "restore", "number": -1}),
            json!({"action": "restore", "number": 4294967296_u64}),
        ] {
            assert!(Action::from_json(&request).is_err(), "{request}");
        }
    }

    #[test]
    fn a_reason_cannot_write_over_the_terminal() {
        assert_eq!(plain("a\u{1b}[2Jb\nc\u{202e}d", 80), "a [2Jb c d");
        assert_eq!(plain("a\u{2028}b\u{2029}c\u{feff}d\u{61c}e\u{2060}f", 80), "a b c d e f");
        assert_eq!(plain("กขค", 2), "กข");
    }
}
