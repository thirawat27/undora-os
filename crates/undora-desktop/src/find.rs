//! What the search of the start menu finds besides programs: files, and the result of a sum.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Enough for the documents of a person; the rest is what programs have made.
const MOST: usize = 30_000;
const DEPTH: usize = 6;

/// The files of the person: their names in small letters, and where they are.
#[derive(Clone, Default)]
pub struct Files(Arc<Mutex<Vec<(String, PathBuf)>>>);

impl Files {
    /// Reads the folders without letting the menu wait.
    pub fn read(&self) {
        let Some(home) = std::env::var_os("HOME") else { return };
        let list = self.0.clone();
        std::thread::spawn(move || {
            let files = walk(Path::new(&home));
            *list.lock().unwrap_or_else(|error| error.into_inner()) = files;
        });
    }

    /// The files whose name has these letters; first those that begin with them.
    pub fn find(&self, wanted: &str, most: usize) -> Vec<PathBuf> {
        let list = self.0.lock().unwrap_or_else(|error| error.into_inner());
        let mut found: Vec<_> = list.iter().filter(|(name, _)| name.contains(wanted)).collect();
        found.sort_by_key(|(name, _)| (!name.starts_with(wanted), name.len()));
        found.into_iter().take(most).map(|(_, path)| path.clone()).collect()
    }
}

/// The files with these letters in their name, for a program that ends then.
pub fn named(wanted: &str, most: usize) -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    Files(Arc::new(Mutex::new(walk(&home)))).find(&wanted.trim().to_lowercase(), most)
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

/// The result of a sum such as `12*(3+4)`, if the text is one.
pub fn sum(text: &str) -> Option<String> {
    let letters: Vec<char> = text.chars().filter(|c| !c.is_whitespace() && *c != ',').collect();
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
            assert_eq!(sum(text).as_deref(), Some(result), "{text}");
        }
    }

    #[test]
    fn other_texts_are_no_sums() {
        for text in ["", "42", "-5", "foot", "a+b", "1+", "(1+2", "1/0", "1..2+1", "x-1", "2026-"] {
            assert_eq!(sum(text), None, "{text}");
        }
        assert_eq!(sum(&"(".repeat(100_000)), None);
        assert_eq!(sum(&"-".repeat(100_000)), None);
        assert_eq!(sum(&format!("{}1+1", "(".repeat(100_000))), None);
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
        let files = Files(Arc::new(Mutex::new(walk(&home))));
        assert_eq!(files.find("report", 9), [home.join("report"), home.join("งาน/ลึก/My Report.pdf")]);
        assert_eq!(files.find("รายงาน", 9), [home.join("งาน/รายงาน.txt")]);
        assert_eq!(files.find("report", 1).len(), 1);
        std::fs::remove_dir_all(&home).unwrap();
    }
}
