//! What the desktop shows and does. `wayland.rs` puts each view on the screen.

use crate::apps::{self, App, Group};
use crate::login::Login;
use crate::look;
use crate::words::{LANGUAGES, Language, Word};
use alovira::icons;
use alovira::prelude::*;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Space around everything that floats, in which its shadow falls.
pub const MARGIN: f32 = 10.0;
const BAR_HEIGHT: f32 = 56.0;
/// What the windows leave free for the bar: it and the space below it.
pub const BAR_ZONE: f32 = BAR_HEIGHT + MARGIN;
const BUTTON: f32 = 44.0;
const ROW: f32 = 48.0;
/// Programs that are always on the bar, if they are installed.
const PINNED: [&str; 5] = ["thunar", "firefox-esr", "foot", "org.xfce.mousepad", "org.gnome.Software"];
/// What the start menu shows first, after those.
const FAVORITES: [&str; 9] = [
    "atril",
    "org.xfce.ristretto",
    "io.github.celluloid_player.Celluloid",
    "galculator",
    "xarchiver",
    "xfce4-taskmanager",
    "undora-tools",
    "org.gnome.SimpleScan",
    "calamares",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum View {
    Wallpaper,
    Bar,
    Start,
    Quick,
    /// A picture that a tool shows, such as a QR code.
    Card,
    Login,
}

/// A window of a program.
#[derive(Clone, Debug, Default)]
pub struct Window {
    pub number: u32,
    pub title: String,
    pub app: String,
    pub active: bool,
}

/// What the desktop wants from the compositor.
#[derive(Clone, Copy, Debug)]
pub enum Wish {
    Activate(u32),
    Minimize(u32),
}

/// What the start menu lists.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum Shelf {
    #[default]
    Favorites,
    All,
    Of(Group),
}

const SHELVES: [(Icon, Shelf); 6] = [
    (icons::STAR, Shelf::Favorites),
    (icons::APPS, Shelf::All),
    (icons::DOCUMENT, Shelf::Of(Group::Office)),
    (icons::PHOTO, Shelf::Of(Group::Media)),
    (icons::TOOLBOX, Shelf::Of(Group::Tools)),
    (icons::GEAR, Shelf::Of(Group::System)),
];

impl Shelf {
    fn name(self) -> Word {
        match self {
            Self::Favorites => Word::Favorites,
            Self::All => Word::All,
            Self::Of(group) => group.name(),
        }
    }
}

#[derive(Default)]
pub struct Shell {
    pub apps: Vec<App>,
    pub windows: Vec<Window>,
    pub wishes: Vec<Wish>,
    pub open: Option<View>,
    pub dark: bool,
    pub language: Language,
    /// The size of the screen, in points.
    pub screen: (u32, u32),
    /// What is typed in the start menu.
    search: String,
    shelf: Shelf,
    /// Whether the start menu asks how to end.
    ending: bool,
    /// Whether the panel lists the languages in place of the calendar.
    choosing: bool,
    /// The month in the panel, counted from this one.
    turned: i64,
    volume: f32,
    network: Option<Network>,
    battery: Option<(u32, bool)>,
    /// How bright the screen is, if the computer can change that.
    brightness: Option<f32>,
    /// Whether it is on, if there is one.
    bluetooth: Option<bool>,
    power: Option<Power>,
    warm: bool,
    recording: bool,
    /// The picture of the card, and its lines.
    card: Option<(PathBuf, String)>,
    /// There before a session, and then it is all there is.
    pub login: Option<Login>,
}

/// How the computer uses its energy, in the words of power-profiles-daemon.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Power {
    Saver,
    Balanced,
    Performance,
}

impl Power {
    const ALL: [(Self, &str, Word); 3] = [
        (Self::Saver, "power-saver", Word::PowerSaver),
        (Self::Balanced, "balanced", Word::Balanced),
        (Self::Performance, "performance", Word::Performance),
    ];
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Network {
    Cable,
    Wireless,
}

impl Shell {
    pub fn new() -> Self {
        let language = Language::of_session();
        Self {
            apps: apps::installed(&language),
            language,
            dark: look::is_dark(),
            network: network(),
            battery: battery(),
            ..Default::default()
        }
    }

    /// What every view shows. After a change all of them are drawn again.
    pub fn state(&self) -> (Option<View>, bool, usize) {
        (self.open, self.dark, self.language.index)
    }

    /// The size of a view on a screen, with its margin. 0 is as large as the screen.
    pub fn size(&self, view: View) -> (u32, u32) {
        let (width, height) = match view {
            View::Wallpaper | View::Login => return (0, 0),
            View::Bar => return (0, (BAR_HEIGHT + 2.0 * MARGIN) as u32),
            View::Start => (620.0, 500.0),
            View::Quick => (372.0, if self.brightness.is_some() { 670.0 } else { 626.0 }),
            View::Card => (420.0, 520.0),
        };
        let fit = |wanted: f32, most: f32| (wanted + 2.0 * MARGIN).min(most.max(200.0)) as u32;
        let (most, high) = self.screen;
        (fit(width, most as f32), fit(height, high as f32 - BAR_ZONE))
    }

    /// What is on the bar: programs that are always there, each with its windows, then others.
    fn shown(&self) -> Vec<(App, Option<Window>)> {
        let is_of = |window: &Window, app: &App| app.owns(&window.app);
        let mut shown = Vec::new();
        let pinned: Vec<&App> = self.known(&PINNED).collect();
        for app in &pinned {
            let before = shown.len();
            let windows = self.windows.iter().filter(|window| is_of(window, app));
            shown.extend(windows.map(|window| ((*app).clone(), Some(window.clone()))));
            if shown.len() == before {
                shown.push(((*app).clone(), None));
            }
        }
        for window in self.windows.iter().filter(|window| !pinned.iter().any(|app| is_of(window, app))) {
            let app = self.apps.iter().find(|app| is_of(window, app)).cloned();
            let app = app.unwrap_or_else(|| App::unknown(&window.app, &window.title));
            shown.push((app, Some(window.clone())));
        }
        shown
    }

    /// The programs with these names that are installed.
    fn known<'a>(&'a self, names: &'a [&str]) -> impl Iterator<Item = &'a App> {
        names.iter().filter_map(|id| self.apps.iter().find(|app| app.id == *id))
    }

    pub fn say(&self, word: Word) -> &'static str {
        self.language.say(word)
    }

    /// The other side of an area, for languages that are read from the right.
    pub fn turn(&self, area: Rect, place: Rect) -> Rect {
        if !self.language.starts_right() {
            return place;
        }
        rect(area.min.x + area.max.x - place.max.x, place.min.y, place.width(), place.height())
    }

    /// One line of text that starts where the language starts.
    pub fn write(&self, ui: &mut Ui, place: Rect, text: &str, style: TextStyle, color: Color) {
        write(ui, place, text, style, color, if self.language.starts_right() { 1.0 } else { 0.0 });
    }

    pub fn show(&mut self, view: View, ui: &mut Ui) {
        let screen = ui.ctx.screen();
        let place = screen.shrink(MARGIN);
        let panel = |name: &str| Panel::new(name, place).corners(16.0);
        match view {
            // The compositor draws it from memory.
            View::Wallpaper => {}
            View::Bar => _ = panel("bar").padding((8.0, 6.0)).show(ui, |ui| self.bar(ui)),
            View::Start => _ = panel("start").padding(16.0).show(ui, |ui| self.start(ui)),
            View::Quick => _ = panel("quick").padding(16.0).show(ui, |ui| self.quick(ui)),
            View::Card => _ = panel("card").padding(24.0).show(ui, |ui| self.card(ui)),
            View::Login => self.log_in(ui),
        }
    }

    fn bar(&mut self, ui: &mut Ui) {
        let area = ui.area();
        let at = |left: f32, width: f32| rect(area.min.x + left, area.min.y, width, BUTTON);

        let start = self.turn(area, at(0.0, 48.0));
        let r = spot(ui, "start", start, self.open == Some(View::Start));
        if let Some(logo) = picture(ui, Path::new("/usr/share/undora/logo/undora-64.png")) {
            ui.painter().image(Rect::from_center_size(start.center(), Vec2::splat(32.0)), 0.0, logo);
        }
        if r.clicked {
            self.toggle(View::Start);
        }
        let line = self.turn(area, at(56.0, 1.0));
        let color = ui.surface.separator();
        ui.painter().line(line.min + vec2(0.0, 9.0), line.min + vec2(0.0, 35.0), 1.0, color);

        // The time stays visible on a narrow screen: first the names go, then the last programs.
        let status = if self.battery.is_some() { 240.0 } else { 212.0 };
        let mut shown = self.shown();
        let free = area.width() - 66.0 - status;
        shown.truncate((free / 48.0).max(1.0) as usize);
        let mut style = TextStyle::new(13.5);
        style.max_lines = 1;
        let names: Vec<f32> = shown
            .iter()
            .map(|(_, window)| {
                let Some(window) = window else { return 0.0 };
                ui.ctx.text.layout(&window.title, &style, Some(150.0)).size.x.ceil() + 14.0
            })
            .collect();
        let named = names.iter().sum::<f32>() + 48.0 * shown.len() as f32 <= free;
        let mut left = 64.0;
        for ((app, window), name) in shown.iter().zip(names) {
            let name = if named { name } else { 0.0 };
            let place = self.turn(area, at(left, BUTTON + name));
            left += 48.0 + name;
            let active = window.as_ref().is_some_and(|window| window.active);
            let r = spot(ui, ("app", &app.id, window.as_ref().map(|w| w.number)), place, active);
            let inner = rect(place.min.x + 7.0, place.min.y + 7.0, 30.0, 30.0);
            show_icon(ui, self.turn(place, inner), app);
            if let Some(window) = window {
                if name > 0.0 {
                    let text = rect(place.min.x + BUTTON, place.min.y, name - 10.0, BUTTON - 2.0);
                    let color = ui.surface.text();
                    self.write(ui, self.turn(place, text), &window.title, style, color);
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
                    None => app.start(),
                }
            }
        }

        let status = self.turn(area, rect(area.max.x - status, area.min.y, status, BUTTON));
        let r = spot(ui, "quick", status, self.open == Some(View::Quick));
        let color = ui.surface.text();
        let mut signs = vec![self.network_icon(), self.volume_icon()];
        signs.extend(self.battery.map(|(level, charging)| match level {
            _ if charging => icons::BATTERY_CHARGING,
            0..20 => icons::BATTERY_LOW,
            20..70 => icons::BATTERY_HALF,
            _ => icons::BATTERY_FULL,
        }));
        for (index, icon) in signs.iter().enumerate() {
            let sign = rect(status.min.x + 12.0 + 28.0 * index as f32, status.min.y, 20.0, BUTTON);
            ui.painter().icon(self.turn(status, sign).center(), 18.0, *icon, color);
        }
        let now = Now::read();
        let date = now.date(&self.language);
        let right = |top: f32, height: f32| {
            let left = status.min.x + 12.0 + 28.0 * signs.len() as f32;
            let place =
                Rect::from_min_max(vec2(left, status.min.y + top), vec2(status.max.x - 12.0, status.min.y));
            rect(place.min.x, place.min.y, place.width(), height)
        };
        let side = if self.language.starts_right() { 0.0 } else { 1.0 };
        let time = self.turn(status, right(4.0, 19.0));
        write(ui, time, &now.time(), TextStyle::new(14.0).weight(Weight::Bold), color, side);
        let quiet = ui.surface.secondary();
        write(ui, self.turn(status, right(22.0, 17.0)), &date, TextStyle::new(12.0), quiet, side);
        if r.clicked {
            self.toggle(View::Quick);
        }
        // The clock changes at the next full minute, and with it what the system tells.
        let before = self.battery;
        (self.network, self.battery) = (network(), battery());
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
        ui.ctx.request_repaint_after(now.rest());
    }

    fn network_icon(&self) -> Icon {
        match self.network {
            Some(Network::Cable) => icons::ETHERNET,
            Some(Network::Wireless) => icons::WIFI,
            None => icons::WIFI_OFF,
        }
    }

    fn volume_icon(&self) -> Icon {
        if self.volume > 0.0 { icons::SPEAKER } else { icons::SPEAKER_MUTE }
    }

    /// Asks the sound system, which is not ready yet when the desktop starts, and what else
    /// other programs may have changed.
    pub fn listen(&mut self) {
        self.volume = volume().unwrap_or(self.volume);
        self.brightness = brightness();
        self.bluetooth = bluetooth();
        self.power = power();
        self.warm = is_running("gammastep");
        self.recording = is_recording();
    }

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

    fn card(&mut self, ui: &mut Ui) {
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

    pub fn toggle(&mut self, view: View) {
        self.open = if self.open == Some(view) { None } else { Some(view) };
        if self.open == Some(View::Start) {
            self.search.clear();
            (self.shelf, self.ending) = (Shelf::Favorites, false);
            // Programs may have come or gone since the last time.
            self.apps = apps::installed(&self.language);
        } else if self.open == Some(View::Quick) {
            (self.choosing, self.turned) = (false, 0);
            self.listen();
        }
    }

    fn launch(&mut self, app: &App) {
        self.open = None;
        app.start();
    }

    fn start(&mut self, ui: &mut Ui) {
        let area = ui.area();
        let (color, line, tint) = (ui.surface.text(), ui.surface.separator(), look::tint(self.dark));

        let hint = self.say(Word::Search);
        let field = ui.add(TextField::new(hint, &mut self.search).search().width(area.width()));
        let seen = Id::new("start-was-focused");
        if !ui.ctx.get::<bool>(seen) {
            ui.ctx.set(seen, true);
            ui.ctx.set_focus(Some(field.id));
        }
        let entered = field.submitted(ui);

        let wanted = self.search.trim().to_lowercase();
        let found: Vec<App> = if !wanted.is_empty() {
            self.apps.iter().filter(|app| app.fits(&wanted)).cloned().collect()
        } else {
            match self.shelf {
                Shelf::Favorites => self.known(&PINNED).chain(self.known(&FAVORITES)).cloned().collect(),
                Shelf::All => self.apps.clone(),
                Shelf::Of(group) => self.apps.iter().filter(|app| app.group == group).cloned().collect(),
            }
        };
        if entered && let Some(app) = found.first() {
            self.launch(&app.clone());
            return;
        }

        const SIDE: f32 = 164.0;
        const FOOT: f32 = 52.0;
        let top = field.rect.max.y + 12.0;
        for (index, (icon, shelf)) in SHELVES.into_iter().enumerate() {
            let place = self.turn(area, rect(area.min.x, top + 40.0 * index as f32, SIDE, 38.0));
            let r = spot(ui, ("shelf", index), place, false);
            if wanted.is_empty() && self.shelf == shelf {
                ui.painter().fill(place, 10.0, tint);
            }
            let sign = self.turn(place, rect(place.min.x + 12.0, place.min.y, 18.0, 38.0));
            ui.painter().icon(sign.center(), 18.0, icon, color);
            let text = self.turn(place, rect(place.min.x + 40.0, place.min.y, SIDE - 48.0, 38.0));
            self.write(ui, text, self.say(shelf.name()), TextStyle::new(13.5).max_lines(1), color);
            if r.clicked {
                self.shelf = shelf;
                self.search.clear();
            }
        }

        let bottom = area.max.y - FOOT;
        let list = Rect::from_min_max(vec2(area.min.x + SIDE + 12.0, top), vec2(area.max.x, bottom - 8.0));
        let list = self.turn(area, list);
        let mut chosen = None;
        if found.is_empty() {
            let place = rect(list.min.x, list.min.y, list.width(), 38.0);
            let quiet = ui.surface.secondary();
            self.write(ui, place, self.say(Word::NothingFound), TextStyle::new(13.5), quiet);
        }
        ui.at(Id::new("programs"), list, |ui| {
            Scroll::vertical().height(list.height()).show(ui, |ui| {
                let rows = found.len().div_ceil(2);
                let place = ui.allocate(vec2(ui.available_width(), ROW * rows as f32));
                let width = place.width() / 2.0;
                for (index, app) in found.iter().enumerate() {
                    let corner = place.min + vec2(width * (index % 2) as f32, ROW * (index / 2) as f32);
                    let place = self.turn(place, rect(corner.x, corner.y, width - 4.0, ROW - 2.0));
                    let r = spot(ui, ("start", &app.id), place, false);
                    // Enter starts the first one.
                    if index == 0 && !wanted.is_empty() {
                        ui.painter().fill(place, 10.0, tint);
                    }
                    let inner = rect(place.min.x + 8.0, place.min.y + 7.0, 32.0, 32.0);
                    show_icon(ui, self.turn(place, inner), app);
                    let text = rect(place.min.x + 50.0, place.min.y, width - 60.0, ROW - 2.0);
                    let style = TextStyle::new(13.5).max_lines(2);
                    self.write(ui, self.turn(place, text), &app.name, style, color);
                    if r.clicked {
                        chosen = Some(app.clone());
                    }
                }
            });
        });
        ui.painter().line(vec2(area.min.x, bottom), vec2(area.max.x, bottom), 1.0, line);
        self.foot(ui, rect(area.min.x, bottom + 10.0, area.width(), FOOT - 10.0));
        if let Some(app) = chosen {
            self.launch(&app);
        }
    }

    /// Who uses the computer, and how to end.
    fn foot(&mut self, ui: &mut Ui, area: Rect) {
        let (color, accent) = (ui.surface.text(), ui.ctx.theme.accent);
        if self.ending {
            const WAYS: [(Icon, Word, &[&str]); 5] = [
                (icons::LOCK, Word::Lock, &["undora-lock"]),
                (icons::SIGN_OUT, Word::LogOut, &["undora-leave", "labwc", "--exit"]),
                (icons::MOON, Word::Sleep, &["systemctl", "suspend"]),
                (icons::REFRESH, Word::Restart, &["undora-leave", "systemctl", "reboot"]),
                (icons::POWER, Word::ShutDown, &["undora-leave", "systemctl", "poweroff"]),
            ];
            let width = area.width() / WAYS.len() as f32;
            for (index, (icon, word, command)) in WAYS.into_iter().enumerate() {
                let place = rect(area.min.x + width * index as f32, area.min.y, width - 6.0, area.height());
                let place = self.turn(area, place);
                let r = spot(ui, ("end", index), place, false);
                let sign = self.turn(place, rect(place.min.x + 10.0, place.min.y, 18.0, place.height()));
                ui.painter().icon(sign.center(), 18.0, icon, color);
                let text = rect(place.min.x + 36.0, place.min.y, width - 46.0, place.height());
                let style = TextStyle::new(13.0).max_lines(2);
                self.write(ui, self.turn(place, text), self.say(word), style, color);
                if r.clicked {
                    self.open = None;
                    run(command);
                }
            }
            return;
        }
        let name = std::env::var("USER").unwrap_or_default();
        let face = self.turn(area, rect(area.min.x + 2.0, area.min.y + 5.0, 32.0, 32.0));
        ui.painter().fill(face, Corners::Capsule, accent);
        let first: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
        write(ui, face, &first, TextStyle::new(15.0).weight(Weight::Bold), Color::WHITE, 0.5);
        let text = self.turn(area, rect(area.min.x + 46.0, area.min.y, 260.0, area.height()));
        self.write(ui, text, &name, TextStyle::new(14.0).weight(Weight::Bold), color);
        for (index, icon) in [icons::POWER, icons::GEAR].into_iter().enumerate() {
            let place = rect(area.max.x - 40.0 - 44.0 * index as f32, area.min.y + 1.0, 40.0, 40.0);
            let place = self.turn(area, place);
            let r = spot(ui, ("foot", index), place, false);
            ui.painter().icon(place.center(), 19.0, icon, color);
            if r.clicked && index == 0 {
                self.ending = true;
            } else if r.clicked {
                self.toggle(View::Quick);
            }
        }
    }

    fn quick(&mut self, ui: &mut Ui) {
        let area = ui.area();
        let (color, line) = (ui.surface.text(), ui.surface.separator());
        let on = |on: bool| if on { Word::On } else { Word::Off };
        let connected = if self.network.is_some() { Word::Connected } else { Word::NotConnected };
        let power = Power::ALL.iter().find(|(power, ..)| Some(*power) == self.power);
        let tiles = [
            (self.network_icon(), Word::Network, self.say(connected), self.network.is_some()),
            (
                if self.bluetooth == Some(true) { icons::BLUETOOTH } else { icons::BLUETOOTH_OFF },
                Word::Bluetooth,
                self.say(self.bluetooth.map_or(Word::Missing, on)),
                self.bluetooth == Some(true),
            ),
            (
                icons::BOLT,
                Word::Power,
                self.say(power.map_or(Word::Missing, |(.., word)| *word)),
                self.power.is_some_and(|power| power != Power::Balanced),
            ),
            (icons::TRANSLATE, Word::Language, self.language.name(), self.choosing),
        ];
        let width = (area.width() - 8.0) / 2.0;
        for (index, (icon, name, state, on)) in tiles.into_iter().enumerate() {
            let corner = area.min + vec2((width + 8.0) * (index % 2) as f32, 60.0 * (index / 2) as f32);
            let place = self.turn(area, rect(corner.x, corner.y, width, 52.0));
            let (r, color) = tile(ui, ("tile", index), place, on);
            let sign = self.turn(place, rect(place.min.x + 12.0, place.min.y, 18.0, 52.0));
            ui.painter().icon(sign.center(), 18.0, icon, color);
            let text = |top: f32| rect(place.min.x + 42.0, place.min.y + top, width - 50.0, 19.0);
            let bold = TextStyle::new(13.5).weight(Weight::Bold).max_lines(1);
            self.write(ui, self.turn(place, text(7.0)), self.say(name), bold, color);
            let small = TextStyle::new(12.0).max_lines(1);
            self.write(ui, self.turn(place, text(26.0)), state, small, color);
            if r.clicked {
                self.press(index);
            }
        }

        let buttons = [
            (icons::MOON, Word::DarkMode, self.dark),
            (icons::SUNSET, Word::NightLight, self.warm),
            (icons::HEART_PULSE, Word::Health, false),
            (icons::CAMERA, Word::Screenshot, false),
            (icons::RECORD, if self.recording { Word::StopRecording } else { Word::Record }, self.recording),
            (icons::SCAN, Word::CopyText, false),
        ];
        let top = area.min.y + 122.0;
        let width = (area.width() - 16.0) / 3.0;
        for (index, (icon, name, on)) in buttons.into_iter().enumerate() {
            let corner = vec2((width + 8.0) * (index % 3) as f32, 66.0 * (index / 3) as f32);
            let place = self.turn(area, rect(area.min.x + corner.x, top + corner.y, width, 58.0));
            let (r, color) = tile(ui, ("button", index), place, on);
            ui.painter().icon(vec2(place.center().x, place.min.y + 20.0), 19.0, icon, color);
            let text = rect(place.min.x + 4.0, place.min.y + 34.0, width - 8.0, 18.0);
            write(ui, text, self.say(name), TextStyle::new(12.0).max_lines(1), color, 0.5);
            if r.clicked {
                self.press_button(index);
            }
        }

        let mut top = top + 136.0;
        let sign = self.turn(area, rect(area.min.x, top, 36.0, 36.0));
        let r = spot(ui, "sound", sign, false);
        ui.painter().icon(sign.center(), 19.0, self.volume_icon(), color);
        if r.clicked {
            self.open = None;
            run(&["pavucontrol"]);
        }
        let place = self.turn(area, rect(area.min.x + 44.0, top + 2.0, area.width() - 48.0, 32.0));
        let (before, label) = (self.volume, self.say(Word::Volume));
        ui.at(Id::new("slider"), place, |ui| ui.add(Slider::new(label, &mut self.volume, 0.0..=1.0)));
        if self.volume != before {
            let level = format!("{:.2}", self.volume);
            run(&["wpctl", "set-volume", "@DEFAULT_AUDIO_SINK@", &level]);
        }
        if let Some(before) = self.brightness {
            top += 44.0;
            let sign = self.turn(area, rect(area.min.x, top, 36.0, 36.0));
            ui.painter().icon(sign.center(), 19.0, icons::SUN, color);
            let place = self.turn(area, rect(area.min.x + 44.0, top + 2.0, area.width() - 48.0, 32.0));
            let (mut level, label) = (before, self.say(Word::Brightness));
            // A black screen would hide the way back.
            ui.at(Id::new("brightness"), place, |ui| ui.add(Slider::new(label, &mut level, 0.05..=1.0)));
            if level != before {
                self.brightness = Some(level);
                run(&["brightnessctl", "--quiet", "set", &format!("{:.0}%", level * 100.0)]);
            }
        }

        let top = top + 48.0;
        ui.painter().line(vec2(area.min.x, top), vec2(area.max.x, top), 1.0, line);
        let rest = Rect::from_min_max(vec2(area.min.x, top + 10.0), area.max);
        if self.choosing {
            self.languages(ui, rest);
        } else if rest.height() > 210.0 {
            // On a low screen the calendar has no room.
            self.month(ui, rest);
        }
    }

    fn press(&mut self, tile: usize) {
        match tile {
            0 | 1 => {
                self.open = None;
                run(if tile == 0 { &["nm-connection-editor"] } else { &["blueman-manager"] });
            }
            2 => {
                // Not every computer has all three.
                let there = powers();
                let now = there.iter().position(|power| Some(*power) == self.power);
                let Some(next) = now.map(|now| there[(now + 1) % there.len()]) else { return };
                let name =
                    Power::ALL.iter().find(|(power, ..)| *power == next).map_or("", |(_, name, _)| name);
                if ask_system(&["set-property"], POWER, &["ActiveProfile", "s", name]).is_some() {
                    self.power = Some(next);
                }
            }
            _ => self.choosing = !self.choosing,
        }
    }

    fn press_button(&mut self, button: usize) {
        let tool: &[&str] = match button {
            0 => {
                self.dark = !self.dark;
                return look::tell_programs(self.dark);
            }
            1 => {
                self.warm = !self.warm;
                // It keeps the color for as long as it runs.
                return run(if self.warm {
                    &["gammastep", "-P", "-O", "3800"]
                } else {
                    &["pkill", "-x", "gammastep"]
                });
            }
            2 => &["undora", "doctor", "--window"],
            3 => &["undora", "picture"],
            4 => &["undora", "record"],
            _ => &["undora", "copy-text"],
        };
        self.open = None;
        run(tool);
    }

    fn languages(&mut self, ui: &mut Ui, area: Rect) {
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let note = rect(area.min.x, area.max.y - 34.0, area.width(), 34.0);
        self.write(ui, note, self.say(Word::AfterLogin), TextStyle::new(12.0).max_lines(2), quiet);
        let list = Rect::from_min_max(area.min, vec2(area.max.x, note.min.y - 6.0));
        let mut chosen = None;
        ui.at(Id::new("languages"), list, |ui| {
            Scroll::vertical().height(list.height()).show(ui, |ui| {
                let rows = LANGUAGES.len().div_ceil(2);
                let place = ui.allocate(vec2(ui.available_width(), 36.0 * rows as f32));
                let width = place.width() / 2.0;
                for (index, (_, name)) in LANGUAGES.into_iter().enumerate() {
                    let corner = place.min + vec2(width * (index % 2) as f32, 36.0 * (index / 2) as f32);
                    let place = self.turn(place, rect(corner.x, corner.y, width - 4.0, 34.0));
                    let r = spot(ui, ("language", index), place, false);
                    if index == self.language.index {
                        ui.painter().fill(place, 10.0, look::tint(self.dark));
                    }
                    let text = rect(place.min.x + 12.0, place.min.y, width - 20.0, 34.0);
                    self.write(ui, text, name, TextStyle::new(13.5).max_lines(1), color);
                    if r.clicked {
                        chosen = Some(index);
                    }
                }
            });
        });
        if let Some(index) = chosen {
            self.language = Language::new(index);
            self.apps = apps::installed(&self.language);
            remember_language(self.language.locale());
            // Chinese, Japanese and Korean need more than a keyboard.
            run(&["undora", "input", &self.language.locale()[..2]]);
        }
    }

    fn month(&mut self, ui: &mut Ui, area: Rect) {
        let now = Now::read();
        let (year, month) = now.month_after(self.turned);
        let (first, days) = month_shape(year, month);
        let color = ui.surface.text();
        let title = self.turn(area, rect(area.min.x + 6.0, area.min.y, area.width() - 90.0, 32.0));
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

        const LINE: f32 = 30.0;
        let width = area.width() / 7.0;
        let cell = |column: usize, line: usize| {
            let corner = vec2(column as f32 * width, 36.0 + line as f32 * LINE);
            rect(area.min.x + corner.x, area.min.y + corner.y, width, LINE)
        };
        let (quiet, accent) = (ui.surface.secondary(), ui.ctx.theme.accent);
        let start = self.language.first_day;
        for column in 0..7 {
            let place = self.turn(area, cell(column, 0));
            write(ui, place, self.language.day(start + column), TextStyle::new(12.0), quiet, 0.5);
        }
        for day in 1..=days {
            let index = (first + 7 - start) % 7 + day as usize - 1;
            let place = self.turn(area, cell(index % 7, 1 + index / 7));
            let today = day == now.day && self.turned == 0;
            if today {
                let mark = Rect::from_center_size(place.center(), Vec2::splat(28.0));
                ui.painter().fill(mark, Corners::Capsule, accent);
            }
            let color = if today { Color::WHITE } else { color };
            write(ui, place, &day.to_string(), TextStyle::new(13.0), color, 0.5);
        }
    }
}

/// Whether a cable or a radio is connected.
fn network() -> Option<Network> {
    let cards = Path::new("/sys/class/net").read_dir().ok()?.flatten().map(|card| card.path());
    let mut on = cards.filter(|card| {
        card.join("device").exists()
            && std::fs::read_to_string(card.join("operstate")).is_ok_and(|state| state.trim() == "up")
    });
    let card = on.next()?;
    Some(if card.join("wireless").exists() { Network::Wireless } else { Network::Cable })
}

/// How full the battery is, in percent, and whether it is being charged.
fn battery() -> Option<(u32, bool)> {
    let supplies = Path::new("/sys/class/power_supply").read_dir().ok()?.flatten();
    supplies.map(|supply| supply.path()).find_map(|supply| {
        let read = |name: &str| std::fs::read_to_string(supply.join(name)).ok();
        // A mouse has a battery too; only that of the computer has no scope.
        let of_computer = read("type")?.trim() == "Battery" && read("scope").is_none();
        let level = read("capacity").filter(|_| of_computer)?.trim().parse().ok()?;
        Some((level, read("status")?.trim() == "Charging"))
    })
}

/// Once when the battery falls to a tenth, and not again while it falls further.
fn is_warning_due(before: Option<(u32, bool)>, now: Option<(u32, bool)>) -> bool {
    let is_low = |state: Option<(u32, bool)>| state.is_some_and(|(level, charging)| level <= 10 && !charging);
    is_low(now) && !is_low(before)
}

const POWER: [&str; 3] =
    ["net.hadess.PowerProfiles", "/net/hadess/PowerProfiles", "net.hadess.PowerProfiles"];

/// Asks a service of the system: its name, its object and its interface.
fn ask_system(verb: &[&str], service: [&str; 3], words: &[&str]) -> Option<String> {
    let mut command = std::process::Command::new("busctl");
    command.args(["--system", "--timeout=1"]).args(verb).args(service).args(words);
    let output = command.output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn power() -> Option<Power> {
    let answer = ask_system(&["get-property"], POWER, &["ActiveProfile"])?;
    Power::ALL.iter().find(|(_, name, _)| answer.contains(&format!("\"{name}\""))).map(|(power, ..)| *power)
}

/// The profiles that this computer has.
fn powers() -> Vec<Power> {
    let answer = ask_system(&["get-property"], POWER, &["Profiles"]).unwrap_or_default();
    Power::ALL
        .iter()
        .filter(|(_, name, _)| answer.contains(&format!("\"{name}\"")))
        .map(|(power, ..)| *power)
        .collect()
}

fn bluetooth() -> Option<bool> {
    // Without an adapter nobody starts the service.
    Path::new("/sys/class/bluetooth").read_dir().ok()?.next()?.ok()?;
    let service = ["org.bluez", "/org/bluez/hci0", "org.bluez.Adapter1"];
    ask_system(&["get-property"], service, &["Powered"]).map(|answer| answer == "b true")
}

fn brightness() -> Option<f32> {
    let light = Path::new("/sys/class/backlight").read_dir().ok()?.next()?.ok()?.path();
    let read = |name: &str| std::fs::read_to_string(light.join(name)).ok()?.trim().parse::<f32>().ok();
    Some(read("brightness")? / read("max_brightness")?.max(1.0))
}

fn is_running(name: &str) -> bool {
    std::process::Command::new("pgrep")
        .args(["-x", name])
        .output()
        .is_ok_and(|output| output.status.success())
}

/// `undora record` leaves this file for as long as it records.
fn is_recording() -> bool {
    std::env::var_os("XDG_RUNTIME_DIR")
        .is_some_and(|folder| Path::new(&folder).join("undora-recording").exists())
}

pub fn run(words: &[&str]) {
    apps::start(&words.iter().map(|word| word.to_string()).collect::<Vec<_>>());
}

/// The volume, from `Volume: 0.40 [MUTED]`.
fn volume() -> Option<f32> {
    let output = std::process::Command::new("wpctl").args(["get-volume", "@DEFAULT_AUDIO_SINK@"]).output();
    String::from_utf8_lossy(&output.ok()?.stdout).split_whitespace().nth(1)?.parse().ok()
}

/// Programs speak the new language after the next login.
fn remember_language(locale: &str) {
    let Some(home) = std::env::var_os("HOME") else { return };
    let folder = Path::new(&home).join(".config/undora");
    if let Err(error) = std::fs::create_dir_all(&folder)
        .and_then(|()| std::fs::write(folder.join("language"), format!("{locale}\n")))
    {
        eprintln!("the language was not kept: {error}");
    }
}

/// A place that can be clicked, and shows when the pointer is over it.
pub fn spot(ui: &mut Ui, name: impl std::hash::Hash, place: Rect, on: bool) -> Response {
    let id = ui.name(name);
    let r = ui.interact(id, place, Sense::Click);
    let strength = if on || r.held {
        1.0
    } else if r.hovered {
        0.7
    } else {
        0.0
    };
    let strength = ui.ctx.animate(id.with("light"), strength, Motion::SMOOTH);
    let color = ui.surface.fill().fade(strength);
    ui.painter().fill(place, 12.0, color);
    ui.focusable(&r);
    ui.focus_ring(id, place, 12.0);
    r
}

/// A button of the panel, and the color of what stands on it. It has the accent when it is on.
fn tile(ui: &mut Ui, name: impl std::hash::Hash, place: Rect, on: bool) -> (Response, Color) {
    let r = spot(ui, name, place, true);
    if !on {
        return (r, ui.surface.text());
    }
    let accent = ui.ctx.theme.accent;
    ui.painter().fill(place, 12.0, accent);
    (r, Color::WHITE)
}

fn show_icon(ui: &mut Ui, place: Rect, app: &App) {
    if let Some(icon) = app.icon.as_deref().and_then(|path| picture(ui, path)) {
        ui.painter().image(place, 0.0, icon);
    }
}

/// A picture from a file. It is read once for each view, because each has its own memory.
pub fn picture(ui: &mut Ui, path: &Path) -> Option<ImageId> {
    let id = Id::new("picture").with(path);
    if let Some(known) = ui.ctx.get::<Option<Option<ImageId>>>(id) {
        return known;
    }
    let picture = match read_png(path) {
        Ok((width, height, pixels)) => ui.ctx.add_image(width, height, pixels),
        Err(error) => {
            eprintln!("{}: {error}", path.display());
            None
        }
    };
    ui.ctx.set(id, Some(picture));
    picture
}

/// Text in the middle of a place: `side` is 0 at the left, 0.5 in the middle and 1 at the right.
pub fn write(ui: &mut Ui, place: Rect, text: &str, style: TextStyle, color: Color, side: f32) {
    // Without a width first: a line that is read from the right would stand at its end.
    let mut layout = ui.ctx.text.layout(text, &style, None);
    if layout.size.x > place.width() {
        layout = ui.ctx.text.layout(text, &style, Some(place.width()));
    }
    let free = place.size() - layout.size;
    ui.painter().text(place.min + vec2(free.x * side, free.y * 0.5), &layout, color);
}

/// The drawing of the wallpaper as large as the screen and a little more on one side, of which
/// the middle is taken. The bytes of a pixel are blue, green, red and one that means nothing.
pub fn wallpaper(dark: bool, (width, height): (u32, u32)) -> Option<Vec<u8>> {
    let file = format!("/usr/share/backgrounds/undora/undora-{}.svg", if dark { "dark" } else { "light" });
    let scale = (f64::from(width) / 2560.0).max(f64::from(height) / 1440.0);
    let sides = [2560.0, 1440.0].map(|side: f64| (side * scale).ceil().to_string());
    let words = ["--width", &sides[0], "--height", &sides[1], &file];
    let output = std::process::Command::new("rsvg-convert").args(words).output();
    let drawn = output.map_err(Into::into).and_then(|output| decode_png(std::io::Cursor::new(output.stdout)));
    let (wide, high, pixels) = drawn.map_err(|error| eprintln!("{file}: {error}")).ok()?;
    let (left, top) = (wide.checked_sub(width)? as usize / 2, high.checked_sub(height)? as usize / 2);
    let mut cut = Vec::with_capacity(width as usize * height as usize * 4);
    for row in pixels.chunks_exact(wide as usize * 4).skip(top).take(height as usize) {
        for &[red, green, blue, _] in &row.as_chunks::<4>().0[left..left + width as usize] {
            cut.extend([blue, green, red, 255]);
        }
    }
    Some(cut)
}

fn read_png(path: &Path) -> Result<(u32, u32, Vec<u8>), Box<dyn std::error::Error>> {
    decode_png(std::io::BufReader::new(std::fs::File::open(path)?))
}

fn decode_png(
    source: impl std::io::BufRead + std::io::Seek,
) -> Result<(u32, u32, Vec<u8>), Box<dyn std::error::Error>> {
    let mut decoder = png::Decoder::new(source);
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info()?;
    let mut pixels = vec![0; reader.output_buffer_size().ok_or("the picture is too large")?];
    let info = reader.next_frame(&mut pixels)?;
    pixels.truncate(info.buffer_size());
    match info.color_type {
        png::ColorType::Rgba => {}
        png::ColorType::GrayscaleAlpha => {
            pixels =
                pixels.as_chunks().0.iter().flat_map(|&[gray, alpha]| [gray, gray, gray, alpha]).collect();
        }
        other => return Err(format!("the picture has the colors {other:?}").into()),
    }
    Ok((info.width, info.height, pixels))
}

pub struct Now {
    year: i64,
    month: u32,
    day: u32,
    weekday: usize,
    minutes: u32,
    second: u32,
}

impl Now {
    pub fn read() -> Self {
        let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs() as i64);
        Self::at(seconds + offset())
    }

    /// From seconds since 1970 in local time.
    fn at(seconds: i64) -> Self {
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

    pub fn date(&self, language: &Language) -> String {
        language.date(self.year, self.month, self.day, self.weekday)
    }

    /// How long this minute still lasts.
    pub fn rest(&self) -> Duration {
        Duration::from_secs(u64::from(60 - self.second))
    }

    pub fn time(&self) -> String {
        format!("{:02}:{:02}", self.minutes / 60, self.minutes % 60)
    }

    /// The year and the month that come so many months later.
    fn month_after(&self, months: i64) -> (i64, u32) {
        let all = self.year * 12 + i64::from(self.month) - 1 + months;
        (all.div_euclid(12), all.rem_euclid(12) as u32 + 1)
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

/// Seconds between local time and UTC, which `date` knows from the time zone. It is asked
/// again every hour, for places with summer time.
fn offset() -> i64 {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static KNOWN: Mutex<Option<(Instant, i64)>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap_or_else(|error| error.into_inner());
    if let Some((_, offset)) = known.filter(|(at, _)| at.elapsed() < Duration::from_secs(3600)) {
        return offset;
    }
    let zone = std::process::Command::new("date").arg("+%z").output();
    let zone =
        zone.map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string()).unwrap_or_default();
    let offset = parse_offset(&zone).unwrap_or(0);
    *known = Some((Instant::now(), offset));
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

pub fn theme(shell: &Shell) -> Theme {
    look::theme(shell.dark)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_right() {
        let now = Now::at(1_798_239_000); // 2026-12-25 22:50:00
        let day = |now: &Now| (now.year, now.month, now.day, now.weekday);
        assert_eq!((now.time().as_str(), day(&now)), ("22:50", (2026, 12, 25, 4)));
        assert_eq!(day(&Now::at(951_782_400)), (2000, 2, 29, 1));
        assert_eq!(day(&Now::at(0)), (1970, 1, 1, 3));
        assert_eq!([now.month_after(1), now.month_after(-12)], [(2027, 1), (2025, 12)]);
    }

    #[test]
    fn months_start_on_the_right_day() {
        assert_eq!(month_shape(2026, 12), (1, 31));
        assert_eq!(month_shape(2000, 2), (1, 29));
        assert_eq!(month_shape(1970, 1), (3, 31));
        assert_eq!([month_shape(1900, 2).1, month_shape(2027, 2).1], [28, 28]);
    }

    #[test]
    fn a_low_battery_is_told_once() {
        assert!(is_warning_due(Some((11, false)), Some((10, false))));
        assert!(is_warning_due(Some((8, true)), Some((8, false))));
        assert!(!is_warning_due(Some((10, false)), Some((9, false))));
        assert!(!is_warning_due(Some((11, true)), Some((10, true))));
        assert!(!is_warning_due(None, None));
    }

    #[test]
    fn time_zones_are_read() {
        assert_eq!(parse_offset("+0700"), Some(25_200));
        assert_eq!(parse_offset("-0330"), Some(-12_600));
        assert_eq!(parse_offset(""), None);
    }
}
