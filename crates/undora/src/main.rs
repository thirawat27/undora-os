//! The command `undora`: the tools of the desktop. What it does not know it hands to `undora-system` of the
//! package `undora`, so that all of Undora OS has one command. It runs on Linux only: `cargo undora unit`
//! tests it from Windows.
#![cfg(target_os = "linux")]

mod contain;
mod own;
mod prompt;
mod reader;
mod share;
mod tools;

use run::ALLOWED;
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, ExitCode};
use undora_shared::dialog::or_tell;
use undora_shared::{apt, command, dialog, layout, run, words};

/// The rest of Undora OS, which the package `undora` brings.
struct System<'a> {
    /// There only with that package. Without it this is the desktop alone, on another Debian.
    mark: &'a str,
    program: &'a str,
}

const SYSTEM: System = System { mark: "/usr/share/undora/system", program: "/usr/libexec/undora-system" };

/// The tools, for a person. `undora commands` prints them, and `undora-system` shows them below its own.
const COMMANDS: &str = "  password                        changes your own password
  contain [--net] [--folder <path>] <program> [argument...]
                                  runs a program that does not see your files, and no network
  send <file...>                  shows a QR code with which a phone loads the file, once
  copy-text                       copies the text in a part of the screen
  copy-text <picture>             prints the text in a picture
  picture [all]                   a picture of a part of the screen, or of everything
  color                           copies the color of a point on the screen
  draw                            opens a picture of a part of the screen, to draw on it
  record                          records a part of the screen; the second time ends it
  fix-layout <text>               repairs text that was typed with the wrong keyboard layout";

/// Whether a command works on the whole system, of which the desktop alone has nothing. The list is only
/// for saying so: a system that knows more commands gets them all the same.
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
    command::run(|arguments| command(arguments, &SYSTEM))
}

fn command(arguments: &[&str], system: &System) -> Result<String, String> {
    // `pkexec` finds the words of its question by this one; it gives no rights by itself.
    if let ["as-admin", wanted @ ..] = arguments {
        // The one who has asked opens its next window now. If nobody listens, the work goes on.
        let mut out = std::io::stdout();
        let _ = writeln!(out, "{ALLOWED}").and_then(|()| out.flush());
        return command(wanted, system);
    }
    match tool(arguments) {
        Some(tool) => tool(),
        None => hand_over(arguments, system),
    }
}

type Tool<'a> = Box<dyn FnOnce() -> Result<String, String> + 'a>;

/// The tool of the desktop that these words ask for, which has not begun yet.
fn tool<'a>(arguments: &'a [&'a str]) -> Option<Tool<'a>> {
    Some(match arguments {
        ["commands"] => Box::new(|| Ok(COMMANDS.to_string())),
        ["prompt", status, time, columns] => Box::new(|| Ok(prompt(status, time, columns))),
        ["password"] => Box::new(|| or_tell(tools::change_password())),
        // Of the one who asks. The rules of polkit know these by their first word.
        ["set-own", "password"] => Box::new(own::set_own_password),
        ["set-own", "face"] => Box::new(own::set_face),
        ["people", "face", "--window"] => Box::new(|| or_tell(own::face_window())),
        ["contain", words @ ..] => Box::new(|| or_tell(contain::start(words))),
        ["send", paths @ ..] => Box::new(|| share::send(paths)),
        ["fix-typing", layouts @ ..] => Box::new(|| or_tell(tools::fix_typing(layouts))),
        ["copy-text"] => Box::new(|| or_tell(tools::copy_text())),
        ["copy-text", picture] => Box::new(|| tools::read_file(picture)),
        ["picture"] => Box::new(|| or_tell(tools::picture(false))),
        ["picture", "all"] => Box::new(|| or_tell(tools::picture(true))),
        ["color"] => Box::new(|| or_tell(tools::color())),
        ["draw"] => Box::new(|| or_tell(tools::draw())),
        ["record"] => Box::new(|| or_tell(tools::record())),
        ["clipboard"] => Box::new(|| or_tell(tools::clipboard())),
        ["windows-program", file] => Box::new(|| or_tell(tools::windows_program(file))),
        ["input", language] => Box::new(|| or_tell(tools::input(language))),
        ["add", name] => Box::new(|| tools::add(name)),
        ["sound", name] => Box::new(|| {
            tools::sound(name);
            Ok(String::new())
        }),
        ["fix-layout", text @ ..] if !text.is_empty() => Box::new(|| Ok(layout::fix(&text.join(" ")))),
        _ => return None,
    })
}

/// Lets the program of the system do what is no tool of the desktop. It takes the place of this one, so
/// the terminal, the input, the signals and the way it ends are those of one command. This comes back
/// only if that did not work.
fn hand_over(arguments: &[&str], system: &System) -> Result<String, String> {
    let is_known = needs_system(arguments);
    if !Path::new(system.mark).exists() {
        return if is_known { tools::without_system(arguments[0]) } else { command::unknown(COMMANDS) };
    }
    let error = Command::new(system.program).args(arguments).exec();
    if !is_known {
        return command::unknown(COMMANDS);
    }
    // The two packages come together, so this is an update that was cut off.
    or_tell(Err(format!(
        "cannot run {}: {error}. This repairs the packages: \
         sudo dpkg --configure -a && sudo apt --fix-broken install",
        system.program
    )))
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Output, Stdio};

    fn words(line: &str) -> Vec<&str> {
        line.split(' ').collect()
    }

    #[test]
    fn the_desktop_alone_knows_what_it_cannot_do() {
        for line in [
            "restore-point list",
            "restore-point before-apt",
            "restore-point after-apt",
            "state export /tmp/a",
            "daemon",
            "boot check",
            "ai serve",
            "ai window",
            "files versions /home/a/b.txt",
            "files keep",
            "backup now --window",
            "from-windows",
            "guest prepare",
            "firewall",
            "people",
            "people --window",
            "people add a A",
            "auto-login off",
            "button lid lock",
            "language --window",
            "language use th_TH.UTF-8",
            "try gimp",
            "diary",
            "doctor --window",
            "security",
            "flathub on",
            "non-free off",
            "tools",
            "scrub note",
            "scrub due",
        ] {
            assert!(needs_system(&words(line)), "{line}");
            assert!(tool(&words(line)).is_none(), "{line}");
        }
        for line in [
            "password",
            "set-own password",
            "set-own face",
            "people face --window",
            "send a.txt",
            "picture",
            "picture all",
            "copy-text",
            "copy-text a.png",
            "color",
            "draw",
            "contain --net firefox",
            "record",
            "clipboard",
            "windows-program a.exe",
            "add wine",
            "sound bell",
            "input ja",
            "fix-layout x",
            "fix-typing abc",
            "prompt 0 0 80",
            "commands",
        ] {
            assert!(!needs_system(&words(line)), "{line}");
            assert!(tool(&words(line)).is_some(), "{line}");
        }
        for line in ["nonsense", "people face", "picture none", "fix-layout", "add", "as-admin", ""] {
            assert!(!needs_system(&words(line)) && tool(&words(line)).is_none(), "{line}");
        }
        assert!(!needs_system(&[]) && tool(&[]).is_none());
    }

    #[test]
    fn every_command_of_the_help_has_a_program() {
        let lines = COMMANDS.lines().filter_map(|line| line.strip_prefix("  "));
        let verbs: Vec<&str> =
            lines.filter(|line| !line.starts_with(' ')).filter_map(|line| line.split(' ').next()).collect();
        assert!(verbs.len() >= 10, "{verbs:?}");
        for verb in verbs {
            let is_tool = [&[verb][..], &[verb, "x"]].iter().any(|words| tool(words).is_some());
            assert!(is_tool && !needs_system(&[verb]), "{verb}");
        }
    }

    /// Does what `command` does, in a program of its own: the other one takes the place of that.
    fn run(words: &[&str], system: &System) -> Output {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "tests::a_program_that_hands_over", "--nocapture"])
            .env("UNDORA_TEST", [&[system.mark, system.program], words].concat().join("\t"))
            .env_remove("WAYLAND_DISPLAY")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        writeln!(child.stdin.take().unwrap(), "from {}", child.id()).unwrap();
        child.wait_with_output().unwrap()
    }

    /// The other half of `run`.
    #[test]
    fn a_program_that_hands_over() {
        let Ok(given) = std::env::var("UNDORA_TEST") else { return };
        let given: Vec<&str> = given.split('\t').collect();
        let end = match command(&given[2..], &System { mark: given[0], program: given[1] }) {
            Ok(_) => 100,
            Err(error) => {
                eprintln!("{error}");
                101
            }
        };
        std::process::exit(end);
    }

    /// A shell stands for the program of the system: it takes the script as an argument.
    const SHELL: System = System { mark: "/", program: "/bin/sh" };

    #[test]
    fn the_system_takes_the_place_of_the_command() {
        let script = "read line; echo \"$line is $$\"; printf '<%s>' \"$@\"; echo why >&2; exit 7";
        let output = run(&["-c", script, "sh", "a  b", "", "-x", "ก*"], &SHELL);
        let text = String::from_utf8(output.stdout).unwrap();
        // The number of the process stays, and so do its input, both outputs and the end.
        let (first, rest) = text.split_once("from ").unwrap().1.split_once('\n').unwrap();
        let (before, now) = first.split_once(" is ").unwrap();
        assert_eq!(before, now);
        assert_eq!(rest, "<a  b><><-x><ก*>");
        assert_eq!((output.status.code(), &*output.stderr), (Some(7), &b"why\n"[..]));
        // One that a signal ends is told from one that fails.
        let killed = run(&["-c", "kill -TERM $$"], &SHELL);
        assert_eq!(std::os::unix::process::ExitStatusExt::signal(&killed.status), Some(15));
    }

    #[test]
    fn an_administrator_is_told_first_that_it_begins() {
        let output = run(&["as-admin", "-c", "echo \"$1\"; exit 3", "sh", "done"], &SHELL);
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(text.ends_with(&format!("{ALLOWED}\ndone\n")), "{text}");
        assert_eq!(output.status.code(), Some(3));
        let alone = run(&["as-admin", "people"], &System { mark: "/no/such/mark", ..SHELL });
        assert!(String::from_utf8(alone.stdout).unwrap().ends_with(&format!("{ALLOWED}\n")));
        assert_eq!(alone.status.code(), Some(101));
    }

    #[test]
    fn without_the_system_its_commands_say_so() {
        let error = |words: &[&str], system: &System| {
            let output = run(words, system);
            assert_eq!(output.status.code(), Some(101), "{words:?}");
            String::from_utf8(output.stderr).unwrap()
        };
        // Also when a program is there: without its mark it is not the whole system.
        let alone = System { mark: "/no/such/mark", ..SHELL };
        assert_eq!(
            error(&["restore-point", "list"], &alone),
            "restore-point needs the package `undora`, the whole Undora OS; only its desktop is installed here\n"
        );
        let help = format!("{}\n", command::unknown(COMMANDS).unwrap_err());
        assert_eq!(error(&["nonsense"], &alone), help);
        assert_eq!(error(&["people", "face"], &alone), help);
        assert_eq!(error(&[], &alone), help);
        // An update that was cut off between the two packages.
        let half = System { mark: "/", program: "/no/such/program" };
        let said = error(&["restore-point", "after-apt"], &half);
        assert!(said.starts_with("cannot run /no/such/program: ") && said.contains("--fix-broken"), "{said}");
        assert_eq!(error(&["nonsense"], &half), help);
    }
}
