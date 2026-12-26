//! The command line of Undora OS. It runs on Linux only: `cargo undora unit` tests it from Windows.
#![cfg(target_os = "linux")]

mod ai;
mod backup;
mod boot;
mod daemon;
mod dialog;
mod diary;
mod doctor;
mod files;
mod firewall;
mod guest;
mod layout;
mod people;
mod prompt;
mod reader;
mod requests;
mod restore;
mod run;
mod security;
mod share;
mod state;
mod tools;
mod trial;
mod windows;
mod words;

use serde_json::json;
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "\
Usage: undora <command>

  restore-point create [reason]   keeps the system as it is now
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
  files list                      the earlier versions of /home
  files restore <file> <time>     puts a version beside the present file
  files on | off                  keeps a version every hour, or no new ones
  backup use <folder>             backs up your files to that disk; asks for a password
  backup now | list | off
  backup restore <id> [name]      brings a backup, or a part of it, into a new folder
  from-windows                    copies files from a Windows on this computer
  password                        changes your own password
  guest on | off                  lets anyone in without a password; nothing they save stays
  try <package>                   runs a program in a copy of the system, before you install it
  diary                           what has changed, when, by whom, and the way back
  doctor                          says what is wrong with this computer, and what helps
  security                        what protects this computer, and what does not
  people                          lists who uses this computer; --window adds and removes somebody
  people add | add-administrator <name> <full name>
                                  makes an account; the password is the first line of the input
  people remove <name>            takes an account away; the files stay
  auto-login on <name> | off      lets somebody in without a password after the start
  button lid | power <action>     what the lid and the power button do: suspend, lock, poweroff, ignore
  firewall [on | off]             shows the firewall, or turns it on or off
  firewall open | close <port>    lets the network reach a port, such as 22/tcp, or stops that
  send <file...>                  shows a QR code with which a phone loads the file, once
  copy-text                       copies the text in a part of the screen
  copy-text <picture>             prints the text in a picture
  picture [all]                   a picture of a part of the screen, or of everything
  record                          records a part of the screen; the second time ends it
  flathub on | off                shows the programs of Flathub in the store
  non-free on | off               lets apt install what Debian keeps apart, such as Steam
  fix-layout <text>               repairs text that was typed with the wrong keyboard layout";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match command(&arguments) {
        Ok(text) => {
            if !text.is_empty() {
                println!("{text}");
            }
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("undora: {message}");
            ExitCode::FAILURE
        }
    }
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
        ["state", "choose"] => tools::choose_state(),
        ["state", "first-session"] => tools::or_tell(tools::first_session()),
        ["ai", "on"] => {
            run::output("systemctl", &["enable", "--now", "undorad.service"])?;
            Ok("An AI can now ask for changes. Its program is: undora ai serve\n\
                Only members of the group undora-ai can use it: sudo adduser <name> undora-ai"
                .to_string())
        }
        ["ai", "off"] => {
            run::output("systemctl", &["disable", "--now", "undorad.service"])?;
            Ok("An AI can no longer ask for changes.".to_string())
        }
        ["ai", "serve"] => ai::serve(),
        ["ai", "requests"] => {
            let answer = daemon::send(daemon::DECIDE, &json!({ "list": true }))?;
            let requests: Vec<String> =
                answer["requests"].as_array().into_iter().flatten().map(ai::report).collect();
            Ok(if requests.is_empty() { "nothing is waiting".to_string() } else { requests.join("\n\n") })
        }
        ["ai", decision @ ("approve" | "deny"), number] => {
            let message = json!({ "number": parse(number)?, "approve": *decision == "approve" });
            daemon::send(daemon::DECIDE, &message).map(|answer| ai::report(&answer))
        }
        ["daemon"] => daemon::serve(),
        ["prompt", status, time, columns] => Ok(prompt(status, time, columns)),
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
        ["files", "versions", file] => tools::or_tell(files::window(file)),
        ["backup", "use", folder] => backup::choose(folder, &password()?),
        ["backup", "now"] => backup::now(),
        ["backup", "list"] => backup::list(),
        ["backup", "off"] => backup::forget(),
        ["backup", "restore", id] => backup::restore(id, "").map(|path| path.display().to_string()),
        ["backup", "restore", id, name] => backup::restore(id, name).map(|path| path.display().to_string()),
        ["backup", "plugged-in"] => tools::or_tell(backup::plugged_in()),
        ["from-windows"] => tools::or_tell(windows::window()),
        ["password"] => tools::or_tell(tools::change_password()),
        ["guest", "on"] => guest::turn(true),
        ["guest", "off"] => guest::turn(false),
        ["guest", "prepare"] => guest::prepare(),
        ["guest", "clean"] => guest::clean(),
        ["guest", "hello"] => tools::guest_hello(),
        ["try", "--serve", name, wayland, display, lang] => trial::serve(name, wayland, display, lang),
        ["try", text @ ..] => tools::or_tell(trial::window(&text.join(" "))),
        ["diary"] => diary::list(),
        ["diary", "--window"] => tools::or_tell(diary::window()),
        ["doctor"] => Ok(doctor::report()),
        ["firewall"] => Ok(firewall::report()),
        ["firewall", "on"] => firewall::turn(true),
        ["firewall", "off"] => firewall::turn(false),
        ["firewall", "open", port] => firewall::change(port, true),
        ["firewall", "close", port] => firewall::change(port, false),
        ["firewall", "start"] => firewall::start(),
        ["firewall", "stop"] => firewall::stop(),
        ["people"] => people::list(),
        ["people", "--window"] => tools::or_tell(people::window()),
        ["people", "add", name, full] => people::add(name, full, false),
        ["people", "add-administrator", name, full] => people::add(name, full, true),
        ["people", "remove", name] => people::remove(name),
        ["people", "face"] => people::set_face(),
        ["people", "face", "--window"] => tools::or_tell(people::face_window()),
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
        ["send", paths @ ..] => tools::send(paths),
        ["fix-typing", layouts @ ..] => tools::or_tell(tools::fix_typing(layouts)),
        ["copy-text"] => tools::or_tell(tools::copy_text()),
        ["copy-text", picture] => tools::read_file(picture),
        ["picture"] => tools::or_tell(tools::picture(false)),
        ["picture", "all"] => tools::or_tell(tools::picture(true)),
        ["record"] => tools::or_tell(tools::record()),
        ["clipboard"] => tools::or_tell(tools::clipboard()),
        ["windows-program", file] => tools::or_tell(tools::windows_program(file)),
        ["input", language] => tools::or_tell(tools::input(language)),
        ["flathub", "on"] => tools::flathub(true),
        ["flathub", "off"] => tools::flathub(false),
        ["non-free", "on"] => tools::non_free(true),
        ["non-free", "off"] => tools::non_free(false),
        ["add", name] => tools::add(name),
        ["ai", "window"] => tools::or_tell(tools::ai_window()),
        ["sound", name] => {
            tools::sound(name);
            Ok(String::new())
        }
        ["tools"] => tools::or_tell(tools::center()),
        ["fix-layout", text @ ..] if !text.is_empty() => Ok(layout::fix(&text.join(" "))),
        _ => Err(format!("unknown command\n{USAGE}")),
    }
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
    Ok(line.trim_end_matches('\n').to_string())
}

fn prompt(status: &str, time: &str, columns: &str) -> String {
    let variable = |name: &str| std::env::var(name).unwrap_or_default();
    let (home, folder, terminal) = (variable("HOME"), variable("PWD"), variable("TERM"));
    let read = |program: &str, arguments: &[&str]| run::output(program, arguments).unwrap_or_default();
    let user = read("id", &["-un"]);
    let host = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
    let clock = read("date", &["+%H:%M"]);
    let facts = prompt::Facts {
        user: &user,
        host: host.trim(),
        folder: &folder,
        home: &home,
        branch: prompt::branch(Path::new(&folder)),
        time: &clock,
        milliseconds: time.parse().unwrap_or(0),
        status: status.parse().unwrap_or(0),
        columns: columns.parse().unwrap_or(80),
    };
    let rich = ["xterm", "kmscon", "foot", "tmux", "screen"].iter().any(|name| terminal.starts_with(name));
    if rich { prompt::colorful(&facts) } else { prompt::plain(&facts) }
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
            return format!("{name} {}", words[1..].join(" ")).trim().chars().take(80).collect();
        }
    }
    "a change of packages".to_string()
}
