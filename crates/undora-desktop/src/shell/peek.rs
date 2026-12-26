//! A window on the bar shows its picture while the pointer rests on it.

use super::*;
use std::time::Instant;

/// How long the pointer rests before.
const REST: Duration = Duration::from_millis(450);
const WIDTH: f32 = 264.0;
const HEIGHT: f32 = 196.0;

/// The window below the pointer.
pub struct Peek {
    pub window: u32,
    /// The screen with the bar.
    screen: u32,
    /// Where the middle of its place is, from the left.
    middle: f32,
    since: Instant,
    pub shown: bool,
}

impl Shell {
    pub(super) const PEEK: (f32, f32) = (WIDTH, HEIGHT);

    /// The bar tells on which window the pointer is.
    pub(super) fn point_at(&mut self, ui: &mut Ui, pointed: Option<(u32, f32)>) {
        let Some((window, middle)) = pointed.filter(|_| self.has_pictures && self.open.is_none()) else {
            // The bars of the other screens know nothing of it.
            if self.open.is_some() || self.peek.as_ref().is_some_and(|peek| peek.screen == self.here) {
                self.peek = None;
            }
            return;
        };
        // Beside one that is shown there is no wait.
        let shown = self.peek.as_ref().is_some_and(|peek| peek.shown);
        if self.peek.as_ref().is_none_or(|peek| (peek.window, peek.screen) != (window, self.here)) {
            self.peek = Some(Peek { window, screen: self.here, middle, since: Instant::now(), shown });
        }
        let Some(peek) = &mut self.peek else { return };
        peek.middle = middle;
        match REST.checked_sub(peek.since.elapsed()) {
            Some(rest) if !peek.shown && !rest.is_zero() => ui.ctx.request_repaint_after(rest),
            _ => peek.shown = true,
        }
    }

    /// A screen is gone, and with it the bar on which the pointer was.
    pub(super) fn forget_peek(&mut self, screen: u32) {
        self.peek.take_if(|peek| peek.screen == screen);
    }

    pub fn peek_left(&self) -> i32 {
        let width = WIDTH + 2.0 * MARGIN;
        let middle = self.peek.as_ref().map_or(0.0, |peek| peek.middle);
        (middle - width / 2.0).clamp(0.0, (self.screen.0 as f32 - width).max(0.0)) as i32
    }

    pub(super) fn show_peek(&mut self, ui: &mut Ui) {
        // While it goes, it still shows the last one.
        let last = Id::new("last");
        if let Some(peek) = self.peek.as_ref().filter(|peek| peek.shown) {
            ui.ctx.set(last, peek.window);
        }
        let number = ui.ctx.get::<u32>(last);
        let Some(window) = self.windows.iter().find(|window| window.number == number).cloned() else {
            return;
        };
        self.miniature(ui, ui.area(), &window, 0.0);
    }

    /// The name of a window and its picture below, or the sign of its program. `free` is left at
    /// the end of the first line.
    pub(super) fn miniature(&self, ui: &mut Ui, area: Rect, window: &Window, free: f32) {
        let app = self.app_of(window);
        let color = ui.surface.text();
        let sign = rect(area.min.x + 2.0, area.min.y + 1.0, 22.0, 22.0);
        show_icon(ui, self.turn(area, sign), &app);
        let text = rect(area.min.x + 32.0, area.min.y, area.width() - 34.0 - free, 24.0);
        self.write(
            ui,
            self.turn(area, text),
            name_of(window, &app),
            TextStyle::new(13.0).max_lines(1),
            color,
        );
        let room = Rect::from_min_max(vec2(area.min.x, area.min.y + 32.0), area.max);
        let Some((picture, size)) = self.picture_of(ui, window.number) else {
            let side = (room.height() * 0.5).min(72.0);
            return show_icon(ui, Rect::from_center_size(room.center(), Vec2::splat(side)), &app);
        };
        let scale = (room.width() / size.x).min(room.height() / size.y).min(1.0);
        let place = Rect::from_center_size(room.center(), size * scale);
        ui.painter().image(place, 8.0, picture);
        // Light windows would have no edge on a light ground.
        let line = ui.surface.separator();
        ui.painter().stroke(place, 8.0, 1.0, line);
    }

    /// The newest picture of a window, in the memory of this view.
    fn picture_of(&self, ui: &mut Ui, window: u32) -> Option<(ImageId, Vec2)> {
        let picture = self.pictures.get(&window)?;
        let (width, height) = picture.size;
        let id = Id::new("window-picture").with(window);
        let known = ui.ctx.get::<Option<(ImageId, u64)>>(id);
        let image = match known {
            Some((image, turn)) if turn == picture.turn => image,
            Some((image, _)) => {
                ui.ctx.update_image(image, width, height, picture.pixels.to_vec());
                image
            }
            None => ui.ctx.add_image(width, height, picture.pixels.to_vec())?,
        };
        ui.ctx.set(id, Some((image, picture.turn)));
        Some((image, vec2(width as f32, height as f32)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_goes_with_its_screen() {
        let peek = |screen| Peek { window: 1, screen, middle: 0.0, since: Instant::now(), shown: true };
        let mut shell = Shell { peek: Some(peek(2)), ..Default::default() };
        shell.forget_screen(1);
        assert!(shell.peek.is_some());
        shell.forget_screen(2);
        assert!(shell.peek.is_none());
    }
}
