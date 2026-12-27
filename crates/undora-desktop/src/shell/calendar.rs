//! A month in the panel.

use super::*;

impl Shell {
    pub(super) fn month(&mut self, ui: &mut Ui, area: Rect) {
        let now = Now::read();
        let (year, month) = now.month_after(self.turned);
        let (first, days) = month_shape(year, month);
        let color = ui.surface.text();
        let title = self.turn(area, rect(area.min.x + 6.0, area.min.y, area.width() - 126.0, 32.0));
        let bold = TextStyle::new(14.0).weight(Weight::Bold);
        self.write(ui, title, &self.language.month(year, month), bold, color);
        let ways =
            [(1, icons::CHEVRON_RIGHT, icons::CHEVRON_LEFT), (-1, icons::CHEVRON_LEFT, icons::CHEVRON_RIGHT)];
        for (index, (way, icon, turned)) in ways.into_iter().enumerate() {
            let place = rect(area.max.x - 34.0 - 36.0 * index as f32, area.min.y, 32.0, 32.0);
            let place = self.turn(area, place);
            let r = spot(ui, ("month", index), place, false);
            let icon = if self.language.starts_right() { turned } else { icon };
            ui.painter().icon(place.center(), 17.0, icon, color);
            if r.clicked {
                self.turned += way;
            }
        }

        let place = self.turn(area, rect(area.max.x - 112.0, area.min.y, 32.0, 32.0));
        let r = spot(ui, "messages", place, false);
        let icon = if self.quiet { icons::BELL_OFF } else { icons::BELL };
        ui.painter().icon(place.center(), 17.0, icon, color);
        if !self.messages.is_empty() {
            let mark = Rect::from_center_size(place.center() + vec2(7.0, -7.0), Vec2::splat(7.0));
            let accent = ui.ctx.theme.accent;
            ui.painter().fill(mark, Corners::Capsule, accent);
        }
        if r.clicked {
            self.reading = true;
        }

        // Lower on a low screen: the names of the days and up to six weeks have to fit.
        let high = ((area.height() - 36.0) / 7.0).min(30.0);
        // The numbers of the weeks have a narrow column of their own before the days.
        let before = if self.style.weeks { 30.0 } else { 0.0 };
        let width = (area.width() - before) / 7.0;
        let cell = |column: usize, line: usize| {
            let corner = vec2(before + column as f32 * width, 36.0 + line as f32 * high);
            rect(area.min.x + corner.x, area.min.y + corner.y, width, high)
        };
        let (quiet, accent) = (ui.surface.secondary(), ui.ctx.theme.accent);
        let start = self.language.first_day;
        for column in 0..7 {
            let place = self.turn(area, cell(column, 0));
            write(ui, place, self.language.day(start + column), TextStyle::new(12.0), quiet, 0.5);
        }
        let empty = (first + 7 - start) % 7;
        let lines = if self.style.weeks { (empty + days as usize).div_ceil(7) } else { 0 };
        for line in 0..lines {
            // A week has the number of its Thursday, wherever it starts.
            let thursday = (line * 7 + (10 - start) % 7 + 1) as i64 - empty as i64;
            let place = rect(area.min.x, cell(0, 1 + line).min.y, before - 4.0, high);
            let week = dates::week(year, month, thursday).to_string();
            write(ui, self.turn(area, place), &week, TextStyle::new(10.5), quiet, 0.5);
        }
        for day in 1..=days {
            let index = empty + day as usize - 1;
            let place = self.turn(area, cell(index % 7, 1 + index / 7));
            let today = day == now.day && self.turned == 0;
            if today {
                let mark = Rect::from_center_size(place.center(), Vec2::splat(high.min(28.0)));
                ui.painter().fill(mark, Corners::Capsule, accent);
            }
            let color = if today { accent.contrasting() } else { color };
            write(ui, place, &day.to_string(), TextStyle::new(13.0), color, 0.5);
        }
    }
}

/// On which weekday a month starts, from Monday, and how many days it has.
fn month_shape(year: i64, month: u32) -> (usize, u32) {
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        2 => 28 + u32::from(leap),
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    // The rule of Tomohiko Sakamoto, which counts from Sunday.
    const SHIFT: [i64; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let year = if month < 3 { year - 1 } else { year };
    let sunday = year + year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400);
    let weekday = sunday + SHIFT[month as usize - 1] + 1;
    ((weekday + 6).rem_euclid(7) as usize, days)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_start_on_the_right_day() {
        assert_eq!(month_shape(2026, 12), (1, 31));
        assert_eq!(month_shape(2000, 2), (1, 29));
        assert_eq!(month_shape(1970, 1), (3, 31));
        assert_eq!([month_shape(1900, 2).1, month_shape(2027, 2).1], [28, 28]);
    }
}
