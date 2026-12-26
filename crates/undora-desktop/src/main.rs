//! The desktop of Undora OS: wallpaper, task bar, start menu and quick settings.
//!
//! Alovira draws everything. The windows of Alovira itself cannot stand at an edge of the
//! screen, so this program opens the surfaces and lets Alovira paint into them.
#![cfg(target_os = "linux")]

mod apps;
mod keys;
mod login;
mod look;
mod shell;
mod wayland;
mod words;

use std::os::unix::net::UnixDatagram;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    // `undora-desktop menu` opens or closes the start menu of the desktop that runs already;
    // labwc starts it for the Windows key.
    let words: Vec<String> = std::env::args().skip(1).collect();
    let result = match words.first().map(String::as_str) {
        None => wayland::run(shell::Shell::new()),
        Some("login") => login::run(),
        _ => ask(&words),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("undora-desktop: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Where the desktop listens. Only the person can write there.
fn socket() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("undora-desktop"))
}

fn ask(words: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let known = matches!(
        words.iter().map(String::as_str).collect::<Vec<_>>()[..],
        ["menu" | "panel" | "fix-typing"] | ["card", _, _]
    );
    if !known {
        return Err("it can be: menu, panel, fix-typing, card <picture> <text>".into());
    }
    let socket = socket().ok_or("there is no session")?;
    UnixDatagram::unbound()?
        .send_to(words.join("\0").as_bytes(), socket)
        .map_err(|error| format!("no desktop answers: {error}"))?;
    Ok(())
}
