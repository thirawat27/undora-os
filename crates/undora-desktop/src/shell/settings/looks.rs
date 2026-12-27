//! The rows with the looks of the desktop, its wallpapers and its colors.

use super::*;

/// The wallpapers beside the usual one, which `undora-wallpapers` draws.
pub(super) const PAPERS: [&str; 6] = ["plume", "geode", "tide", "ember", "pebbles", "mist"];

pub(super) const IN_A_ROW: usize = 4;

pub(super) const BETWEEN: f32 = 6.0;

impl Shell {
    /// The light and the dark desktop, small.
    pub(super) fn looks(&mut self, ui: &mut Ui, area: Rect) {
        let width = (area.width() - 14.0) / 2.0;
        let height = area.height() - 40.0;
        let color = ui.surface.text();
        let looks = [(false, Word::LightMode), (true, Word::DarkMode)];
        for (index, (dark, word)) in looks.into_iter().enumerate() {
            let x = area.min.x + (width + 14.0) * index as f32;
            let place = self.turn(area, rect(x, area.min.y, width, area.height()));
            let r = spot(ui, ("look", index), place, true);
            if dark == self.dark {
                let accent = ui.ctx.theme.accent;
                ui.painter().stroke(place, 12.0, 2.0, accent);
            }
            let desk = rect(place.min.x + 6.0, place.min.y + 6.0, width - 12.0, height - 6.0);
            show_drawing(ui, desk, if dark { "desk-dark" } else { "desk-light" });
            let text = self.turn(place, rect(place.min.x + 14.0, desk.max.y, width - 28.0, 40.0));
            let bold = TextStyle::new(13.5).weight(Weight::Bold).max_lines(1);
            self.write(ui, text, self.say(word), bold, color);
            if r.clicked && dark != self.dark {
                self.set_dark(!self.dark);
            }
        }
    }

    /// The sky that follows the time of day, and then all others.
    pub(super) fn papers(&mut self, ui: &mut Ui, row: Rect) {
        let area = row.shrink(12.0);
        let size = paper_size(row.width());
        let usual = if self.dark { "undora-dark" } else { "undora-light" };
        for (index, name) in [usual].into_iter().chain(PAPERS).enumerate() {
            let (column, line) = ((index % IN_A_ROW) as f32, (index / IN_A_ROW) as f32);
            let place = rect(
                area.min.x + column * (size.x + BETWEEN),
                area.min.y + line * (size.y + BETWEEN),
                size.x,
                size.y,
            );
            let place = self.turn(area, place);
            let r = spot(ui, ("paper", index), place, false);
            let small = format!("/usr/share/undora/papers/{name}.png");
            if let Some(picture) = picture(ui, Path::new(&small)) {
                ui.painter().image(place.shrink(4.0), 9.0, picture);
            }
            let file = (index > 0).then(|| Path::new(PAPERS_FOLDER).join(format!("{name}.png")));
            if self.style.picture == file && (index > 0 || self.style.ground.is_none()) {
                let accent = ui.ctx.theme.accent;
                ui.painter().stroke(place.shrink(1.0), 12.0, 2.5, accent);
            }
            if r.clicked {
                self.style.ground = None;
                self.set_picture(&file.unwrap_or_default().to_string_lossy());
            }
        }
    }

    /// Colors to begin with, and at the end the way to every other one.
    pub(super) fn colors(&mut self, ui: &mut Ui, row: Rect, word: Word, colors: &[u32], now: u32, act: Act) {
        let end = self.name_of(ui, row, self.say(word));
        let color = ui.surface.text();
        let own = !colors.contains(&now);
        let count = colors.len() + 1;
        for index in 0..count {
            let from_end = (count - index) as f32 * 36.0;
            let place = self.turn(end, rect(end.max.x - from_end, end.center().y - 16.0, 32.0, 32.0));
            let r = spot(ui, (word as usize, index), place, false);
            let is_now = colors.get(index).map_or(own, |color| *color == now);
            let shown = colors.get(index).copied().unwrap_or(now);
            if index < colors.len() || own {
                ui.painter().fill(place.shrink(5.0), Corners::Capsule, Color::hex(shown));
            } else {
                rainbow(ui, place.center(), 11.0);
            }
            if index == colors.len() {
                let ink = if own { Color::hex(now).contrasting() } else { Color::WHITE };
                ui.painter().icon(place.center(), 14.0, icons::PLUS, ink);
            }
            if is_now {
                ui.painter().stroke(place.shrink(1.5), 15.0, 2.0, color);
            }
            if r.clicked {
                self.act(act, index);
            }
        }
    }

    /// Every color there is: by its hue, its strength and its light, or by its name on the web.
    pub(super) fn choose_color(&mut self, ui: &mut Ui, area: Rect, act: Act) {
        let before = self.settings.color;
        let now = to_hex(Color::from_hsv(before[0], before[1], before[2]));
        // Smaller where the rows below it need the room.
        let high = (area.height() - 238.0).clamp(22.0, 110.0);
        let place = rect(area.min.x, area.min.y, area.width(), high);
        ui.painter().fill(place, 14.0, Color::hex(now));
        let ink = Color::hex(now).contrasting();
        let bold = TextStyle::new(26.0_f32.min(high * 0.7)).weight(Weight::Bold);
        write(ui, place, &write_color(now), bold, ink, 0.5);
        let mut top = place.max.y + 16.0;
        let card = rect(area.min.x, top - 4.0, area.width(), 3.0 * 58.0 + ROW + 8.0);
        let ground = ui.surface.fill().fade(0.5);
        ui.painter().fill(card, 14.0, ground);
        for (index, word) in [Word::Hue, Word::Strength, Word::Light].into_iter().enumerate() {
            let row = rect(area.min.x, top, area.width(), 58.0);
            let end = self.name_of(ui, row, self.say(word));
            // What the color becomes along the way.
            const PARTS: usize = 48;
            let width = end.width() / PARTS as f32;
            for part in 0..PARTS {
                let along = (part as f32 + 0.5) / PARTS as f32;
                let mut at = before;
                at[index] = along;
                if index == 0 {
                    (at[1], at[2]) = (0.85, 0.95);
                }
                // Each one lies on the end of the one before it, so no gap can be seen.
                let left = width * part as f32;
                let strip = rect(end.min.x + left, end.min.y, end.width() - left, 9.0);
                ui.painter().fill(strip, 0.0, Color::from_hsv(at[0], at[1], at[2]));
            }
            let label = self.say(word);
            let slider = rect(end.min.x, end.min.y + 14.0, end.width(), end.height() - 14.0);
            let value = &mut self.settings.color[index];
            ui.at(Id::new(("color", index)), slider, |ui| ui.add(Slider::new(label, value, 0.0..=1.0)));
            top += 58.0;
        }
        let row = rect(area.min.x, top, area.width(), ROW);
        let end = self.name_of(ui, row, self.say(Word::ColorName));
        let typed = self.settings.color_name.clone();
        ui.at(Id::new("color name"), end, |ui| {
            ui.surface.glass = true;
            let name = &mut self.settings.color_name;
            ui.add(TextField::new("#2f6fe0", name).width(end.width()))
        });
        let mut color = None;
        if self.settings.color != before {
            let [hue, strength, light] = self.settings.color;
            let new = to_hex(Color::from_hsv(hue, strength, light));
            self.settings.color_name = write_color(new);
            color = Some(new);
        } else if self.settings.color_name != typed
            && let Some(new) = read_color(&self.settings.color_name)
        {
            self.settings.color = Color::hex(new).to_hsv();
            color = Some(new);
        }
        if let Some(color) = color {
            match act {
                Act::Accent => self.style.accent = color,
                Act::Ground => self.style.ground = Some(color),
                _ => self.style.pointer = color,
            }
            self.later(act);
        }
    }
}

/// The small picture of a wallpaper, with room around it for the mark.
pub(super) fn paper_size(width: f32) -> Vec2 {
    let wide = (width - 24.0 + BETWEEN) / IN_A_ROW as f32 - BETWEEN;
    vec2(wide, (wide - 8.0) * 9.0 / 16.0 + 8.0)
}

/// The sign of all colors.
fn rainbow(ui: &mut Ui, center: Vec2, radius: f32) {
    const PARTS: usize = 24;
    let turn = std::f32::consts::TAU / PARTS as f32;
    for part in 0..PARTS {
        let color = Color::from_hsv(part as f32 / PARTS as f32, 0.75, 0.9);
        let start = turn * part as f32;
        ui.painter().arc(center, radius / 2.0, radius, start, turn * 1.1, [color; 2]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::tests::frame;
    use alovira::input::Event;

    #[test]
    fn every_color_can_be_chosen_freely() {
        for act in [Act::Accent, Act::PointerColor, Act::Ground] {
            let mut shell = Shell { screen: (1366, 768), still: true, ..Default::default() };
            shell.settings.color = [0.0, 1.0, 1.0];
            shell.settings.list = Some(act);
            let mut ctx = Context::default();
            // On the first slider, which is the hue.
            let at = Event::PointerMoved(vec2(800.0, 238.0));
            frame(&mut shell, &mut ctx, View::Settings, vec![at]);
            frame(&mut shell, &mut ctx, View::Settings, vec![Event::PointerDown]);
            frame(&mut shell, &mut ctx, View::Settings, Vec::new());
            assert_ne!(shell.settings.color, [0.0, 1.0, 1.0], "{act:?}");
        }
    }
}
