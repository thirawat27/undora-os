//! One place for the settings: what the desktop can change itself, and the way to the programs
//! that change the rest.

mod acts;
mod facts;
mod index;
mod lists;
mod looks;
mod pages;
mod rows;
mod screens;

use acts::idle_place;
use facts::startup;
use index::{BELOW, PAGES, SECTIONS};
pub(super) use lists::Choice;
use looks::{BETWEEN, IN_A_ROW, PAPERS, paper_size};
use pages::{BUTTONS, CHANGES_OF_PICTURE, PAPERS_FOLDER, WEEK_STARTS, gigabytes};
use rows::GAP;
use screens::{TRIAL, most_scale};

use super::*;
use crate::resources;
use crate::style::{ACCENTS, GROUNDS, POINTERS, Style, TILINGS, fonts, read_color, to_hex, write_color};
use crate::system::{self, CAPS, CHANGES, Device, Hands, Screen};
use crate::words::IN_ENGLISH;
use std::time::Instant;

/// The pages, with the picture of each and the group in which it is.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum Page {
    #[default]
    Look,
    Desk,
    Bar,
    Windows,
    Notifications,
    Accessibility,
    Language,
    Display,
    Sound,
    Mouse,
    Keyboard,
    Keys,
    Connections,
    Phones,
    Power,
    Apps,
    Storage,
    Resources,
    Time,
    Account,
    Privacy,
    Ai,
    Care,
    About,
}

/// What a row changes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Act {
    Night,
    AiConnect,
    CopyConnection,
    AiLevel,
    StopAi,
    Animations,
    /// The place among those that are offered; one more is the way to all others.
    Accent,
    PointerColor,
    Picture,
    Ground,
    Fit,
    Dim,
    Change,
    Icons,
    Warmth,
    WarmEvening,
    DarkEvening,
    AccentOfPicture,
    Frosted,
    HotCorner,
    Games,
    Reopen,
    BarPlace,
    BarApps,
    BarHides,
    BarNames,
    BarDate,
    BarPercent,
    Buttons,
    Shadows,
    Snap,
    Follow,
    NewPlace,
    Font,
    Corners,
    Solid,
    DeskClock,
    Outline,
    HalfDays,
    DateForm,
    BarForm,
    /// A part of the form that is open.
    FormPart(u8),
    Seconds,
    WeekStart,
    WeekNumbers,
    YearCount,
    /// The lid, and the power button.
    Lid,
    PowerButton,
    OldTrash,
    VariableRate,
    AutoLogin,
    Reset,
    Tiling,
    Gap,
    Others,
    Frame,
    Spaces,
    Swipe,
    EachScreen,
    Quiet,
    MessageTime,
    MessageCorner,
    Sounds,
    TextSize,
    PointerSize,
    Contrast,
    UseScreen,
    Mode,
    Scale,
    Turn,
    Order,
    Mirror,
    Brightness,
    Volume,
    Output,
    Input,
    Hearing,
    Speed,
    Natural,
    Left,
    Tap,
    Wheel,
    Faster,
    Typing,
    Middle,
    Double,
    Numbers,
    Caps,
    ChangeKeys,
    /// The key after Super+F1 that is so many places further.
    Key(usize),
    HostName,
    Rate,
    Delay,
    Layout,
    Language,
    Power,
    /// The place in `system::idle`.
    Idle(usize),
    /// The place in `system::KINDS`.
    Opener(usize),
    Startup,
    Smart,
    Phones,
    AutoTime,
    Zone,
    Guest,
    Firewall,
    Recent,
    Clipboard,
    Board,
}

enum Row {
    /// The light and the dark desktop.
    Looks,
    /// The wallpapers that come with the system.
    Papers,
    /// Some colors, the one there is now, and the way to all others.
    Colors(Word, [u32; 7], u32, Act),
    /// The screens as they stand.
    Screens,
    /// The desktop with its dates, and forms for one of them.
    DatePreview,
    Forms(Act),
    Logo,
    Switch(Word, bool, Act),
    /// A few words side by side, of which one is on.
    Pick(Word, Vec<(String, bool)>, Act),
    /// How far it is, and what that means.
    Slide(Word, f32, String, Act),
    /// What is chosen, and the way to all there is.
    List(String, String, Act),
    /// What is so, and a question that changes it.
    Ask(Word, String, Act),
    /// A place in `PAGES`.
    Door(usize),
    /// A page below this one.
    Below(Page),
    /// Shows the rest of the page, or hides it again.
    More,
    Fact(String, String),
    /// What some keys do.
    Keys(&'static sheet::Shortcut),
    /// How full something is.
    Level(Word, f32, String),
    /// A question that waits for an answer.
    Keep(u64),
}

/// Rows that stand together, and what there is to say about them.
struct Card {
    rows: Vec<Row>,
    note: Option<Word>,
}

const SIDE: f32 = 208.0;

/// What the pages show, read when one of them opens.
#[derive(Default)]
pub(super) struct Settings {
    page: Page,
    /// The page of which everything is known that it shows.
    read: Option<Page>,
    /// The families of letters.
    fonts: Vec<String>,
    /// What is typed above the pages.
    search: String,
    /// What the list shows that is open in the place of the page.
    list: Option<Act>,
    /// The list, the language and the screen for which the choices were put together.
    listed: Option<(Act, usize, usize)>,
    screens: Vec<Screen>,
    /// The scale that the hand is choosing.
    scale: Option<u32>,
    /// What waits until the hand rests.
    waiting: Vec<Act>,
    /// The color that is chosen freely: its hue, strength and light, and its name.
    color: [f32; 3],
    color_name: String,
    /// The place of the screen that is changed.
    screen: usize,
    /// How the screens were before the last change, until somebody says that it is good.
    before: Option<(Vec<Screen>, Instant)>,
    mirrors: bool,
    sound: [Vec<Device>; 2],
    hearing: Option<f32>,
    hands: Hands,
    idle: [u32; 3],
    openers: Vec<(Option<String>, Vec<String>)>,
    /// The places in `LANGUAGES` that are built, for a computer with the desktop alone.
    built: Vec<usize>,
    /// Those of Debian in which the desktop itself has no words: the locale, the name, and that in English.
    languages: Vec<(String, String, String)>,
    startup: Vec<String>,
    pub(super) text_size: u32,
    pub(super) contrast: bool,
    pub(super) sounds: bool,
    message_time: u32,
    /// A place in `CORNERS`.
    message_corner: usize,
    /// What the lid and the power button do, in the words of logind.
    buttons: [String; 2],
    has_lid: bool,
    old_trash: bool,
    auto_login: bool,
    /// Whether a page shows everything, not only what most people come for.
    pub(super) is_open: bool,
    /// The same for the parts of a date.
    has_parts: bool,
    /// What is searched in an open list, the order of its choices, and how many stand in front.
    filter: String,
    order: (Vec<usize>, usize),
    /// Whether the list has just opened, and what is typed shall go into its search.
    is_new: bool,
    /// How large the icons on the desktop are; 0 is hidden.
    icons: usize,
    host: String,
    recent: bool,
    clipboard: bool,
    phones: Option<bool>,
    auto_time: bool,
    zone: String,
    guest: bool,
    firewall: bool,
    /// Whether AI programs may ask, what they may do by themselves and until when, and what they did.
    ai: bool,
    ai_level: (usize, u64),
    ai_task: Option<ai::Task>,
    ai_done: Vec<(String, String)>,
    /// Whether the connection for them was just copied.
    copied: bool,
    powers: Vec<Power>,
    /// What is in use and all there is, of the memory and of the disk, in bytes.
    memory: Option<(u64, u64)>,
    disk: Option<(u64, u64)>,
    largest: Vec<(String, u64)>,
    facts: Vec<(Option<Word>, String)>,
}

impl Settings {
    pub(super) fn is_at(&self, page: Page) -> bool {
        self.page == page
    }
}

impl Shell {
    pub(super) fn settings(&mut self, ui: &mut Ui) {
        let area = ui.area();
        let (color, line) = (ui.surface.text(), ui.surface.separator());
        let hint = self.say(Word::FindSetting);
        let place = self.turn(area, rect(area.min.x, area.min.y, SIDE, 36.0));
        let mut entered = false;
        ui.at(Id::new("find"), place, |ui| {
            // A field has a ground of its own only on glass; here nobody would see where it is.
            ui.surface.glass = true;
            let field = ui.add(TextField::new(hint, &mut self.settings.search).search().width(SIDE));
            entered = field.submitted(ui);
        });
        let side =
            Rect::from_min_max(vec2(area.min.x, area.min.y + 48.0), vec2(area.min.x + SIDE, area.max.y));
        let side = self.turn(area, side);
        ui.at(Id::new("side"), side, |ui| {
            Scroll::vertical().height(side.height()).show(ui, |ui| self.side(ui, entered));
        });
        let middle = self.turn(area, rect(area.min.x + SIDE + 14.0, area.min.y, 1.0, area.height()));
        ui.painter().line(middle.min, vec2(middle.min.x, area.max.y), 1.0, line);

        let content = area.width() - SIDE - 30.0;
        let body = self.turn(area, rect(area.max.x - content, area.min.y, content, area.height()));
        let all = SECTIONS.iter().flat_map(|(_, pages)| pages.iter());
        let page =
            all.clone().find(|(page, ..)| *page == self.settings.page).map_or(Word::Settings, |page| page.2);
        let mut start = body.min.x;
        let mut title = self.say(page).to_string();
        let above = BELOW.iter().find(|(page, _)| *page == self.settings.page).map(|(_, above)| *above);
        if self.settings.list.is_some() || above.is_some() {
            let place = self.turn(body, rect(body.min.x, body.min.y, 34.0, 34.0));
            let r = spot(ui, "back", place, false);
            let way = if self.language.starts_right() { icons::CHEVRON_RIGHT } else { icons::CHEVRON_LEFT };
            ui.painter().icon(place.center(), 18.0, way, color);
            if r.clicked && self.settings.list.take().is_none() {
                self.turn_to(above.unwrap_or(Page::Look));
            }
            start += 44.0;
        }
        if let Some(act) = self.settings.list {
            title = self.name_of_list(act);
        }
        let bold = TextStyle::new(22.0).weight(Weight::Bold).max_lines(1);
        let place = rect(start, body.min.y, body.max.x - start - 48.0, 36.0);
        self.write(ui, self.turn(body, place), &title, bold, color);
        let place = self.turn(body, rect(body.max.x - 34.0, body.min.y, 34.0, 34.0));
        let r = spot(ui, "close", place, false);
        ui.painter().icon(place.center(), 18.0, icons::CLOSE, color);
        if r.clicked {
            self.open = None;
        }
        self.wait_for_answer(ui);
        if let Some(wait) = self.settle(false) {
            ui.ctx.request_repaint_after(wait);
        }
        let rest = Rect::from_min_max(vec2(body.min.x, body.min.y + 50.0), body.max);
        self.follow_list();
        if let Some(act) = self.open_list() {
            if matches!(act, Act::Accent | Act::PointerColor | Act::Ground) {
                return self.choose_color(ui, rest, act);
            }
            if !matches!(act, Act::DateForm | Act::BarForm) {
                return self.show_list(ui, rest, act);
            }
        }
        if self.settings.read != Some(self.settings.page) {
            return;
        }
        ui.at(Id::new(("page", self.settings.page as usize, self.settings.list.is_some())), rest, |ui| {
            Scroll::vertical().height(rest.height()).show(ui, |ui| self.show_page(ui));
        });
    }

    pub fn show_languages(&mut self) {
        self.show_settings(Page::Language);
    }

    /// Opens the settings on a page, or turns to it if they are open.
    pub(super) fn show_settings(&mut self, page: Page) {
        if self.open != Some(View::Settings) {
            self.toggle(View::Settings);
        }
        self.turn_to(page);
    }

    pub(super) fn turn_to(&mut self, page: Page) {
        // A command can ask for a page that is not there.
        let page = if self.has_page(page) { page } else { Page::default() };
        (self.settings.page, self.settings.list) = (page, None);
        // Somebody who searches does not have to look for the rest as well.
        self.settings.is_open = !self.settings.search.trim().is_empty();
        self.read_settings();
    }

    fn name(&self, word: Word) -> String {
        self.say(word).to_string()
    }

    /// The name of a program by that of its file.
    pub(super) fn app_name(&self, file: &str) -> String {
        let id = file.trim_end_matches(".desktop");
        self.apps.iter().find(|app| app.id == id).map_or(id, |app| &app.name).to_string()
    }

    fn name_of_list(&self, act: Act) -> String {
        const OPENERS: [Word; 7] =
            [Word::Browser, Word::Mail, Word::Pictures, Word::Video, Word::Music, Word::TextFiles, Word::Pdf];
        self.name(match act {
            Act::Accent => Word::Accent,
            Act::PointerColor => Word::PointerColor,
            Act::Ground => Word::GroundColor,
            Act::Key(_) => Word::KeysPage,
            Act::Font => Word::Font,
            Act::Mode => Word::Resolution,
            Act::Output => Word::PlayOn,
            Act::Input => Word::ListenWith,
            Act::Layout => Word::Layouts,
            Act::Zone => Word::TimeZone,
            Act::Startup => Word::AtLogin,
            Act::DateForm => Word::DateForm,
            Act::BarForm => Word::BarForm,
            Act::Opener(kind) => OPENERS[kind],
            _ => Word::Settings,
        })
    }

    /// What has to be done when the window closes, in whatever way.
    pub fn end_settings(&mut self) {
        self.settle(true);
        self.undo_screens();
        self.settings.scale = None;
        (self.settings.list, self.settings.listed, self.settings.read) = (None, None, None);
        self.settings.search.clear();
    }

    pub fn forget_screen(&mut self, screen: u32) {
        self.places.remove(&screen);
        // The bar that would take it away is gone.
        self.forget_peek(screen);
    }

    /// Starts what the person wants after every login, but not again when only the desktop does.
    pub fn start_programs(&self) {
        let Some(folder) = std::env::var_os("XDG_RUNTIME_DIR") else { return };
        let session = std::env::var("LABWC_PID").unwrap_or_default();
        let mark = Path::new(&folder).join("undora-started");
        if std::fs::read_to_string(&mark).is_ok_and(|text| text == session) {
            return;
        }
        _ = std::fs::write(mark, session);
        let ids = startup();
        let before = self.last_programs();
        let is_wanted = |app: &&App| ids.contains(&app.id) || before.contains(&app.id);
        self.apps.iter().filter(is_wanted).for_each(App::start);
        if kept("phones").is_some_and(|text| text.trim() == "on") {
            run(&["kdeconnectd"]);
        }
    }

    /// The programs of GTK follow, as they do with the look.
    pub(super) fn set_still(&mut self, still: bool) {
        self.still = still;
        keep("animations", if still { "off\n" } else { "on\n" });
        let value = if still { "false" } else { "true" };
        run(&["gsettings", "set", "org.gnome.desktop.interface", "enable-animations", value]);
        self.later(Act::Animations);
    }

    /// The look of the first day. What the person has is only gone after a question.
    pub fn usual_look(&mut self) {
        self.take_style(Style::default());
    }

    /// What another program has put into the files of the person. Without this, the next change
    /// here would write the old choices over them.
    pub fn read_again(&mut self) {
        self.pins = choices::pins();
        let still = is_still();
        if still != self.still {
            self.set_still(still);
        }
        self.dark = look::is_dark();
        self.take_style(Style::read());
        self.set_dark(self.dark);
    }

    /// Everything that it says, at once.
    pub(super) fn take_style(&mut self, style: Style) {
        let was_warm = std::mem::replace(&mut self.style, style).warmth;
        if self.warm && was_warm != self.style.warmth {
            self.set_warm(true);
        }
        self.follow_calendar();
        self.show_paper();
        look::tell_accent(&self.style, self.dark);
        self.style.tell_windows(self.dark);
    }

    /// The next way in which the windows arrange themselves.
    pub fn next_tiling(&mut self) {
        self.arrange(TILINGS[(self.style.tiling + 1) % TILINGS.len()]);
    }

    pub fn arrange(&mut self, way: &str) {
        self.style.tiling = TILINGS.iter().position(|known| *known == way).unwrap_or(0);
        self.style.keep();
        self.style.tell_windows(self.dark);
    }
}

/// How large the letters of programs can be, in percent.
pub(super) const TEXT_SIZES: std::ops::RangeInclusive<u32> = 75..=250;

/// Where messages can appear, in the words of mako.
pub(super) const CORNERS: [&str; 4] = ["top-left", "top-right", "bottom-left", "bottom-right"];

pub(super) const INTERFACE: &str = "org.gnome.desktop.interface";
pub(super) const ACCESS: &str = "org.gnome.desktop.a11y.interface";
const PRIVACY: &str = "org.gnome.desktop.privacy";
pub(super) const SOUND: &str = "org.gnome.desktop.sound";

/// Whether the person has turned off everything that moves.
pub fn is_still() -> bool {
    kept("animations").is_some_and(|text| text.trim() == "off")
}

/// Whether what the desktop shows has to stand out more.
pub(super) fn is_strong() -> bool {
    system::setting(ACCESS, "high-contrast") == "true"
}

pub(super) fn is_smart() -> bool {
    kept("smart").is_none_or(|text| text.trim() != "off")
}
