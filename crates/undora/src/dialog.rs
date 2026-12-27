//! Windows and messages of the tools. Zenity draws them, so that they look like other programs.

use crate::run;
use crate::words::Word;
use std::process::{Child, Command, Stdio};

/// The pictures of the windows, by what is in the title or in the text.
const PICTURES: [(&str, &[Word]); 17] = [
    ("monitor", &[Word::Health]),
    ("security", &[Word::Security]),
    ("try", &[Word::TryOut]),
    ("diary", &[Word::Diary]),
    ("move", &[Word::MoveComputer]),
    ("backup", &[Word::Backup, Word::FilesBack]),
    ("from-windows", &[Word::FromWindows]),
    ("recent", &[Word::FileCopies, Word::Versions]),
    ("guest", &[Word::Guest, Word::GuestAsk]),
    ("store", &[Word::Flathub, Word::FlathubAsk]),
    ("program", &[Word::NonFree, Word::NonFreeAsk]),
    ("phone", &[Word::Send]),
    ("password", &[Word::WrongPassword, Word::NotTheSame]),
    ("update", &[Word::KeptIt]),
    ("note", &[Word::TextCopied, Word::ColorCopied, Word::NoText, Word::SelectFirst, Word::NothingCopied]),
    ("language", &[Word::Languages]),
    ("users", &[Word::People]),
];
/// The layout of Zenity with the picture above the text, which the package `undora` makes.
const LAYOUT: (&str, &str) = ("G_RESOURCE_OVERLAYS", "/org/gnome/Zenity=/usr/share/undora/zenity");

/// Asks for a decision; everything but the button counts as no.
pub fn ask(title: &str, text: &str, yes: &str, no: &str) -> bool {
    question(&picture(title, text), 0, title, text, yes, no)
}

/// The question of an AI. After some seconds it counts as no.
pub fn ask_for_ai(seconds: u32, title: &str, text: &str, yes: &str, no: &str) -> bool {
    question("--icon=undora-ai", seconds, title, text, yes, no)
}

/// 0 seconds wait for ever.
fn question(picture: &str, seconds: u32, title: &str, text: &str, yes: &str, no: &str) -> bool {
    let end = format!("--timeout={seconds}");
    let labels = [format!("--ok-label={yes}"), format!("--cancel-label={no}")];
    let text = [format!("--text={text}"), room(text)];
    let mut words = vec!["--question", picture, "--no-markup", &text[0], &text[1], &labels[0], &labels[1]];
    if seconds > 0 {
        words.push(&end);
    }
    zenity(title, &words).is_some()
}

pub fn tell(title: &str, text: &str) {
    let label = format!("--ok-label={}", Word::Close.say());
    let picture = picture(title, text);
    zenity(title, &["--info", &picture, "--no-markup", &format!("--text={text}"), &room(text), &label]);
}

pub fn fail(title: &str, error: &str) {
    let (text, label) = (Word::Failed.with(error), format!("--ok-label={}", Word::Close.say()));
    let picture = "--icon=undora-error";
    zenity(title, &["--info", picture, "--no-markup", &format!("--text={text}"), &room(&text), &label]);
}

fn picture(title: &str, text: &str) -> String {
    format!("--icon=undora-{}", subject(title, text).unwrap_or("tools"))
}

/// The text says more than the title, so it comes first.
fn subject(title: &str, text: &str) -> Option<&'static str> {
    let of = |wanted: &str| PICTURES.iter().find(|(_, words)| words.iter().any(|word| word.say() == wanted));
    of(text).or_else(|| of(title)).map(|(name, _)| *name)
}

/// A window is as wide as a short text; a long one gets the width at which it is easy to read.
fn room(text: &str) -> String {
    let long = text.lines().any(|line| width(line) > 26);
    format!("--width={}", if long { 330 } else { 200 })
}

/// Shows a table. The first column is hidden and names the row that was chosen.
pub fn choose(title: &str, text: &str, yes: &str, columns: &[&str], rows: &[Vec<String>]) -> Option<String> {
    let mut words = ["--list", "--hide-column=1", "--print-column=1"].map(str::to_string).to_vec();
    words.extend(["--width=620", "--height=440"].map(str::to_string));
    if !text.is_empty() {
        words.push(format!("--text={}", no_markup(text)));
    }
    words.push(format!("--ok-label={yes}"));
    words.push(format!("--cancel-label={}", Word::Close.say()));
    words.push("--column=".to_string());
    if columns.iter().all(|column| column.is_empty()) {
        words.push("--hide-header".to_string());
    }
    words.extend(columns.iter().map(|column| format!("--column={column}")));
    words.extend(after_all_options(rows.iter().flatten().cloned()));
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    zenity(title, &words).filter(|answer| !answer.is_empty())
}

/// Shows a table and asks whether it shall become so: each row has the name of its icon and three words.
pub fn compare(title: &str, text: &str, yes: &str, columns: &[&str; 3], rows: &[[String; 4]]) -> bool {
    // With `--multiple` no row is marked at first, as if only that one were meant.
    let mut words = ["--list", "--imagelist", "--multiple", "--print-column=2"].map(str::to_string).to_vec();
    let height = (220 + 48 * rows.len()).clamp(300, 560);
    words.extend(["--width=800".to_string(), format!("--height={height}")]);
    words.extend([format!("--text={}", no_markup(text)), format!("--ok-label={yes}")]);
    words.push(format!("--cancel-label={}", Word::NotNow.say()));
    words.push("--column=".to_string());
    words.extend(columns.iter().map(|column| format!("--column={column}")));
    words.extend(after_all_options(with_pictures(rows)));
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    // For Zenity a double click on a row is a yes. Somebody who only looks at the table must not start it.
    zenity(title, &words)
        .is_some_and(|row| row.is_empty() || ask(title, Word::TakeOver.say(), yes, Word::NotNow.say()))
}

/// The cells of rows that begin with the name of an icon.
fn with_pictures(rows: &[[String; 4]]) -> impl Iterator<Item = String> {
    let picture = |icon: &str| format!("/usr/share/undora/icons/{icon}.svg");
    rows.iter().flat_map(move |[icon, rest @ ..]| [&[picture(icon)], &rest[..]].concat())
}

/// Shows what can be opened: each row has the name of its icon, the word for the answer, what the
/// person reads, and its state.
pub fn menu(title: &str, yes: &str, rows: &[[String; 4]]) -> Option<String> {
    let mut words = ["--list", "--imagelist", "--hide-header", "--hide-column=2", "--print-column=2"]
        .map(str::to_string)
        .to_vec();
    words.extend(["--width=620", "--height=680"].map(str::to_string));
    words.push(format!("--ok-label={yes}"));
    words.push(format!("--cancel-label={}", Word::Close.say()));
    words.extend(rows[0].iter().map(|_| "--column=".to_string()));
    words.extend(after_all_options(with_pictures(rows)));
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    zenity(title, &words).filter(|answer| !answer.is_empty())
}

/// The cells of a table. A name that begins with a hyphen would be an option before the `--`.
fn after_all_options(cells: impl Iterator<Item = String>) -> impl Iterator<Item = String> {
    std::iter::once("--".to_string()).chain(cells)
}

/// Asks for a line of text.
pub fn entry(title: &str, text: &str) -> Option<String> {
    zenity(title, &["--entry", &format!("--text={}", fold(text)), "--width=440"])
}

pub fn folder(title: &str) -> Option<String> {
    zenity(title, &["--file-selection", "--directory"])
}

/// A window that says that something takes a while; `Child::kill` closes it.
pub fn wait(title: &str, text: &str) -> Option<Child> {
    Command::new("zenity")
        .args(["--progress", "--pulsate", "--no-cancel", "--width=440"])
        .args([format!("--title={title}"), format!("--text={}", no_markup(text))])
        // Zenity ends when its input ends.
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

/// Runs `undora` with the rights of an administrator, and shows this window meanwhile. It comes only
/// after the password was given: one that opens beside that question would take the keyboard from it.
pub fn wait_for_admin(title: &str, text: &str, words: &[&str]) -> Result<Option<()>, String> {
    let mut window = None;
    let result = run::with_rights_then(words, b"", || window = wait(title, text));
    done(&mut window);
    result
}

/// Closes the window of `wait`.
pub fn done(window: &mut Option<Child>) {
    if let Some(window) = window {
        let _ = window.kill();
        let _ = window.wait();
    }
}

/// Like `choose`, but several rows can be ticked, and all are at first.
pub fn check(title: &str, text: &str, yes: &str, rows: &[Vec<String>]) -> Option<Vec<String>> {
    let mut words: Vec<String> =
        ["--list", "--checklist", "--hide-header", "--hide-column=2", "--print-column=2", "--separator=\n"]
            .map(str::to_string)
            .to_vec();
    words.extend(["--width=620", "--height=440", "--column="].map(str::to_string));
    words.extend([format!("--text={}", no_markup(text)), format!("--ok-label={yes}")]);
    words.push(format!("--cancel-label={}", Word::NotNow.say()));
    words.extend(rows[0].iter().map(|_| "--column=".to_string()));
    let cells = rows.iter().flat_map(|row| [&["TRUE".to_string()], &row[..]].concat());
    words.extend(after_all_options(cells));
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let answer = zenity(title, &words)?;
    Some(answer.lines().map(str::to_string).collect())
}

/// Asks for a password; `Some(None)` means that the second one was another than the first.
pub fn password(title: &str, text: &str, twice: bool) -> Option<Option<String>> {
    let mut words = vec!["--forms".to_string(), "--width=440".to_string(), "--separator=\n".to_string()];
    words.extend([
        format!("--text={}", no_markup(&fold(text))),
        format!("--add-password={}", Word::Password.say()),
    ]);
    if twice {
        words.push(format!("--add-password={}", Word::PasswordAgain.say()));
    }
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let answer = zenity(title, &words)?;
    let mut answers = answer.split('\n');
    let first = answers.next().unwrap_or_default().to_string();
    let same = !twice || answers.next().unwrap_or_default() == first;
    Some(same.then_some(first))
}

/// Asks for a new person: two names, the password twice, and what they may do.
pub fn person(title: &str, entries: &[Word; 2], rights: &[&str; 2]) -> Option<[String; 5]> {
    let mut words = vec!["--forms".to_string(), "--width=440".to_string(), "--separator=\n".to_string()];
    words.push("--text=".to_string());
    words.extend(entries.iter().map(|entry| format!("--add-entry={}", entry.say())));
    words.extend([Word::Password, Word::PasswordAgain].map(|word| format!("--add-password={}", word.say())));
    words.push(format!("--add-combo={}", Word::Rights.say()));
    words.push(format!("--combo-values={}", rights.join("|")));
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let answer = zenity(title, &words)?;
    let mut answers = answer.split('\n').map(str::to_string);
    Some(std::array::from_fn(|_| answers.next().unwrap_or_default()))
}

pub fn picture_file(title: &str) -> Option<String> {
    let kinds = "--file-filter=PNG, JPEG, WebP | *.png *.jpg *.jpeg *.webp *.PNG *.JPG *.JPEG";
    zenity(title, &["--file-selection", kinds])
}

/// About how many letters wide a text is.
fn width(text: &str) -> usize {
    let one = |c| match c {
        // The vowels and tones of Thai above and below a letter.
        '\u{e31}' | '\u{e34}'..='\u{e3a}' | '\u{e47}'..='\u{e4e}' => 0,
        // The signs of Chinese, Japanese and Korean are twice as wide.
        '\u{1100}'.. => 2,
        _ => 1,
    };
    text.chars().map(one).sum()
}

/// Breaks a text into lines, where the window would become as wide as the text instead.
fn fold(text: &str) -> String {
    let mut lines = vec![String::new()];
    // Chinese and Japanese have no spaces, but they may break after the end of a sentence.
    for word in text.split_inclusive([' ', '。', '，', '、']) {
        let line = lines.last_mut().unwrap();
        if !line.is_empty() && width(line) + width(word.trim_end()) > 64 {
            lines.push(word.to_string());
        } else {
            line.push_str(word);
        }
    }
    lines.iter().map(|line| line.trim_end()).collect::<Vec<_>>().join("\n")
}

fn zenity(title: &str, words: &[&str]) -> Option<String> {
    let mut all = vec![words[0].to_string(), format!("--title={title}")];
    all.extend(words[1..].iter().map(|word| word.to_string()));
    let output = Command::new("zenity")
        .env(LAYOUT.0, LAYOUT.1)
        .args(all)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    let output = output.map_err(|error| eprintln!("undora: cannot run zenity: {error}")).ok()?;
    output.status.success().then(|| answer(&output.stdout))
}

/// Without the end of the line that Zenity adds. A space at the end can belong to a password or
/// to the name of a file.
fn answer(printed: &[u8]) -> String {
    let text = String::from_utf8_lossy(printed);
    text.strip_suffix('\n').unwrap_or(&text).to_string()
}

/// For a text that is read as markup, with a backslash before some letters: `<b>` stays `<b>`, and
/// does not become bold letters, or no text at all.
pub fn no_markup(text: &str) -> String {
    text.replace('\\', "\\\\").replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The question of an AI for something: the heading of the window, and what is below.
pub fn ai_asks(what: &str) -> (String, String) {
    let asks = Word::AiAsks.with(what);
    let (heading, text) = asks.split_once("\n\n").unwrap_or(("Undora OS", &asks));
    (heading.trim_end_matches([':', '：', ' ', '\u{a0}']).to_string(), text.to_string())
}

/// A message in the corner that goes away by itself.
pub fn notify(title: &str, text: &str) {
    let icon = subject(title, text).map_or("undora".to_string(), |name| format!("undora-{name}"));
    message("Undora OS", &icon, title, text);
}

/// The same with one of the icons in `assets/notices`.
pub fn notify_as(icon: &str, title: &str, text: &str) {
    message("Undora OS", &format!("undora-{icon}"), title, text);
}

/// Says where a file is, with the picture itself if it is one.
pub fn notify_of_file(title: &str, file: &str) {
    let home = run::home().unwrap_or_default();
    let short = file
        .strip_prefix(&*home.to_string_lossy())
        .filter(|rest| rest.starts_with('/'))
        .map(|rest| format!("~{rest}"));
    let text = short.as_deref().unwrap_or(file);
    if file.ends_with(".png") {
        message("picture", file, title, text);
    } else {
        message("Undora OS", "undora-media", title, text);
    }
}

fn message(program: &str, icon: &str, title: &str, text: &str) {
    let text = no_markup(text);
    let words = [&format!("--app-name={program}"), &format!("--icon={icon}"), "--", title, &text];
    if let Err(error) = run::output("notify-send", &words) {
        eprintln!("undora: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_message_has_an_icon() {
        // Relative, because the tests run in Linux also when Windows has built them.
        let folder = "../../assets/notices";
        for (name, _) in PICTURES {
            assert!(std::path::Path::new(folder).join(format!("{name}.svg")).exists(), "{name}");
        }
    }

    #[test]
    fn windows_have_the_picture_of_their_subject() {
        assert_eq!(picture(Word::Backup.say(), "text"), "--icon=undora-backup");
        assert_eq!(picture(Word::Center.say(), Word::GuestAsk.say()), "--icon=undora-guest");
        assert_eq!(picture("Undora OS", "text"), "--icon=undora-tools");
    }

    #[test]
    fn a_name_is_never_an_option() {
        let words: Vec<String> =
            after_all_options(["-x.txt", "--help"].map(str::to_string).into_iter()).collect();
        assert_eq!(words, ["--", "-x.txt", "--help"]);
    }

    #[test]
    fn an_answer_keeps_its_spaces() {
        assert_eq!([answer(b"pass word \n"), answer(b" \n\n"), answer(b"")], ["pass word ", " \n", ""]);
    }

    #[test]
    fn a_text_is_not_read_as_markup() {
        assert_eq!(no_markup(r"C:\new <b>&"), r"C:\\new &lt;b&gt;&amp;");
    }

    #[test]
    fn long_texts_get_room() {
        assert_eq!((width("ที่นี่"), width("abc"), width("字")), (2, 3, 2));
        assert_eq!(room("It is done"), "--width=200");
        assert_eq!(room("short\nThe disk is nearly full. Delete files."), "--width=330");
    }

    #[test]
    fn long_texts_get_lines() {
        assert_eq!(fold("short text"), "short text");
        let folded = fold(&"twelve signs ".repeat(12));
        assert!(folded.lines().count() == 3 && folded.lines().all(|line| line.len() <= 64), "{folded}");
        assert_eq!(fold(&format!("{0}。{0}。", "字".repeat(20))).lines().count(), 2);
        assert_eq!(fold(&"ก".repeat(90)).lines().count(), 1);
    }
}
