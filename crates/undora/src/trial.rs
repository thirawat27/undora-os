//! Tries a program out before it is installed: apt puts it into a copy of the system, it runs there
//! with an empty home folder, and afterwards the person keeps it or everything of it is deleted.
//!
//! This keeps the system and the home folder clean. It is no wall against harmful programs: a trial
//! talks to the same desktop as every other program.

use crate::run::output;
use crate::words::Word;
use crate::{apt, dialog, doctor, requests};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};

/// Beside the restore points, whose folders have numbers. tmpfiles.d deletes what a crash has left.
const FOLDER: &str = "/.snapshots/try";
const ROOM: u64 = 3_000_000_000;
/// How `systemd-run` starts something in the copy, and waits for its end.
const START: [&str; 5] =
    ["--quiet", "--wait", "--collect", "--expand-environment=no", "--property=MountAPIVFS=yes"];
/// The lists of Debian are large, so they are loaded only if they are a day old, or if one of the
/// packages in them is no longer there. `$get` is the one way to call apt.
const INSTALL: &str = r#"
install() { $get install -- "$1"; }
lists=/var/lib/apt/lists
if [ -n "$(find $lists/partial -maxdepth 0 -mtime -1)" ] && ls $lists/*Packages* >/dev/null 2>&1; then
    install "$1" 2>/dev/null && exit
fi
$get update && install "$1""#;

/// Asks which program, unless `text` names one, and tries it out.
pub fn window(text: &str) -> Result<String, String> {
    let title = Word::TryOut.say();
    let asked = match text.trim() {
        "" => dialog::entry(title, Word::TryWhich.say()),
        text => Some(text.to_string()),
    };
    let Some(asked) = asked.map(|text| text.trim().to_lowercase()).filter(|text| !text.is_empty()) else {
        return Ok(String::new());
    };
    let known = output("apt-cache", &["search", "--names-only", "--", &pattern(&asked)]).unwrap_or_default();
    let found = matches(&known, &asked);
    // A computer that has never asked Debian knows no names. The trial asks.
    let name = if found.first().is_some_and(|[name, _]| *name == asked)
        || found.is_empty() && requests::is_package(&asked)
    {
        asked
    } else if found.is_empty() {
        dialog::tell(title, &Word::TryNothing.with(&asked));
        return Ok(String::new());
    } else {
        let rows: Vec<Vec<String>> =
            found.into_iter().map(|[name, about]| vec![name.clone(), name, about]).collect();
        match dialog::choose(title, "", Word::TryIt.say(), &["", ""], &rows) {
            Some(name) => name,
            None => return Ok(String::new()),
        }
    };
    run(&name)
}

/// What apt searches for: these letters, wherever they are in a name.
fn pattern(text: &str) -> String {
    text.chars().map(|c| if c.is_alphanumeric() { c.to_string() } else { format!("[{c}]") }).collect()
}

/// The lines `name - description`, the closest names first, without the parts of programs.
fn matches(text: &str, asked: &str) -> Vec<[String; 2]> {
    let mut found: Vec<[String; 2]> = text
        .lines()
        .filter_map(|line| line.split_once(" - "))
        .filter(|(name, _)| {
            let part = name.starts_with("lib")
                || ["-dev", "-dbg", "-doc", "-data", "-common"].iter().any(|end| name.ends_with(end));
            *name == asked || !part
        })
        .map(|(name, about)| [name.to_string(), about.to_string()])
        .collect();
    found.sort_by_key(|[name, _]| (name != asked, !name.starts_with(asked), name.len(), name.clone()));
    found.truncate(200);
    found
}

/// The side of the person: the windows. The other side has the rights of root, asked for once.
fn run(name: &str) -> Result<String, String> {
    let title = Word::TryOut.say();
    if apt::has(name) {
        return Err(Word::TryThere.with(name));
    }
    let value = |name: &str| std::env::var(name).unwrap_or_default();
    let fail = |error: std::io::Error| format!("pkexec: {error}");
    let mut window = dialog::wait(title, &Word::TryPreparing.with(name));
    let started = Command::new("pkexec")
        .args(["undora", "try", "--serve", name])
        .args([value("WAYLAND_DISPLAY"), value("DISPLAY"), value("LANG")])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut kept = false;
    let mut hear = |line: &str| {
        match line {
            "ready" => {
                dialog::done(&mut window);
                dialog::notify_as("try", name, &Word::TryRunning.with(name));
            }
            "ended" => {
                if dialog::ask(title, &Word::TryKeep.with(name), Word::Install.say(), Word::Discard.say()) {
                    window = dialog::wait(title, &Word::Installing.with(name));
                    return Some("keep");
                }
                return Some("discard");
            }
            "kept" => kept = true,
            _ => {}
        }
        None
    };
    let end = started.and_then(|other| follow(other, &mut hear));
    dialog::done(&mut window);
    let (status, message) = end.map_err(fail)?;
    match status.code() {
        Some(0) if kept => {
            dialog::notify_as("install", name, &Word::Installed.with(name));
            Ok(String::new())
        }
        // 126: the person has closed the window for the password.
        Some(0 | 126) => Ok(String::new()),
        _ => Err(message.trim().trim_start_matches("undora: ").to_string()),
    }
}

/// Hears every line of a program and gives it the answers, until it ends. Returns how it ended, and
/// its errors.
fn follow(
    mut other: Child,
    mut hear: impl FnMut(&str) -> Option<&'static str>,
) -> std::io::Result<(ExitStatus, String)> {
    let errors = other.stderr.take();
    // Both at once: a program that cannot get rid of its errors does not come to its next line.
    let errors = std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = errors.map(|mut errors| errors.read_to_end(&mut text));
        String::from_utf8_lossy(&text).into_owned()
    });
    let lines = other.stdout.take().into_iter().flat_map(|from| BufReader::new(from).lines());
    for line in lines.map_while(Result::ok) {
        if let (Some(answer), Some(to)) = (hear(&line), &mut other.stdin) {
            // One that has ended already says why in its errors.
            let _ = writeln!(to, "{answer}");
        }
    }
    let status = other.wait()?;
    Ok((status, errors.join().unwrap_or_default()))
}

/// The side of root. It says on its output how far it is, and is told whether to keep the program.
pub fn serve(name: &str, wayland: &str, display: &str, lang: &str) -> Result<String, String> {
    if !requests::is_package(name) {
        return Err(format!("{name} is not a package"));
    }
    let number = std::env::var("PKEXEC_UID").ok().filter(|number| number.parse::<u32>().is_ok());
    let number = number.ok_or("start it with: undora try <package>")?;
    let person = output("getent", &["passwd", &number])?;
    let person: Vec<&str> = person.split(':').collect();
    let [person, _, _, _, _, home, ..] = person[..] else { return Err("who asks for this?".to_string()) };

    let path = "/run/undora-try.lock";
    let lock = File::create(path).map_err(|error| format!("{path}: {error}"))?;
    lock.try_lock().map_err(|_| "another program is being tried out now")?;
    if doctor::space("/").is_some_and(|(_, free)| free < ROOM) {
        return Err("the disk is too full to try a program out".to_string());
    }
    clean()?;
    let _clean = Clean;
    let root = format!("{FOLDER}/root");
    let own = format!("{FOLDER}/home");
    copy_system(&root)?;

    let install = format!("get='{}'\n{INSTALL}", apt::GET);
    let inside = format!("--property=RootDirectory={root}");
    let words = [
        inside.as_str(),
        "--pipe",
        "--property=BindReadOnlyPaths=-/run/systemd/resolve",
        "--",
        "sh",
        "-c",
        &install,
        "sh",
        name,
    ];
    output("systemd-run", &[&START[..], &words[..]].concat())?;
    let command = command(&root, name)?;
    make_home(&own, person, home)?;

    say("ready")?;
    let run = format!("/run/user/{number}");
    let words = [
        inside,
        format!("--uid={person}"),
        format!("--working-directory={home}"),
        format!("--property=BindPaths={own}:{home} {run} -/tmp/.X11-unix"),
        "--property=NoNewPrivileges=yes".to_string(),
        // Many programs go on in another process.
        "--property=ExitType=cgroup".to_string(),
        format!("--setenv=HOME={home}"),
        format!("--setenv=XDG_RUNTIME_DIR={run}"),
        format!("--setenv=DBUS_SESSION_BUS_ADDRESS=unix:path={run}/bus"),
        format!("--setenv=WAYLAND_DISPLAY={wayland}"),
        format!("--setenv=DISPLAY={display}"),
        format!("--setenv=LANG={lang}"),
        "--setenv=XDG_SESSION_TYPE=wayland".to_string(),
        "--".to_string(),
        "sh".to_string(),
        "-c".to_string(),
        command,
    ];
    let words: Vec<&str> = START.into_iter().chain(words.iter().map(String::as_str)).collect();
    // How a program ends says nothing about whether the person likes it.
    if let Err(error) = output("systemd-run", &words) {
        eprintln!("{error}");
    }
    say("ended")?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer).map_err(|error| error.to_string())?;
    if answer.trim() == "keep" {
        // What was loaded for the trial is not loaded again.
        let copy = "cp -n -- \"$1\"/var/cache/apt/archives/*.deb /var/cache/apt/archives/; \
                    cp -a -- \"$1\"/var/lib/apt/lists/. /var/lib/apt/lists/";
        let _ = output("sh", &["-c", copy, "sh", &root]);
        output("sh", &["-c", &install, "sh", name])?;
        say("kept")?;
    }
    Ok(String::new())
}

/// Makes a copy of the system in which a program can be installed.
fn copy_system(root: &str) -> Result<(), String> {
    let fail = |error: std::io::Error| format!("{FOLDER}: {error}");
    fs::create_dir_all(FOLDER).map_err(fail)?;
    fs::set_permissions(FOLDER, fs::Permissions::from_mode(0o711)).map_err(fail)?;
    output("btrfs", &["subvolume", "snapshot", "/", root])?;
    // In the copy, apt makes no restore points and starts no services.
    let _ = fs::remove_file(format!("{root}/etc/apt/apt.conf.d/80undora"));
    fs::create_dir_all(format!("{root}/var/log/apt")).map_err(fail)?;
    let policy = format!("{root}/usr/sbin/policy-rc.d");
    fs::write(&policy, "#!/bin/sh\nexit 101\n").map_err(fail)?;
    fs::set_permissions(&policy, fs::Permissions::from_mode(0o755)).map_err(fail)?;
    Ok(())
}

/// The empty home folder of the trial, for this person whose own one is `home`.
fn make_home(own: &str, person: &str, home: &str) -> Result<(), String> {
    output("cp", &["-rT", "--", "/etc/skel", own])?;
    output("chown", &["-R", "--no-dereference", &format!("{person}:"), own])?;
    // It looks like the other programs. The person copies this, not root: a link leads nowhere new.
    let look = "cd \"$1\" && cp -r --parents -- .config/dconf .config/gtk-3.0 .config/gtk-4.0 \"$2\"";
    let _ = output("runuser", &["-u", person, "--", "sh", "-c", look, "sh", home, own]);
    Ok(())
}

fn say(word: &str) -> Result<(), String> {
    let mut out = std::io::stdout();
    writeln!(out, "{word}").and_then(|()| out.flush()).map_err(|error| error.to_string())
}

/// Deletes the copy, however the trial ends.
struct Clean;

impl Drop for Clean {
    fn drop(&mut self) {
        if let Err(error) = clean() {
            eprintln!("{error}");
        }
    }
}

fn clean() -> Result<(), String> {
    let root = format!("{FOLDER}/root");
    if Path::new(&root).exists() {
        output("btrfs", &["subvolume", "delete", &root])?;
    }
    if Path::new(FOLDER).exists() {
        output("rm", &["-rf", "--one-file-system", "--", FOLDER])?;
    }
    Ok(())
}

/// How to start what was installed: a new entry of the start menu, or else a terminal.
fn command(root: &str, name: &str) -> Result<String, String> {
    const ENTRIES: &str = "/usr/share/applications";
    let folder = format!("{root}{ENTRIES}");
    let entries = fs::read_dir(&folder).map_err(|error| format!("{folder}: {error}"))?;
    let mut new: Vec<(String, String)> = entries
        .flatten()
        .filter(|entry| !Path::new(ENTRIES).join(entry.file_name()).exists())
        .filter_map(|entry| {
            let command = entry_command(&fs::read_to_string(entry.path()).ok()?)?;
            Some((entry.file_name().to_string_lossy().to_lowercase(), command))
        })
        .collect();
    new.sort_by_key(|(file, _)| (!file.contains(name), file.len(), file.clone()));
    Ok(new.into_iter().next().map_or("exec foot".to_string(), |(_, command)| command))
}

/// What an entry of the start menu runs, for a shell. Its quotes mean the same there.
fn entry_command(text: &str) -> Option<String> {
    let own = text.lines().skip_while(|line| line.trim() != "[Desktop Entry]").skip(1);
    let own: Vec<&str> = own.take_while(|line| !line.starts_with('[')).collect();
    let value = |name: &str| own.iter().find_map(|line| line.strip_prefix(name)?.trim().strip_prefix('='));
    if value("NoDisplay").is_some_and(|value| value.trim() == "true") {
        return None;
    }
    let (mut command, mut code) = (String::new(), false);
    for c in value("Exec")?.trim().chars() {
        match (code, c) {
            (false, '%') => code = true,
            (true, c) => {
                command.extend((c == '%').then_some('%'));
                code = false;
            }
            (false, c) => command.push(c),
        }
    }
    let in_terminal = value("Terminal").is_some_and(|value| value.trim() == "true");
    let command = command.trim();
    (!command.is_empty()).then(|| format!("exec {}{command}", if in_terminal { "foot " } else { "" }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_become_commands() {
        let entry = |more: &str| {
            entry_command(&format!("# x\n[Desktop Entry]\nName=A\n{more}\n[Desktop Action b]\nExec=no\n"))
        };
        assert_eq!(entry("Exec=gimp-3.0 %U").as_deref(), Some("exec gimp-3.0"));
        assert_eq!(entry("Exec=\"a b\" --x=%f 5%%").as_deref(), Some("exec \"a b\" --x= 5%"));
        assert_eq!(entry("Exec=htop\nTerminal=true").as_deref(), Some("exec foot htop"));
        for nothing in ["", "Exec=a\nNoDisplay=true", "Exec=%f"] {
            assert_eq!(entry(nothing), None, "{nothing}");
        }
    }

    #[test]
    fn a_program_with_many_errors_comes_to_its_end() {
        let start = |script: &str| {
            let pipe = Stdio::piped;
            Command::new("sh")
                .args(["-c", script])
                .stdin(pipe())
                .stdout(pipe())
                .stderr(pipe())
                .spawn()
                .unwrap()
        };
        // More than fits between two programs, before the next line.
        let noisy =
            start("echo ready; head -c 300000 /dev/zero | tr '\\0' e >&2; echo ended; read a; echo $a");
        let (tell, told) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut lines = Vec::new();
            let end = follow(noisy, |line| {
                lines.push(line.to_string());
                (line == "ended").then_some("keep")
            });
            tell.send((end.unwrap(), lines))
        });
        let ((status, errors), lines) = told.recv_timeout(std::time::Duration::from_secs(20)).unwrap();
        assert!(status.success());
        assert_eq!((errors.len(), lines), (300_000, ["ready", "ended", "keep"].map(String::from).to_vec()));
        // One that has gone before it reads the answer still says why.
        let (status, errors) = follow(start("exec <&-; echo ended; echo why >&2; exit 4"), |_| {
            std::thread::sleep(std::time::Duration::from_millis(300));
            Some("keep")
        })
        .unwrap();
        assert_eq!((status.code(), errors.as_str()), (Some(4), "why\n"));
    }

    #[test]
    fn the_closest_name_comes_first() {
        let text =
            "libgimp3 - part\ngimp-data - files\ngimp-help-en - help\nxgimp - other\ngimp - pictures - all\n";
        let names: Vec<String> = matches(text, "gimp").into_iter().map(|[name, _]| name).collect();
        assert_eq!(names, ["gimp", "gimp-help-en", "xgimp"]);
        assert_eq!(matches("gimp - pictures - all", "gimp")[0][1], "pictures - all");
        assert_eq!(pattern("g++ x"), "g[+][+][ ]x");
    }
}
