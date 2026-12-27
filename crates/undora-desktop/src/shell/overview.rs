//! All windows at once, and the workspaces between which they can be spread.

use super::*;

/// A workspace of the compositor.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Space {
    pub number: u32,
    pub name: String,
    pub active: bool,
    /// Another one stands for it.
    pub hidden: bool,
    /// The number of the screen to which it belongs, or 0 for all of them.
    pub screen: u32,
}

/// How wide a window may be. The widest with which all of them fit is taken.
const WIDTHS: [f32; 5] = [520.0, 440.0, 360.0, 300.0, 240.0];
const GAP: f32 = 16.0;

impl Shell {
    pub(super) fn overview(&mut self, ui: &mut Ui, there: f32) {
        let screen = ui.ctx.screen();
        let (all, ground) = look::overview(self.dark);
        ui.painter().fill(screen, 0.0, all);
        if let Some(glass) = self.glass(View::Overview, screen.size()) {
            glass.paint(ui, screen, 0.0);
        }
        let color = ui.surface.text();
        let back = ui.name("back");
        let back = ui.interact(back, screen, Sense::Click);
        let wishes = self.wishes.len();

        let mut done = false;
        let mut top = screen.min.y + 24.0;
        // One workspace is no choice.
        let spaces: Vec<Space> = self.spaces_here().cloned().collect();
        if spaces.len() > 1 {
            const SPACE: (f32, f32) = (92.0, 56.0);
            let width = (SPACE.0 + 10.0) * spaces.len() as f32 - 10.0;
            let row = rect(screen.center().x - width / 2.0, top, width, SPACE.1);
            let accent = ui.ctx.theme.accent;
            for (index, space) in spaces.iter().enumerate() {
                let left = row.min.x + (SPACE.0 + 10.0) * index as f32;
                let place = self.turn(row, rect(left, row.min.y, SPACE.0, SPACE.1));
                ui.painter().fill(place, 12.0, if space.active { accent } else { ground });
                let r = spot(ui, ("space", space.number), place, false);
                let ink = if space.active { accent.contrasting() } else { color };
                let bold = TextStyle::new(18.0).weight(Weight::Bold).max_lines(1);
                write(ui, place, &space.name, bold, ink, 0.5);
                if r.clicked {
                    self.wishes.push(Wish::Go(space.screen, space.number));
                }
            }
            top += SPACE.1 + 24.0;
        }

        let ashes = rect(screen.min.x, screen.max.y - 60.0, screen.width(), 48.0);
        done |= self.show_foot(ui, ashes, ground);
        let list = Rect::from_min_max(vec2(screen.min.x + 24.0, top), screen.max - vec2(24.0, 72.0));
        let windows: Vec<Window> = self.windows_here().cloned().collect();
        if windows.is_empty() {
            let place = rect(list.min.x, list.min.y, list.width(), list.height().min(200.0));
            write(ui, place, self.say(Word::NoWindows), TextStyle::new(16.0), color, 0.5);
        }
        ui.at(Id::new("windows"), list, |ui| {
            Scroll::vertical().height(list.height()).show(ui, |ui| {
                let (wide, columns) = columns((list.width(), list.height()), windows.len());
                let card = (wide, card_height(wide));
                let rows = windows.len().div_ceil(columns);
                // A few windows stand a little above the middle.
                let free = list.height() - (card.1 + GAP) * rows as f32;
                ui.space((free * 0.35).max(0.0));
                let all = ui.allocate(vec2(ui.available_width(), (card.1 + GAP) * rows as f32));
                for (index, window) in windows.iter().enumerate() {
                    // The last row stands in the middle too.
                    let in_row = columns.min(windows.len() - index / columns * columns);
                    let wide = (card.0 + GAP) * in_row as f32 - GAP;
                    let left = all.center().x - wide / 2.0 + (card.0 + GAP) * (index % columns) as f32;
                    let top = all.min.y + (card.1 + GAP) * (index / columns) as f32;
                    let place = self.turn(all, rect(left, top, card.0, card.1));
                    // The others move together when one goes, and all rise when the overview comes.
                    let id = Id::new("place").with(window.number);
                    let mut place =
                        if self.still { place } else { ui.ctx.animate_rect(id, place, Motion::SMOOTH) };
                    let rise = vec2(0.0, (1.0 - there) * (24.0 + 10.0 * index.min(8) as f32));
                    (place.min, place.max) = (place.min + rise, place.max + rise);
                    done |= self.window_card(ui, place, window, ground);
                }
            });
        });
        // A click beside everything goes back, as Escape does.
        if done || back.clicked && self.wishes.len() == wishes {
            self.open = None;
        }
    }

    /// A window of the overview. Says whether it was chosen.
    fn window_card(&mut self, ui: &mut Ui, place: Rect, window: &Window, ground: Color) -> bool {
        let (color, accent) = (ui.surface.text(), ui.ctx.theme.accent);
        ui.painter().fill(place, 16.0, ground);
        let r = spot(ui, ("window", window.number), place, false);
        if window.active {
            ui.painter().stroke(place, 16.0, 2.0, accent);
        }
        self.miniature(ui, place.shrink(10.0), window, 30.0);
        let corner = self.turn(place, rect(place.max.x - 36.0, place.min.y + 7.0, 30.0, 30.0));
        let close = spot(ui, ("close", window.number), corner, false);
        ui.painter().icon(corner.center(), 16.0, icons::CLOSE, color);
        if close.clicked {
            self.wishes.push(Wish::Close(window.number));
            return false;
        }
        if r.clicked {
            self.wishes.push(Wish::Activate(window.number));
        }
        r.clicked
    }
}

/// The name is above a picture with the shape of a wide screen.
fn card_height(width: f32) -> f32 {
    52.0 + (width - 20.0) * 9.0 / 16.0
}

/// How wide the windows are, and how many stand side by side: as large as they can be while all of
/// them fit, in a shape like that of a screen.
fn columns((width, height): (f32, f32), windows: usize) -> (f32, usize) {
    let good = ((windows as f32 * 1.6).sqrt().ceil() as usize).min(windows);
    let all = WIDTHS.map(|card| {
        let most = ((width + GAP) / (card + GAP)).max(1.0) as usize;
        (card, good.clamp(1, most))
    });
    let fits = |(card, columns): &(f32, usize)| {
        *card <= width && (card_height(*card) + GAP) * windows.div_ceil(*columns) as f32 <= height + GAP
    };
    all.into_iter().find(fits).unwrap_or(all[all.len() - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_are_as_large_as_they_can_be() {
        let screen = (1318.0, 580.0);
        assert_eq!(
            [0, 1, 2, 4, 6, 40].map(|windows| columns(screen, windows)),
            [(520.0, 1), (520.0, 1), (520.0, 2), (360.0, 3), (360.0, 3), (240.0, 5)]
        );
        assert_eq!(columns((100.0, 300.0), 9), (240.0, 1));
    }

    #[test]
    fn every_screen_has_its_own() {
        let space = |screen, number| Space { screen, number, active: number == 1, ..Default::default() };
        let window =
            |number, screens: &[u32]| Window { number, screens: screens.to_vec(), ..Default::default() };
        let mut shell = Shell {
            windows: vec![window(1, &[5]), window(2, &[7]), window(3, &[5, 7]), window(4, &[])],
            spaces: vec![space(5, 1), space(5, 2), space(7, 1), space(7, 2)],
            here: 7,
            ..Default::default()
        };
        let seen = |shell: &Shell| shell.windows_here().map(|window| window.number).collect::<Vec<_>>();
        assert_eq!(seen(&shell), [2, 3, 4]);
        assert!(shell.spaces_here().all(|space| space.screen == 7));
        shell.roll(vec2(500.0, 20.0), -15.0);
        assert!(matches!(shell.wishes[..], [Wish::Go(7, 2)]));
        // With one screen, or when all change together, nothing is left out.
        shell.spaces.retain(|space| space.screen == 5);
        assert_eq!(seen(&shell).len(), 4);
        shell.spaces = vec![space(0, 1), space(0, 2)];
        assert_eq!((seen(&shell).len(), shell.spaces_here().count()), (4, 2));
    }
}
