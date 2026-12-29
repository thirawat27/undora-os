//! The part of the command `undora` that needs all of Undora OS. `/usr/bin/undora` hands over to it what is no
//! tool of the desktop. It runs on Linux only: `cargo undora unit` tests it from Windows.
#![cfg(target_os = "linux")]

mod agent;
mod ai;
mod asked;
mod backup;
mod boot;
mod daemon;
mod diary;
mod disk;
mod doctor;
mod files;
mod firewall;
mod guest;
mod hands;
mod kernels;
mod language;
mod people;
mod requests;
mod restore;
mod scrub;
mod security;
mod state;
mod tools;
mod trial;
mod updates;
mod windows;
mod words;

use serde_json::json;
use std::path::Path;
use std::process::ExitCode;
use undora_shared::dialog::or_tell;
use undora_shared::{apt, command, dialog, layout, run};

/// What this program does, for a person.
const COMMANDS: &str = "  restore-point create [reason]   keeps the system as it is now
  restore-point list              shows what you can go back to
  restore-point restore <number>  goes back, with the next start
  restore-point delete <number>
  state export <folder> [file...] writes the programs, the settings and these dotfiles down
  state diff <folder>             shows what this computer lacks
  state apply <folder> [--yes]    makes this computer the same
  ai on | off                     lets an AI ask for changes, or stops that (off at first)
  ai serve                        the connection for an AI: the Model Context Protocol
  ai requests                     shows what the AI asks for
  ai approve <number>             does what was asked
  ai deny <number>
  ai level [ask | helper | automatic] [hours]
                                  how much an AI may do by itself, for 8 hours or as long as you say
  ai stop                         takes all of that back at once
  files list                      the earlier versions of /home
  files restore <file> <time>     puts a version beside the present file
  files on | off                  keeps a version every hour, or no new ones
  backup use <folder>             backs up your files to that disk; asks for a password
  backup now | list | off
  backup restore <id> [name]      brings a backup, or a part of it, into a new folder
  from-windows                    copies files from a Windows on this computer
  guest on | off                  lets anyone in without a password; nothing they save stays
  try <package>                   runs a program in a copy of the system, before you install it
  diary                           what has changed, when, by whom, and the way back
  doctor                          says what is wrong with this computer, and what helps
  updates                         lists the packages with a new version
  security                        what protects this computer, and what does not
  people                          lists who uses this computer; --window adds and removes somebody
  people add | add-administrator <name> <full name>
                                  makes an account; the password is the first line of the input
  people remove <name>            takes an account away; the files stay
  auto-login on <name> | off      lets somebody in without a password after the start
  button lid | power <action>     what the lid and the power button do: suspend, lock, poweroff, ignore
  language                        lists all languages of Debian
  language use <name>             speaks one after the next login
  language add <name>             builds one, with the words of the programs, such as: he_IL.UTF-8
  firewall [on | off]             shows the firewall, or turns it on or off
  firewall open | close <port>    lets the network reach a port, such as 22/tcp, or stops that
  flathub on | off                shows the programs of Flathub in the store
  non-free on | off               lets apt install what Debian keeps apart, such as Steam";

fn main() -> ExitCode {
    dialog::add_pictures(words::PICTURES);
    command::run(command)
}

fn command(arguments: &[&str]) -> Result<String, String> {
    match arguments {
        ["restore-point", "create", reason @ ..] => {
            let reason = if reason.is_empty() { "made by hand".to_string() } else { reason.join(" ") };
            let point = restore::create(&reason, false)?;
            Ok(format!("restore point {}: {}", point.number, point.reason))
        }
        ["restore-point", "before-apt"] => {
            let point = restore::create(&apt_command(), true)?;
            Ok(format!("undora: restore point {} (before: {})", point.number, point.reason))
        }
        ["restore-point", "list"] => {
            let points = restore::list()?;
            if points.is_empty() {
                return Ok("there are no restore points yet".to_string());
            }
            let lines = points.iter().rev().map(|point| {
                format!("{:>4}  {}  {}  ({})", point.number, point.created, point.reason, point.kernel)
            });
            Ok(lines.collect::<Vec<_>>().join("\n"))
        }
        ["restore-point", "restore", number] => {
            let before = restore::restore(parse(number)?)?;
            Ok(format!(
                "done; restart to use it. Restore point {} brings the present system back.",
                before.number
            ))
        }
        ["restore-point", "delete", number] => {
            restore::delete(parse(number)?)?;
            Ok(format!("restore point {number} is deleted"))
        }
        ["state", "export", folder, dotfiles @ ..] => state::export(Path::new(folder), dotfiles),
        ["state", "diff", folder] => state::diff(Path::new(folder)),
        ["state", "apply", folder] => state::apply(Path::new(folder), false),
        ["state", "apply", folder, "--yes"] => state::apply(Path::new(folder), true),
        ["state", "install", packages @ ..] => state::install_checked(packages),
        ["state", "choose"] => tools::choose_state(),
        ["state", "first-session"] => or_tell(tools::first_session()),
        ["ai", "on"] => {
            daemon::turn_on()?;
            Ok("An AI can now ask for changes. Its program is: undora ai serve\n\
                Others on this computer can use it after: sudo adduser <name> undora-ai"
                .to_string())
        }
        ["ai", "off"] => {
            daemon::turn_off()?;
            Ok("An AI can no longer ask for changes.".to_string())
        }
        ["ai", "serve"] => ai::serve(),
        ["ai", "requests"] => {
            let answer = daemon::send(daemon::DECIDE, &json!({ "list": true }))?;
            let requests: Vec<String> =
                answer["requests"].as_array().into_iter().flatten().map(ai::report).collect();
            Ok(if requests.is_empty() { "nothing is waiting".to_string() } else { requests.join("\n\n") })
        }
        ["ai", decision @ ("approve" | "deny"), number, time @ ..] if time.len() < 2 => {
            let mut message = json!({ "number": parse(number)?, "approve": *decision == "approve" });
            // The window names the request that it showed also by its time.
            if let [time] = time {
                message["time"] = parse(time)?.into();
            }
            let answer = daemon::send(daemon::DECIDE, &message)?;
            // Whoever has said yes, and the window that did it for them, hear that it did not work.
            if answer["state"] == "failed" { Err(ai::report(&answer)) } else { Ok(ai::report(&answer)) }
        }
        ["ai", "level"] => {
            daemon::send(daemon::ASK, &json!({ "level": true })).map(|answer| ai::level(&answer))
        }
        ["ai", "level", name] => daemon::set_level(name, None),
        ["ai", "level", name, hours] => daemon::set_level(name, Some(parse(hours)?)),
        ["ai", "stop"] => {
            agent::stop();
            daemon::send(daemon::ASK, &json!({ "stop": true })).map(|_| "stopped".to_string())
        }
        ["daemon"] => daemon::serve(),
        ["restore-point", "after-apt"] => boot::after_change().map(|()| String::new()),
        ["boot", "check"] => boot::check(),
        ["boot", "note"] => boot::note_fallback(),
        ["boot", "tell"] => boot::tell_fallback(),
        ["files", "keep"] => files::keep(),
        ["files", "list"] => files::list(),
        ["files", "on"] => files::turn(true),
        ["files", "off"] => files::turn(false),
        ["files", "restore", file, copy] => {
            files::bring_back(file, copy).map(|path| path.display().to_string())
        }
        ["files", "versions", file] => or_tell(files::window(file)),
        ["backup", "use", folder] => backup::choose(folder, &password()?),
        ["backup", "now"] => backup::now().map(|made| made.say().to_string()),
        ["backup", "now", "--window"] => {
            backup::now_with_messages();
            Ok(String::new())
        }
        ["backup", "list"] => backup::list(),
        ["backup", "off"] => backup::forget(),
        ["backup", "restore", id] => backup::restore(id, "").map(|path| path.display().to_string()),
        ["backup", "restore", id, name] => backup::restore(id, name).map(|path| path.display().to_string()),
        ["backup", "plugged-in"] => or_tell(backup::plugged_in()),
        ["from-windows"] => or_tell(windows::window()),
        ["guest", "on"] => guest::turn(true),
        ["guest", "off"] => guest::turn(false),
        ["guest", "prepare"] => guest::prepare(),
        ["guest", "clean"] => guest::clean(),
        ["guest", "hello"] => tools::guest_hello(),
        ["try", "--serve", name, wayland, display, lang] => trial::serve(name, wayland, display, lang),
        ["try", text @ ..] => or_tell(trial::window(&text.join(" "))),
        ["diary"] => diary::list(),
        ["diary", "--window"] => or_tell(diary::window()),
        ["doctor"] => Ok(doctor::report()),
        ["updates"] => updates::list(),
        ["updates", "tell"] => updates::tell(),
        ["scrub", "note"] => scrub::note(),
        ["scrub", "due"] => scrub::due(),
        ["language"] => language::list(),
        ["language", "use", name] => or_tell(language::choose(name)),
        ["language", "add", name] => language::add(name, &[]),
        ["firewall"] => Ok(firewall::report()),
        ["firewall", "on"] => firewall::turn(true),
        ["firewall", "off"] => firewall::turn(false),
        ["firewall", "open", port] => firewall::change(port, true),
        ["firewall", "close", port] => firewall::change(port, false),
        ["firewall", "start"] => firewall::start(),
        ["firewall", "stop"] => firewall::stop(),
        ["people"] => people::list(),
        ["people", "--window"] => or_tell(people::window()),
        ["people", "add", name, full] => people::add(name, full, false),
        ["people", "add-administrator", name, full] => people::add(name, full, true),
        ["people", "remove", name] => people::remove(name),
        ["auto-login", "off"] => people::set_auto_login(None),
        ["auto-login", "on", name] => people::set_auto_login(Some(name)),
        ["button", button, action] => people::set_button(button, action),
        ["security"] => Ok(security::report()),
        ["security", "--window"] => {
            security::window();
            Ok(String::new())
        }
        ["doctor", "--window"] => {
            doctor::window();
            Ok(String::new())
        }
        ["flathub", "on"] => tools::flathub(true),
        ["flathub", "off"] => tools::flathub(false),
        ["non-free", "on"] => tools::non_free(true),
        ["non-free", "off"] => tools::non_free(false),
        ["ai", "window"] => or_tell(tools::ai_window()),
        ["tools"] => or_tell(tools::center()),
        _ => unknown(),
    }
}

/// For a person all of it is one command, so the tools of the desktop are in the list too.
fn unknown() -> Result<String, String> {
    let tools = run::output("undora", &["commands"]).unwrap_or_default();
    command::unknown(format!("{COMMANDS}\n{tools}").trim_end())
}

/// One line of the input; a terminal does not show it.
fn password() -> Result<String, String> {
    use std::io::IsTerminal;
    let terminal = std::io::stdin().is_terminal();
    if terminal {
        eprint!("Password for the backup (empty for none): ");
        run::show("stty", &["-echo"])?;
    }
    let mut line = String::new();
    let result = std::io::stdin().read_line(&mut line);
    if terminal {
        run::show("stty", &["echo"])?;
        eprintln!();
    }
    result.map_err(|error| error.to_string())?;
    Ok(line.strip_suffix('\n').unwrap_or(&line).to_string())
}

fn parse(number: &str) -> Result<u32, String> {
    number.parse().map_err(|_| format!("{number} is not a number"))
}

/// The apt command that is running this program, such as `apt install gimp`.
fn apt_command() -> String {
    let mut process = std::process::id().to_string();
    for _ in 0..8 {
        let Ok(status) = std::fs::read_to_string(format!("/proc/{process}/status")) else { break };
        let Some(parent) = status.lines().find_map(|line| line.strip_prefix("PPid:")) else { break };
        process = parent.trim().to_string();
        let line = std::fs::read(format!("/proc/{process}/cmdline")).unwrap_or_default();
        let words: Vec<String> =
            line.split(|byte| *byte == 0).map(|word| String::from_utf8_lossy(word).into_owned()).collect();
        let name = words[0].rsplit('/').next().unwrap_or_default();
        if name.starts_with("apt") {
            return format!("{name} {}", without_settings(&words[1..])).trim().chars().take(80).collect();
        }
    }
    "a change of packages".to_string()
}

/// Without the settings, such as `-o DPkg::Lock::Timeout=120`. They would fill the line, and the
/// packages at its end would be missing.
fn without_settings(words: &[String]) -> String {
    let mut words = words.iter();
    let mut kept = Vec::new();
    while let Some(word) = words.next() {
        if word == "-o" {
            words.next();
        } else {
            kept.push(word.as_str());
        }
    }
    kept.join(" ")
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_tools_of_the_desktop_are_not_known_here() {
        for words in [&["picture"][..], &["people", "face", "--window"], &["as-admin", "people"], &["x"], &[]]
        {
            assert_eq!(super::command(words), super::unknown(), "{words:?}");
        }
    }

    #[test]
    fn every_command_of_the_help_is_known() {
        let code = include_str!("main.rs");
        let lines = super::COMMANDS.lines().filter_map(|line| line.strip_prefix("  "));
        let verbs: Vec<&str> =
            lines.filter(|line| !line.starts_with(' ')).filter_map(|line| line.split(' ').next()).collect();
        assert!(verbs.len() > 30, "{verbs:?}");
        for verb in verbs {
            assert!(code.contains(&format!("\n        [\"{verb}\"")), "{verb}");
        }
    }

    #[test]
    fn a_restore_point_names_the_packages() {
        let line = "-q -y -o Undora::By=AI -o DPkg::Lock::Timeout=120 --no-remove install -- sl";
        let words: Vec<String> = line.split(' ').map(str::to_string).collect();
        assert_eq!(super::without_settings(&words), "-q -y --no-remove install -- sl");
        assert_eq!(super::without_settings(&words[..3]), "-q -y");
    }
}
