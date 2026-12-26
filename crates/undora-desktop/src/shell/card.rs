//! A picture that a tool shows, with a few lines of text.

use super::*;

impl Shell {
    /// Shows a picture until the person closes it, or until its file is gone.
    pub fn show_card(&mut self, picture: &str, text: &str) {
        self.card = Some((PathBuf::from(picture), text.to_string()));
        self.open = Some(View::Card);
    }

    /// The tool that has shown the card sees by its file whether the card is still open.
    pub fn forget_card(&mut self) {
        let Some((picture, _)) = &self.card else { return };
        if self.open != Some(View::Card) {
            _ = std::fs::remove_file(picture);
            self.card = None;
        } else if !picture.exists() {
            (self.open, self.card) = (None, None);
        }
    }

    pub(super) fn card(&mut self, ui: &mut Ui) {
        let Some((path, text)) = self.card.clone() else { return };
        let area = ui.area();
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let mut lines = text.lines();
        let title = rect(area.min.x, area.min.y, area.width() - 40.0, 44.0);
        let bold = TextStyle::new(16.0).weight(Weight::Bold).max_lines(2);
        self.write(ui, self.turn(area, title), lines.next().unwrap_or_default(), bold, color);
        let place = self.turn(area, rect(area.max.x - 34.0, area.min.y + 4.0, 34.0, 34.0));
        let r = spot(ui, "close", place, false);
        ui.painter().icon(place.center(), 18.0, icons::CLOSE, color);
        if r.clicked {
            self.open = None;
        }
        let side = area.width().min(area.height() - 128.0);
        let corner = vec2(area.center().x - side / 2.0, area.min.y + 56.0);
        let place = rect(corner.x, corner.y, side, side);
        // Cameras need a light ground around a code.
        ui.painter().fill(place, 16.0, Color::WHITE);
        if let Some(picture) = picture(ui, &path) {
            ui.painter().image(place.shrink(8.0), 0.0, picture);
        }
        let mut top = place.max.y + 10.0;
        for line in lines {
            let place = rect(area.min.x, top, area.width(), 34.0);
            write(ui, place, line, TextStyle::new(13.0).max_lines(2), quiet, 0.5);
            top += 32.0;
        }
        // The file goes when the phone has everything.
        ui.ctx.request_repaint_after(Duration::from_millis(500));
    }
}
