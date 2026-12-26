//! Windows and messages of the tools. Zenity draws them, so that they look like other programs.

use crate::run;
use crate::words::Word;
use std::process::{Child, Command, Stdio};

const ICON: &str = "--icon=undora-tools";

/// Asks for a decision; everything but the button counts as no.
pub fn ask(title: &str, text: &str, yes: &str, no: &str) -> bool {
    let labels = [format!("--ok-label={yes}"), format!("--cancel-label={no}")];
    zenity(
        title,
        &[
            "--question",
            ICON,
            "--no-markup",
            "--width=440",
            &format!("--text={text}"),
            &labels[0],
            &labels[1],
        ],
    )
    .is_some()
}

pub fn tell(title: &str, text: &str) {
    let label = format!("--ok-label={}", Word::Close.say());
    zenity(title, &["--info", ICON, "--no-markup", "--width=440", &format!("--text={text}"), &label]);
}

/// Shows a table. The first column is hidden and names the row that was chosen.
pub fn choose(title: &str, text: &str, yes: &str, columns: &[&str], rows: &[Vec<String>]) -> Option<String> {
    let mut words: Vec<String> =
        ["--list", "--hide-column=1", "--print-column=1", "--width=620", "--height=440"]
            .map(str::to_string)
            .to_vec();
    words.extend([format!("--text={text}"), format!("--ok-label={yes}")]);
    words.push(format!("--cancel-label={}", Word::Close.say()));
    words.push("--column=".to_string());
    if columns.iter().all(|column| column.is_empty()) {
        words.push("--hide-header".to_string());
    }
    words.extend(columns.iter().map(|column| format!("--column={column}")));
    words.extend(rows.iter().flatten().cloned());
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    zenity(title, &words).filter(|answer| !answer.is_empty())
}

pub fn folder(title: &str) -> Option<String> {
    zenity(title, &["--file-selection", "--directory"])
}

/// A window that says that something takes a while; `Child::kill` closes it.
pub fn wait(title: &str, text: &str) -> Option<Child> {
    Command::new("zenity")
        .args(["--progress", "--pulsate", "--no-cancel", "--width=440"])
        .args([format!("--title={title}"), format!("--text={text}")])
        // Zenity ends when its input ends.
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

fn zenity(title: &str, words: &[&str]) -> Option<String> {
    let mut all = vec![words[0].to_string(), format!("--title={title}")];
    all.extend(words[1..].iter().map(|word| word.to_string()));
    let output = Command::new("zenity").args(all).stdin(Stdio::null()).stderr(Stdio::null()).output();
    let output = output.map_err(|error| eprintln!("undora: cannot run zenity: {error}")).ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).trim_end().to_string())
}

/// A message in the corner that goes away by itself.
pub fn notify(title: &str, text: &str) {
    let words = ["--app-name=Undora OS", "--icon=undora", "--", title, text];
    if let Err(error) = run::output("notify-send", &words) {
        eprintln!("undora: {error}");
    }
}
