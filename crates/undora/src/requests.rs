//! What an AI may ask the system to change, and how each change is made.
//!
//! There is no free command: every request is one of these actions, and its words are checked
//! before anything runs.

use crate::{restore, run::output};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Install(Vec<String>),
    Remove(Vec<String>),
    CreateRestorePoint(String),
    Restore(u32),
    SetTimezone(String),
}

impl Action {
    /// Reads an action such as `{"action": "install", "packages": ["gimp"]}`.
    pub fn from_json(value: &Value) -> Result<Action, String> {
        match value["action"].as_str() {
            Some("install") => Ok(Action::Install(packages(&value["packages"])?)),
            Some("remove") => Ok(Action::Remove(packages(&value["packages"])?)),
            Some("create_restore_point") => {
                let reason = value["reason"].as_str().ok_or("a reason is missing")?;
                Ok(Action::CreateRestorePoint(plain(reason, 80)))
            }
            Some("restore") => {
                let number = value["number"].as_u64().and_then(|number| u32::try_from(number).ok());
                Ok(Action::Restore(number.ok_or("the number of a restore point is missing")?))
            }
            Some("set_timezone") => {
                let zone = value["timezone"].as_str().ok_or("a time zone is missing")?;
                let allowed = |c: char| c.is_ascii_alphanumeric() || "/_+-".contains(c);
                if zone.is_empty() || zone.starts_with(['-', '/']) || !zone.chars().all(allowed) {
                    return Err(format!("{} is not a time zone", plain(zone, 40)));
                }
                Ok(Action::SetTimezone(zone.to_string()))
            }
            _ => Err("this action does not exist".to_string()),
        }
    }

    /// What a person reads before the decision.
    pub fn title(&self) -> String {
        match self {
            Action::Install(packages) => format!("install {}", packages.join(" ")),
            Action::Remove(packages) => format!("remove {}", packages.join(" ")),
            Action::CreateRestorePoint(reason) => format!("make a restore point: {reason}"),
            Action::Restore(number) => format!("go back to restore point {number}"),
            Action::SetTimezone(zone) => format!("set the time zone to {zone}"),
        }
    }

    /// The effect, worked out without changing anything. Fails if the action cannot work.
    pub fn preview(&self) -> Result<String, String> {
        match self {
            Action::Install(packages) => simulate("install", packages),
            Action::Remove(packages) => simulate("remove", packages),
            Action::CreateRestorePoint(_) => Ok("The present system is kept. Nothing changes.".to_string()),
            Action::Restore(number) => {
                let point = restore::list()?.into_iter().find(|point| point.number == *number);
                let point = point.ok_or_else(|| format!("there is no restore point {number}"))?;
                Ok(format!(
                    "The system becomes what it was at {} ({}). Files in /home stay as they are.",
                    point.created, point.reason
                ))
            }
            Action::SetTimezone(zone) => {
                let zones = output("timedatectl", &["list-timezones"])?;
                if zones.lines().any(|line| line == zone) {
                    Ok(format!(
                        "The time zone is now {}.",
                        output("timedatectl", &["show", "-P", "Timezone"])?
                    ))
                } else {
                    Err(format!("there is no time zone {zone}"))
                }
            }
        }
    }

    pub fn perform(&self) -> Result<String, String> {
        match self {
            // The hook of apt makes a restore point before these two.
            Action::Install(packages) => apt("install", packages, &["-y"]),
            Action::Remove(packages) => apt("remove", packages, &["-y"]),
            Action::CreateRestorePoint(reason) => {
                restore::create(reason, false).map(|point| format!("restore point {}", point.number))
            }
            Action::Restore(number) => restore::restore(*number).map(|before| {
                format!(
                    "done after a restart; restore point {} brings the present system back",
                    before.number
                )
            }),
            Action::SetTimezone(zone) => {
                output("timedatectl", &["set-timezone", zone]).map(|_| format!("the time zone is {zone}"))
            }
        }
    }
}

fn simulate(verb: &str, packages: &[String]) -> Result<String, String> {
    let text = apt(verb, packages, &["-s"])?;
    let list = |start: &str| -> Vec<&str> {
        text.lines().filter_map(|line| line.strip_prefix(start)?.split(' ').next()).collect()
    };
    let (new, gone) = (list("Inst "), list("Remv "));
    let line = |label: &str, names: Vec<&str>| {
        if names.is_empty() {
            String::new()
        } else {
            format!("{label} ({}): {}\n", names.len(), names.join(" "))
        }
    };
    let summary = line("Installs or upgrades", new) + &line("Removes", gone);
    if summary.is_empty() {
        Err("nothing would change".to_string())
    } else {
        Ok(summary.trim_end().to_string())
    }
}

fn apt(verb: &str, packages: &[String], options: &[&str]) -> Result<String, String> {
    let mut arguments = vec!["DEBIAN_FRONTEND=noninteractive", "apt-get", "-q"];
    arguments.extend(options);
    arguments.extend([verb, "--"]);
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
            // The rules of Debian. A name at apt can also carry an operator at its end ("vim-" removes
            // vim, "vim+" installs it); a request must not say something else than it seems to.
            let valid = name.len() >= 2
                && name.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
                && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "+-.".contains(c))
                && !name.ends_with('-');
            if valid { Ok(name.to_string()) } else { Err(format!("{:?} is not a package", plain(name, 40))) }
        })
        .collect()
}

/// A text for one line of a terminal: without control characters, and not longer than `limit`.
/// An AI writes these texts, and a person decides by them.
pub fn plain(text: &str, limit: usize) -> String {
    let hidden = |c: char| {
        c.is_control()
            || ('\u{200b}'..='\u{200f}').contains(&c)
            || ('\u{202a}'..='\u{202e}').contains(&c)
            || ('\u{2066}'..='\u{2069}').contains(&c)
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
        assert_eq!(plain("กขค", 2), "กข");
    }
}
