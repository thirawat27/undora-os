//! What the desktop shows and does. `wayland.rs` puts each view on the screen.

use crate::apps::{self, App, Group};
use crate::dates::{self, Date};
use crate::find::{self, Files};
use crate::login::Login;
use crate::look;
use crate::style::{self, Style};
use crate::units;
use crate::words::{LANGUAGES, Language, Word};
use alovira::icons;
use alovira::prelude::*;
use std::borrow::Cow;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

mod ai;
pub mod changes;
mod choices;
pub mod level;
mod motion;
mod nest;
mod overview;
mod peek;
pub mod settings;
mod sky;
mod stage;
mod timer;

use motion::{lively, presence};
pub use overview::Space;
pub use peek::Peek;
pub use settings::is_still;
pub use stage::send_messages_to;

/// Space around everything that floats, in which its shadow falls.
pub const MARGIN: f32 = 10.0;
const BAR_HEIGHT: f32 = 56.0;
/// What the windows leave free for the bar: it and the space below it.
pub const BAR_ZONE: f32 = BAR_HEIGHT + MARGIN;
const BUTTON: f32 = 44.0;
const ROW: f32 = 48.0;
/// Where the battery stands at the end of the bar, behind the network and the sound.
const BATTERY: f32 = 68.0;
/// Between the last of these signs and the clock, with a line in the middle.
const BESIDE_CLOCK: f32 = 25.0;
/// How often the battery is read, where there is one.
const BATTERY_TIME: Duration = Duration::from_secs(5);
/// Programs that are on the bar until the person chooses others, if they are installed.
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
    /// The time, large, on the desktop.
    Clock,
    Bar,
    Start,
    Quick,
    /// What a program on the bar offers.
    Choices,
    /// The picture of a window, while the pointer rests on it on the bar.
    Peek,
    /// All windows, and the workspaces.
    Overview,
    Settings,
    /// How loud or how bright it is, for a moment.
    Level,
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
    /// Whether it is put away on the bar.
    pub hidden: bool,
    /// The numbers of the screens on which it is.
    pub screens: Vec<u32>,
}

/// How a window looks, made small: 8 bit RGBA.
pub struct Picture {
    pub size: (u32, u32),
    pub pixels: Rc<Vec<u8>>,
    /// Changes with every new picture of the window.
    pub turn: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Size {
    Own,
    Maximized,
    Full,
}

/// What the desktop wants from the compositor.
#[derive(Clone, Copy, Debug)]
pub enum Wish {
    Activate(u32),
    Minimize(u32),
    Close(u32),
    Size(u32, Size),
    /// Goes to a workspace: the number of its screen, or 0 for all, and its own.
    Go(u32, u32),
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
    pub spaces: Vec<Space>,
    /// The screen that others look at, which the desktop leaves to the windows.
    pub stage: Option<u32>,
    /// Whether its picture stands still.
    pub frozen: bool,
    /// The programs that are always on the bar.
    pins: Vec<String>,
    choices: Option<choices::Choices>,
    /// Whether the compositor gives pictures of the windows, and those that there are.
    pub has_pictures: bool,
    pub pictures: HashMap<u32, Picture>,
    pub peek: Option<Peek>,
    /// Whether the person wants nothing to move.
    pub still: bool,
    /// The programs whose last window was closed, the newest first.
    ashes: Vec<App>,
    /// Programs that belong together, by their identifiers.
    nests: Vec<Vec<String>>,
    timer: Option<timer::Timer>,
    /// When a timer has ended, for a moment of joy.
    cheer: Option<std::time::Instant>,
    /// The minute of the day that the sky of the wallpaper shows, or that of noon.
    pub sky: Option<u32>,
    /// Where the sound and the programs are on the bar, for the wheel of the mouse.
    sound_place: Rect,
    places: HashMap<u32, Vec<(Rect, App)>>,
    /// The screen whose bar is drawn or used now.
    pub here: u32,
    /// How far the wheel has turned since the last step.
    turned_by: f32,
    /// The programs that start, and since when.
    starting: Vec<(String, std::time::Instant)>,
    /// Whether the choices belong to another place now.
    pub moved: bool,
    pub level: Option<level::Level>,
    /// What is typed in the start menu.
    search: String,
    files: Files,
    /// The program of the start menu that shows what else it offers.
    asked: Option<App>,
    shelf: Shelf,
    /// Whether the start menu asks how to end.
    ending: bool,
    /// Whether the panel lists the languages in place of the calendar.
    choosing: bool,
    /// Whether the panel lists the messages in place of the calendar.
    reading: bool,
    messages: Vec<Message>,
    /// Whether messages wait there without showing up.
    quiet: bool,
    /// The month in the panel, counted from this one.
    turned: i64,
    volume: f32,
    muted: bool,
    /// Whether the computer is connected, by a cable or a radio.
    connected: bool,
    battery: Option<(u32, bool)>,
    /// How bright the screen is, if the computer can change that.
    brightness: Option<f32>,
    /// Whether it is on, if there is one.
    bluetooth: Option<bool>,
    power: Option<Power>,
    /// Whether a low battery has changed that, and what it was before.
    saved_power: Option<Power>,
    settings: settings::Settings,
    /// What an open list of the settings offers.
    choices_now: Vec<settings::Choice>,
    /// When something of the settings is handed over.
    settings_due: Option<std::time::Instant>,
    pub style: Style,
    /// Whether it was evening when that was last looked at.
    evening: Option<bool>,
    /// When the picture of the wallpaper came, for the next one.
    changed: Option<std::time::Instant>,
    /// How often the picture of the wallpaper has changed.
    pub paper: u32,
    /// Whether the wallpaper is bright where the large clock stands.
    pub bright: bool,
    /// Whether everything has to stand out more.
    pub contrast: bool,
    /// Whether the programs share the computer by themselves.
    smart: bool,
    sharing: crate::resources::Sharing,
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

impl Shell {
    pub fn new() -> Self {
        let language = Language::of_session();
        let mut shell = Self {
            apps: apps::installed(&language),
            language,
            dark: look::is_dark(),
            pins: choices::pins(),
            still: settings::is_still(),
            smart: settings::is_smart(),
            contrast: settings::is_strong(),
            style: Style::read(),
            timer: timer::kept_timer(),
            nests: nest::kept_nests(),
            connected: is_connected(),
            battery: battery(),
            ..Default::default()
        };
        shell.follow_calendar();
        shell
    }

    /// What every view shows. After a change all of them are drawn again.
    pub fn state(&self) -> (Option<View>, bool, usize) {
        (self.open, self.dark, self.language.index)
    }

    /// All that the large clock looks like now.
    pub fn face(&self) -> Face {
        let (now, style) = (Now::read(), &self.style);
        let look = [style.clock, style.half_days, style.outline, self.bright, style.since_christ];
        (self.language.index, [style.font.clone(), style.date.clone()], look, now.day, now.minutes)
    }

    /// The size of a view on a screen, with its margin. 0 is as large as the screen.
    pub fn size(&self, view: View) -> (u32, u32) {
        let (width, height) = match view {
            View::Wallpaper | View::Login | View::Overview => return (0, 0),
            // It is there before the size of the screen is known, and fits on every one.
            View::Clock => return ((400.0 + 2.0 * MARGIN) as u32, (112.0 + 2.0 * MARGIN) as u32),
            View::Bar => return (0, (BAR_HEIGHT + 2.0 * MARGIN) as u32),
            View::Start => (620.0, 500.0),
            View::Quick => (372.0, if self.brightness.is_some() { 670.0 } else { 626.0 }),
            View::Card => (420.0, 520.0),
            View::Choices => self.choices_size(),
            View::Peek => (Self::PEEK.0 + 20.0, Self::PEEK.1 + 20.0),
            View::Settings => (920.0, 620.0),
            View::Level => (300.0, 52.0),
        };
        let fit = |wanted: f32, most: f32| (wanted + 2.0 * MARGIN).min(most.max(200.0)) as u32;
        let (most, high) = self.screen;
        (fit(width, most as f32), fit(height, high as f32 - BAR_ZONE))
    }

    /// Whether every screen has workspaces of its own, and there is more than one.
    fn is_apart(&self) -> bool {
        let first = self.spaces.first().map_or(0, |space| space.screen);
        first != 0 && self.spaces.iter().any(|space| space.screen != first)
    }

    /// The workspaces of this screen.
    fn spaces_here(&self) -> impl Iterator<Item = &Space> {
        self.spaces.iter().filter(|space| space.screen == 0 || space.screen == self.here)
    }

    /// The windows that belong to this screen. One that is nowhere can be reached from all.
    fn windows_here(&self) -> impl Iterator<Item = &Window> {
        let all = !self.is_apart();
        self.windows.iter().filter(move |window| {
            all || window.screens.is_empty() || window.screens.contains(&self.here)
                // The stage has no bar of its own.
                || self.stage.is_some_and(|stage| window.screens.contains(&stage))
        })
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

    /// The program to which a window belongs.
    fn app_of(&self, window: &Window) -> App {
        let owner = self.apps.iter().find(|app| app.owns(&window.app));
        let app = owner.or_else(|| self.apps.iter().find(|app| app.runs_as(&window.app))).cloned();
        app.unwrap_or_else(|| App::unknown(&window.app, &window.title))
    }

    /// The programs with these names that are installed.
    fn known<'a, S: AsRef<str>>(&'a self, names: &'a [S]) -> impl Iterator<Item = &'a App> {
        names.iter().filter_map(|id| self.apps.iter().find(|app| app.id == id.as_ref()))
    }

    /// Behind what is chosen.
    pub fn tint(&self) -> Color {
        self.style.tint(self.dark)
    }

    /// Divides the computer between the programs anew.
    pub fn share(&mut self) {
        let apps = &self.apps;
        let owner = |window: &Window| {
            let known = apps.iter().find(|app| app.owns(&window.app));
            known.or_else(|| apps.iter().find(|app| app.runs_as(&window.app)))
        };
        self.sharing.follow(self.smart, &self.windows, owner);
    }

    /// Ours if there is something wrong with the picture of the person.
    pub fn wallpaper(&self, size: (u32, u32)) -> Option<Vec<u8>> {
        let own = self.style.picture.as_deref();
        let (dark, style) = (self.dark, &self.style);
        let mut pixels = match (own, style.ground) {
            (None, Some(color)) => plain(color, size),
            _ => own
                .and_then(|picture| draw_wallpaper(dark, None, Some((picture, style)), size))
                .or_else(|| draw_wallpaper(dark, self.sky, None, size))?,
        };
        if style.dim > 0 {
            pixels.iter_mut().for_each(|part| *part = (u32::from(*part) * (100 - style.dim) / 100) as u8);
        }
        Some(pixels)
    }

    /// The next picture of the folder, and what the evening brings. The bar asks every minute.
    fn follow_time(&mut self, minutes: u32) {
        let due = Duration::from_secs(u64::from(self.style.change) * 60);
        let since = self.changed.get_or_insert_with(std::time::Instant::now);
        if !due.is_zero() && since.elapsed() >= due {
            self.changed = None;
            if let Some(next) = self.style.picture.as_deref().and_then(style::after) {
                self.set_picture(&next.to_string_lossy());
            }
        }
        let evening = is_evening(minutes);
        if self.evening.replace(evening) != Some(evening) {
            crate::system::delete_old_trash();
            if self.style.warm_evening {
                self.set_warm(evening);
            }
            if self.style.dark_evening && self.dark != evening {
                self.press_button(0);
            }
        }
    }

    /// The light of the night. It keeps its color for as long as its program runs.
    fn set_warm(&mut self, on: bool) {
        self.warm = on;
        let words = if on { "pkill -x gammastep; exec gammastep -P -O \"$0\"" } else { "pkill -x gammastep" };
        run(&["sh", "-c", words, &self.style.warmth.to_string()]);
    }

    pub fn set_picture(&mut self, path: &str) {
        self.style.picture = Some(PathBuf::from(path)).filter(|path| path.is_absolute());
        self.style.keep();
        self.paper += 1;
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

    /// `there` is 1 when the view has fully come.
    fn view(&mut self, view: View, ui: &mut Ui, there: f32) {
        let screen = ui.ctx.screen();
        let place = screen.shrink(MARGIN);
        // A little rounder than the windows, which are smaller at their edge.
        let corners = self.style.corners as f32 * 4.0 / 3.0;
        let panel = |name: &str| Panel::new(name, place).corners(corners);
        match view {
            // The compositor draws it from memory.
            View::Wallpaper => {}
            View::Clock if self.style.clock => self.clock(ui),
            View::Clock => {}
            View::Bar => _ = panel("bar").padding((8.0, 6.0)).show(ui, |ui| self.bar(ui)),
            View::Start => _ = panel("start").padding(16.0).show(ui, |ui| self.start(ui)),
            View::Quick => _ = panel("quick").padding(16.0).show(ui, |ui| self.quick(ui)),
            View::Card => _ = panel("card").padding(24.0).show(ui, |ui| self.card(ui)),
            View::Login => self.log_in(ui),
            View::Choices => _ = panel("choices").padding(8.0).show(ui, |ui| self.show_choices(ui)),
            View::Peek => _ = panel("peek").padding(10.0).show(ui, |ui| self.show_peek(ui)),
            View::Overview => self.overview(ui, there),
            View::Settings => _ = panel("settings").padding(20.0).show(ui, |ui| self.settings(ui)),
            View::Level => _ = panel("level").padding((18.0, 8.0)).show(ui, |ui| self.level(ui)),
        }
    }

    fn bar(&mut self, ui: &mut Ui) {
        let before = self.battery;
        (self.connected, self.battery) = (is_connected(), battery());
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

        // A quarter of an hour at a time: nobody sees the step.
        self.sky = (!self.still).then(|| Now::read().minutes / 15 * 15);
        self.follow_time(Now::read().minutes);
        let area = ui.area();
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
        let free = area.width() - 114.0 - status - counting - staging - trusting;
        shown.truncate((free / 48.0).max(1.0) as usize);
        let mut style = TextStyle::new(13.5);
        style.max_lines = 1;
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
            let key = ("app", &app.id, window.as_ref().map(|window| window.number));
            let id = ui.name(key);
            // What is there makes room when a window comes or goes.
            let start = if self.still { left } else { ui.ctx.animate(id.with("left"), left, Motion::SMOOTH) };
            let place = self.turn(area, at(start, BUTTON + name));
            left += 48.0 + name;
            places.push((place, app.clone()));
            let active = window.as_ref().is_some_and(|window| window.active);
            let r = spot(ui, key, place, active);
            let inner = rect(place.min.x + 7.0, place.min.y + 7.0, 30.0, 30.0);
            let inner = lively(ui, &r, self.turn(place, inner));
            let up = self.jump(ui, id, app, window.is_some());
            let there = presence(ui, id.with("there"), true, self.still);
            let inner =
                Rect::from_center_size(inner.center() - vec2(0.0, up), inner.size() * (0.5 + 0.5 * there));
            ui.faded(there.clamp(0.0, 1.0), |ui| show_icon(ui, inner, app));
            let middle = MARGIN + 8.0 + place.center().x - area.min.x;
            if let Some(window) = window
                && r.hovered
                && !r.held
            {
                pointed = Some((window.number, middle));
            }
            if let Some(window) = window {
                if name > 0.0 {
                    let text = rect(place.min.x + BUTTON, place.min.y, name - 10.0, BUTTON - 2.0);
                    let color = ui.surface.text();
                    self.write(ui, self.turn(place, text), name_of(window, app), style, color);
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
                self.offer(app, window.as_ref(), middle);
            }
        }
        self.places.insert(self.here, places);
        self.point_at(ui, pointed);

        let timer = rect(area.max.x - status - counting, area.min.y, counting - 4.0, BUTTON);
        self.show_timer(ui, self.turn(area, timer));
        if self.stage.is_some() {
            let place = rect(timer.min.x - staging, area.min.y, staging - 4.0, BUTTON);
            self.show_stage(ui, self.turn(area, place));
        }
        if trusting > 0.0 {
            let place = rect(timer.min.x - staging - trusting, area.min.y, trusting - 4.0, BUTTON);
            self.show_ai(ui, self.turn(area, place), task.as_ref());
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

    /// The time and the date on a bar of this width. A small screen needs the room for programs.
    fn bar_clock(&self, width: f32) -> (String, String) {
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
    fn width_of_status(&self, ui: &mut Ui, (time, date): &(String, String)) -> f32 {
        let widths = [(time, bar_time_style()), (date, TextStyle::new(12.0).max_lines(1))]
            .map(|(text, style)| width_of(ui, text, &style, 400.0));
        self.end_of_signs(ui) + BESIDE_CLOCK + widths[0].max(widths[1]) + 12.0
    }

    /// The end of the bar: the network, the sound, the battery and the clock. Tells where the sound is.
    fn show_status(&self, ui: &mut Ui, status: Rect, (time, date): &(String, String)) -> Rect {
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

    /// What the person has chosen for the calendar, over what is usual in the language.
    pub fn follow_calendar(&mut self) {
        self.language.first_day = self.style.week_start.unwrap_or(self.language.usual_first_day);
        self.language.since_christ = self.style.since_christ;
    }

    fn network_icon(&self) -> Icon {
        if self.connected { icons::WIFI } else { icons::WIFI_OFF }
    }

    fn volume_icon(&self) -> Icon {
        if self.volume > 0.0 && !self.muted { icons::SPEAKER } else { icons::SPEAKER_MUTE }
    }

    /// Asks the sound system, which is not ready yet when the desktop starts, and what else
    /// other programs may have changed.
    pub fn listen(&mut self) {
        (self.volume, self.muted) = sound().unwrap_or((self.volume, self.muted));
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

    /// The panel with the languages.
    pub fn choose_language(&mut self) {
        self.open = None;
        self.toggle(View::Quick);
        self.choosing = true;
    }

    pub fn toggle(&mut self, view: View) {
        self.open = if self.open == Some(view) { None } else { Some(view) };
        if self.open == Some(View::Start) {
            self.search.clear();
            (self.shelf, self.ending, self.asked) = (Shelf::Favorites, false, None);
            self.files.read();
            // Programs may have come or gone since the last time.
            self.apps = apps::installed(&self.language);
        } else if self.open == Some(View::Quick) {
            (self.choosing, self.reading, self.turned) = (false, false, 0);
            (self.messages, self.quiet) = (messages(), is_quiet());
            self.listen();
        } else if self.open == Some(View::Settings) {
            self.listen();
            self.read_settings();
        }
    }

    fn launch(&mut self, app: &App) {
        self.open = None;
        self.begin(app);
    }

    fn start(&mut self, ui: &mut Ui) {
        let area = ui.area();
        let (color, line, tint) = (ui.surface.text(), ui.surface.separator(), self.tint());

        let hint = self.say(Word::Search);
        let glass = std::mem::replace(&mut ui.surface.glass, true);
        let field = ui.add(TextField::new(hint, &mut self.search).search().width(area.width()));
        ui.surface.glass = glass;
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
        let mut others: Vec<Other> = Vec::new();
        if !wanted.is_empty() {
            if let Some(length) = timer::time_in(&wanted) {
                others.extend([Other::Timer(length, false), Other::Timer(length, true)]);
            }
            others.extend(find::sum(&wanted).or_else(|| units::convert(&wanted)).map(Other::Sum));
            others.extend(self.pages_for(&wanted).into_iter().map(Other::Page));
            others.extend(self.files.find(&wanted, 8).into_iter().map(Other::File));
            // The last hope: Debian may have it.
            if found.is_empty() && others.is_empty() {
                others.push(Other::Try(wanted.clone()));
            }
        }
        // The result of a sum is what was asked for, even if a program has such a name.
        let is_sum = matches!(others.first(), Some(Other::Sum(_) | Other::Timer(..)));
        if entered
            && !is_sum
            && let Some(app) = found.first()
        {
            self.launch(&app.clone());
            return;
        } else if entered && let Some(other) = others.first() {
            self.open = None;
            return self.open_other(other);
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
        let (mut chosen, mut opened, mut asked) = (None, None, None);
        if found.is_empty() && others.is_empty() {
            let place = rect(list.min.x, list.min.y, list.width(), 38.0);
            let quiet = ui.surface.secondary();
            self.write(ui, place, self.say(Word::NothingFound), TextStyle::new(13.5), quiet);
        }
        ui.at(Id::new("programs"), list, |ui| {
            Scroll::vertical().height(list.height()).show(ui, |ui| {
                let rows = found.len().div_ceil(2);
                let all = ui.allocate(vec2(ui.available_width(), ROW * (rows + others.len()) as f32));
                let (first, last) = if is_sum { (1, rows + 1) } else { (0, rows) };
                for (index, other) in others.iter().enumerate() {
                    let row = if is_sum && index == 0 { 0 } else { last + index - first };
                    let place = rect(all.min.x, all.min.y + ROW * row as f32, all.width() - 4.0, ROW - 2.0);
                    let r = spot(ui, ("other", index), place, false);
                    if index == 0 && (is_sum || found.is_empty()) {
                        ui.painter().fill(place, 10.0, tint);
                    }
                    self.show_other(ui, place, other);
                    if r.clicked {
                        opened = Some(index);
                    }
                }
                let place = rect(all.min.x, all.min.y + ROW * first as f32, all.width(), ROW * rows as f32);
                let width = place.width() / 2.0;
                for (index, app) in found.iter().enumerate() {
                    let corner = place.min + vec2(width * (index % 2) as f32, ROW * (index / 2) as f32);
                    let place = self.turn(place, rect(corner.x, corner.y, width - 4.0, ROW - 2.0));
                    let r = spot(ui, ("start", &app.id), place, false);
                    // Enter starts the first one.
                    if index == 0 && !wanted.is_empty() && !is_sum {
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
                    if r.secondary_clicked {
                        asked = Some(app.clone());
                    }
                }
            });
        });
        ui.painter().line(vec2(area.min.x, bottom), vec2(area.max.x, bottom), 1.0, line);
        self.foot(ui, rect(area.min.x, bottom + 10.0, area.width(), FOOT - 10.0));
        if asked.is_some() {
            (self.asked, self.ending) = (asked, false);
        }
        if let Some(app) = chosen {
            self.launch(&app);
        } else if let Some(other) = opened.map(|index| &others[index]) {
            self.open = None;
            self.open_other(other);
        }
    }

    fn open_other(&mut self, other: &Other) {
        match other {
            Other::Sum(result) => run(&["wl-copy", "--", result]),
            Other::Timer(length, focus) => self.start_timer(*length, *focus),
            Other::Page((page, ..)) => {
                self.turn_to(*page);
                self.settings.is_open = true;
                self.toggle(View::Settings);
            }
            Other::Try(name) => run(&["undora", "try", name]),
            Other::File(path) => run(&["gio", "open", &path.to_string_lossy()]),
        }
    }

    fn show_other(&self, ui: &mut Ui, place: Rect, other: &Other) {
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let (icon, name, note) = match other {
            Other::Sum(result) => ("calculator", result.clone(), self.say(Word::Copy).to_string()),
            Other::Timer(length, focus) => {
                let (icon, word, note) = if *focus {
                    ("focus", Word::Focus, Word::DoNotDisturb)
                } else {
                    ("timer", Word::Timer, Word::OnTheBar)
                };
                (icon, format!("{} {}", self.say(word), timer::clock(*length)), self.say(note).to_string())
            }
            Other::Page((_, icon, word)) => {
                (*icon, self.say(*word).to_string(), self.say(Word::Settings).to_string())
            }
            Other::Try(name) => ("try", name.clone(), self.say(Word::TryOut).to_string()),
            Other::File(path) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                let home = std::env::var("HOME").unwrap_or_default();
                let folder = path.parent().map(|folder| folder.display().to_string()).unwrap_or_default();
                let icon = if path.is_dir() { "folder" } else { drawing_of(&name) };
                (icon, name, folder.replacen(&home, "~", 1))
            }
        };
        let sign = self.turn(place, rect(place.min.x + 8.0, place.min.y + 7.0, 32.0, 32.0));
        show_drawing(ui, sign, icon);
        let text = |top: f32| rect(place.min.x + 50.0, place.min.y + top, place.width() - 60.0, 20.0);
        let style = TextStyle::new(13.5).max_lines(1);
        self.write(ui, self.turn(place, text(4.0)), &name, style, color);
        self.write(ui, self.turn(place, text(23.0)), &note, TextStyle::new(11.5).max_lines(1), quiet);
    }

    /// Who uses the computer, and how to end.
    fn foot(&mut self, ui: &mut Ui, area: Rect) {
        let (color, accent) = (ui.surface.text(), ui.ctx.theme.accent);
        if let Some(app) = self.asked.clone() {
            let picture = self.turn(area, rect(area.min.x + 2.0, area.min.y + 5.0, 32.0, 32.0));
            show_icon(ui, picture, &app);
            let text = rect(area.min.x + 46.0, area.min.y, area.width() - 330.0, area.height());
            let bold = TextStyle::new(14.0).weight(Weight::Bold).max_lines(1);
            self.write(ui, self.turn(area, text), &app.name, bold, color);
            let pinned = self.pins.contains(&app.id);
            let place = self.turn(area, rect(area.max.x - 280.0, area.min.y + 1.0, 234.0, 40.0));
            let r = spot(ui, "pin", place, true);
            self.line(ui, place, icons::PIN, self.say(if pinned { Word::Unpin } else { Word::Pin }), color);
            if r.clicked {
                self.pin(&app.id, !pinned);
            }
            let place = self.turn(area, rect(area.max.x - 40.0, area.min.y + 1.0, 40.0, 40.0));
            let back = spot(ui, "back", place, false);
            ui.painter().icon(place.center(), 18.0, icons::CLOSE, color);
            if r.clicked || back.clicked {
                self.asked = None;
            }
            return;
        }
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
        crate::login::show_face(ui, face, [&name, &name], accent);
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
                self.toggle(View::Settings);
            }
        }
    }

    fn quick(&mut self, ui: &mut Ui) {
        let area = ui.area();
        let (color, line) = (ui.surface.text(), ui.surface.separator());
        let on = |on: bool| if on { Word::On } else { Word::Off };
        let connected = if self.connected { Word::Connected } else { Word::NotConnected };
        let power = Power::ALL.iter().find(|(power, ..)| Some(*power) == self.power);
        let energy = self.say(power.map_or(Word::Missing, |(.., word)| *word));
        let energy = match self.battery {
            // A line begins in its own direction: a number in front would fall off its edge.
            Some((level, _)) if power.is_some() && self.language.starts_right() => {
                format!("{energy} · {level}%")
            }
            Some((level, _)) if power.is_some() => format!("{level}% · {energy}"),
            Some((level, _)) => format!("{level}%"),
            None => energy.to_string(),
        };
        let language = self.language.name().to_string();
        let tiles = [
            (self.network_icon(), Word::Network, self.say(connected), self.connected),
            (
                if self.bluetooth == Some(true) { icons::BLUETOOTH } else { icons::BLUETOOTH_OFF },
                Word::Bluetooth,
                self.say(self.bluetooth.map_or(Word::Missing, on)),
                self.bluetooth == Some(true),
            ),
            (icons::BOLT, Word::Power, &energy, self.power.is_some_and(|power| power != Power::Balanced)),
            (icons::TRANSLATE, Word::Language, &language, self.choosing),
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
        self.slide_volume(ui, place);
        if self.brightness.is_some() {
            top += 44.0;
            let sign = self.turn(area, rect(area.min.x, top, 36.0, 36.0));
            ui.painter().icon(sign.center(), 19.0, icons::SUN, color);
            let place = self.turn(area, rect(area.min.x + 44.0, top + 2.0, area.width() - 48.0, 32.0));
            self.slide_brightness(ui, place);
        }

        let top = top + 48.0;
        ui.painter().line(vec2(area.min.x, top), vec2(area.max.x, top), 1.0, line);
        let rest = Rect::from_min_max(vec2(area.min.x, top + 10.0), area.max);
        if self.choosing {
            self.languages(ui, rest);
        } else {
            // On a low screen the calendar has no room, and the messages are there from the start.
            let has_room = rest.height() > 210.0;
            if self.reading || !has_room {
                self.read(ui, rest, has_room);
            } else {
                self.month(ui, rest);
            }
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
                self.set_power(next);
            }
            _ => (self.choosing, self.reading) = (!self.choosing, false),
        }
    }

    /// An empty battery ends every work: the last part of it is used slowly.
    fn save_energy(&mut self) {
        let Some((level, charging)) = self.battery.filter(|_| self.smart) else { return };
        if charging {
            if let Some(before) = self.saved_power.take() {
                self.set_power(before);
            }
        } else if level <= 20 && self.saved_power.is_none() {
            let now = power().unwrap_or(Power::Balanced);
            self.saved_power = Some(now);
            if now != Power::Saver {
                self.set_power(Power::Saver);
            }
        }
    }

    fn set_power(&mut self, power: Power) {
        let name = Power::ALL.iter().find(|(known, ..)| *known == power).map_or("", |(_, name, _)| name);
        if ask_system(&["set-property"], POWER, &["ActiveProfile", "s", name]).is_some() {
            self.power = Some(power);
        }
    }

    fn slide_volume(&mut self, ui: &mut Ui, place: Rect) {
        let (mut level, label) = (self.volume, self.say(Word::Volume));
        ui.at(Id::new("slider"), place, |ui| ui.add(Slider::new(label, &mut level, 0.0..=1.0)));
        if level != self.volume {
            self.set_volume(level);
        }
    }

    fn set_volume(&mut self, level: f32) {
        self.volume = level;
        run(&["wpctl", "set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{level:.2}")]);
    }

    fn slide_brightness(&mut self, ui: &mut Ui, place: Rect) {
        let Some(before) = self.brightness else { return };
        let (mut level, label) = (before, self.say(Word::Brightness));
        // A black screen would hide the way back.
        ui.at(Id::new("brightness"), place, |ui| ui.add(Slider::new(label, &mut level, 0.05..=1.0)));
        if level != before {
            self.set_brightness(level);
        }
    }

    fn set_brightness(&mut self, level: f32) {
        self.brightness = Some(level);
        run(&["brightnessctl", "--quiet", "set", &format!("{:.0}%", level * 100.0)]);
    }

    pub fn set_dark(&mut self, on: bool) {
        self.dark = on;
        look::tell_programs(on, &self.style);
    }

    fn press_button(&mut self, button: usize) {
        let tool: &[&str] = match button {
            0 => return self.set_dark(!self.dark),
            1 => return self.set_warm(!self.warm),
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
                const HIGH: f32 = 54.0;
                // The last place leads to all others.
                let rows = (LANGUAGES.len() + 1).div_ceil(2);
                let all = ui.allocate(vec2(ui.available_width(), (HIGH + 6.0) * rows as f32));
                let width = (all.width() - 10.0) / 2.0;
                let foreign = self.language.is_foreign();
                let (more, about) = (self.say(Word::MoreLanguages), self.say(Word::AllOfDebian));
                let more = if foreign { self.language.name() } else { more };
                for index in 0..=LANGUAGES.len() {
                    let (letters, name, small_name) = match LANGUAGES.get(index) {
                        Some((locale, name)) => {
                            (locale[..2].to_uppercase(), *name, crate::words::IN_ENGLISH[index])
                        }
                        None => ("…".to_string(), more, about),
                    };
                    let corner =
                        all.min + vec2((width + 6.0) * (index % 2) as f32, (HIGH + 6.0) * (index / 2) as f32);
                    let place = self.turn(all, rect(corner.x, corner.y, width, HIGH));
                    let r = spot(ui, ("language", index), place, true);
                    let is_on = if foreign { index == LANGUAGES.len() } else { index == self.language.index };
                    if is_on {
                        let (tint, accent) = (self.tint(), ui.ctx.theme.accent);
                        ui.painter().fill(place, 12.0, tint);
                        ui.painter().stroke(place.shrink(1.0), 12.0, 2.0, accent);
                    }
                    let sign = self.turn(place, rect(place.min.x + 10.0, place.min.y + 12.0, 30.0, 30.0));
                    let ground = ui.surface.fill();
                    show_letters(ui, sign, &letters, ground);
                    let line = |top: f32, height: f32| {
                        self.turn(place, rect(place.min.x + 50.0, place.min.y + top, width - 60.0, height))
                    };
                    let bold = TextStyle::new(13.5).weight(Weight::Bold).max_lines(1);
                    self.write(ui, line(8.0, 20.0), name, bold, color);
                    let small = TextStyle::new(11.5).max_lines(1);
                    self.write(ui, line(28.0, 17.0), small_name, small, quiet);
                    if r.clicked {
                        chosen = Some(index);
                    }
                }
            });
        });
        if chosen == Some(LANGUAGES.len()) {
            self.open = None;
            run(&["undora", "language", "--window"]);
        } else if let Some(index) = chosen {
            self.language = Language::new(index);
            self.follow_calendar();
            self.apps = apps::installed(&self.language);
            remember_language(self.language.locale());
            // Chinese, Japanese and Korean need more than a keyboard.
            run(&["undora", "input", self.language.code()]);
        }
    }

    /// The time on the desktop, for those who look from further away. The wallpaper is violet there
    /// in both looks; a shadow keeps it readable on a picture of the person.
    fn clock(&mut self, ui: &mut Ui) {
        let area = ui.ctx.screen();
        self.write_clock(ui, area, self.bright);
        ui.ctx.request_repaint_after(Now::read().rest());
    }

    fn write_clock(&self, ui: &mut Ui, area: Rect, bright: bool) {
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

    /// The last messages, the newest first, and a way back to the calendar.
    fn read(&mut self, ui: &mut Ui, area: Rect, has_back: bool) {
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        if has_back {
            let back = self.turn(area, rect(area.min.x, area.min.y, 32.0, 32.0));
            let r = spot(ui, "back", back, false);
            let turned = self.language.starts_right();
            let icon = if turned { icons::CHEVRON_RIGHT } else { icons::CHEVRON_LEFT };
            ui.painter().icon(back.center(), 17.0, icon, color);
            if r.clicked {
                self.reading = false;
            }
        }
        let start = if has_back { 38.0 } else { 6.0 };
        let title = self.turn(area, rect(area.min.x + start, area.min.y, area.width() - 42.0 - start, 32.0));
        let bold = TextStyle::new(14.0).weight(Weight::Bold).max_lines(1);
        self.write(ui, title, self.say(Word::Messages), bold, color);
        if !self.messages.is_empty() {
            let place = self.turn(area, rect(area.max.x - 34.0, area.min.y, 32.0, 32.0));
            let r = spot(ui, "clear", place, false);
            ui.painter().icon(place.center(), 17.0, icons::TRASH, color);
            if r.clicked {
                self.messages.clear();
                // Mako has no other way to forget them.
                run(&["undora-notify"]);
            }
        }

        let switch = rect(area.min.x, area.max.y - 40.0, area.width(), 40.0);
        let (r, on) = tile(ui, "quiet", switch, self.quiet);
        let icon = if self.quiet { icons::BELL_OFF } else { icons::BELL };
        let sign = self.turn(switch, rect(switch.min.x + 12.0, switch.min.y, 18.0, 40.0));
        ui.painter().icon(sign.center(), 18.0, icon, on);
        let text = rect(switch.min.x + 42.0, switch.min.y, switch.width() - 54.0, 40.0);
        let style = TextStyle::new(13.5).max_lines(1);
        self.write(ui, self.turn(switch, text), self.say(Word::DoNotDisturb), style, on);
        if r.clicked {
            self.quiet = !self.quiet;
            run(&["makoctl", "mode", if self.quiet { "-a" } else { "-r" }, "do-not-disturb"]);
        }

        let list = Rect::from_min_max(area.min + vec2(0.0, 38.0), vec2(area.max.x, switch.min.y - 8.0));
        if self.messages.is_empty() {
            let place = rect(list.min.x, list.min.y, list.width(), list.height().min(120.0));
            return write(ui, place, self.say(Word::NothingNew), TextStyle::new(13.0), quiet, 0.5);
        }
        ui.at(Id::new("messages"), list, |ui| {
            Scroll::vertical().height(list.height()).show(ui, |ui| {
                const ROW: f32 = 54.0;
                let place = ui.allocate(vec2(ui.available_width(), ROW * self.messages.len() as f32));
                for (index, message) in self.messages.iter().enumerate() {
                    let row = rect(place.min.x, place.min.y + ROW * index as f32, place.width(), ROW - 6.0);
                    let ground = ui.surface.fill().fade(0.6);
                    ui.painter().fill(row, 10.0, ground);
                    let line = |top: f32| rect(row.min.x + 12.0, row.min.y + top, row.width() - 24.0, 19.0);
                    let bold = TextStyle::new(13.0).weight(Weight::Bold).max_lines(1);
                    self.write(ui, line(5.0), &message.title, bold, color);
                    self.write(ui, line(24.0), &message.text, TextStyle::new(12.0).max_lines(1), quiet);
                }
            });
        });
    }

    fn month(&mut self, ui: &mut Ui, area: Rect) {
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

        const LINE: f32 = 30.0;
        // The numbers of the weeks have a narrow column of their own before the days.
        let before = if self.style.weeks { 30.0 } else { 0.0 };
        let width = (area.width() - before) / 7.0;
        let cell = |column: usize, line: usize| {
            let corner = vec2(before + column as f32 * width, 36.0 + line as f32 * LINE);
            rect(area.min.x + corner.x, area.min.y + corner.y, width, LINE)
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
            let place = rect(area.min.x, cell(0, 1 + line).min.y, before - 4.0, LINE);
            let week = dates::week(year, month, thursday).to_string();
            write(ui, self.turn(area, place), &week, TextStyle::new(10.5), quiet, 0.5);
        }
        for day in 1..=days {
            let index = empty + day as usize - 1;
            let place = self.turn(area, cell(index % 7, 1 + index / 7));
            let today = day == now.day && self.turned == 0;
            if today {
                let mark = Rect::from_center_size(place.center(), Vec2::splat(28.0));
                ui.painter().fill(mark, Corners::Capsule, accent);
            }
            let color = if today { accent.contrasting() } else { color };
            write(ui, place, &day.to_string(), TextStyle::new(13.0), color, 0.5);
        }
    }
}

fn percent_style() -> TextStyle {
    TextStyle::new(12.5).max_lines(1)
}

fn bar_time_style() -> TextStyle {
    TextStyle::new(14.0).weight(Weight::Bold).max_lines(1)
}

/// What the search finds besides programs.
enum Other {
    Sum(String),
    /// In seconds, and whether messages wait meanwhile.
    Timer(u64, bool),
    /// Of the settings.
    Page((settings::Page, &'static str, Word)),
    File(PathBuf),
    /// A program that is not installed.
    Try(String),
}

/// Whether a cable or a radio is connected.
fn is_connected() -> bool {
    let mut cards =
        Path::new("/sys/class/net").read_dir().into_iter().flatten().flatten().map(|card| card.path());
    cards.any(|card| {
        card.join("device").exists()
            && std::fs::read_to_string(card.join("operstate")).is_ok_and(|state| state.trim() == "up")
    })
}

/// How full the battery is, in percent, and whether it is being charged.
pub fn battery() -> Option<(u32, bool)> {
    battery_in(Path::new("/sys/class/power_supply"))
}

/// Some notebooks have two batteries, which count as one here.
fn battery_in(folder: &Path) -> Option<(u32, bool)> {
    let supplies = folder.read_dir().ok()?.flatten().map(|supply| supply.path());
    let batteries: Vec<(u32, bool)> = supplies
        .filter_map(|supply| {
            let read = |name: &str| std::fs::read_to_string(supply.join(name)).ok();
            // A mouse has a battery too; only that of the computer has no scope.
            let of_computer = read("type")?.trim() == "Battery" && read("scope").is_none();
            let level: u32 = read("capacity").filter(|_| of_computer)?.trim().parse().ok()?;
            Some((level.min(100), read("status")?.trim() == "Charging"))
        })
        .collect();
    let level = batteries.iter().map(|(level, _)| level).sum::<u32>().checked_div(batteries.len() as u32)?;
    Some((level, batteries.iter().any(|(_, charging)| *charging)))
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
fn name_of<'a>(window: &'a Window, app: &'a App) -> &'a str {
    let has_title = !window.title.is_empty() && !window.title.eq_ignore_ascii_case(&window.app);
    if has_title { &window.title } else { &app.name }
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

struct Message {
    title: String,
    text: String,
}

/// What mako has shown, the newest first. `makoctl` leaves out the text.
fn messages() -> Vec<Message> {
    let mut command = std::process::Command::new("busctl");
    command.args(["--user", "--json=short", "--timeout=1", "call", "org.freedesktop.Notifications"]);
    let output = command.args(["/fr/emersion/Mako", "fr.emersion.Mako", "ListHistory"]).output();
    output.map(|output| read_messages(&output.stdout)).unwrap_or_default()
}

fn read_messages(answer: &[u8]) -> Vec<Message> {
    let answer: serde_json::Value = serde_json::from_slice(answer).unwrap_or_default();
    let messages = answer["data"][0].as_array().map(Vec::as_slice).unwrap_or_default();
    let text = |message: &serde_json::Value, key: &str| {
        let text = message[key]["data"].as_str().unwrap_or_default();
        // Programs may make parts of it bold.
        let text = ["<b>", "</b>", "<i>", "</i>", "<u>", "</u>"]
            .iter()
            .fold(text.to_string(), |text, mark| text.replace(mark, ""));
        let text = text.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&");
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    messages
        .iter()
        .map(|message| Message { title: text(message, "summary"), text: text(message, "body") })
        .collect()
}

fn is_quiet() -> bool {
    let output = std::process::Command::new("makoctl").arg("mode").output();
    output.is_ok_and(|output| {
        String::from_utf8_lossy(&output.stdout).lines().any(|mode| mode == "do-not-disturb")
    })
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

/// How loud it is, and whether it is silent.
fn sound() -> Option<(f32, bool)> {
    let output = std::process::Command::new("wpctl").args(["get-volume", "@DEFAULT_AUDIO_SINK@"]).output();
    read_sound(&String::from_utf8_lossy(&output.ok()?.stdout))
}

/// From `Volume: 0.40 [MUTED]`.
fn read_sound(text: &str) -> Option<(f32, bool)> {
    Some((text.split_whitespace().nth(1)?.parse().ok()?, text.contains("[MUTED]")))
}

/// Programs speak the new language after the next login.
fn remember_language(locale: &str) {
    keep("language", &format!("{locale}\n"));
}

/// Where the choices of the person are.
fn choices_folder() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("HOME")?).join(".config/undora"))
}

pub fn kept(name: &str) -> Option<String> {
    std::fs::read_to_string(choices_folder()?.join(name)).ok()
}

pub fn keep(name: &str, text: &str) {
    let Some(folder) = choices_folder() else { return };
    if let Err(error) =
        std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(folder.join(name), text))
    {
        eprintln!("the {name} was not kept: {error}");
    }
}

/// A place that can be clicked, and shows when the pointer is over it.
pub fn spot(ui: &mut Ui, name: impl std::hash::Hash, place: Rect, on: bool) -> Response {
    let id = ui.name(name);
    let r = ui.interact(id, place, Sense::Click);
    if r.hovered {
        ui.ctx.set_cursor(Cursor::Hand);
    }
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
    (r, accent.contrasting())
}

fn show_icon(ui: &mut Ui, place: Rect, app: &App) {
    if let Some(icon) = app.icon.as_deref().and_then(|path| picture(ui, path)) {
        ui.painter().image(place, 0.0, icon);
    }
}

/// A picture of the system, which the package has drawn.
fn show_drawing(ui: &mut Ui, place: Rect, name: &str) {
    if let Some(drawing) = picture(ui, &Path::new("/usr/share/undora/pictures").join(format!("{name}.png"))) {
        ui.painter().image(place, 0.0, drawing);
    }
}

/// A few letters in a circle, for what has no picture.
fn show_letters(ui: &mut Ui, place: Rect, letters: &str, ground: Color) {
    ui.painter().fill(place, Corners::Capsule, ground);
    let size = if letters.chars().count() > 2 { 9.5 } else { 11.5 };
    let color = ui.surface.text();
    write(ui, place, letters, TextStyle::new(size).weight(Weight::Bold).max_lines(1), color, 0.5);
}

/// Which picture a file has, by the end of its name.
fn drawing_of(name: &str) -> &'static str {
    let end = name.rsplit_once('.').map(|(_, end)| end.to_lowercase()).unwrap_or_default();
    match end.as_str() {
        "pdf" => "file-pdf",
        "doc" | "docx" | "odt" | "rtf" => "file-document",
        "xls" | "xlsx" | "ods" | "csv" => "file-sheet",
        "ppt" | "pptx" | "odp" => "file-slides",
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" | "bmp" | "avif" | "heic" => "file-picture",
        "mp3" | "ogg" | "opus" | "flac" | "wav" | "m4a" => "file-sound",
        "mp4" | "mkv" | "webm" | "mov" | "avi" => "file-video",
        "zip" | "7z" | "rar" | "tar" | "gz" | "xz" | "zst" | "bz2" => "file-archive",
        "deb" | "flatpakref" | "appimage" => "file-package",
        "exe" | "msi" => "file-windows",
        "ttf" | "otf" | "woff2" => "file-font",
        "html" | "htm" => "file-web",
        "rs" | "py" | "js" | "ts" | "c" | "h" | "cpp" | "sh" | "json" | "toml" | "yaml" | "yml" | "css" => {
            "file-code"
        }
        _ => "file-text",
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
    let text = &with_its_number(text);
    let mut layout = ui.ctx.text.layout(text, &style, None);
    if layout.size.x > place.width() {
        layout = ui.ctx.text.layout(text, &style, Some(place.width()));
    }
    let free = place.size() - layout.size;
    ui.painter().text(place.min + vec2(free.x * side, free.y * 0.5), &layout, color);
}

/// How wide a line is, up to the most it may have. With a width, a line that is read from the right
/// would always be as wide as that.
pub fn width_of(ui: &mut Ui, text: &str, style: &TextStyle, most: f32) -> f32 {
    ui.ctx.text.layout(&with_its_number(text), style, None).size.x.min(most).ceil()
}

/// Alovira leaves out a number at the start of a line that is read from the right, unless a mark for
/// the direction stands before it.
fn with_its_number(text: &str) -> Cow<'_, str> {
    let is_right = |letter: char| ('\u{590}'..='\u{8FF}').contains(&letter) && !letter.is_numeric();
    if text.starts_with(|first: char| first.is_ascii_digit()) && text.contains(is_right) {
        Cow::Owned(format!("\u{200F}{text}"))
    } else {
        Cow::Borrowed(text)
    }
}

/// The letters of the large clock on something bright, and their edge on something dark.
const DARK_INK: Color = Color::hex(0x2b2545);

/// Whether a wallpaper is bright behind the large clock, which stands above the bar at the end.
pub fn is_bright(pixels: &[u8], (width, height): (u32, u32), scale: u32) -> bool {
    let bottom = height.saturating_sub(BAR_ZONE as u32 * scale);
    let (wide, high) = ((300 * scale).min(width), (112 * scale).min(bottom));
    is_bright_at(pixels, width, (width - wide, bottom - high), (width, bottom))
}

/// The same for the icons, which begin at the left.
pub fn is_bright_below_icons(pixels: &[u8], (width, height): (u32, u32), scale: u32) -> bool {
    is_bright_at(pixels, width, (0, 0), ((200 * scale).min(width), height))
}

fn is_bright_at(pixels: &[u8], width: u32, (left, top): (u32, u32), (right, bottom): (u32, u32)) -> bool {
    let (mut sum, mut count) = (0, 0);
    for y in (top..bottom).step_by(4) {
        for x in (left..right).step_by(4) {
            let at = (y as usize * width as usize + x as usize) * 4;
            let Some([blue, green, red]) = pixels.get(at..at + 3) else {
                continue;
            };
            sum += (u64::from(*red) * 299 + u64::from(*green) * 587 + u64::from(*blue) * 114) / 1000;
            count += 1;
        }
    }
    sum > count * 150
}

/// Where the programs begin on the bar when they stand in its middle, between what is always there.
fn middle_of(bar: f32, all: f32, free: f32) -> f32 {
    ((bar - all) / 2.0).min(112.0 + free - all).max(112.0)
}

fn is_evening(minutes: u32) -> bool {
    !(6 * 60..18 * 60).contains(&minutes)
}

/// A wallpaper of one color.
fn plain(color: u32, (width, height): (u32, u32)) -> Vec<u8> {
    let [_, red, green, blue] = color.to_be_bytes();
    [blue, green, red, 255].repeat(width as usize * height as usize)
}

/// The drawing of the wallpaper as large as the screen and a little more on one side, of which
/// the middle is taken. The bytes of a pixel are blue, green, red and one that means nothing.
fn draw_wallpaper(
    dark: bool,
    sky: Option<u32>,
    picture: Option<(&Path, &Style)>,
    (width, height): (u32, u32),
) -> Option<Vec<u8>> {
    let sides = |scale: f64| [2560.0, 1440.0].map(|side: f64| (side * scale).ceil().to_string());
    let file = format!("/usr/share/backgrounds/undora/undora-{}.svg", if dark { "dark" } else { "light" });
    let scale = (f64::from(width) / 2560.0).max(f64::from(height) / 1440.0);
    let sides = if picture.is_some() { [width, height].map(|side| side.to_string()) } else { sides(scale) };
    let words = ["--width", &sides[0], "--height", &sides[1]];
    let draw = || -> Result<_, Box<dyn std::error::Error>> {
        let drawing = match picture {
            Some((picture, style)) => style::frame(picture, (width, height), style)?,
            None => {
                let drawing = std::fs::read_to_string(&file)?;
                sky.map_or(drawing.clone(), |minute| sky::paint(&drawing, dark, minute))
            }
        };
        let pipe = std::process::Stdio::piped;
        let mut program = std::process::Command::new("rsvg-convert")
            .arg("--unlimited")
            .args(words)
            .stdin(pipe())
            .stdout(pipe())
            .spawn()?;
        // It reads all of it before it writes anything.
        std::io::Write::write_all(&mut program.stdin.take().ok_or("no input")?, drawing.as_bytes())?;
        decode_png(std::io::Cursor::new(program.wait_with_output()?.stdout))
    };
    let drawn = draw();
    let (wide, high, pixels) = drawn.map_err(|error| eprintln!("the wallpaper: {error}")).ok()?;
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

/// See `Shell::face`.
pub type Face = (usize, [String; 2], [bool; 5], u32, u32);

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
    fn rest_of_second() -> Duration {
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

    fn time_with_seconds(&self, half_days: bool) -> String {
        let time = self.time(half_days);
        let (time, half) = time.split_at(time.find(' ').unwrap_or(time.len()));
        format!("{time}:{:02}{half}", self.second)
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

/// Seconds between local time and UTC, which `date` knows from the time zone. It is asked again
/// when another zone was chosen, and every quarter of an hour: summer time begins at one.
fn offset() -> i64 {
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

pub fn theme(shell: &Shell) -> Theme {
    let mut theme = look::theme(shell.dark, &shell.style);
    theme.increase_contrast = shell.contrast;
    theme.reduce_motion = shell.still;
    theme
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_stays_at_the_start_of_a_line_read_from_the_right() {
        assert_eq!(with_its_number("26 ديسمبر 2026"), "\u{200F}26 ديسمبر 2026");
        for text in ["26 December 2026", "26 ธันวาคม 2569", "السبت، 26 ديسمبر", "19:49", "٢٦ ديسمبر", ""]
        {
            assert_eq!(with_its_number(text), text);
        }
    }

    #[test]
    fn the_clock_has_its_size_before_there_is_a_screen() {
        let size = Shell::default().size(View::Clock);
        assert_eq!(size, (420, 132));
        assert_eq!(size, Shell { screen: (1366, 768), ..Default::default() }.size(View::Clock));
    }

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
    fn the_clock_knows_what_is_behind_it() {
        // The left half is white and the right half black.
        let size = (1000, 400);
        let pixels: Vec<u8> =
            (0..size.0 * size.1).flat_map(|at| [if at % size.0 < 500 { 255 } else { 0 }; 4]).collect();
        assert!(!is_bright(&pixels, size, 1));
        let turned: Vec<u8> = pixels.iter().map(|part| 255 - part).collect();
        assert!(is_bright(&turned, size, 1));
        // The icons stand at the other end.
        assert!(is_bright_below_icons(&pixels, size, 1) != is_bright_below_icons(&turned, size, 1));
        // A screen that is smaller than the clock, or none.
        assert!(!is_bright(&[255; 40 * 30 * 4], (40, 30), 2));
        assert!(!is_bright(&[], (0, 0), 1));
    }

    #[test]
    fn the_programs_stand_in_the_middle_of_the_bar() {
        assert_eq!(middle_of(1300.0, 300.0, 900.0), 500.0);
        // What stands at the end is wider than what stands at the start.
        assert_eq!(middle_of(1300.0, 880.0, 900.0), 132.0);
        assert_eq!(middle_of(400.0, 300.0, 100.0), 112.0);
    }

    #[test]
    fn the_evening_ends_in_the_morning() {
        let at = |hour: u32| is_evening(hour * 60);
        assert_eq!([at(0), at(5), at(6), at(17), at(18), at(23)], [true, true, false, false, true, true]);
    }

    #[test]
    fn a_plain_wallpaper_has_one_color() {
        assert_eq!(plain(0x112233, (2, 1)), [0x33, 0x22, 0x11, 255, 0x33, 0x22, 0x11, 255]);
        let style = Style { ground: Some(0xFFFFFF), dim: 50, ..Style::default() };
        let shell = Shell { style, ..Default::default() };
        assert_eq!(shell.wallpaper((1, 1)).unwrap()[..3], [127; 3]);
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
    fn months_start_on_the_right_day() {
        assert_eq!(month_shape(2026, 12), (1, 31));
        assert_eq!(month_shape(2000, 2), (1, 29));
        assert_eq!(month_shape(1970, 1), (3, 31));
        assert_eq!([month_shape(1900, 2).1, month_shape(2027, 2).1], [28, 28]);
    }

    #[test]
    fn messages_are_read() {
        let answer = r#"{"type":"aa{sv}","data":[[
            {"summary":{"type":"s","data":"สำรองแล้ว"},"body":{"type":"s","data":"<b>2</b>\nfiles &amp; more"}},
            {"summary":{"type":"s","data":"Second"}}]]}"#;
        let messages = read_messages(answer.as_bytes());
        assert_eq!(messages.len(), 2);
        assert_eq!((messages[0].title.as_str(), messages[0].text.as_str()), ("สำรองแล้ว", "2 files & more"));
        assert_eq!((messages[1].title.as_str(), messages[1].text.as_str()), ("Second", ""));
        assert!(read_messages(b"").is_empty());
        assert!(read_messages(b"[]").is_empty());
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
    fn batteries_of_the_computer_count() {
        let folder = std::env::temp_dir().join(format!("undora-battery-{}", std::process::id()));
        let add = |name: &str, files: &[(&str, &str)]| {
            std::fs::create_dir_all(folder.join(name)).unwrap();
            for (file, text) in files {
                std::fs::write(folder.join(name).join(file), format!("{text}\n")).unwrap();
            }
        };
        assert_eq!(battery_in(&folder), None);
        add("AC", &[("type", "Mains"), ("online", "1")]);
        add(
            "mouse",
            &[("type", "Battery"), ("scope", "Device"), ("capacity", "5"), ("status", "Discharging")],
        );
        assert_eq!(battery_in(&folder), None);
        add("BAT0", &[("type", "Battery"), ("capacity", "104"), ("status", "Full")]);
        assert_eq!(battery_in(&folder), Some((100, false)));
        add("BAT1", &[("type", "Battery"), ("capacity", "50"), ("status", "Charging")]);
        assert_eq!(battery_in(&folder), Some((75, true)));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn silence_is_seen() {
        assert_eq!(read_sound("Volume: 0.40 [MUTED]\n"), Some((0.4, true)));
        assert_eq!(read_sound("Volume: 1.00\n"), Some((1.0, false)));
        assert_eq!(read_sound(""), None);
    }

    #[test]
    fn time_zones_are_read() {
        assert_eq!(parse_offset("+0700"), Some(25_200));
        assert_eq!(parse_offset("-0330"), Some(-12_600));
        assert_eq!(parse_offset(""), None);
    }
}
