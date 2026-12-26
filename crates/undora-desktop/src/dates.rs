//! How a date is written: as the language does it, or in a form of the person such as
//! `dd/MM/yyyy`. The letters are those that people know from other systems: `d` is a day, `M` a
//! month and `y` a year; text with one of these letters stands between apostrophes.

use crate::words::Language;

/// What can stand between a day, a month and a year.
pub const SIGNS: [&str; 4] = [" ", "/", ".", "-"];

/// The day as a language writes it out, and in short.
pub const FULL: &str = "full";
pub const SHORT: &str = "short";
/// What is offered. Every other form can be typed.
pub const FORMS: [&str; 8] =
    [FULL, SHORT, "d MMMM yyyy", "dddd d MMMM", "dd/MM/yyyy", "MM/dd/yyyy", "dd.MM.yyyy", "yyyy-MM-dd"];
/// A form that is longer than this is no date any more.
pub const LONGEST: usize = 60;

#[derive(Clone, Copy, Debug)]
pub struct Date {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    /// From Monday, which is 0.
    pub weekday: usize,
}

/// The number of the week with this Thursday, which may be a day before the month or after it. The
/// first week of a year has its first Thursday.
pub fn week(year: i64, month: u32, thursday: i64) -> i64 {
    let thursday = days(year, month, thursday);
    let start = [year + 1, year, year - 1].into_iter().map(|year| days(year, 1, 1));
    (thursday - start.into_iter().find(|start| *start <= thursday).unwrap_or(thursday)) / 7 + 1
}

/// Days since a day long ago.
pub fn days(year: i64, month: u32, day: i64) -> i64 {
    let (year, month) = if month < 3 { (year - 1, month + 12) } else { (year, month) };
    let leap = year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400);
    365 * year + leap + i64::from((153 * (month - 3) + 2) / 5) + day
}

enum Part {
    Text(String),
    /// A letter, and how often it stands there.
    Value(char, usize),
}

fn parts(form: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut letters = form.chars().peekable();
    let mut quoted = false;
    while let Some(letter) = letters.next() {
        if letter == '\'' {
            // Two of them are one that is meant.
            if letters.next_if_eq(&'\'').is_some() {
                parts.push(Part::Text(letter.to_string()));
            } else {
                quoted = !quoted;
            }
        } else if !quoted && "dMy".contains(letter) {
            let mut count = 1;
            while letters.next_if_eq(&letter).is_some() {
                count += 1;
            }
            parts.push(Part::Value(letter, count));
        } else if let Some(Part::Text(text)) = parts.last_mut() {
            text.push(letter);
        } else {
            parts.push(Part::Text(letter.to_string()));
        }
    }
    parts
}

/// The letters of a form that stands for what the language does.
fn letters<'a>(form: &'a str, language: &Language) -> &'a str {
    let code = &language.locale()[..2];
    match (form, code) {
        (FULL | "", "th") => "วันddddที่ d MMMM yyyy",
        (FULL | "", "de") => "dddd, d. MMMM yyyy",
        (FULL | "", "es" | "pt") => "dddd, d 'de' MMMM 'de' yyyy",
        (FULL | "", "fr" | "it") => "dddd d MMMM yyyy",
        (FULL | "", "ja") => "yyyy年M月d日dddd",
        (FULL | "", "zh") => "yyyy年M月d日 dddd",
        (FULL | "", "ko") => "yyyy년 M월 d일 dddd",
        (FULL | "", "ar") => "dddd، d MMMM yyyy",
        (FULL | "", "vi") => "dddd, d MMMM, yyyy",
        (FULL | "", _) => "dddd, d MMMM yyyy",
        (SHORT, "ja" | "zh") => "yyyy年M月d日 (ddd)",
        (SHORT, "ko") => "yyyy년 M월 d일 (ddd)",
        (SHORT, _) => "ddd d MMM yyyy",
        _ => form,
    }
}

/// A form as somebody puts it together who knows nothing of its letters.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Built {
    /// Without it, in short or in full.
    pub weekday: usize,
    /// As a number, in short or in full.
    pub month: usize,
    /// Without it, with two digits or with all.
    pub year: usize,
    /// Which one comes first: the day, the month or the year.
    pub order: usize,
    /// A place in `SIGNS`.
    pub sign: usize,
    /// Whether numbers below ten have a zero.
    pub zero: bool,
}

impl Built {
    /// What a form is made of, as far as it can be told that way.
    pub fn read(form: &str, language: &Language) -> Self {
        let parts = parts(letters(form, language));
        let count = |wanted: char| {
            parts.iter().filter_map(move |part| match part {
                Part::Value(letter, count) if *letter == wanted => Some(*count),
                _ => None,
            })
        };
        let day = count('d').find(|count| *count < 3).unwrap_or(1);
        let month = count('M').next().unwrap_or(1);
        let first = parts.iter().find_map(|part| match part {
            Part::Value('d', 1 | 2) => Some(0),
            Part::Value('M', _) => Some(1),
            Part::Value('y', _) => Some(2),
            _ => None,
        });
        let is_sign = |part: &Part| match part {
            Part::Text(text) => SIGNS[1..].iter().position(|sign| sign == text),
            Part::Value(..) => None,
        };
        Self {
            weekday: count('d').find(|count| *count > 2).map_or(0, |count| count.min(4) - 2),
            month: month.saturating_sub(2).min(2),
            year: count('y').next().map_or(0, |count| if count < 3 { 1 } else { 2 }),
            order: first.unwrap_or(0),
            sign: parts.iter().find_map(is_sign).map_or(0, |sign| sign + 1),
            zero: day == 2 || month == 2,
        }
    }

    /// The letters for it. What a language has of its own stays whole, with its little words.
    pub fn form(self, language: &Language) -> String {
        if let Some(whole) = [FULL, SHORT].into_iter().find(|form| Self::read(form, language) == self) {
            return whole.to_string();
        }
        let sign = SIGNS[self.sign % SIGNS.len()];
        let day = if self.zero { "dd" } else { "d" };
        let month = ["M", "MMM", "MMMM"][self.month % 3];
        let month = if self.zero && self.month == 0 { "MM" } else { month };
        let year = ["", "yy", "yyyy"][self.year % 3];
        let order = [[day, month, year], [month, day, year], [year, month, day]][self.order % 3];
        let date: Vec<&str> = order.into_iter().filter(|part| !part.is_empty()).collect();
        let date = date.join(sign);
        match self.weekday {
            0 => date,
            1 => format!("ddd {date}"),
            _ => format!("dddd {date}"),
        }
    }
}

pub fn write(form: &str, language: &Language, date: Date) -> String {
    let mut text = String::new();
    for part in parts(letters(form, language)) {
        match part {
            Part::Text(words) => text += &words,
            Part::Value('d', 1) => text += &date.day.to_string(),
            Part::Value('d', 2) => text += &format!("{:02}", date.day),
            Part::Value('d', 3) => text += language.day(date.weekday),
            Part::Value('d', _) => text += language.long_day(date.weekday),
            Part::Value('M', 1) => text += &date.month.to_string(),
            Part::Value('M', 2) => text += &format!("{:02}", date.month),
            Part::Value('M', count) => text += language.month_name(date.month, count > 3),
            Part::Value(_, count) => {
                let year = language.year(date.year);
                text += &if count < 3 { format!("{:02}", year.rem_euclid(100)) } else { year.to_string() };
            }
        }
    }
    // Many languages write their days in small letters, but not at the start.
    let mut rest = text.chars();
    rest.next().map_or(String::new(), |first| first.to_uppercase().chain(rest).collect())
}

/// The same form in the words of `strftime`, for the lock.
pub fn for_system(form: &str, language: &Language) -> String {
    let thai = language.year(0) != 0;
    let mut text = String::new();
    for part in parts(letters(form, language)) {
        match part {
            Part::Text(words) => text += &words.replace('%', "%%"),
            Part::Value(letter, count) => {
                text += match (letter, count) {
                    ('d', 1) => "%-d",
                    ('d', 2) => "%d",
                    ('d', 3) => "%a",
                    ('d', _) => "%A",
                    ('M', 1) => "%-m",
                    ('M', 2) => "%m",
                    ('M', 3) => "%b",
                    ('M', _) => "%B",
                    // The years since the Buddha are an era for the system.
                    _ if thai => "%Ey",
                    (_, 1 | 2) => "%y",
                    _ => "%Y",
                }
            }
        }
    }
    text
}

/// The lines with which the lock writes the time and the date as the person has chosen.
pub fn for_lock() -> String {
    let (style, mut language) = (crate::style::Style::read(), Language::of_session());
    language.since_christ = style.since_christ;
    let time = if style.half_days { "%-I:%M %p" } else { "%H:%M" };
    format!("time-format={time}\ndate-format={}\n", for_system(&style.date, &language))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: Date = Date { year: 2026, month: 12, day: 6, weekday: 6 };

    #[test]
    fn a_form_can_be_put_together_and_taken_apart() {
        for index in 0..14 {
            let language = Language::new(index);
            for place in 0..3 * 3 * 3 * 3 * 4 * 2 {
                let part = |among: usize, before: usize| place / before % among;
                let built = Built {
                    weekday: part(3, 1),
                    month: part(3, 3),
                    year: part(3, 9),
                    order: part(3, 27),
                    sign: part(4, 81),
                    zero: part(2, 324) == 1,
                };
                let form = built.form(&language);
                // Without a year nothing can begin with it.
                let order = if built.year == 0 && built.order == 2 { 1 } else { built.order };
                assert_eq!(Built::read(&form, &language), Built { order, ..built }, "{index} {form}");
            }
        }
        let english = Language::new(0);
        let form = Built { sign: 1, ..Built::read("d MM yyyy", &english) }.form(&english);
        assert_eq!(form, "dd/MM/yyyy");
        assert_eq!(Built::read(FULL, &english).form(&english), FULL);
    }

    #[test]
    fn letters_become_a_date() {
        let english = Language::new(0);
        let written = |form: &str| write(form, &english, DAY);
        assert_eq!(written("dd/MM/yyyy"), "06/12/2026");
        assert_eq!(written("d.M.yy"), "6.12.26");
        assert_eq!(written("'day' d 'o''clock'"), "Day 6 o'clock");
        assert_eq!(written(SHORT), "Sun 6 Dec 2026");
        assert_eq!(written("'open"), "Open");
        assert_eq!(for_system("dd/MM/yyyy 100%", &english), "%d/%m/%Y 100%%");
    }

    #[test]
    fn weeks_have_numbers() {
        assert_eq!(
            [week(2026, 12, 3), week(2026, 12, 31), week(2027, 1, 0), week(2027, 1, 7)],
            [49, 53, 53, 1]
        );
        assert_eq!([week(2024, 12, 33), week(2025, 1, 2), week(2024, 2, 29)], [1, 1, 9]);
    }
}
