//! What an AI may ask the system to change, and how each change is made.
//!
//! There is no free command: every request is one of these actions, and its words are checked
//! before anything runs.

use crate::diary::BY_AI;
use crate::words::Word;
use crate::{apt, boot, firewall, language, restore, run::output};
use serde_json::{Value, json};
use std::time::Duration;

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

/// What an action would do.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Effect {
    /// For the person who decides.
    pub text: String,
    /// Whether somebody could miss something afterwards: a program goes, or a service that works stops.
    pub takes: bool,
    /// The packages that come, and those that go.
    pub new: Vec<String>,
    pub gone: Vec<String>,
}

impl Effect {
    fn of(text: String) -> Self {
        Self { text, ..Self::default() }
    }
}

/// With so many restore points that nothing deletes by itself, a person decides about each new one.
const MOST_POINTS: usize = 10;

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
                // With these words the diary would tell of a way back that nobody went.
                // A restore point keeps one space where there are several.
                let reason = plain(reason, 80).split_whitespace().collect::<Vec<_>>().join(" ");
                Ok(Action::CreateRestorePoint(reason.trim_start_matches(restore::WENT_BACK).to_string()))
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

    /// The words from which `from_json` makes the same again.
    pub fn to_json(&self) -> Value {
        match self {
            Action::Install(names) => json!({ "action": "install", "packages": names }),
            Action::Remove(names) => json!({ "action": "remove", "packages": names }),
            Action::Update => json!({ "action": "update" }),
            Action::CreateRestorePoint(reason) => {
                json!({ "action": "create_restore_point", "reason": reason })
            }
            Action::Restore(number) => json!({ "action": "restore", "number": number }),
            Action::DeleteRestorePoint(number) => {
                json!({ "action": "delete_restore_point", "number": number })
            }
            Action::SetTimezone(zone) => json!({ "action": "set_timezone", "timezone": zone }),
            Action::Refresh => json!({ "action": "refresh_packages" }),
            Action::Repair => json!({ "action": "repair_packages" }),
            Action::CleanUp => json!({ "action": "clean_up" }),
            Action::Service(name, way) => json!({ "action": "service", "service": name, "way": way }),
            Action::SetHostname(name) => json!({ "action": "set_hostname", "hostname": name }),
            Action::Firewall(on) => json!({ "action": "firewall", "on": on }),
            Action::Port(port, open) => json!({ "action": "port", "port": port, "open": open }),
            Action::AddLanguage(name) => json!({ "action": "add_language", "language": name }),
            Action::SetNetworkTime(on) => json!({ "action": "set_network_time", "on": on }),
        }
    }

    /// What is done with a service, for one of `WAYS`.
    pub fn service_word(way: &str) -> Word {
        match way {
            "start" => Word::DoStart,
            "stop" => Word::DoStop,
            "enable" => Word::DoStartAlways,
            "disable" => Word::DoStartNever,
            _ => Word::DoStartAgain,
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
            Action::Service(name, way) => Self::service_word(way).english(name),
            Action::SetHostname(name) => Word::DoName.english(name),
            Action::Firewall(true) => Word::DoFirewallOn.english(""),
            Action::Firewall(false) => Word::DoFirewallOff.english(""),
            Action::Port(port, true) => Word::DoPortOpen.english(port),
            Action::Port(port, false) => Word::DoPortClose.english(port),
            Action::AddLanguage(name) => Word::DoLanguage.english(name),
            Action::SetNetworkTime(true) => Word::DoNetworkTime.english(""),
            Action::SetNetworkTime(false) => Word::DoOwnTime.english(""),
        }
    }

    /// The effect, worked out without changing anything. Fails if the action cannot work, or if others
    /// change packages for longer than this.
    pub fn preview(&self, longest: Duration) -> Result<Effect, String> {
        let packages = |verb: &str, names: &[String]| {
            simulate(verb, names, longest)?.ok_or_else(|| "nothing would change".to_string())
        };
        let text = match self {
            Action::Install(names) => return packages("install", names),
            Action::Remove(names) => return packages("remove", names),
            Action::Update => return packages(apt::UPGRADE, &[]),
            Action::CreateRestorePoint(_) => {
                // These stay until somebody deletes them, and hold the disk space of all that was there.
                let own = restore::list()?.iter().filter(|point| !point.automatic).count();
                let text = Word::WillKeep.english("");
                return Ok(Effect { takes: own >= MOST_POINTS, ..Effect::of(text) });
            }
            Action::DeleteRestorePoint(number) => {
                let point = restore::find(*number)?;
                let what = format!("{} ({})", point.created, point.reason);
                Ok(format!("{what}\n{}", Word::WillForget.english("")))
            }
            Action::Refresh => Ok(String::new()),
            // What is only unpacked is finished without a new package.
            Action::Repair => return Ok(simulate(FINISH, &[], longest)?.unwrap_or_default()),
            Action::CleanUp => return packages("autoremove", &[]),
            Action::Service(name, _) => {
                let show = ["show", "--property=LoadState,Description,ActiveState,UnitFileState", "--", name];
                let text = output("systemctl", &show)?;
                let is = |state: &str| text.lines().any(|line| line == state);
                if is("LoadState=not-found") {
                    return Err(format!("there is no service {name}"));
                }
                let takes = !is("ActiveState=failed");
                return Ok(Effect { text, takes, ..Effect::default() });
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
                let point = restore::find(*number)?;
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
        };
        text.map(Effect::of)
    }

    /// Whether it can do something else than the preview said: new lists bring other packages, and
    /// the number of a restore point that was deleted is given to the next one.
    pub fn can_change(&self) -> bool {
        matches!(
            self,
            Action::Install(_)
                | Action::Remove(_)
                | Action::Update
                | Action::Repair
                | Action::CleanUp
                | Action::Restore(_)
                | Action::DeleteRestorePoint(_)
        )
    }

    /// Whether an AI that works by itself may do this without a question. Whatever takes something
    /// away, or protects less, is for a person to decide.
    pub fn may_go_alone(&self, effect: &Effect) -> bool {
        match self {
            Action::Install(_) | Action::Update | Action::Repair | Action::CreateRestorePoint(_) => {
                !effect.takes
            }
            Action::SetTimezone(_) | Action::Refresh | Action::AddLanguage(_) | Action::SetHostname(_) => {
                true
            }
            // Without the right time certificates cannot be checked.
            Action::Firewall(on) | Action::SetNetworkTime(on) => *on,
            Action::Port(_, open) => !open,
            // Nobody misses what a service that failed was doing.
            Action::Service(_, way) => *way == "restart" && !effect.takes,
            Action::Remove(_) | Action::Restore(_) | Action::DeleteRestorePoint(_) | Action::CleanUp => false,
        }
    }

    /// `alone` is without the decision of a person: apt then stops if it would have to remove
    /// something after all.
    pub fn perform(&self, alone: bool) -> Result<String, String> {
        let run = |verb: &str, names: &[String]| {
            let options = if alone { &["-o", BY_AI, "--no-remove"][..] } else { &["-o", BY_AI] };
            apt::get(options, verb, &words(names))
        };
        match self {
            // The hook of apt makes a restore point before these.
            Action::Install(names) => run("install", names),
            Action::Update => run(apt::UPGRADE, &[]),
            Action::Remove(names) => run("remove", names),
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
            // Without a network apt only warns, and the lists would be the old ones without a word.
            Action::Refresh => apt::get(&["--error-on=any"], "update", &[]).map(|_| "done".to_string()),
            Action::Repair => {
                // The first step is dpkg alone, which does not know the hook of apt. As there, a restore point that
                // cannot be made does not stand in the way.
                let point = restore::create(&format!("apt-get {FINISH}"), true);
                if let Err(error) = point.and_then(|_| boot::after_change()) {
                    eprintln!("undora: no restore point before the repair: {error}");
                }
                apt::configure()?;
                run(FINISH, &[])
            }
            Action::CleanUp => run("autoremove", &[]),
            Action::Service(name, way) => {
                output("systemctl", &[way, "--", name]).map(|_| format!("{name}: {way}"))
            }
            Action::SetHostname(name) => {
                output("hostnamectl", &["set-hostname", "--", name]).map(|_| format!("the name is {name}"))
            }
            Action::Firewall(on) => firewall::turn(*on),
            Action::Port(port, open) => firewall::change(port, *open),
            Action::AddLanguage(name) => language::add(name, &["-o", BY_AI]),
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

fn words(names: &[String]) -> Vec<&str> {
    names.iter().map(String::as_str).collect()
}

/// What apt would do, or nothing.
fn simulate(verb: &str, packages: &[String], longest: Duration) -> Result<Option<Effect>, String> {
    // To apt a name that it does not know is a pattern if it has one of these, and a plus at the end says
    // "install". So there has to be a package with exactly this name, such as g++.
    for name in packages.iter().filter(|name| name.contains(['+', '.'])) {
        let known = output("apt-cache", &["show", "--no-all-versions", "--", name]).unwrap_or_default();
        if !has_package(&known, name) {
            return Err(format!("there is no package {name}"));
        }
    }
    let text = apt::when_idle(longest, || apt::get(&["-s"], verb, &words(packages)))??;
    Ok(effect(&text))
}

/// Whether one of the packages that apt-cache shows has this name.
fn has_package(shown: &str, name: &str) -> bool {
    shown.lines().any(|line| line.strip_prefix("Package: ") == Some(name))
}

fn effect(text: &str) -> Option<Effect> {
    let list = |start: &str| -> Vec<&str> {
        text.lines().filter_map(|line| line.strip_prefix(start)?.split(' ').next()).collect()
    };
    let (new, gone) = (list("Inst "), list("Remv "));
    let line = |word: Word, names: &[&str]| {
        if names.is_empty() {
            String::new()
        } else {
            word.english(&format!("({}): {}", names.len(), names.join(" "))) + "\n"
        }
    };
    let text = line(Word::WillInstall, &new) + &line(Word::WillRemove, &gone);
    let all = |names: Vec<&str>| names.into_iter().map(str::to_string).collect();
    (!text.is_empty()).then(|| Effect {
        text: text.trim_end().to_string(),
        takes: !gone.is_empty(),
        new: all(new),
        gone: all(gone),
    })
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

    #[test]
    fn actions_are_read() {
        let action = Action::from_json(&json!({"action": "install", "packages": ["g++", "libc6"]})).unwrap();
        assert_eq!(action.title(), "install g++ libc6");
        let reason = format!("{0}{0}Monday", restore::WENT_BACK).replace(' ', "  ");
        let action = Action::from_json(&json!({"action": "create_restore_point", "reason": reason})).unwrap();
        assert_eq!(action, Action::CreateRestorePoint("Monday".to_string()));
        let action = Action::from_json(&json!({"action": "restore", "number": 3})).unwrap();
        assert_eq!(action, Action::Restore(3));
    }

    #[test]
    fn the_window_reads_the_same_action() {
        let words = ["gimp".to_string(), "vlc".to_string()].to_vec();
        let mut all = vec![
            Action::Install(words.clone()),
            Action::Remove(words),
            Action::Update,
            Action::CreateRestorePoint("before the test".to_string()),
            Action::Restore(3),
            Action::DeleteRestorePoint(4),
            Action::SetTimezone("Asia/Bangkok".to_string()),
            Action::Refresh,
            Action::Repair,
            Action::CleanUp,
            Action::SetHostname("desk".to_string()),
            Action::Firewall(true),
            Action::Firewall(false),
            Action::Port("22/tcp".to_string(), true),
            Action::AddLanguage("he_IL.UTF-8".to_string()),
            Action::SetNetworkTime(false),
        ];
        all.extend(WAYS.map(|way| Action::Service("cups.service".to_string(), way)));
        for action in all {
            assert_eq!(Action::from_json(&action.to_json()), Ok(action));
        }
    }

    #[test]
    fn only_a_person_takes_something_away() {
        let install = Action::Install(vec!["gimp".to_string()]);
        let of = |text: &str| effect(text).unwrap();
        let (new, gone) = (of("Inst gimp (3.0 Debian)\nConf gimp (3.0 Debian)"), of("Remv vim [9.1]"));
        assert_eq!(
            (new.text.as_str(), gone.text.as_str()),
            ("Installs or upgrades (1): gimp", "Removes (1): vim")
        );
        assert!(install.may_go_alone(&new) && Action::Update.may_go_alone(&new));
        assert!(!install.may_go_alone(&of("Remv vim [9.1]\nInst gimp (3.0)")));
        assert!(!Action::Update.may_go_alone(&gone) && effect("Reading package lists...").is_none());
        assert!(!Action::Remove(vec!["gimp".to_string()]).may_go_alone(&new));
        let keep = Action::CreateRestorePoint("a".to_string());
        assert!(keep.may_go_alone(&new) && !keep.may_go_alone(&gone));
        assert!(!Action::Restore(1).may_go_alone(&new) && !Action::DeleteRestorePoint(1).may_go_alone(&new));
        assert!(!Action::CleanUp.may_go_alone(&new) && !Action::Repair.may_go_alone(&gone));
    }

    #[test]
    fn only_a_person_makes_the_computer_less_safe() {
        let nothing = Effect::default();
        assert!(
            Action::Firewall(true).may_go_alone(&nothing) && !Action::Firewall(false).may_go_alone(&nothing)
        );
        let port = |open| Action::Port("22/tcp".to_string(), open);
        assert!(port(false).may_go_alone(&nothing) && !port(true).may_go_alone(&nothing));
        assert!(!Action::SetNetworkTime(false).may_go_alone(&nothing));
        let service = |way| Action::Service("cups.service".to_string(), way);
        assert!(service("restart").may_go_alone(&nothing));
        assert!(!service("restart").may_go_alone(&Effect { takes: true, ..Effect::default() }));
        assert!(
            WAYS.iter().filter(|way| **way != "restart").all(|way| { !service(way).may_go_alone(&nothing) })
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
    fn a_name_is_no_pattern_for_apt() {
        let shown = "Package: vim\nVersion: 9\n\nPackage: g++\n";
        assert!(has_package(shown, "g++") && has_package(shown, "vim"));
        assert!(!has_package(shown, "vim+") && !has_package(shown, "v.m") && !has_package("", "python3.1"));
    }

    #[test]
    fn a_reason_cannot_write_over_the_terminal() {
        assert_eq!(plain("a\u{1b}[2Jb\nc\u{202e}d", 80), "a [2Jb c d");
        assert_eq!(plain("a\u{2028}b\u{2029}c\u{feff}d\u{61c}e\u{2060}f", 80), "a b c d e f");
        assert_eq!(plain("กขค", 2), "กข");
    }
}
