//! What an AI can do in the session of the person: programs, windows, sound, network, settings, files.
//!
//! Every tool is one fixed command, and its words are checked before it runs. It has the rights of
//! the user. Most of them need a yes each time, until an administrator has raised the level (see
//! `daemon`); what cannot be undone, or sends something out, needs one always.

use crate::agent::{self, Job, LONGEST_WAIT, Wait};
use crate::asked;
use crate::daemon::{ASK, Level, send};
use crate::dialog::{self, no_markup};
use crate::requests::plain;
use crate::run::{copy, output, output_for_person, start_alone};
use crate::words::Word;
use serde_json::{Value, json};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use undora_shared::page::Page;

mod deed;
mod list;
mod places;

use deed::Deed;
pub use list::tools;
use places::there;
pub use places::{own, place_of, shown};

/// How long an AI has to be quiet after a no.
const PAUSE: Duration = Duration::from_secs(60);
/// How long a tool can take, in seconds.
const PATIENCE: &str = "45";
/// How long a question waits, in seconds. A yes long after the AI has given up would surprise.
const QUESTION: u32 = 120;
/// The most that a message to the person has.
const LONGEST: usize = 600;

/// Who decides about a tool.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Care {
    /// It changes nothing and tells nothing about the person.
    None,
    /// The person, until the level is at least that of a helper.
    Usual,
    /// Always the person, except for a file in the folder of a task.
    Always,
    /// Only in the folder of a task, which the person has allowed.
    Folder,
}

pub struct Tool {
    pub name: &'static str,
    pub about: &'static str,
    pub properties: Value,
    /// Which of the properties it cannot do without.
    pub needs: &'static [&'static str],
    pub care: Care,
}

/// What the AI may do now. Without the service it may do nothing.
fn level() -> Result<Level, String> {
    let answer = send(ASK, &json!({ "level": true }))?;
    Ok(answer["level"].as_str().and_then(Level::from_name).unwrap_or_default())
}

pub fn begin_task(arguments: &Value) -> Result<String, String> {
    agent::begin(arguments, level()? >= Level::Helper)
}

/// Uses a tool for an AI, after a yes if it needs one.
pub fn call(name: &str, arguments: &Value) -> Result<String, String> {
    let care = tools().into_iter().find(|tool| tool.name == name).map(|tool| tool.care);
    let care = care.ok_or_else(|| format!("there is no tool {name}"))?;
    let deed = Deed::read(name, arguments)?;
    if care == Care::None {
        return deed.perform().map(|text| or_done(name, text));
    }
    let level = level()?;
    let title = deed.title()?;
    let is_free = match care {
        Care::Usual => level >= Level::Helper || agent::allows(&[]),
        Care::Always => !deed.files.is_empty() && agent::allows(&deed.files),
        // It is only a deed at all in the folder of a task.
        Care::Folder | Care::None => true,
    };
    if !is_free {
        allow(&title)?;
    }
    let result = deed.perform();
    write_down(&title, result.is_ok());
    result.map(|text| or_done(name, text))
}

fn or_done(name: &str, text: String) -> String {
    let is_list = name.starts_with("list_") || name.starts_with("find_");
    let nothing = if is_list { "nothing found" } else { "done" };
    if text.is_empty() { nothing.to_string() } else { text }
}

/// Asks the person. After a no the AI cannot go on asking.
pub fn allow(title: &str) -> Result<(), String> {
    allow_page(dialog::page(&asked::heading(), &asked::begin(title)), title)
}

/// The same with a page, and with the text for where no page can be shown.
pub fn allow_page(page: Page, plain: &str) -> Result<(), String> {
    static NO: Mutex<Option<Instant>> = Mutex::new(None);
    let mut no = NO.lock().unwrap_or_else(|error| error.into_inner());
    if no.is_some_and(|since| since.elapsed() < PAUSE) {
        return Err("the person has just said no; do not ask again now".to_string());
    }
    let words = [Word::Allow, Word::NotNow].map(|word| word.say().to_string());
    if dialog::ask_for_ai(QUESTION, page, plain, words, || true) {
        return Ok(());
    }
    *no = Some(Instant::now());
    Err("the person said no".to_string())
}

fn desktop(words: &[&str]) -> Result<String, String> {
    output_for_person("undora-desktop", words)
}

/// The parts of each line, which tabs divide.
fn lines(text: &str) -> impl Iterator<Item = [&str; 3]> {
    text.lines().map(|line| {
        let mut parts = line.splitn(3, '\t');
        std::array::from_fn(|_| parts.next().unwrap_or_default())
    })
}

/// Such as `1:30:00` or `05:00`.
fn length(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

fn book() -> Option<PathBuf> {
    let home = || Some(crate::run::home().ok()?.join(".local/state"));
    let folder = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).or_else(home)?;
    Some(folder.join("undora/ai.log"))
}

/// Keeps what the AI did for the person. It is not a proof: it belongs to the user.
pub fn write_down(title: &str, worked: bool) {
    let Some(path) = book() else { return };
    let time = output("date", &["+%F %H:%M"]).unwrap_or_default();
    let line = format!("{time}\t{}\t{title}\n", if worked { "done" } else { "failed" });
    let work = || {
        std::fs::create_dir_all(path.parent().unwrap_or(&path))?;
        // It does not grow for ever.
        if path.metadata().is_ok_and(|file| file.len() > 100_000) {
            std::fs::rename(&path, path.with_extension("old"))?;
        }
        OpenOptions::new().create(true).append(true).open(&path)?.write_all(line.as_bytes())
    };
    if let Err(error) = work() {
        eprintln!("undora: {}: {error}", path.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_of_the_desktop_have_three_parts() {
        let all: Vec<_> = lines("7\tfoot\tA\ttitle\nfirefox\tFirefox").collect();
        assert_eq!(all, [["7", "foot", "A\ttitle"], ["firefox", "Firefox", ""]]);
        assert_eq!([length(5400), length(90)], ["1:30:00", "01:30"]);
    }
}
