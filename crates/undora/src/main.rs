//! The command line of Undora OS. It runs on Linux only: `cargo undora unit` tests it from Windows.
#![cfg(target_os = "linux")]

mod ai;
mod boot;
mod daemon;
mod dialog;
mod doctor;
mod files;
mod layout;
mod prompt;
mod reader;
mod requests;
mod restore;
mod run;
mod share;
mod state;
mod tools;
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
  doctor                          says what is wrong with this computer, and what helps
  send <file...>                  shows a QR code with which a phone loads the file, once
  copy-text                       copies the text in a part of the screen
  copy-text <picture>             prints the text in a picture
  picture [all]                   a picture of a part of the screen, or of everything
  record                          records a part of the screen; the second time ends it
  flathub on | off                shows the programs of Flathub in the store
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
        ["doctor"] => Ok(doctor::report()),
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
