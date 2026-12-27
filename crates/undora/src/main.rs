//! The command line of Undora OS. It runs on Linux only: `cargo undora unit` tests it from Windows.
#![cfg(target_os = "linux")]

mod agent;
mod ai;
mod apt;
mod backup;
mod boot;
mod contain;
mod daemon;
mod dialog;
mod diary;
mod disk;
mod doctor;
mod files;
mod firewall;
mod guest;
mod hands;
mod kernels;
mod language;
mod layout;
mod people;
mod prompt;
mod reader;
mod requests;
mod restore;
mod run;
mod scrub;
mod security;
mod share;
mod state;
mod tools;
mod trial;
mod windows;
mod words;

use run::ALLOWED;
use serde_json::json;
use std::ffi::OsString;
use std::io::Write;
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
  password                        changes your own password
  guest on | off                  lets anyone in without a password; nothing they save stays
  try <package>                   runs a program in a copy of the system, before you install it
  contain [--net] [--folder <path>] <program> [argument...]
                                  runs a program that does not see your files, and no network
  diary                           what has changed, when, by whom, and the way back
  doctor                          says what is wrong with this computer, and what helps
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
  send <file...>                  shows a QR code with which a phone loads the file, once
  copy-text                       copies the text in a part of the screen
  copy-text <picture>             prints the text in a picture
  picture [all]                   a picture of a part of the screen, or of everything
  color                           copies the color of a point on the screen
  draw                            opens a picture of a part of the screen, to draw on it
  record                          records a part of the screen; the second time ends it
  flathub on | off                shows the programs of Flathub in the store
  non-free on | off               lets apt install what Debian keeps apart, such as Steam
  fix-layout <text>               repairs text that was typed with the wrong keyboard layout";

/// There only with the package `undora`. Without it this is the desktop alone, on another Debian.
const SYSTEM: &str = "/usr/share/undora/system";

/// Whether a command works on the whole system, of which the desktop alone has nothing.
fn needs_system(arguments: &[&str]) -> bool {
    const VERBS: [&str; 22] = [
        "restore-point",
        "state",
        "ai",
        "daemon",
        "boot",
        "files",
        "backup",
        "from-windows",
        "guest",
        "try",
        "diary",
        "doctor",
        "language",
        "firewall",
        "people",
        "auto-login",
        "button",
        "security",
        "flathub",
        "non-free",
        "tools",
        "scrub",
    ];
    match arguments {
        // Everybody has a picture.
        ["people", "face", ..] => false,
        [verb, ..] => VERBS.contains(verb),
        [] => false,
    }
}

fn main() -> ExitCode {
    let result = texts(std::env::args_os().skip(1)).and_then(|arguments| {
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        command(&arguments)
    });
    match result {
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

/// The arguments as texts. The name of a file can be other bytes, such as one from an old disk.
fn texts(arguments: impl Iterator<Item = OsString>) -> Result<Vec<String>, String> {
    let text = |argument: OsString| {
        argument.into_string().map_err(|argument| {
            format!("{}: this name is not valid Unicode; rename it first", argument.display())
        })
    };
    arguments.map(text).collect()
}

fn command(arguments: &[&str]) -> Result<String, String> {
    // `pkexec` finds the words of its question by this one; it gives no rights by itself.
    if let ["as-admin", wanted @ ..] = arguments {
        // The one who has asked opens its next window now. If nobody listens, the work goes on.
        let mut out = std::io::stdout();
        let _ = writeln!(out, "{ALLOWED}").and_then(|()| out.flush());
        return command(wanted);
    }
    if needs_system(arguments) && !Path::new(SYSTEM).exists() {
        return tools::without_system(arguments[0]);
    }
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
        ["state", "first-session"] => tools::or_tell(tools::first_session()),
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
        ["ai", decision @ ("approve" | "deny"), number] => {
            let message = json!({ "number": parse(number)?, "approve": *decision == "approve" });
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
        ["backup", "now"] => backup::now().map(|made| made.say().to_string()),
        ["backup", "now", "--window"] => {
            backup::now_with_messages();
            Ok(String::new())
        }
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
        ["contain", words @ ..] => tools::or_tell(contain::start(words)),
        ["diary"] => diary::list(),
        ["diary", "--window"] => tools::or_tell(diary::window()),
        ["doctor"] => Ok(doctor::report()),
        ["scrub", "note"] => scrub::note(),
        ["scrub", "due"] => scrub::due(),
        ["language"] => language::list(),
        ["language", "use", name] => tools::or_tell(language::choose(name)),
        ["language", "add", name] => language::add(name),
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
        // Of the one who asks. The rules of polkit know these by their first word.
        ["set-own", "password"] => people::set_own_password(),
        ["set-own", "face"] => people::set_face(),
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
        ["color"] => tools::or_tell(tools::color()),
        ["draw"] => tools::or_tell(tools::draw()),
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
    Ok(line.strip_suffix('\n').unwrap_or(&line).to_string())
}

fn prompt(status: &str, time: &str, columns: &str) -> String {
    let variable = |name: &str| std::env::var(name).unwrap_or_default();
    let (home, folder, terminal) = (variable("HOME"), variable("PWD"), variable("TERM"));
    let host = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
    let facts = prompt::Facts {
        is_root: run::is_root(),
        host: host.trim(),
        folder: &folder,
        home: &home,
        branch: prompt::branch(Path::new(&folder)),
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
    fn the_desktop_alone_knows_what_it_cannot_do() {
        let needs = |line: &str| super::needs_system(&line.split(' ').collect::<Vec<_>>());
        for line in [
            "restore-point list",
            "ai serve",
            "files versions /home/a/b.txt",
            "firewall",
            "people --window",
            "people add a A",
            "auto-login off",
            "language --window",
            "try gimp",
            "tools",
            "scrub note",
            "scrub due",
        ] {
            assert!(needs(line), "{line}");
        }
        for line in [
            "password",
            "set-own password",
            "people face --window",
            "send a.txt",
            "picture all",
            "copy-text",
            "color",
            "draw",
            "contain --net firefox",
            "record",
            "clipboard",
            "sound bell",
            "input ja",
            "fix-layout x",
            "prompt 0 0 80",
            "nonsense",
        ] {
            assert!(!needs(line), "{line}");
        }
        assert!(!super::needs_system(&[]));
    }

    #[test]
    fn a_name_that_is_no_text_is_an_error() {
        use std::os::unix::ffi::OsStringExt;
        let argument = |bytes: &[u8]| std::ffi::OsString::from_vec(bytes.to_vec());
        assert_eq!(
            super::texts([argument(b"send"), argument("ก".as_bytes())].into_iter()).unwrap(),
            ["send", "ก"]
        );
        assert!(
            super::texts([argument(b"a\xff.txt")].into_iter()).unwrap_err().contains("not valid Unicode")
        );
    }

    #[test]
    fn a_restore_point_names_the_packages() {
        let line = "-q -y -o Undora::By=AI -o DPkg::Lock::Timeout=120 --no-remove install -- sl";
        let words: Vec<String> = line.split(' ').map(str::to_string).collect();
        assert_eq!(super::without_settings(&words), "-q -y --no-remove install -- sl");
        assert_eq!(super::without_settings(&words[..3]), "-q -y");
    }
}
