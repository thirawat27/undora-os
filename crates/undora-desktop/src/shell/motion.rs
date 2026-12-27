//! How the views come and go.

use super::*;
use std::time::Instant;

/// How long the sign of a program that starts moves, if no window comes.
const PATIENCE: Duration = Duration::from_secs(4);

impl Shell {
    /// Shows a view, also while it comes or goes. Says whether it is there; one that is gone can be
    /// taken away.
    pub fn show(&mut self, view: View, ui: &mut Ui, leaving: bool) -> bool {
        let (scale, way) = match view {
            View::Wallpaper | View::Icons | View::Clock | View::Login => (1.0, 0.0),
            View::Bar => (1.0, 40.0),
            View::Overview => (1.0, 0.0),
            View::Card | View::Settings | View::Emoji | View::Sheet => (0.94, 0.0),
            View::Start | View::Quick | View::Choices | View::Peek | View::Level => (0.95, 12.0),
            View::Board => (1.0, 40.0),
        };
        let is_still =
            self.still || matches!(view, View::Wallpaper | View::Icons | View::Clock | View::Login);
        let there = presence(ui, Id::new("presence"), !leaving, is_still);
        let screen = ui.ctx.screen();
        // The point that stays where it is, near what has opened the view.
        let side = match view {
            View::Start => 0.0,
            View::Quick => 1.0,
            _ => 0.5,
        };
        let side = if self.language.starts_right() { 1.0 - side } else { side };
        let height = if way > 0.0 { screen.max.y } else { screen.center().y };
        let fixed = vec2(screen.min.x + screen.width() * side, height);
        let scale = 1.0 - (1.0 - scale) * (1.0 - there);
        let shift = (fixed - ui.area().min) * (1.0 - scale) + vec2(0.0, way * (1.0 - there));
        let transform = Transform::scale(scale).around((0.0, 0.0)).shifted(shift);
        ui.faded(there.clamp(0.0, 1.0), |ui| {
            if there == 1.0 || scale == 1.0 && shift == Vec2::ZERO {
                self.view(view, ui, there);
            } else {
                ui.transformed(transform, |ui| self.view(view, ui, there));
            }
        });
        !leaving || there > 0.03
    }

    /// Starts a program and remembers it, so that its place on the bar can show that it comes.
    pub(super) fn begin(&mut self, app: &App) {
        app.start();
        self.starting.retain(|(id, _)| *id != app.id);
        self.starting.push((app.id.clone(), Instant::now()));
    }

    /// What a key of the person starts.
    pub fn start_by_name(&mut self, id: &str) {
        if let Some(app) = self.apps.iter().find(|app| app.id == id).cloned() {
            self.begin(&app);
        }
    }

    /// The logo as a picture of 64 or 128 points: the bird of Undora OS, or one of its feathers where Plumora
    /// is alone.
    pub(super) fn logo_file(&self, size: u32) -> PathBuf {
        let name = if self.whole { "undora" } else { "plumora" };
        format!("/usr/share/undora/logo/{name}-{size}.png").into()
    }

    /// The bird of the start menu looks at the pointer, and flies up when a timer has ended.
    pub(super) fn phoenix(&mut self, ui: &mut Ui, r: &Response, center: Vec2, logo: ImageId) {
        self.cheer.take_if(|since| since.elapsed() > PATIENCE || self.still);
        let is_awake = !self.still && (r.hovered || self.open == Some(View::Start));
        let turn = ui.ctx.animate(r.id.with("turn"), if is_awake { -0.2 } else { 0.0 }, Motion::BOUNCY);
        let size = if r.held {
            0.86
        } else if is_awake {
            1.14
        } else {
            1.0
        };
        let size = if self.still { 1.0 } else { ui.ctx.animate(r.id.with("size"), size, Motion::BOUNCY) };
        let (mut up, mut sway) = (0.0, 0.0);
        if let Some(since) = self.cheer {
            let time = since.elapsed().as_secs_f32();
            let rest = (1.0 - time / PATIENCE.as_secs_f32()).max(0.0);
            (up, sway) = ((time * 7.0).sin().abs() * 9.0 * rest, (time * 14.0).sin() * 0.3 * rest);
            ui.ctx.request_repaint();
        }
        let place = Rect::from_center_size(center - vec2(0.0, up), Vec2::splat(32.0));
        ui.at(Id::new("phoenix"), place, |ui| {
            ui.transformed(Transform::turn(turn + sway).scaled(size), |ui| {
                let place = ui.allocate(Vec2::splat(32.0));
                ui.painter().image(place, 0.0, logo);
            });
        });
    }

    /// The last window of a program was closed. It can rise again.
    pub fn ended(&mut self, window: &Window) {
        let app = self.app_of(window);
        if app.command.is_empty() || self.windows.iter().any(|other| app.owns(&other.app)) {
            return;
        }
        self.ashes.retain(|other| other.id != app.id);
        self.ashes.insert(0, app);
        self.ashes.truncate(6);
    }

    /// Starts the program that was closed last.
    pub fn rebirth(&mut self) {
        if !self.ashes.is_empty() {
            let app = self.ashes.remove(0);
            self.begin(&app);
        }
    }

    fn closed(&self) -> Vec<App> {
        let open = |app: &App| self.windows.iter().any(|window| app.owns(&window.app));
        self.ashes.iter().filter(|app| !open(app)).cloned().collect()
    }

    /// What `show_ashes` needs, or nothing if everything is open.
    pub(super) fn ashes_width(&self, ui: &mut Ui) -> f32 {
        let closed = self.closed().len();
        if closed == 0 { 0.0 } else { self.ashes_title(ui) + 48.0 * closed as f32 + 8.0 }
    }

    fn ashes_title(&self, ui: &mut Ui) -> f32 {
        let style = TextStyle::new(13.0).max_lines(1);
        ui.ctx.text.layout(self.say(Word::JustClosed), &style, None).size.x.ceil() + 44.0
    }

    /// What was closed. Says whether one of it was chosen.
    pub(super) fn show_ashes(&mut self, ui: &mut Ui, row: Rect, ground: Color) -> bool {
        let ashes = self.closed();
        let style = TextStyle::new(13.0).max_lines(1);
        let title = self.say(Word::JustClosed);
        let wide = self.ashes_title(ui);
        ui.painter().fill(row, Corners::Capsule, ground);
        let color = ui.surface.secondary();
        let sign = self.turn(row, rect(row.min.x + 14.0, row.min.y, 18.0, row.height()));
        let accent = ui.ctx.theme.accent;
        ui.painter().icon(sign.center(), 18.0, icons::FLAME, accent);
        let text = self.turn(row, rect(row.min.x + 36.0, row.min.y, wide - 40.0, row.height()));
        self.write(ui, text, title, style, color);
        let mut chosen = None;
        for (index, app) in ashes.iter().enumerate() {
            let left = row.min.x + wide + 48.0 * index as f32;
            let place = self.turn(row, rect(left, row.min.y + 4.0, 44.0, row.height() - 8.0));
            let r = spot(ui, ("ash", &app.id), place, false);
            let icon = lively(ui, &r, Rect::from_center_size(place.center(), Vec2::splat(30.0)));
            show_icon(ui, icon, app);
            if r.clicked {
                chosen = Some(app.clone());
            }
        }
        let Some(app) = chosen else { return false };
        self.ashes.retain(|other| other.id != app.id);
        self.begin(&app);
        true
    }

    /// The wheel on the bar: the sound above its sign, else the workspaces.
    pub fn roll(&mut self, at: Vec2, distance: f32) {
        // One step of most wheels. A touchpad sends many small ones.
        const STEP: f32 = 15.0;
        if self.turned_by * distance < 0.0 {
            self.turned_by = 0.0;
        }
        self.turned_by += distance;
        if self.turned_by.abs() < STEP {
            return;
        }
        let is_up = self.turned_by > 0.0;
        self.turned_by = 0.0;
        if self.sound_place.contains(at) {
            return run(&["undora-desktop", if is_up { "louder" } else { "quieter" }]);
        }
        let spaces: Vec<&Space> = self.spaces_here().collect();
        let Some(now) = spaces.iter().position(|space| space.active) else { return };
        let next = if is_up { now.checked_sub(1) } else { Some(now + 1) };
        if let Some(space) = next.and_then(|next| spaces.get(next)) {
            self.wishes.push(Wish::Go(space.screen, space.number));
        }
    }

    /// The wheel was pressed: another window of the program.
    pub fn press_wheel(&mut self, at: Vec2) {
        let app = self
            .places
            .get(&self.here)
            .into_iter()
            .flatten()
            .find(|(place, _)| place.contains(at))
            .map(|(_, app)| app.clone());
        if let Some(app) = app.filter(|app| !app.command.is_empty()) {
            self.begin(&app);
        }
    }

    /// How far a program on the bar jumps up, while it has no window yet.
    pub(super) fn jump(&mut self, ui: &mut Ui, id: Id, app: &App, has_window: bool) -> f32 {
        self.starting.retain(|(_, since)| since.elapsed() < PATIENCE);
        let since = self.starting.iter().find(|(id, _)| *id == app.id).map(|(_, since)| *since);
        let is_coming = since.is_some() && !has_window && !self.still;
        let strength = ui.ctx.animate(id.with("jump"), if is_coming { 1.0 } else { 0.0 }, Motion::SMOOTH);
        let Some(since) = since.filter(|_| strength > 0.01) else { return 0.0 };
        ui.ctx.request_repaint();
        (since.elapsed().as_secs_f32() * 5.5).sin().abs() * 7.0 * strength
    }
}

/// Goes from 0 to 1 when something appears, and back when it leaves.
pub(super) fn presence(ui: &mut Ui, id: Id, there: bool, is_still: bool) -> f32 {
    let target = if there { 1.0 } else { 0.0 };
    if is_still {
        return target;
    }
    let seen = id.with("seen");
    if !ui.ctx.get::<bool>(seen) {
        ui.ctx.set(seen, true);
        ui.ctx.request_repaint();
        return ui.ctx.animate(id, 0.0, Motion::SMOOTH);
    }
    ui.ctx.animate(id, target, if there { Motion::SMOOTH } else { Motion::SNAP })
}

/// A little larger below the pointer, and smaller while it is pressed.
pub(super) fn lively(ui: &mut Ui, r: &Response, place: Rect) -> Rect {
    let size = if r.held {
        0.88
    } else if r.hovered {
        1.12
    } else {
        1.0
    };
    let size = if ui.ctx.theme.reduce_motion {
        1.0
    } else {
        ui.ctx.animate(r.id.with("size"), size, Motion::BOUNCY)
    };
    Rect::from_center_size(place.center(), place.size() * size)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str) -> App {
        let mut app = App::unknown(id, id, None);
        app.command = vec!["true".to_string()];
        app
    }

    #[test]
    fn a_program_can_rise_when_its_last_window_is_gone() {
        let window = |number, app: &str| Window { number, app: app.to_string(), ..Default::default() };
        let mut shell = Shell { apps: vec![app("foot"), app("thunar")], ..Default::default() };
        shell.windows = vec![window(1, "foot")];
        shell.ended(&window(2, "foot"));
        assert!(shell.ashes.is_empty());
        shell.windows.clear();
        for ended in ["foot", "thunar", "foot", "no-such-program"] {
            shell.ended(&window(3, ended));
        }
        assert_eq!(shell.ashes.iter().map(|app| app.id.as_str()).collect::<Vec<_>>(), ["foot", "thunar"]);
    }

    #[test]
    fn the_wheel_goes_through_the_workspaces() {
        let space = |number| Space { number, active: number == 1, ..Default::default() };
        let mut shell = Shell { spaces: vec![space(1), space(2)], ..Default::default() };
        let went = |shell: &mut Shell| std::mem::take(&mut shell.wishes).len();
        let at = vec2(500.0, 20.0);
        shell.roll(at, -7.0);
        assert_eq!(went(&mut shell), 0);
        shell.roll(at, -8.0);
        assert_eq!(went(&mut shell), 1);
        // There is nothing before the first one, and another way starts again.
        shell.roll(at, 15.0);
        shell.roll(at, -14.0);
        shell.roll(at, 14.0);
        assert_eq!(went(&mut shell), 0);
    }
}
