//! Runs other programs.

use std::fs::{File, Permissions};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::mpsc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Runs a program and returns what it printed; fails with its own message.
pub fn output(program: &str, arguments: &[&str]) -> Result<String, String> {
    answer(Command::new(program).env("LC_ALL", "C.UTF-8"), program, arguments)
}

/// The same in the language of the person, for what they are going to read.
pub fn output_for_person(program: &str, arguments: &[&str]) -> Result<String, String> {
    answer(&mut Command::new(program), program, arguments)
}

fn answer(command: &mut Command, program: &str, arguments: &[&str]) -> Result<String, String> {
    let output = command
        .args(arguments)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("cannot run {program}: {error}"))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).trim_end().to_string());
    }
    Err(problem(program, &output))
}

/// What a program that failed says about it.
fn problem(program: &str, output: &Output) -> String {
    let message = String::from_utf8_lossy(&output.stderr);
    match message.trim() {
        "" => format!("{program} failed ({})", output.status),
        message => format!("{program}: {message}"),
    }
}

/// Says how to get a program that is not on this computer, before the person has done something for it.
pub fn need(program: &str, package: &str) -> Result<(), String> {
    let folders = std::env::var_os("PATH").unwrap_or_default();
    if std::env::split_paths(&folders).any(|folder| folder.join(program).is_file()) {
        return Ok(());
    }
    Err(format!("{package} is not installed. This installs it: sudo apt install {package}"))
}

/// Runs a program that a person watches: it uses this terminal.
pub fn show(program: &str, arguments: &[&str]) -> Result<(), String> {
    let status = Command::new(program)
        .args(arguments)
        .status()
        .map_err(|error| format!("cannot run {program}: {error}"))?;
    if status.success() { Ok(()) } else { Err(format!("{program} failed ({status})")) }
}

/// Starts a program that goes on by itself.
pub fn start(program: &str, arguments: &[&str]) -> Result<Child, String> {
    Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map_err(|error| format!("cannot run {program}: {error}"))
}

/// The same for one whose end nobody waits for.
pub fn start_alone(program: &str, arguments: &[&str]) -> Result<(), String> {
    let mut child = start(program, arguments)?;
    // Until somebody has asked how it ended, the kernel keeps it in its list.
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Runs a program that may take longer than anyone waits. It is never cut off: what still goes on
/// after `longest` is named by its number.
pub fn go_on(program: &str, arguments: &[&str], longest: Duration) -> Result<Option<u32>, String> {
    let fail = |error: std::io::Error| format!("cannot run {program}: {error}");
    let child = Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()
        .map_err(fail)?;
    let number = child.id();
    let (tell, ended) = mpsc::channel();
    std::thread::spawn(move || tell.send(child.wait_with_output()));
    match ended.recv_timeout(longest) {
        Ok(output) => match output.map_err(fail)? {
            output if output.status.success() => Ok(None),
            output => Err(problem(program, &output)),
        },
        Err(_) => Ok(Some(number)),
    }
}

/// Gives a program its input and waits for its end.
pub fn give(program: &str, arguments: &[&str], input: &[u8]) -> Result<Output, String> {
    let fail = |error: std::io::Error| format!("cannot run {program}: {error}");
    let mut child = Command::new(program)
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(fail)?;
    let mut to = child.stdin.take().ok_or("no input")?;
    std::thread::scope(|scope| {
        // Both at once: a program may print before it has read everything. One that does not read
        // it says why.
        scope.spawn(move || to.write_all(input));
        child.wait_with_output().map_err(fail)
    })
}

/// Gives a program its input and returns what it printed, as bytes.
pub fn filter(program: &str, arguments: &[&str], input: &[u8]) -> Result<Vec<u8>, String> {
    let output = give(program, arguments, input)?;
    if output.status.success() { Ok(output.stdout) } else { Err(problem(program, &output)) }
}

/// What `undora as-admin` says first: the person has given the password.
pub const ALLOWED: &str = "allowed";

/// Runs `undora` again with the rights of an administrator. `None` is somebody who did not say who
/// they are.
pub fn with_rights(words: &[&str], input: &[u8]) -> Result<Option<()>, String> {
    with_rights_then(words, input, || ())
}

/// The same, and calls `begun` as soon as the person has given the password.
pub fn with_rights_then(words: &[&str], input: &[u8], mut begun: impl FnMut()) -> Result<Option<()>, String> {
    let fail = |error: std::io::Error| format!("cannot run pkexec: {error}");
    // The first word tells the question for the password what it is about. "set-own" has its own.
    let asked: &[&str] = if words.first() == Some(&"set-own") { &[] } else { &["as-admin"] };
    let mut child = Command::new("pkexec")
        .arg("/usr/bin/undora")
        .args(asked)
        .args(words)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(fail)?;
    let mut to = child.stdin.take().ok_or("no input")?;
    let (status, errors) = std::thread::scope(|scope| {
        // One that ends before it has read everything says why.
        scope.spawn(move || to.write_all(input));
        follow(child, |line| {
            if line == ALLOWED {
                begun();
            }
            None
        })
    })
    .map_err(fail)?;
    match status.code() {
        Some(0) => Ok(Some(())),
        Some(126 | 127) => Ok(None),
        _ => {
            let output = Output { status, stdout: Vec::new(), stderr: errors.into_bytes() };
            Err(problem("undora", &output).replacen("undora: undora: ", "undora: ", 1))
        }
    }
}

/// Hears every line of a program and gives it the answers, until it ends. Returns how it ended, and
/// its errors.
pub fn follow(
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

/// Fails unless this program runs with the rights of root.
pub fn need_root() -> Result<(), String> {
    if is_root() { Ok(()) } else { Err("this needs the rights of an administrator".to_string()) }
}

pub fn is_root() -> bool {
    std::fs::metadata("/proc/self").is_ok_and(|process| process.uid() == 0)
}

/// The number of the person who has asked for these rights with `pkexec` or `sudo`.
pub fn who_asks() -> Option<u32> {
    let number = |name: &str| std::env::var(name).ok()?.parse().ok();
    number("PKEXEC_UID").or_else(|| number("SUDO_UID"))
}

/// The home folder of the person.
pub fn home() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME").map(PathBuf::from).filter(|home| home.is_absolute());
    home.ok_or_else(|| "HOME is not set".to_string())
}

/// In seconds since 1970.
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |now| now.as_secs())
}

/// Writes a file of the system. Whatever goes wrong, such as a full disk, leaves the one before: half
/// of the settings of the login would let nobody in.
pub fn replace(file: &str, text: &str) -> Result<(), String> {
    let new = format!("{file}.new");
    let work = || {
        std::fs::create_dir_all(Path::new(file).parent().unwrap_or(Path::new("/")))?;
        let mut unready = File::create(&new)?;
        unready.write_all(text.as_bytes())?;
        // Everybody may read these, whatever the shell of the administrator gives to new files.
        unready.set_permissions(Permissions::from_mode(0o644))?;
        unready.sync_all()?;
        std::fs::rename(&new, file)
    };
    work().map_err(|error| {
        let _ = std::fs::remove_file(&new);
        format!("{file}: {error}")
    })
}

/// The folder for files of this person that can be made again.
pub fn cache() -> Option<PathBuf> {
    let own = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from);
    own.or_else(|| Some(home().ok()?.join(".cache")))
}

/// Puts something on the clipboard. The program that offers it stays in the background, so
/// nobody may wait for the end of its output.
pub fn copy(kind: &str, contents: &[u8]) -> Result<(), String> {
    hand("wl-copy", &["--type", kind], contents)
}

/// Gives a program its input and waits for its end, without what it prints.
fn hand(program: &str, arguments: &[&str], input: &[u8]) -> Result<(), String> {
    let fail = |error: std::io::Error| format!("cannot run {program}: {error}");
    let mut child = Command::new(program)
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(fail)?;
    let written = child.stdin.take().ok_or("no input")?.write_all(input);
    // One that ends without reading it says why, and stays in the list of the kernel until it is
    // asked.
    let status = child.wait().map_err(fail)?;
    if status.success() { written.map_err(fail) } else { Err(format!("{program} failed ({status})")) }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_missing_program_names_its_package() {
        assert_eq!(need("sh", "dash"), Ok(()));
        assert!(need("no-such-program", "its-package").unwrap_err().ends_with("apt install its-package"));
    }

    #[test]
    fn a_program_gets_all_of_its_input() {
        let much = vec![b'a'; 1 << 20];
        assert_eq!(filter("cat", &[], &much), Ok(much));
        assert_eq!(filter("sh", &["-c", "echo why >&2; exit 3"], b"x"), Err("sh: why".to_string()));
    }

    #[test]
    fn a_program_that_does_not_read_is_waited_for() {
        let file = std::env::temp_dir().join(format!("undora-hand-{}", std::process::id()));
        let words = ["-c", "echo $$ > \"$1\"; exit 3", "sh", file.to_str().unwrap()];
        let error = hand("sh", &words, &vec![b'a'; 1 << 20]).unwrap_err();
        let number = std::fs::read_to_string(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        // The kernel has forgotten it, and the error is its own.
        assert!(!std::path::Path::new("/proc").join(number.trim()).exists());
        assert_eq!(error, "sh failed (exit status: 3)");
    }

    #[test]
    fn a_file_is_replaced_whole_or_not_at_all() {
        let folder = std::env::temp_dir().join(format!("undora-replace-{}", std::process::id()));
        let file = folder.join("inside/file");
        let name = file.to_str().unwrap();
        replace(name, "one").unwrap();
        // Whoever reads the old one goes on with all of it.
        let mut old = File::open(&file).unwrap();
        replace(name, "two").unwrap();
        let mut text = String::new();
        std::io::Read::read_to_string(&mut old, &mut text).unwrap();
        assert_eq!((text.as_str(), std::fs::read_to_string(&file).unwrap().as_str()), ("one", "two"));
        // A disk that takes nothing.
        std::os::unix::fs::symlink("/dev/full", format!("{name}.new")).unwrap();
        assert!(replace(name, "three").is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "two");
        assert_eq!(std::fs::read_dir(folder.join("inside")).unwrap().count(), 1);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_long_work_is_not_cut_off() {
        let run = |words: &str, longest| go_on("sh", &["-c", words], Duration::from_millis(longest));
        assert_eq!(run("exit 0", 5000), Ok(None));
        assert_eq!(run("echo full >&2; exit 1", 5000), Err("sh: full".to_string()));
        let process = run("sleep 0.3", 20).unwrap().unwrap();
        assert!(std::path::Path::new(&format!("/proc/{process}")).exists());
    }

    #[test]
    fn a_program_that_ended_is_not_kept_in_the_list() {
        start_alone("sh", &["-c", "exit 0"]).unwrap();
        let ended = || {
            let tasks =
                output("ps", &["--no-headers", "-o", "stat,comm", "--ppid", &std::process::id().to_string()]);
            tasks.unwrap_or_default().lines().all(|line| !(line.starts_with('Z') && line.contains("sh")))
        };
        assert!((0..50).any(|_| {
            std::thread::sleep(Duration::from_millis(20));
            ended()
        }));
    }
}
