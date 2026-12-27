//! The window with all tools, and what it turns on and off for the whole computer.

use crate::requests::Action;
use crate::run::{home, output, replace, start_alone};
use crate::words::{Word, of_request};
use crate::{apt, asked, daemon, dialog, doctor, files, state};
use serde_json::Value;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use undora_shared::page::{Mark, Page, Row};

const FLATHUB: &str = "https://dl.flathub.org/repo/flathub.flatpakrepo";

fn has_flathub() -> bool {
    output("flatpak", &["remotes", "--system", "--columns=name"])
        .is_ok_and(|text| text.lines().any(|line| line.trim() == "flathub"))
}

/// Shows the programs of Flathub in the store, or hides them; as root. What came from there stays.
pub fn flathub(on: bool) -> Result<String, String> {
    if on {
        output("flatpak", &["remote-add", "--system", "--if-not-exists", "flathub", FLATHUB])?;
        output("flatpak", &["remote-modify", "--system", "--enable", "flathub"])?;
    } else {
        output("flatpak", &["remote-modify", "--system", "--disable", "flathub"])?;
    }
    Ok(String::new())
}

/// The parts of Debian whose programs are not free, or need one that is not.
const NON_FREE: &str = "/etc/apt/sources.list.d/undora-non-free.sources";
const NON_FREE_SOURCES: &str = "\
Types: deb
URIs: http://deb.debian.org/debian
Suites: trixie trixie-updates
Components: contrib non-free
Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg

Types: deb
URIs: http://security.debian.org/debian-security
Suites: trixie-security
Components: contrib non-free
Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg
";

pub fn non_free(on: bool) -> Result<String, String> {
    let file = Path::new(NON_FREE);
    if !on {
        // What was installed stays, but gets no updates.
        return match std::fs::remove_file(file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(format!("{NON_FREE}: {error}")),
            _ => Ok(String::new()),
        };
    }
    let was_on = file.exists();
    replace(NON_FREE, NON_FREE_SOURCES)?;
    // Without the network apt only warns, and the lists would be missing without a word.
    if let Err(error) = apt::get(&["--error-on=any"], "update", &[]) {
        if !was_on {
            let _ = std::fs::remove_file(file);
        }
        return Err(error);
    }
    Ok(String::new())
}

/// Moves the programs and settings of a person to another computer, or takes them over.
fn move_computer() -> Result<(), String> {
    let title = Word::MoveComputer.say();
    let rows = [("write", "documents", Word::WriteDown), ("take", "computer", Word::TakeOver)];
    let rows = rows.map(|(id, icon, word)| Row::new(id, icon, word.say())).to_vec();
    let Some(way) = dialog::menu(title, Word::Show.say(), rows) else { return Ok(()) };
    let Some(folder) = dialog::folder(title) else { return Ok(()) };
    if way == "write" {
        let folder = Path::new(&folder).join("undora");
        state::export(&folder, &usual_dotfiles())?;
        dialog::tell(title, &Word::Wrote.with(&folder.to_string_lossy()));
        return Ok(());
    }
    take_over(&inside(&folder))
}

/// The person may choose the folder itself, or the one in which it was put.
fn inside(folder: &str) -> PathBuf {
    let inside = Path::new(folder).join("undora");
    if inside.join("undora.toml").exists() { inside } else { PathBuf::from(folder) }
}

fn take_over(folder: &Path) -> Result<(), String> {
    let title = Word::MoveComputer.say();
    let (rows, is_replaced) = state::changes_as_rows(folder)?;
    if rows.is_empty() {
        dialog::tell(title, Word::Same.say());
        return Ok(());
    }
    let mut text = Word::WillChange.say().to_string();
    if is_replaced {
        text = format!("{text}\n{}", Word::CopyKept.say());
    }
    let page = Page {
        columns: [Word::What, Word::Now, Word::Afterwards].map(|word| word.say().to_string()),
        rows,
        yes: Word::MakeChanges.say().to_string(),
        no: Word::NotNow.say().to_string(),
        ..dialog::page(title, &text)
    };
    if dialog::compare(page) {
        state::apply(folder, true)?;
        dialog::tell(title, Word::TookOver.say());
    }
    Ok(())
}

/// Before the installation: prints the folder of an earlier computer, if the person has one.
pub fn choose_state() -> Result<String, String> {
    let title = Word::MoveComputer.say();
    while dialog::ask(title, Word::StartFrom.say(), Word::ChooseFolder.say(), Word::NotNow.say()) {
        let Some(folder) = dialog::folder(title) else { continue };
        let folder = inside(&folder);
        match state::changes_as_text(&folder) {
            Ok(_) => return Ok(folder.to_string_lossy().into_owned()),
            Err(error) => dialog::fail(title, &error),
        }
    }
    Ok(String::new())
}

/// After it: the installer has put that folder into the home of the person. The question comes
/// back with the next session until it was answered, for example when there was no network.
pub fn first_session() -> Result<String, String> {
    let home = home()?;
    let marker = home.join(".config/undora/take-over");
    if marker.exists() {
        take_over(&home.join("undora"))?;
        std::fs::remove_file(&marker).map_err(|error| format!("{}: {error}", marker.display()))?;
    }
    Ok(String::new())
}

/// The settings that people change most often, as far as they are there.
fn usual_dotfiles() -> Vec<String> {
    const FILES: [&str; 17] = [
        ".bashrc",
        ".profile",
        ".gitconfig",
        ".config/foot/foot.ini",
        ".config/labwc/rc.xml",
        ".config/plumora/shortcuts",
        ".config/labwc/environment",
        ".config/plumora/language",
        ".config/plumora/style",
        ".config/plumora/bar",
        ".config/plumora/hands",
        ".config/plumora/animations",
        ".config/plumora/message-corner",
        ".config/plumora/message-time",
        ".config/plumora/message-programs",
        ".config/mimeapps.list",
        ".config/gtk-3.0/bookmarks",
    ];
    let Ok(home) = home() else { return Vec::new() };
    let files = FILES.iter().map(|file| home.join(file)).filter(|file| file.is_file());
    files.map(|file| file.to_string_lossy().into_owned()).collect()
}

/// At the beginning of the session of a guest.
pub fn guest_hello() -> Result<String, String> {
    if output("id", &["-un"])? == crate::guest::NAME {
        dialog::tell(Word::Guest.say(), Word::GuestHello.say());
    }
    Ok(String::new())
}

/// Turns something of the whole computer on or off, after a question that says what follows from that.
fn switch(title: &str, command: &str, is_on: bool, [on, off]: [Word; 2]) -> Result<(), String> {
    let (text, button, way) = if is_on { (off, Word::TurnOff, "off") } else { (on, Word::TurnOn, "on") };
    if dialog::ask(title, text.say(), button.say(), Word::NotNow.say()) {
        dialog::wait_for_admin(title, Word::Working.say(), &[command, way])?;
    }
    Ok(())
}

/// The tools of the desktop are in its own program, which takes the place of this one.
fn tool(name: &str) -> Result<String, String> {
    Err(format!("cannot run undora: {}", Command::new("undora").arg(name).exec()))
}

/// Tools for the same thing stand together.
fn subject_of(tool: &str) -> Word {
    match tool {
        "backup" | "copies" | "windows" => Word::Files,
        "try" | "flathub" | "non-free" => Word::Programs,
        "color" | "draw" => Word::Screen,
        _ => Word::ThisComputer,
    }
}

/// One place for the tools that have no button of their own.
pub fn center() -> Result<String, String> {
    let title = Word::Center.say();
    loop {
        let row = |icon: &str, id: &str, word: Word, about: Word| Row {
            text: about.say().to_string(),
            group: subject_of(id).say().to_string(),
            ..Row::new(id, icon, word.say())
        };
        let with_state = |on: bool, row: Row| Row {
            value: if on { Word::On } else { Word::Off }.say().to_string(),
            mark: if on { Mark::Good } else { Mark::None },
            ..row
        };
        let (copies, flathub, apart) = (files::is_on(), has_flathub(), Path::new(NON_FREE).exists());
        let guest = crate::guest::is_on();
        let rows = vec![
            row("monitor", "health", Word::Health, Word::AboutHealth),
            row("security", "security", Word::Security, Word::AboutSecurity),
            row("diary", "diary", Word::Diary, Word::AboutDiary),
            row("move", "move", Word::MoveComputer, Word::AboutMove),
            with_state(guest, row("guest", "guest", Word::Guest, Word::AboutGuest)),
            with_state(crate::backup::is_on(), row("backup", "backup", Word::Backup, Word::AboutBackup)),
            with_state(copies, row("recent", "copies", Word::FileCopies, Word::AboutCopies)),
            row("from-windows", "windows", Word::FromWindows, Word::AboutWindows),
            row("try", "try", Word::TryOut, Word::AboutTry),
            with_state(flathub, row("store", "flathub", Word::Flathub, Word::AboutFlathub)),
            with_state(apart, row("program", "non-free", Word::NonFree, Word::AboutNonFree)),
            row("palette", "color", Word::PickColor, Word::AboutColor),
            row("editor", "draw", Word::DrawOnPicture, Word::AboutDraw),
        ];
        let Some(chosen) = dialog::menu(title, Word::Show.say(), rows) else {
            return Ok(String::new());
        };
        let result = match chosen.as_str() {
            // These need the screen, so the window does not come back after them.
            "color" => return tool("color"),
            "draw" => return tool("draw"),
            "health" => {
                doctor::window();
                Ok(())
            }
            "security" => {
                crate::security::window();
                Ok(())
            }
            "try" => crate::trial::window("").map(|_| ()),
            "diary" => crate::diary::window().map(|_| ()),
            "move" => move_computer(),
            // Over the folder with the files that came back this window would only stand in the way.
            "backup" => match crate::backup::window() {
                Ok(true) => return Ok(String::new()),
                result => result.map(|_| ()),
            },
            "windows" => crate::windows::window().map(|_| ()),
            "guest" => switch(Word::Guest.say(), "guest", guest, [Word::GuestAsk, Word::GuestOff]),
            "copies" => switch(Word::FileCopies.say(), "files", copies, [Word::AboutCopies, Word::CopiesOff]),
            "non-free" => {
                switch(Word::NonFree.say(), "non-free", apart, [Word::NonFreeAsk, Word::NonFreeOff])
            }
            _ => switch("Flathub", "flathub", flathub, [Word::FlathubAsk, Word::FlathubOff]),
        };
        if let Err(error) = result {
            dialog::fail(title, &error);
        }
    }
}

/// Asks the person about each request of an AI that waits. A no only leaves it to expire; a yes
/// needs the password, which polkit asks for. Every new request starts this again, so what was
/// refused stands in a file of the session.
pub fn ai_window() -> Result<String, String> {
    let folder = std::env::var_os("XDG_RUNTIME_DIR").ok_or("there is no session")?;
    let file = Path::new(&folder).join("undora-ai-asked");
    let mut asked = std::fs::read_to_string(&file).unwrap_or_default();
    loop {
        // One of the requests may have come while the window was open.
        let Ok(text) = std::fs::read_to_string(daemon::WAITING) else { return Ok(String::new()) };
        let all: Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
        let (next, known) = next_request(&all, &asked);
        asked = known;
        std::fs::write(&file, &asked).map_err(|error| format!("{}: {error}", file.display()))?;
        let Some((number, request)) = next else { return Ok(String::new()) };
        let part = |name: &str| request[name].as_str().unwrap_or_default();
        // The reason is what the AI wrote; the rest comes from the service.
        let (action, effect) = (of_request(part("action")), of_request(part("effect")));
        let mut text = vec![action.clone()];
        for (word, value) in [(Word::AiReason, part("why")), (Word::AiEffect, &effect)] {
            if !value.is_empty() {
                text.push(word.with(value));
            }
        }
        let text = text.join("\n\n");
        let names = |part: &str| -> Vec<String> {
            let all = request[part].as_array().into_iter().flatten();
            all.filter_map(|name| name.as_str().map(str::to_string)).collect()
        };
        // A service from before an update tells only the text.
        let page = match Action::from_json(&request["asked"]) {
            Ok(asked) => asked::page(&asked, &names("new"), &names("gone"), part("why")),
            Err(_) => dialog::page(&asked::heading(), &text),
        };
        let heading = page.title.clone();
        let words = [Word::Allow, Word::NotNow].map(|word| word.say().to_string());
        let _ = start_alone("undora", &["sound", "dialog-question"]);
        let is_waiting =
            || std::fs::read_to_string(daemon::WAITING).is_ok_and(|text| waits(&text, number, request));
        if !dialog::ask_for_ai(0, page, &text, words, is_waiting) {
            continue;
        }
        let (number, time) = (number.to_string(), request["time"].to_string());
        match dialog::wait_for_admin(&heading, Word::Working.say(), &["ai", "approve", &number, &time]) {
            Ok(None) => {}
            Ok(Some(())) => dialog::notify("Undora OS", &Word::AiDone.with(&action)),
            Err(error) => dialog::fail("Undora OS", &error),
        }
    }
}

/// Whether a request still waits. A text that cannot be read says nothing about it.
fn waits(text: &str, number: u64, request: &Value) -> bool {
    let Ok(all) = serde_json::from_str::<Value>(text) else { return true };
    let mut requests = all["requests"].as_array().into_iter().flatten();
    requests.any(|other| other["number"] == number && other["time"] == request["time"])
}

/// The first request that the person was not asked about yet, and the list with it. Those that no
/// longer wait leave the list. The numbers begin again with the service, so the time belongs to them.
fn next_request<'a>(all: &'a Value, asked: &str) -> (Option<(u64, &'a Value)>, String) {
    let requests = all["requests"].as_array().into_iter().flatten();
    let (mut next, mut known) = (None, String::new());
    for request in requests {
        let Some(number) = request["number"].as_u64() else { continue };
        let line = format!("{number} {}", request["time"]);
        let is_new = !asked.lines().any(|it| it == line);
        if is_new && next.is_some() {
            continue;
        }
        if is_new {
            next = Some((number, request));
        }
        known += &format!("{line}\n");
    }
    (next, known)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_request_is_asked_about_once() {
        let all = |requests: &[(u64, u64)]| {
            let one = |(number, time): &(u64, u64)| json!({ "number": number, "time": time });
            json!({ "requests": requests.iter().map(one).collect::<Vec<_>>() })
        };
        let next = |all: &Value, asked: &str| {
            let (next, asked) = next_request(all, asked);
            (next.map(|(number, _)| number), asked)
        };
        let two = all(&[(1, 50), (2, 60)]);
        assert_eq!(next(&two, ""), (Some(1), "1 50\n".to_string()));
        assert_eq!(next(&two, "1 50\n"), (Some(2), "1 50\n2 60\n".to_string()));
        assert_eq!(next(&two, "1 50\n2 60\n").0, None);
        // The first one was answered, and later the service has begun again with the same number.
        assert_eq!(next(&all(&[(2, 60)]), "1 50\n2 60\n"), (None, "2 60\n".to_string()));
        assert_eq!(next(&all(&[(2, 99)]), "2 60\n"), (Some(2), "2 99\n".to_string()));
        // Its window goes away once somebody has decided it in the terminal.
        let one = &two["requests"][0];
        assert!(waits(&two.to_string(), 1, one) && waits("", 1, one));
        assert!(!waits(&all(&[(2, 60)]).to_string(), 1, one) && !waits(&all(&[(1, 99)]).to_string(), 1, one));
    }
}
