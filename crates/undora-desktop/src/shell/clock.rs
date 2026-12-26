//! The time, and the large clock on the desktop.

use super::*;
use crate::dates::Date;

/// See `Shell::face`.
pub type Face = (usize, [String; 2], [bool; 5], u32, u32);

/// The letters of the large clock on something bright, and their edge on something dark.
const DARK_INK: Color = Color::hex(0x2b2545);

impl Shell {
    /// All that the large clock looks like now.
    pub fn face(&self) -> Face {
        let (now, style) = (Now::read(), &self.style);
        let look = [style.clock, style.half_days, style.outline, self.bright, style.since_christ];
        (self.language.index, [style.font.clone(), style.date.clone()], look, now.day, now.minutes)
    }

    /// The time on the desktop, for those who look from further away. The wallpaper is violet there
    /// in both looks; a shadow keeps it readable on a picture of the person.
    pub(super) fn clock(&mut self, ui: &mut Ui) {
        let area = ui.ctx.screen();
        self.write_clock(ui, area, self.bright);
        ui.ctx.request_repaint_after(Now::read().rest());
    }

    pub(super) fn write_clock(&self, ui: &mut Ui, area: Rect, bright: bool) {
        let now = Now::read();
        // At the right in every language: the icons of the desktop begin at the left in all of them.
        let side = 1.0;
        let area = rect(area.min.x + MARGIN, area.min.y, area.width() - 2.0 * MARGIN, area.height());
        let date = now.date(&self.style.date, &self.language);
        let time = now.time(self.style.half_days);
        let mut line = |by: Vec2, color: Color| {
            let place = rect(area.min.x + by.x, area.min.y + by.y, area.width(), 78.0);
            // "12:59 PM" is longer than "12:59".
            let size = if self.style.half_days { 56.0 } else { 64.0 };
            let bold = TextStyle::new(size).weight(Weight::Bold).max_lines(1);
            write(ui, place, &time, bold, color, side);
            // The edge of small letters is thinner.
            let place = rect(area.min.x + by.x * 0.6, area.min.y + 78.0 + by.y * 0.6, area.width(), 26.0);
            let style = TextStyle::new(16.0).weight(Weight::Bold).max_lines(1);
            write(ui, place, &date, style, color, side);
        };
        if self.style.outline {
            let (ink, edge) = if bright { (DARK_INK, Color::WHITE) } else { (Color::WHITE, DARK_INK) };
            for step in 0..16 {
                let (down, right) = (step as f32 * std::f32::consts::TAU / 16.0).sin_cos();
                line(vec2(right, down) * 2.2, edge);
            }
            line(Vec2::ZERO, ink);
        } else {
            line(vec2(0.0, 1.5), Color::BLACK.fade(0.35));
            line(Vec2::ZERO, Color::WHITE);
        }
    }
}

pub struct Now {
    pub(super) year: i64,
    pub(super) month: u32,
    pub(super) day: u32,
    pub(super) weekday: usize,
    pub(super) minutes: u32,
    pub(super) second: u32,
}

impl Now {
    pub fn read() -> Self {
        let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs() as i64);
        Self::at(seconds + offset())
    }

    /// The time somewhere else, so many seconds away from Greenwich.
    pub fn in_zone(offset: i64) -> Self {
        let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs() as i64);
        Self::at(seconds + offset)
    }

    /// From Monday, which is 0.
    pub fn weekday(&self) -> usize {
        self.weekday
    }

    /// From seconds since 1970 in local time.
    pub(super) fn at(seconds: i64) -> Self {
        let (days, rest) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400) as u32);
        // Days since 0000-03-01, in years that end with the leap day.
        let shifted = days + 719_468;
        let era = shifted.div_euclid(146_097);
        let day_of_era = shifted.rem_euclid(146_097);
        let year = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year + year / 4 - year / 100);
        let month = (5 * day_of_year + 2) / 153;
        let day = (day_of_year - (153 * month + 2) / 5 + 1) as u32;
        let month = if month < 10 { month + 3 } else { month - 9 } as u32;
        Self {
            year: year + era * 400 + i64::from(month <= 2),
            month,
            day,
            weekday: (days + 3).rem_euclid(7) as usize,
            minutes: rest / 60,
            second: rest % 60,
        }
    }

    /// In a form of `dates`.
    pub fn date(&self, form: &str, language: &Language) -> String {
        let (year, month, day, weekday) = (self.year, self.month, self.day, self.weekday);
        dates::write(form, language, Date { year, month, day, weekday })
    }

    /// The number of this day, to count days with.
    pub fn number(&self) -> i64 {
        dates::days(self.year, self.month, self.day.into())
    }

    /// How long this minute still lasts.
    pub fn rest(&self) -> Duration {
        Duration::from_secs(u64::from(60 - self.second))
    }

    /// How long this second still lasts, and a little more, so that the next one has begun.
    pub(super) fn rest_of_second() -> Duration {
        let part = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.subsec_millis());
        Duration::from_millis(u64::from(1000 - part) + 5)
    }

    /// How people greet at this time of the day.
    pub fn greeting(&self) -> Word {
        match self.minutes / 60 {
            5..12 => Word::GoodMorning,
            12..17 => Word::GoodDay,
            _ => Word::GoodEvening,
        }
    }

    pub fn time(&self, half_days: bool) -> String {
        let (hour, minute) = (self.minutes / 60, self.minutes % 60);
        if half_days {
            let half = if hour < 12 { "AM" } else { "PM" };
            return format!("{}:{minute:02} {half}", (hour + 11) % 12 + 1);
        }
        format!("{hour:02}:{minute:02}")
    }

    pub(super) fn time_with_seconds(&self, half_days: bool) -> String {
        let time = self.time(half_days);
        let (time, half) = time.split_at(time.find(' ').unwrap_or(time.len()));
        format!("{time}:{:02}{half}", self.second)
    }

    /// The year and the month that come so many months later.
    pub(super) fn month_after(&self, months: i64) -> (i64, u32) {
        let all = self.year * 12 + i64::from(self.month) - 1 + months;
        (all.div_euclid(12), all.rem_euclid(12) as u32 + 1)
    }
}

/// Seconds between local time and UTC, which `date` knows from the time zone. It is asked again
/// when another zone was chosen, and every quarter of an hour: summer time begins at one.
pub(super) fn offset() -> i64 {
    use std::path::PathBuf;
    use std::sync::Mutex;
    type Asked = (Option<PathBuf>, u64);
    static KNOWN: Mutex<Option<(Asked, i64)>> = Mutex::new(None);
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs());
    let asked = (std::fs::read_link("/etc/localtime").ok(), seconds / 900);
    let mut known = KNOWN.lock().unwrap_or_else(|error| error.into_inner());
    if let Some((before, offset)) = known.as_ref()
        && *before == asked
    {
        return *offset;
    }
    let zone = std::process::Command::new("date").arg("+%z").output();
    let zone =
        zone.map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string()).unwrap_or_default();
    let offset = parse_offset(&zone).unwrap_or(0);
    *known = Some((asked, offset));
    offset
}

/// `+0730` as seconds.
fn parse_offset(zone: &str) -> Option<i64> {
    let sign = match zone.as_bytes().first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let (hours, minutes) = zone.get(1..)?.split_at_checked(2)?;
    Some(sign * (hours.parse::<i64>().ok()? * 3600 + minutes.parse::<i64>().ok()? * 60))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_stays_as_it_is_when_a_view_opens() {
        let mut shell = Shell::default();
        // Not in the moment in which a minute ends.
        let face = |shell: &Shell| (shell.face().1, shell.face().2);
        let before = face(&shell);
        shell.toggle(View::Start);
        assert_eq!(face(&shell), before);
        shell.style.outline = !shell.style.outline;
        assert_ne!(face(&shell), before);
    }

    #[test]
    fn dates_are_right() {
        let now = Now::at(1_798_239_000); // 2026-12-25 22:50:00
        let day = |now: &Now| (now.year, now.month, now.day, now.weekday);
        assert_eq!((now.time(false).as_str(), day(&now)), ("22:50", (2026, 12, 25, 4)));
        assert_eq!(day(&Now::at(951_782_400)), (2000, 2, 29, 1));
        assert_eq!(day(&Now::at(0)), (1970, 1, 1, 3));
        assert_eq!([now.month_after(1), now.month_after(-12)], [(2027, 1), (2025, 12)]);
    }

    #[test]
    fn time_zones_are_read() {
        assert_eq!(parse_offset("+0700"), Some(25_200));
        assert_eq!(parse_offset("-0330"), Some(-12_600));
        assert_eq!(parse_offset(""), None);
    }
}
