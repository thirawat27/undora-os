//! What the search of the start menu finds besides programs: files, and the result of a sum.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Enough for the documents of a person; the rest is what programs have made.
const MOST: usize = 30_000;
const DEPTH: usize = 6;

/// Somebody who opens the menu again and again finds the same files.
const FRESH: Duration = Duration::from_secs(60);

/// The files of the person: their names in small letters, and where they are.
#[derive(Clone, Default)]
pub struct Files {
    list: Arc<Mutex<Vec<(String, PathBuf)>>>,
    /// When they were read last.
    since: Option<Instant>,
}

impl Files {
    /// Reads the folders without letting the menu wait.
    pub fn read(&mut self) {
        if !self.is_due(Instant::now()) {
            return;
        }
        let Some(home) = std::env::var_os("HOME") else { return };
        let list = self.list.clone();
        std::thread::spawn(move || {
            let files = walk(Path::new(&home));
            *list.lock().unwrap_or_else(|error| error.into_inner()) = files;
        });
    }

    fn is_due(&mut self, now: Instant) -> bool {
        let is_due = self.since.is_none_or(|since| now.saturating_duration_since(since) >= FRESH);
        if is_due {
            self.since = Some(now);
        }
        is_due
    }

    /// The files whose name has these letters; first those that begin with them.
    pub fn find(&self, wanted: &str, most: usize) -> Vec<PathBuf> {
        let list = self.list.lock().unwrap_or_else(|error| error.into_inner());
        let mut found: Vec<_> = list.iter().filter(|(name, _)| name.contains(wanted)).collect();
        found.sort_by_key(|(name, _)| (!name.starts_with(wanted), name.len()));
        found.into_iter().take(most).map(|(_, path)| path.clone()).collect()
    }
}

/// The files with these letters in their name, for a program that ends then.
pub fn named(wanted: &str, most: usize) -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let list = Arc::new(Mutex::new(walk(&home)));
    Files { list, since: None }.find(&wanted.trim().to_lowercase(), most)
}

/// The nearest folders first, without what is hidden.
fn walk(home: &Path) -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    let mut folders = vec![home.to_path_buf()];
    for _ in 0..DEPTH {
        for folder in std::mem::take(&mut folders) {
            for file in folder.read_dir().into_iter().flatten().flatten() {
                let name = file.file_name().to_string_lossy().to_lowercase();
                // The programs have their own place in the menu.
                if name.starts_with('.') || name.ends_with(".desktop") {
                    continue;
                }
                // The kind of a link is not that of a folder: there is no way in a circle.
                if file.file_type().is_ok_and(|kind| kind.is_dir()) {
                    folders.push(file.path());
                }
                found.push((name, file.path()));
                if found.len() == MOST {
                    return found;
                }
            }
        }
    }
    found
}

/// The text with its numbers as the computer reads them: `1,250.5` and `1.250,5` are both `1250.5`,
/// and `1,5` is `1.5`. Only one with three digits after its one sign can be both; there the
/// language decides, in which the comma or the point begins the smaller part of a number.
pub fn plain_numbers(text: &str, comma: bool) -> Option<String> {
    let mut plain = String::new();
    let mut rest = text;
    while let Some(start) = rest.find(|c: char| c.is_ascii_digit() || matches!(c, '.' | ',')) {
        let (before, from) = rest.split_at(start);
        let end = from.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',')));
        let (number, after) = from.split_at(end.unwrap_or(from.len()));
        plain += before;
        plain += &plain_number(number, comma)?;
        rest = after;
    }
    Some(plain + rest)
}

fn plain_number(number: &str, comma: bool) -> Option<String> {
    let Some(last) = number.rfind(['.', ',']) else { return Some(number.to_string()) };
    let (whole, part) = (&number[..last], &number[last + 1..]);
    let sign = &number[last..=last];
    let is_group = |digits: &str| digits.len() == 3;
    let is_mixed = whole.contains(['.', ',']) && !whole.contains(sign);
    let is_whole = if whole.contains(sign) {
        // A number has only one place where its smaller part begins.
        true
    } else {
        let first = whole.len();
        let can_be = !is_mixed && is_group(part) && (1..=3).contains(&first) && whole != "0";
        can_be && (sign == ",") != comma
    };
    let digits = if is_whole { number } else { whole };
    let mut groups = digits.split(['.', ',']);
    let first = groups.next().unwrap_or_default();
    let others: Vec<&str> = groups.collect();
    let one_sign = !(digits.contains('.') && digits.contains(','));
    // In India the groups before the last one have two digits.
    let is_right = others.split_last().is_none_or(|(end, middle)| {
        !first.is_empty()
            && first.len() < 4
            && is_group(end)
            && middle.iter().all(|group| (2..4).contains(&group.len()))
    });
    if !one_sign || !is_right {
        return None;
    }
    let digits = first.to_string() + &others.concat();
    Some(if is_whole { digits } else { format!("{digits}.{part}") })
}

/// The result of a sum such as `12*(3+4)`, if the text is one. `comma` is for `plain_numbers`.
pub fn sum(text: &str, comma: bool) -> Option<String> {
    let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let letters: Vec<char> = plain_numbers(&text, comma)?.chars().collect();
    // A number alone is no question.
    if !letters.iter().skip(1).any(|c| "+-*/^×÷%".contains(*c)) {
        return None;
    }
    let mut sum = Sum { letters: &letters, at: 0, depth: 0 };
    let value = sum.add()?;
    (sum.at == letters.len() && value.is_finite()).then(|| number(value))
}

/// Without the last digits, which a computer gets wrong: 0.1+0.2 is 0.3.
pub fn number(value: f64) -> String {
    if value != 0.0 && !(1e-6..1e15).contains(&value.abs()) {
        return format!("{value:e}");
    }
    let whole = value.abs().log10().max(0.0) as usize;
    let text = format!("{value:.*}", 14_usize.saturating_sub(whole).min(10));
    let text = if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { &text };
    if text == "-0" { "0".to_string() } else { text.to_string() }
}

struct Sum<'a> {
    letters: &'a [char],
    at: usize,
    depth: usize,
}

impl Sum<'_> {
    fn take(&mut self, wanted: &str) -> Option<char> {
        let letter = *self.letters.get(self.at).filter(|letter| wanted.contains(**letter))?;
        self.at += 1;
        Some(letter)
    }

    fn add(&mut self) -> Option<f64> {
        let mut value = self.multiply()?;
        while let Some(sign) = self.take("+-") {
            let other = self.multiply()?;
            value = if sign == '+' { value + other } else { value - other };
        }
        Some(value)
    }

    fn multiply(&mut self) -> Option<f64> {
        let mut value = self.sign()?;
        while let Some(sign) = self.take("*/×÷") {
            let other = self.sign()?;
            value = if matches!(sign, '*' | '×') { value * other } else { value / other };
        }
        Some(value)
    }

    /// `-2^2` is -4, as people write it.
    fn sign(&mut self) -> Option<f64> {
        // A search with thousands of brackets must not use up the stack.
        self.depth += 1;
        let value = if self.depth > 100 {
            None
        } else if let Some(sign) = self.take("+-") {
            self.sign().map(|value| if sign == '-' { -value } else { value })
        } else {
            self.power()
        };
        self.depth -= 1;
        value
    }

    fn power(&mut self) -> Option<f64> {
        let mut value = self.value()?;
        while self.take("%").is_some() {
            value /= 100.0;
        }
        if self.take("^").is_some() { Some(value.powf(self.sign()?)) } else { Some(value) }
    }

    fn value(&mut self) -> Option<f64> {
        if self.take("(").is_some() {
            let value = self.add()?;
            self.take(")")?;
            return Some(value);
        }
        let start = self.at;
        while self.take("0123456789.").is_some() {}
        self.letters[start..self.at].iter().collect::<String>().parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_are_not_read_at_every_opening() {
        let (mut files, start) = (Files::default(), Instant::now());
        let mut due = |seconds: u64| files.is_due(start + Duration::from_secs(seconds));
        assert_eq!([due(0), due(1), due(59), due(60), due(61)], [true, false, false, true, false]);
    }

    #[test]
    fn sums_are_right() {
        let sums = [
            ("12*(3+4)", "84"),
            ("0.1 + 0.2", "0.3"),
            ("-2^2", "-4"),
            ("2^3^2", "512"),
            ("1,250 × 7%", "87.5"),
            ("10÷4", "2.5"),
            ("1/3", "0.3333333333"),
            ("5-5", "0"),
            // More digits than a number of the computer holds: the last one is rounded.
            ("99999999*99999999", "9.9999998e15"),
        ];
        for (text, result) in sums {
            assert_eq!(sum(text, false).as_deref(), Some(result), "{text}");
        }
    }

    #[test]
    fn a_comma_can_begin_the_smaller_part_of_a_number() {
        for comma in [false, true] {
            let sums = [
                ("1,5*2", "3"),
                ("0,125*8", "1"),
                ("1.250,5+1", "1251.5"),
                ("1,250.5+1", "1251.5"),
                ("1,234,567+1", "1234568"),
                ("1.234.567+1", "1234568"),
                ("1,00,000+1", "100001"),
                ("2+,5", "2.5"),
                ("1234,567*1", "1234.567"),
            ];
            for (text, result) in sums {
                assert_eq!(sum(text, comma).as_deref(), Some(result), "{text}");
            }
            for text in ["1,2,3+1", "1,2.3,4+1", "1,5,+1", "1234,567,890+1", ",123,456+1"] {
                assert_eq!(sum(text, comma), None, "{text}");
            }
        }
        // Here only the language knows.
        assert_eq!(["1,250*2", "1.250*2"].map(|text| sum(text, false).unwrap()), ["2500", "2.5"]);
        assert_eq!(["1,250*2", "1.250*2"].map(|text| sum(text, true).unwrap()), ["2.5", "2500"]);
    }

    #[test]
    fn other_texts_are_no_sums() {
        for text in ["", "42", "-5", "foot", "a+b", "1+", "(1+2", "1/0", "1..2+1", "x-1", "2026-"] {
            assert_eq!(sum(text, false), None, "{text}");
        }
        assert_eq!(sum(&"(".repeat(100_000), false), None);
        assert_eq!(sum(&"-".repeat(100_000), false), None);
        assert_eq!(sum(&format!("{}1+1", "(".repeat(100_000)), false), None);
    }

    #[test]
    fn files_are_found_by_name() {
        let home = std::env::temp_dir().join(format!("undora-find-{}", std::process::id()));
        std::fs::create_dir_all(home.join("งาน/ลึก")).unwrap();
        std::fs::create_dir_all(home.join(".cache")).unwrap();
        for file in ["งาน/รายงาน.txt", "งาน/ลึก/My Report.pdf", "report", "report.desktop", ".cache/report"]
        {
            std::fs::write(home.join(file), "").unwrap();
        }
        let files = Files { list: Arc::new(Mutex::new(walk(&home))), since: None };
        assert_eq!(files.find("report", 9), [home.join("report"), home.join("งาน/ลึก/My Report.pdf")]);
        assert_eq!(files.find("รายงาน", 9), [home.join("งาน/รายงาน.txt")]);
        assert_eq!(files.find("report", 1).len(), 1);
        std::fs::remove_dir_all(&home).unwrap();
    }
}
