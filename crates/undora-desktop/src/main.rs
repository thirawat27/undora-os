//! The desktop of Undora OS: wallpaper, task bar, start menu and quick settings.
//!
//! Alovira draws everything. The windows of Alovira itself cannot stand at an edge of the
//! screen, so this program opens the surfaces and lets Alovira paint into them.
#![cfg(target_os = "linux")]

mod apps;
mod dates;
mod find;
mod keys;
mod lock;
mod login;
mod look;
mod pictures;
mod resources;
mod shell;
mod style;
mod system;
mod units;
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
        None => {
            system::restore_screens();
            wayland::run(shell::Shell::new())
        }
        Some("login") => login::run(),
        Some("lock-look") if words.len() == 2 => {
            lock::write_look(std::path::Path::new(&words[1])).map(|settings| println!("{settings}"))
        }
        // For the package.
        Some("lock-words") if words.len() == 2 => {
            lock::write_words(std::path::Path::new(&words[1])).map_err(Into::into)
        }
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
    if let [key] = words
        && let Some(answer) = shell::level::change(key)
    {
        // Without a desktop the key has worked all the same.
        _ = send(&answer);
        return Ok(());
    }
    let known = matches!(
        words.iter().map(String::as_str).collect::<Vec<_>>()[..],
        ["menu" | "panel" | "overview" | "rebirth" | "settings" | "tiling" | "languages" | "fix-typing"]
            | ["usual"]
            | ["card", _, _]
            | ["wallpaper" | "start", _]
            | ["stage", _, _]
    );
    if !known {
        return Err(
            "it can be: menu, panel, overview, rebirth, settings, tiling, languages, fix-typing, louder, quieter, mute, \
                    brighter, darker, usual, lock-look <folder>, \
                    card <picture> <text>, wallpaper <picture>, start <program>"
                .into(),
        );
    }
    send(words)
}

/// Before the name of the screen on which something is wanted.
const ON_SCREEN: char = '\u{1}';

/// Tells the desktop that runs already.
fn send(words: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let socket = socket().ok_or("there is no session")?;
    let mut word = words.join("\0");
    // Our labwc tells the programs that a key starts on which screen the pointer is.
    if let Ok(screen) = std::env::var("UNDORA_SCREEN") {
        word += &format!("\0{ON_SCREEN}{screen}");
    }
    UnixDatagram::unbound()?
        .send_to(word.as_bytes(), socket)
        .map_err(|error| format!("no desktop answers: {error}"))?;
    Ok(())
}
