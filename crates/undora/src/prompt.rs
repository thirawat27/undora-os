//! The prompt of the shell: where you are, how long the last command took, the time,
//! and whether it worked. A console without the glyphs or the colors gets a plain one.

use std::path::Path;

/// Shapes from the fonts Powerline Symbols and Font Awesome, which the image has.
const ARROW: char = '\u{e0b0}';
const FOLDER: char = '\u{f07b}';
const HOME: char = '\u{f015}';
const BRANCH: char = '\u{f126}';
const HOURGLASS: char = '\u{f252}';
const CLOCK: char = '\u{f017}';
const CHECK: char = '\u{f00c}';
const CROSS: char = '\u{f00d}';
const BOLT: char = '\u{f0e7}';

/// Bash itself puts the time and the name of the user here, which costs no program.
const TIME: &str = "\\A";
const USER: &str = "\\u";

pub struct Facts<'a> {
    pub is_root: bool,
    pub host: &'a str,
    pub folder: &'a str,
    pub home: &'a str,
    pub branch: Option<String>,
    pub milliseconds: u64,
    pub status: u8,
    pub columns: usize,
}

type Color = (u8, u8, u8);

const DARK: Color = (23, 16, 31);
const LIGHT: Color = (250, 244, 255);

/// The prompt with colors, for the variable PS1 of bash.
pub fn colorful(facts: &Facts) -> String {
    let mark = if facts.is_root { "undora · root" } else { "undora" };
    // For bash: what does not come from here is escaped.
    let mut segments = vec![(format!(" {mark} "), (76, 44, 110), LIGHT)];
    let icon = if facts.folder == facts.home { HOME } else { FOLDER };
    let room = facts.columns.saturating_sub(48).clamp(12, 60);
    segments.push((
        format!(" {icon} {} ", escape(&shorten(facts.folder, facts.home, room))),
        (255, 98, 52),
        DARK,
    ));
    if let Some(branch) = &facts.branch {
        segments.push((format!(" {BRANCH} {} ", escape(&cut(branch, 24))), (255, 146, 48), DARK));
    }
    if facts.columns >= 60 {
        segments.push((format!(" {HOURGLASS} {} ", duration(facts.milliseconds)), (255, 176, 64), DARK));
        segments.push((format!(" {CLOCK} {TIME} "), (255, 211, 140), DARK));
    }
    segments.push(if facts.status == 0 {
        (format!(" {CHECK} "), (183, 154, 232), DARK)
    } else {
        (format!(" {CROSS} {} ", facts.status), (232, 40, 74), LIGHT)
    });

    let mut line = String::from("\n");
    for (index, (text, back, front)) in segments.iter().enumerate() {
        line += &format!("{}{}{}", background(*back), foreground(*front), text);
        line += &match segments.get(index + 1) {
            Some((_, next, _)) => format!("{}{}{ARROW}", background(*next), foreground(*back)),
            None => format!("{}{}{ARROW}{}", hidden("0"), foreground(*back), hidden("0")),
        };
    }
    line += &format!(
        "\n{}{BOLT} {}{USER} {}❯{}❯{} ",
        foreground((255, 146, 48)),
        hidden("0"),
        foreground((183, 154, 232)),
        foreground((255, 98, 52)),
        hidden("0"),
    );
    line
}

pub fn plain(facts: &Facts) -> String {
    let sign = if facts.is_root { '#' } else { '$' };
    let folder = shorten(facts.folder, facts.home, usize::MAX);
    format!("{USER}@{}:{}{sign} ", escape(facts.host), escape(&folder))
}

/// The branch of the Git repository around a folder, without running git.
pub fn branch(folder: &Path) -> Option<String> {
    for folder in folder.ancestors() {
        let mut git = folder.join(".git");
        if git.is_file() {
            // A worktree or a submodule names its real folder.
            let text = std::fs::read_to_string(&git).ok()?;
            git = folder.join(text.trim().strip_prefix("gitdir: ")?);
        }
        if let Ok(head) = std::fs::read_to_string(git.join("HEAD")) {
            let head = head.trim();
            return Some(match head.strip_prefix("ref: refs/heads/") {
                Some(name) => name.to_string(),
                None => head.chars().take(7).collect(),
            });
        }
    }
    None
}

/// `/home/me/a/b/c` as `~/a/b/c`, and with the middle left out if it is too long.
fn shorten(folder: &str, home: &str, room: usize) -> String {
    let short = match folder.strip_prefix(home) {
        Some(rest) if home.len() > 1 && (rest.is_empty() || rest.starts_with('/')) => format!("~{rest}"),
        _ => folder.to_string(),
    };
    if short.chars().count() <= room {
        return short;
    }
    let last = short.rsplit('/').next().unwrap_or_default();
    format!("…/{}", cut(last, room.saturating_sub(2)))
}

fn cut(text: &str, room: usize) -> String {
    if text.chars().count() <= room {
        return text.to_string();
    }
    text.chars().take(room.saturating_sub(1)).chain(['…']).collect()
}

fn duration(milliseconds: u64) -> String {
    match milliseconds {
        0..1_000 => format!("{milliseconds}ms"),
        1_000..60_000 => format!("{}.{}s", milliseconds / 1_000, milliseconds % 1_000 / 100),
        60_000..3_600_000 => format!("{}m {}s", milliseconds / 60_000, milliseconds / 1_000 % 60),
        _ => format!("{}h {}m", milliseconds / 3_600_000, milliseconds / 60_000 % 60),
    }
}

/// Bash runs what it finds in PS1: the name of a folder or a branch must stay a name.
fn escape(text: &str) -> String {
    let mut safe = String::new();
    for c in text.chars() {
        match c {
            '\\' => safe += "\\\\\\\\",
            '$' | '`' => {
                safe += "\\\\";
                safe.push(c);
            }
            c if c.is_control() => safe.push('?'),
            c => safe.push(c),
        }
    }
    safe
}

/// The marks tell bash that this takes no space on the line.
fn hidden(code: &str) -> String {
    format!("\\[\\e[{code}m\\]")
}

fn foreground((red, green, blue): Color) -> String {
    hidden(&format!("38;2;{red};{green};{blue}"))
}

fn background((red, green, blue): Color) -> String {
    hidden(&format!("48;2;{red};{green};{blue}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_folders_keep_their_end() {
        assert_eq!(shorten("/home/me", "/home/me", 20), "~");
        assert_eq!(shorten("/home/me/a", "/home/me", 20), "~/a");
        assert_eq!(shorten("/home/meme", "/home/me", 20), "/home/meme");
        assert_eq!(shorten("/", "/", 20), "/");
        assert_eq!(shorten("/usr/share/doc/something", "/root", 14), "…/something");
        assert_eq!(shorten("/very/long-name-indeed", "/root", 8), "…/long-…");
    }

    #[test]
    fn durations_are_short() {
        assert_eq!(duration(28), "28ms");
        assert_eq!(duration(1_250), "1.2s");
        assert_eq!(duration(61_000), "1m 1s");
        assert_eq!(duration(7_260_000), "2h 1m");
    }

    #[test]
    fn bash_adds_the_time_and_the_name() {
        let facts = Facts {
            is_root: false,
            host: "ho$t",
            folder: "/home/me/$(id)",
            home: "/home/me",
            branch: Some("a`b".to_string()),
            milliseconds: 5,
            status: 0,
            columns: 80,
        };
        let text = colorful(&facts);
        assert!(text.contains(r"\A") && text.contains(r"\u ") && text.contains(r"~/\\$(id)"), "{text}");
        assert!(text.contains(r"a\\`b"), "{text}");
        assert_eq!(plain(&facts), r"\u@ho\\$t:~/\\$(id)$ ");
        assert!(plain(&Facts { is_root: true, ..facts }).ends_with("# "));
    }

    #[test]
    fn names_cannot_run_as_commands() {
        assert_eq!(escape("$(id)`id`\u{1b}"), "\\\\$(id)\\\\`id\\\\`?");
    }
}
