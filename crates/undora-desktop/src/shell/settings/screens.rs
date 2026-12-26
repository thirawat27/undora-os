//! The screens: how they stand, and a trial of what was changed.

use super::*;

/// How long a new picture of the screen waits for somebody who can see it.
pub(super) const TRIAL: Duration = Duration::from_secs(15);

impl Shell {
    /// The screens as they stand, small. The one that is clicked is changed below.
    pub(super) fn show_screens(&mut self, ui: &mut Ui, area: Rect) {
        let on = |screen: &&Screen| screen.on;
        let all: i32 = self.settings.screens.iter().filter(on).map(|screen| screen.size().0).sum();
        let high = self.settings.screens.iter().filter(on).map(|screen| screen.size().1).max().unwrap_or(1);
        let off = self.settings.screens.iter().filter(|screen| !screen.on).count() as f32;
        let room = area.width() - 40.0 - off * 104.0;
        let scale = (room / all.max(1) as f32).min((area.height() - 30.0) / high.max(1) as f32);
        let width = all as f32 * scale + off * 104.0;
        // Screens stand the same way in every language.
        let mut left = area.center().x - width / 2.0;
        let mut chosen = None;
        for (index, screen) in self.settings.screens.iter().enumerate() {
            let (wide, tall) = if screen.on {
                (screen.size().0 as f32 * scale, screen.size().1 as f32 * scale)
            } else {
                (104.0, 64.0)
            };
            let place = rect(left, area.center().y - tall / 2.0, wide, tall).shrink(3.0);
            let r = spot(ui, ("screen", index), place, false);
            let is_chosen = index == self.settings.screen;
            let ground = if is_chosen { self.tint() } else { ui.surface.strong_fill() };
            ui.painter().fill(place, 8.0, ground.fade(if screen.on { 1.0 } else { 0.5 }));
            if is_chosen {
                let accent = ui.ctx.theme.accent;
                ui.painter().stroke(place, 8.0, 2.0, accent);
            }
            let color = if screen.on { ui.surface.text() } else { ui.surface.secondary() };
            write(ui, place.shrink(6.0), &screen.title, TextStyle::new(12.5).max_lines(2), color, 0.5);
            if r.clicked {
                chosen = Some(index);
            }
            left += wide;
        }
        if let Some(index) = chosen {
            self.settings.screen = index;
        }
    }

    pub(super) fn change_screen(&mut self, change: impl FnOnce(&mut Screen)) {
        let before = self.settings.screens.clone();
        let Some(screen) = self.settings.screens.get_mut(self.settings.screen) else { return };
        change(screen);
        // Somebody has to be able to see something.
        if !self.settings.screens.iter().any(|screen| screen.on) {
            self.settings.screens = before;
            return;
        }
        self.show_new_screens(before);
    }

    pub(super) fn show_new_screens(&mut self, before: Vec<Screen>) {
        // The first of several changes is the one that goes back to something known.
        let is_first = self.settings.before.is_none();
        let first = self.settings.before.take().map_or(before, |(first, _)| first);
        self.settings.before = Some((first, Instant::now()));
        self.tell_screens(self.settings.screens.clone(), is_first);
    }

    /// Makes the screens like this, and reads what has become of it. If it is not possible, there is
    /// nothing to try.
    fn tell_screens(&mut self, mut wanted: Vec<Screen>, is_trial: bool) {
        let work = move || (system::set_screens(&mut wanted), system::screens());
        self.worker.ask("screens", work, move |shell, (is_done, screens)| {
            let own = &mut shell.settings;
            if is_trial && !is_done {
                own.before = None;
            }
            let name = own.screens.get(own.screen).map(|screen| screen.name.clone());
            let place = screens.iter().position(|screen| Some(&screen.name) == name.as_ref());
            (own.screens, own.screen, own.listed) = (screens, place.unwrap_or(0), None);
        });
    }

    pub(super) fn undo_screens(&mut self) {
        if let Some((before, _)) = self.settings.before.take() {
            self.tell_screens(before, false);
        }
    }

    /// A screen that shows nothing has nobody who answers: then all is as before.
    pub(super) fn wait_for_answer(&mut self, ui: &mut Ui) {
        let Some((_, since)) = &self.settings.before else { return };
        if since.elapsed() >= TRIAL {
            self.undo_screens();
        }
        ui.ctx.request_repaint_after(Duration::from_millis(500));
    }

    /// Shows the first screen on the others too, or ends that.
    pub(super) fn mirror(&mut self) {
        if self.settings.mirrors {
            run(&["pkill", "-x", "wl-mirror"]);
        } else {
            let on: Vec<&Screen> = self.settings.screens.iter().filter(|screen| screen.on).collect();
            for screen in on.iter().skip(1) {
                run(&["wl-mirror", "--fullscreen-output", &screen.name, &on[0].name]);
            }
        }
        self.settings.mirrors = !self.settings.mirrors;
        self.open = None;
    }

    /// A screen was plugged in. While somebody tries something, only that counts.
    pub fn screen_came(&mut self) {
        if self.settings.before.is_none() && self.login.is_none() {
            self.worker.tell("screens", system::restore_screens);
        }
    }
}

/// The scale with which a window still has room on this screen.
pub(super) fn most_scale(screen: &Screen) -> u32 {
    let high = screen.mode.map_or(1080, |mode| if screen.turn % 2 == 1 { mode.size.0 } else { mode.size.1 });
    (high / 6 / 5 * 5).clamp(100, 300).max(screen.scale)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::Mode;

    #[test]
    fn nothing_becomes_too_large_for_the_screen() {
        let screen =
            |size, scale| Screen { mode: Some(Mode { size, rate: 60_000 }), scale, ..Default::default() };
        assert_eq!(most_scale(&screen((1366, 768), 100)), 125);
        assert_eq!(most_scale(&screen((3840, 2160), 100)), 300);
        assert_eq!(most_scale(&screen((800, 480), 100)), 100);
        // What is there already stays possible.
        assert_eq!(most_scale(&screen((800, 480), 150)), 150);
    }
}
