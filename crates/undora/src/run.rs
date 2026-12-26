//! Runs other programs.

use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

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
    let message = String::from_utf8_lossy(&output.stderr);
    let message = message.trim();
    Err(if message.is_empty() {
        format!("{program} failed ({})", output.status)
    } else {
        format!("{program}: {message}")
    })
}

/// Runs a program that a person watches: it uses this terminal.
pub fn show(program: &str, arguments: &[&str]) -> Result<(), String> {
    let status = Command::new(program)
        .args(arguments)
        .status()
        .map_err(|error| format!("cannot run {program}: {error}"))?;
    if status.success() { Ok(()) } else { Err(format!("{program} failed ({status})")) }
}

/// Starts a program and does not wait for it.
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

/// Gives a program its input and returns what it printed, as bytes.
pub fn filter(program: &str, arguments: &[&str], input: &[u8]) -> Result<Vec<u8>, String> {
    let fail = |error: std::io::Error| format!("cannot run {program}: {error}");
    let mut child = Command::new(program)
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(fail)?;
    let mut to = child.stdin.take().ok_or("no input")?;
    std::thread::scope(|scope| {
        // Both at once: a program may print before it has read everything.
        scope.spawn(move || to.write_all(input));
        let output = child.wait_with_output().map_err(fail)?;
        if output.status.success() {
            Ok(output.stdout)
        } else {
            Err(format!("{program} failed ({})", output.status))
        }
    })
}

/// The folder for files of this person that can be made again.
pub fn cache() -> Option<PathBuf> {
    let own = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from);
    own.or_else(|| Some(Path::new(&std::env::var_os("HOME")?).join(".cache")))
}

/// Puts something on the clipboard. The program that offers it stays in the background, so
/// nobody may wait for the end of its output.
pub fn copy(kind: &str, contents: &[u8]) -> Result<(), String> {
    let fail = |error: std::io::Error| format!("cannot run wl-copy: {error}");
    let mut child = Command::new("wl-copy")
        .args(["--type", kind])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(fail)?;
    child.stdin.take().ok_or("no input")?.write_all(contents).map_err(fail)?;
    let status = child.wait().map_err(fail)?;
    if status.success() { Ok(()) } else { Err(format!("wl-copy failed ({status})")) }
}
