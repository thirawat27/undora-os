//! The bar: the programs, what goes on, and the signs beside the clock.

use super::*;

/// Where the battery stands at the end of the bar, behind the network and the sound.
const BATTERY: f32 = 68.0;

/// Between the last of these signs and the clock, with a line in the middle.
const BESIDE_CLOCK: f32 = 25.0;

/// How often the battery is read, where there is one.
const BATTERY_TIME: Duration = Duration::from_secs(5);

/// While something moves, the bar is drawn many times in a second.
const LOOK_TIME: Duration = Duration::from_secs(1);

impl Shell {
    /// Whether what the computer says about itself is too old to be shown again.
    fn is_look_due(&mut self) -> bool {
        let is_due = self.looked.is_none_or(|looked| looked.elapsed() >= LOOK_TIME);
        if is_due {
            self.looked = Some(std::time::Instant::now());
        }
        is_due
    }

    /// How much the battery has, and whether it is charged, for whoever is not logged in yet.
    pub fn look_at_battery(&mut self) -> Option<(u32, bool)> {
        if self.is_look_due() {
            self.battery = battery();
        }
        self.battery
    }

    /// Reads the network and the battery, which can say that it is empty.
    fn look_at_computer(&mut self) {
        if !self.is_look_due() {
            return;
        }
        let before = self.battery;
        (self.network, self.battery) = (network(), battery());
        self.save_energy();
        if is_warning_due(before, self.battery) {
            let (title, text) = (self.say(Word::BatteryLow), self.say(Word::PlugIn));
            run(&[
                "notify-send",
                "--urgency=critical",
                "--icon=battery-low",
                "--app-name=battery",
                title,
                text,
            ]);
        }
    }

    /// What is on the bar: programs that are always there, each with its windows, then others.
    fn shown(&self) -> Vec<(App, Option<Window>)> {
        let is_of = |window: &Window, app: &App| app.owns(&window.app);
        let mut shown = Vec::new();
        let pinned: Vec<&App> = self.known(&self.pins).collect();
        for app in &pinned {
            let before = shown.len();
            let windows = self.windows_here().filter(|window| is_of(window, app));
            shown.extend(windows.map(|window| ((*app).clone(), Some(window.clone()))));
            if shown.len() == before {
                shown.push(((*app).clone(), None));
            }
        }
        for window in self.windows_here().filter(|window| !pinned.iter().any(|app| is_of(window, app))) {
            shown.push((self.app_of(window), Some(window.clone())));
        }
        shown
    }

    pub(super) fn bar(&mut self, ui: &mut Ui) {
        self.look_at_computer();
        // A quarter of an hour at a time: nobody sees the step.
        self.sky = (!self.still).then(|| Now::read().minutes / 15 * 15);
        self.follow_time(Now::read().minutes);
        let area = ui.area();
        let at = |left: f32, width: f32| rect(area.min.x + left, area.min.y, width, BUTTON);

        self.bar_views(ui, area);
        let line = self.turn(area, at(104.0, 1.0));
        let color = ui.surface.separator();
        ui.painter().line(line.min + vec2(0.0, 9.0), line.min + vec2(0.0, 35.0), 1.0, color);

        // The time stays visible on a narrow screen: first the names go, then the last programs.
        let texts = self.bar_clock(area.width());
        let status = self.width_of_status(ui, &texts);
        let counting = if self.timer.is_some() { timer::WIDTH } else { 0.0 };
        let mut shown = self.shown();
        let staging = if self.stage.is_some() { stage::WIDTH } else { 0.0 };
        let task = ai::task();
        let trusting = ai::width(task.as_ref(), area.width());
        // Whoever has a touchscreen may have no other keyboard.
        let keys = if self.has_touch && self.can_type { BUTTON + 4.0 } else { 0.0 };
        let free = area.width() - 114.0 - status - keys - counting - staging - trusting;
        shown.truncate((free / 48.0).max(1.0) as usize);
        let style = bar_text();
        let names: Vec<f32> = shown
            .iter()
            .map(|(app, window)| {
                let Some(window) = window else { return 0.0 };
                width_of(ui, name_of(window, app), &style, 150.0) + 14.0
            })
            .collect();
        let icons = 48.0 * shown.len() as f32;
        let named = self.style.bar_names && names.iter().sum::<f32>() + icons <= free;
        let mut left = 112.0;
        if self.style.bar_middle {
            let all = icons + if named { names.iter().sum::<f32>() } else { 0.0 };
            left = middle_of(area.width(), all, free);
        }
        let mut pointed = None;
        let mut places = Vec::new();
        for ((app, window), name) in shown.iter().zip(names) {
            let name = if named { name } else { 0.0 };
            let id = ui.name(("app", &app.id, window.as_ref().map(|window| window.number)));
            // What is there makes room when a window comes or goes.
            let start = if self.still { left } else { ui.ctx.animate(id.with("left"), left, Motion::SMOOTH) };
            let place = self.turn(area, at(start, BUTTON + name));
            left += 48.0 + name;
            places.push((place, app.clone()));
            pointed = self.bar_app(ui, id, place, app, window.as_ref(), name).or(pointed);
        }
        self.places.insert(self.here, places);
        self.point_at(ui, pointed);

        let timer = rect(area.max.x - status - keys - counting, area.min.y, counting - 4.0, BUTTON);
        self.show_timer(ui, self.turn(area, timer));
        if self.stage.is_some() {
            let place = rect(timer.min.x - staging, area.min.y, staging - 4.0, BUTTON);
            self.show_stage(ui, self.turn(area, place));
        }
        if trusting > 0.0 {
            let place = rect(timer.min.x - staging - trusting, area.min.y, trusting - 4.0, BUTTON);
            self.show_ai(ui, self.turn(area, place), task.as_ref());
        }
        if keys > 0.0 {
            let place = self.turn(area, rect(timer.max.x + 4.0, area.min.y, BUTTON, BUTTON));
            let r = spot(ui, "board", place, self.board.is_some());
            let color = ui.surface.text();
            ui.painter().icon(place.center(), 19.0, icons::KEYBOARD, color);
            if r.clicked {
                self.toggle_board();
            }
        }
        let status = self.turn(area, rect(area.max.x - status, area.min.y, status, BUTTON));
        let r = spot(ui, "quick", status, self.open == Some(View::Quick));
        // The last sign stays, which is the sound.
        self.sound_place = self.show_status(ui, status, &texts).expand(4.0);
        if r.clicked {
            self.toggle(View::Quick);
        }
        // The clock changes at the next full minute, and with it what the system tells; the battery
        // is read more often, because its charger can come and go.
        let rest = if self.style.seconds { Now::rest_of_second() } else { Now::read().rest() };
        ui.ctx.request_repaint_after(if self.battery.is_some() { rest.min(BATTERY_TIME) } else { rest });
    }

    /// The buttons of the start menu and of the overview.
    fn bar_views(&mut self, ui: &mut Ui, area: Rect) {
        let at = |left: f32, width: f32| rect(area.min.x + left, area.min.y, width, BUTTON);
        let start = self.turn(area, at(0.0, 48.0));
        let r = spot(ui, "start", start, self.open == Some(View::Start));
        if let Some(logo) = picture(ui, Path::new("/usr/share/undora/logo/undora-64.png")) {
            self.phoenix(ui, &r, start.center(), logo);
        }
        if r.clicked {
            self.toggle(View::Start);
        }
        let all = self.turn(area, at(52.0, BUTTON));
        let r = spot(ui, "overview", all, self.open == Some(View::Overview));
        let place = lively(ui, &r, Rect::from_center_size(all.center(), Vec2::splat(30.0)));
        show_drawing(ui, place, "overview");
        // Which workspace this screen shows, where that can differ from the others.
        if self.is_apart()
            && let Some(space) = self.spaces_here().find(|space| space.active)
        {
            let accent = ui.ctx.theme.accent;
            let mark = Rect::from_center_size(all.center() + vec2(11.0, 9.0), vec2(16.0, 16.0));
            ui.painter().fill(mark, Corners::Capsule, accent);
            let style = TextStyle::new(10.5).weight(Weight::Bold).max_lines(1);
            write(ui, mark, &space.name, style, accent.contrasting(), 0.5);
        }
        if r.clicked {
            self.toggle(View::Overview);
        }
    }

    /// A program or one of its windows, with a name as wide as `name`. Returns the window whose picture
    /// belongs above the bar, and its place there.
    fn bar_app(
        &mut self,
        ui: &mut Ui,
        id: Id,
        place: Rect,
        app: &App,
        window: Option<&Window>,
        name: f32,
    ) -> Option<(u32, f32)> {
        let active = window.is_some_and(|window| window.active);
        let r = spot(ui, id, place, active);
        let inner = rect(place.min.x + 7.0, place.min.y + 7.0, 30.0, 30.0);
        let inner = lively(ui, &r, self.turn(place, inner));
        let up = self.jump(ui, id, app, window.is_some());
        let there = presence(ui, id.with("there"), true, self.still);
        let inner =
            Rect::from_center_size(inner.center() - vec2(0.0, up), inner.size() * (0.5 + 0.5 * there));
        ui.faded(there.clamp(0.0, 1.0), |ui| show_icon(ui, inner, app));
        let middle = MARGIN + 8.0 + place.center().x - ui.area().min.x;
        if let Some(window) = window {
            if name > 0.0 {
                let text = rect(place.min.x + BUTTON, place.min.y, name - 10.0, BUTTON - 2.0);
                let color = ui.surface.text();
                self.write(ui, self.turn(place, text), name_of(window, app), bar_text(), color);
            }
            let width = if active { 18.0 } else { 5.0 };
            let width = ui.ctx.animate(r.id.with("mark"), width, Motion::SMOOTH);
            let center = vec2(place.center().x, place.max.y - 2.5);
            let mark = Rect::from_center_size(center, vec2(width, 3.5));
            let color = if active { ui.ctx.theme.accent } else { ui.surface.secondary() };
            ui.painter().fill(mark, Corners::Capsule, color);
        }
        if r.clicked {
            self.open = None;
            match window {
                Some(window) if active => self.wishes.push(Wish::Minimize(window.number)),
                Some(window) => self.wishes.push(Wish::Activate(window.number)),
                None => self.begin(app),
            }
        }
        if r.secondary_clicked {
            self.offer(app, window, middle);
        }
        window.filter(|_| r.hovered && !r.held).map(|window| (window.number, middle))
    }

    /// The time and the date on a bar of this width. A small screen needs the room for programs.
    pub(super) fn bar_clock(&self, width: f32) -> (String, String) {
        let (now, style) = (Now::read(), &self.style);
        let time =
            if style.seconds { now.time_with_seconds(style.half_days) } else { now.time(style.half_days) };
        let is_small = width < 1200.0 && style.bar_form == dates::FULL;
        let form = if is_small { dates::SHORT } else { &style.bar_form };
        let date = if style.bar_date { now.date(form, &self.language) } else { String::new() };
        (time, date)
    }

    /// Where the network, the sound and the battery end: the clock stands right beside them.
    fn end_of_signs(&self, ui: &mut Ui) -> f32 {
        match self.battery {
            None => BATTERY - 8.0,
            Some((level, _)) if self.style.bar_percent => {
                BATTERY + 30.0 + width_of(ui, &format!("{level}%"), &percent_style(), 60.0)
            }
            Some(_) => BATTERY + 26.0,
        }
    }

    /// How much of the bar its end needs for these texts, which are the time and the date.
    pub(super) fn width_of_status(&self, ui: &mut Ui, (time, date): &(String, String)) -> f32 {
        let widths = [(time, bar_time_style()), (date, TextStyle::new(12.0).max_lines(1))]
            .map(|(text, style)| width_of(ui, text, &style, 400.0));
        self.end_of_signs(ui) + BESIDE_CLOCK + widths[0].max(widths[1]) + 12.0
    }

    /// The end of the bar: the network, the sound, the battery and the clock. Tells where the sound is.
    pub(super) fn show_status(&self, ui: &mut Ui, status: Rect, (time, date): &(String, String)) -> Rect {
        let color = ui.surface.text();
        let mut sound = status;
        let signs = [self.network_icon(), self.volume_icon()];
        for (index, icon) in signs.iter().enumerate() {
            let sign = rect(status.min.x + 12.0 + 28.0 * index as f32, status.min.y, 20.0, BUTTON);
            let sign = self.turn(status, sign);
            ui.painter().icon(sign.center(), 18.0, *icon, color);
            sound = sign;
        }
        if let Some((level, charging)) = self.battery {
            let place =
                |left: f32, width: f32| rect(status.min.x + BATTERY + left, status.min.y, width, BUTTON);
            show_battery(ui, self.turn(status, place(0.0, 26.0)), level, charging);
            if self.style.bar_percent {
                let side = if self.language.starts_right() { 1.0 } else { 0.0 };
                let place = self.turn(status, place(30.0, 60.0));
                write(ui, place, &format!("{level}%"), percent_style(), color, side);
            }
        }
        let left = status.min.x + self.end_of_signs(ui) + BESIDE_CLOCK;
        let line = rect(left - BESIDE_CLOCK / 2.0, status.min.y + 9.0, 0.0, 26.0);
        let line = self.turn(status, line);
        let separator = ui.surface.separator();
        ui.painter().line(line.min, line.max, 1.0, separator);
        let right = |top: f32, height: f32| {
            let place =
                Rect::from_min_max(vec2(left, status.min.y + top), vec2(status.max.x - 12.0, status.min.y));
            rect(place.min.x, place.min.y, place.width(), height)
        };
        let side = if self.language.starts_right() { 0.0 } else { 1.0 };
        let place = if self.style.bar_date { right(4.0, 19.0) } else { right(0.0, BUTTON) };
        write(ui, self.turn(status, place), time, bar_time_style(), color, side);
        let quiet = ui.surface.secondary();
        if self.style.bar_date {
            write(ui, self.turn(status, right(22.0, 17.0)), date, TextStyle::new(12.0), quiet, side);
        }
        sound
    }

    pub(super) fn network_icon(&self) -> Icon {
        match self.network {
            Some(Network::Cable) => icons::ETHERNET,
            Some(Network::Radio) => icons::WIFI,
            None => icons::WIFI_OFF,
        }
    }

    pub(super) fn volume_icon(&self) -> Icon {
        if self.volume > 0.0 && !self.muted { icons::SPEAKER } else { icons::SPEAKER_MUTE }
    }
}

/// The names of the windows on the bar.
fn bar_text() -> TextStyle {
    TextStyle::new(13.5).max_lines(1)
}

fn percent_style() -> TextStyle {
    TextStyle::new(12.5).max_lines(1)
}

fn bar_time_style() -> TextStyle {
    TextStyle::new(14.0).weight(Weight::Bold).max_lines(1)
}

/// A battery that is as full as the real one: green while it is charged, red when it is low.
pub fn show_battery(ui: &mut Ui, place: Rect, level: u32, charging: bool) {
    let line = ui.surface.text();
    let center = place.center();
    let case = Rect::from_center_size(center - vec2(1.5, 0.0), vec2(23.0, 13.0));
    ui.painter().stroke(case, 4.0, 1.4, line);
    ui.painter().fill(rect(case.max.x + 1.2, center.y - 2.5, 2.0, 5.0), 1.0, line);
    let inner = case.shrink(2.6);
    let color = match level {
        _ if charging => Color::hex(0x2FA866),
        0..20 => ui.ctx.theme.danger,
        _ => line,
    };
    // Even an almost empty battery shows that there is something left.
    let width = (inner.width() * level as f32 / 100.0).max(1.5);
    ui.painter().fill(rect(inner.min.x, inner.min.y, width, inner.height()), 1.8, color);
    if charging {
        ui.painter().icon(case.center(), 11.0, icons::BOLT, line);
    }
}

/// Some windows have no title but the name of their program, such as "foot".
pub(super) fn name_of<'a>(window: &'a Window, app: &'a App) -> &'a str {
    let has_title = !window.title.is_empty() && !window.title.eq_ignore_ascii_case(&window.app);
    if has_title { &window.title } else { &app.name }
}

/// Where the programs begin on the bar when they stand in its middle, between what is always there.
pub(super) fn middle_of(bar: f32, all: f32, free: f32) -> f32 {
    ((bar - all) / 2.0).min(112.0 + free - all).max(112.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_programs_stand_in_the_middle_of_the_bar() {
        assert_eq!(middle_of(1300.0, 300.0, 900.0), 500.0);
        // What stands at the end is wider than what stands at the start.
        assert_eq!(middle_of(1300.0, 880.0, 900.0), 132.0);
        assert_eq!(middle_of(400.0, 300.0, 100.0), 112.0);
    }
}
