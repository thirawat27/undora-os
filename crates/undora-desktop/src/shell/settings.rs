//! One place for the settings: what the desktop can change itself, and the way to the programs
//! that change the rest.

mod lists;

pub(super) use lists::Choice;

use super::*;
use crate::resources;
use crate::style::{ACCENTS, GROUNDS, POINTERS, Style, TILINGS, fonts, read_color, to_hex, write_color};
use crate::system::{self, CAPS, CHANGES, Device, Hands, Screen};
use std::time::Instant;

/// The settings that have a program of their own, each with its picture.
pub(super) const PAGES: [(&str, Word, &[&str]); 17] = [
    ("network", Word::Network, &["nm-connection-editor"]),
    ("bluetooth", Word::Bluetooth, &["blueman-manager"]),
    ("sound", Word::Mixer, &["pavucontrol"]),
    ("printer", Word::Printers, &["system-config-printer"]),
    ("language", Word::Language, &["undora-desktop", "languages"]),
    ("files", Word::Files, &["thunar-settings"]),
    ("update", Word::Updates, &["gnome-software", "--mode=updates"]),
    ("tools", Word::Tools, &["undora", "tools"]),
    ("monitor", Word::Health, &["undora", "doctor", "--window"]),
    ("security", Word::Security, &["undora", "security", "--window"]),
    ("password", Word::ChangePassword, &["undora", "password"]),
    ("logs", Word::TaskManager, &["xfce4-taskmanager"]),
    ("trash", Word::Trash, &["thunar", "trash:///"]),
    ("tablet", Word::PairAndSend, &["kdeconnect-app"]),
    ("users", Word::MadeBy, &["xdg-open", "https://github.com/thirawat27"]),
    ("users", Word::People, &["undora", "people", "--window"]),
    ("camera", Word::MyPicture, &["undora", "people", "face", "--window"]),
];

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

/// A group: its name and its pages.
type Section = (Word, &'static [(Page, &'static str, Word)]);

const SECTIONS: [Section; 3] = [
    (
        Word::Personal,
        &[
            (Page::Look, "palette", Word::Personalize),
            (Page::Desk, "wallpaper", Word::DesktopPage),
            (Page::Bar, "bar", Word::BarPage),
            (Page::Windows, "windows-arranged", Word::WindowsPage),
            (Page::Notifications, "message", Word::Messages),
            (Page::Accessibility, "accessibility", Word::Accessibility),
            (Page::Language, "language", Word::Language),
        ],
    ),
    (
        Word::Devices,
        &[
            (Page::Display, "display", Word::Display),
            (Page::Sound, "sound", Word::Volume),
            (Page::Mouse, "mouse", Word::Mouse),
            (Page::Keyboard, "keyboard", Word::Keyboard),
            (Page::Keys, "shortcuts", Word::KeysPage),
            (Page::Connections, "network", Word::Connections),
            (Page::Phones, "phone", Word::Phones),
            (Page::Power, "energy", Word::Power),
        ],
    ),
    (
        Word::System,
        &[
            (Page::Apps, "program", Word::Apps),
            (Page::Storage, "disk", Word::Storage),
            (Page::Resources, "monitor", Word::Resources),
            (Page::Time, "clock", Word::DateTime),
            (Page::Account, "users", Word::Account),
            (Page::Privacy, "security", Word::Privacy),
            (Page::Ai, "ai", Word::AiPrograms),
            (Page::Care, "tools", Word::Care),
            (Page::About, "computer", Word::About),
        ],
    ),
];

/// Pages that are reached from another one, so that the list at the side stays short. The search
/// shows them all.
const BELOW: [(Page, Page); 3] =
    [(Page::Keys, Page::Keyboard), (Page::Phones, Page::Connections), (Page::Resources, Page::Storage)];

/// What a page changes itself, for the search.
const INSIDE: [(Page, &[Word]); 22] = [
    (
        Page::Windows,
        &[
            Word::Arranged,
            Word::Gap,
            Word::Others,
            Word::Frame,
            Word::Workspaces,
            Word::Swipe,
            Word::EachScreen,
            Word::Stage,
            Word::Buttons,
            Word::Shadows,
            Word::SnapEdge,
            Word::FollowMouse,
            Word::NewPlace,
        ],
    ),
    (
        Page::Desk,
        &[
            Word::Wallpaper,
            Word::GroundColor,
            Word::PictureFit,
            Word::Darker,
            Word::ChangeAfter,
            Word::DeskIcons,
            Word::DeskClock,
            Word::Outline,
        ],
    ),
    (
        Page::Bar,
        &[
            Word::BarPlace,
            Word::BarApps,
            Word::BarHides,
            Word::BarNames,
            Word::BarDate,
            Word::BarForm,
            Word::Seconds,
            Word::BarPercent,
            Word::Solid,
        ],
    ),
    (Page::Keys, &[Word::KeysPage]),
    (Page::About, &[Word::ComputerName]),
    (
        Page::Look,
        &[
            Word::Font,
            Word::Corners,
            Word::Solid,
            Word::LightMode,
            Word::DarkMode,
            Word::Accent,
            Word::DarkEvening,
            Word::Animations,
            Word::Reset,
        ],
    ),
    (Page::Notifications, &[Word::DoNotDisturb, Word::MessageTime, Word::MessageCorner]),
    (
        Page::Accessibility,
        &[Word::TextSize, Word::PointerSize, Word::Magnifier, Word::Contrast, Word::Scale, Word::Animations],
    ),
    (
        Page::Display,
        &[
            Word::Scale,
            Word::Resolution,
            Word::Turned,
            Word::Brightness,
            Word::Mirror,
            Word::NightLight,
            Word::Warmth,
            Word::WarmEvening,
            Word::VariableRate,
        ],
    ),
    (Page::Sound, &[Word::SystemSounds, Word::PlayOn, Word::Microphone, Word::ListenWith, Word::Mixer]),
    (
        Page::Mouse,
        &[
            Word::PointerColor,
            Word::PointerSpeed,
            Word::Natural,
            Word::LeftHanded,
            Word::Tap,
            Word::PointerSize,
            Word::WheelSpeed,
            Word::Faster,
            Word::DoubleClick,
            Word::WhileTyping,
            Word::MiddleClick,
        ],
    ),
    (
        Page::Keyboard,
        &[
            Word::Layouts,
            Word::ChangeKeys,
            Word::CapsLock,
            Word::NumLock,
            Word::RepeatRate,
            Word::RepeatDelay,
        ],
    ),
    (Page::Connections, &[Word::Network, Word::Bluetooth, Word::Printers]),
    (Page::Phones, &[Word::ConnectDevices, Word::PairAndSend]),
    (
        Page::Power,
        &[
            Word::Battery,
            Word::ScreenOff,
            Word::LockAfter,
            Word::SleepAfter,
            Word::LidClosed,
            Word::PowerButton,
        ],
    ),
    (Page::Apps, &[Word::Browser, Word::Mail, Word::Pictures, Word::Video, Word::Music, Word::AtLogin]),
    (Page::Storage, &[Word::Disk, Word::Trash, Word::OldTrash]),
    (Page::Resources, &[Word::Smart, Word::Memory, Word::TaskManager]),
    (
        Page::Time,
        &[
            Word::AutoTime,
            Word::TimeZone,
            Word::HalfDays,
            Word::DateForm,
            Word::BarForm,
            Word::Seconds,
            Word::WeekStart,
            Word::WeekNumbers,
            Word::YearCount,
        ],
    ),
    (Page::Account, &[Word::ChangePassword, Word::Guest, Word::People, Word::MyPicture, Word::AutoLogin]),
    (Page::Ai, &[Word::AiConnect, Word::CopyConnection, Word::AiLevel, Word::StopAi]),
    (Page::Privacy, &[Word::Firewall, Word::RecentFiles, Word::ClipboardKept, Word::Lock, Word::Security]),
];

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

/// The wallpapers beside the usual one, which `undora-wallpapers` draws.
const PAPERS: [&str; 6] = ["plume", "geode", "tide", "ember", "pebbles", "mist"];
/// Monday, Saturday and Sunday: somewhere in the world weeks start on them.
const WEEK_STARTS: [usize; 3] = [0, 5, 6];
const MAGNIFIER: &str = "Super  +   /   Super  \u{2212}";
/// What the lid and the power button can do: in the words of `undora` and logind, and in ours.
type Button = (&'static str, [(&'static str, Word); 3]);
const BUTTONS: [Button; 2] = [
    ("lid", [("suspend", Word::Sleep), ("lock", Word::Lock), ("ignore", Word::Nothing)]),
    ("power", [("poweroff", Word::ShutDown), ("suspend", Word::Sleep), ("ignore", Word::Nothing)]),
];
/// For what opens a kind of file, in the order of `system::KINDS`.
const PICTURES_OF_OPENERS: [&str; 7] =
    ["browser", "mail", "file-picture", "file-video", "file-sound", "file-text", "file-pdf"];
const PAPERS_FOLDER: &str = "/usr/share/backgrounds/undora/more";
const IN_A_ROW: usize = 4;
const BETWEEN: f32 = 6.0;

const SIDE: f32 = 208.0;
const ROW: f32 = 52.0;
const NOTE: f32 = 40.0;
const GAP: f32 = 12.0;
/// How long a new picture of the screen waits for somebody who can see it.
const TRIAL: Duration = Duration::from_secs(15);

/// What the pages show, read when one of them opens.
#[derive(Default)]
pub(super) struct Settings {
    page: Page,
    /// What is typed above the pages.
    search: String,
    /// What the list shows that is open in the place of the page.
    list: Option<Act>,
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
        ui.at(Id::new("find"), place, |ui| {
            // A field has a ground of its own only on glass; here nobody would see where it is.
            ui.surface.glass = true;
            ui.add(TextField::new(hint, &mut self.settings.search).search().width(SIDE))
        });
        let side =
            Rect::from_min_max(vec2(area.min.x, area.min.y + 48.0), vec2(area.min.x + SIDE, area.max.y));
        let side = self.turn(area, side);
        ui.at(Id::new("side"), side, |ui| {
            Scroll::vertical().height(side.height()).show(ui, |ui| self.side(ui));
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
        if let Some(act) = self.settings.list {
            if matches!(act, Act::Accent | Act::PointerColor) {
                return self.choose_color(ui, rest, act);
            }
            if !matches!(act, Act::DateForm | Act::BarForm) {
                return self.show_list(ui, rest, act);
            }
        }
        if self.settings.page == Page::Language && self.settings.list.is_none() {
            return self.languages(ui, rest);
        }
        ui.at(Id::new(("page", self.settings.page as usize, self.settings.list.is_some())), rest, |ui| {
            Scroll::vertical().height(rest.height()).show(ui, |ui| self.show_page(ui));
        });
    }

    /// All pages, or those in which something has the name that is searched.
    fn side(&mut self, ui: &mut Ui) {
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let wanted = self.settings.search.trim().to_lowercase();
        let is_below = |page: Page| BELOW.iter().any(|(below, _)| *below == page);
        let fits = |page: &(Page, &str, Word)| {
            self.is_page_for(page, &wanted) && !(wanted.is_empty() && is_below(page.0))
        };
        let shown: Vec<_> = SECTIONS
            .iter()
            .map(|(group, pages)| (*group, pages.iter().filter(|page| fits(page)).collect::<Vec<_>>()))
            .filter(|(_, pages)| !pages.is_empty())
            .collect();
        let count: usize = shown.iter().map(|(_, pages)| pages.len()).sum();
        let height = shown.len() as f32 * 34.0 + count as f32 * 36.0;
        let area = ui.allocate(vec2(ui.available_width(), height.max(30.0)));
        let mut top = area.min.y;
        let mut chosen = None;
        if shown.is_empty() {
            self.write(ui, area, self.say(Word::NothingFound), TextStyle::new(13.0), quiet);
        }
        for (group, pages) in shown {
            let place = self.turn(area, rect(area.min.x + 10.0, top, area.width() - 20.0, 24.0));
            let bold = TextStyle::new(12.0).weight(Weight::Bold).max_lines(1);
            self.write(ui, place, self.say(group), bold, quiet);
            top += 26.0;
            for (page, drawing, word) in pages {
                let place = self.turn(area, rect(area.min.x, top, area.width() - 6.0, 34.0));
                let r = spot(ui, ("side", *word as usize), place, false);
                let above = BELOW.contains(&(self.settings.page, *page)) && wanted.is_empty();
                if self.settings.page == *page || above {
                    ui.painter().fill(place, 10.0, self.tint());
                }
                let sign = rect(place.min.x + 10.0, place.min.y + 5.0, 24.0, 24.0);
                show_drawing(ui, self.turn(place, sign), drawing);
                let text = rect(place.min.x + 44.0, place.min.y, place.width() - 50.0, 34.0);
                let style = TextStyle::new(13.5).max_lines(1);
                self.write(ui, self.turn(place, text), self.say(*word), style, color);
                if r.clicked {
                    chosen = Some(*page);
                }
                top += 36.0;
            }
            top += 8.0;
        }
        if let Some(page) = chosen {
            self.turn_to(page);
        }
    }

    fn is_page_for(&self, (page, _, word): &(Page, &str, Word), wanted: &str) -> bool {
        let inside = INSIDE.iter().find(|(known, _)| known == page).map_or(&[][..], |(_, words)| words);
        std::iter::once(word).chain(inside).any(|word| self.say(*word).to_lowercase().contains(wanted))
    }

    /// The pages for the search of the start menu: the picture and the name of each.
    pub(super) fn pages_for(&self, wanted: &str) -> Vec<(Page, &'static str, Word)> {
        let all = SECTIONS.iter().flat_map(|(_, pages)| pages.iter());
        all.filter(|page| self.is_page_for(page, wanted)).copied().collect()
    }

    pub(super) fn turn_to(&mut self, page: Page) {
        (self.settings.page, self.settings.list) = (page, None);
        // Somebody who searches does not have to look for the rest as well.
        self.settings.is_open = !self.settings.search.trim().is_empty();
        self.read_settings();
    }

    /// What most people come for, and after a click the rest: a long list of choices makes tired.
    fn cards(&self) -> Vec<Card> {
        let (mut first, mut rest) = (Vec::new(), Vec::new());
        for card in self.all_cards() {
            let (extra, usual): (Vec<Row>, Vec<Row>) =
                card.rows.into_iter().partition(|row| self.is_extra(row));
            // What there is to say about all of them stands with the first ones.
            let note = if usual.is_empty() { None } else { card.note };
            let rest_note = if usual.is_empty() { card.note } else { None };
            if !usual.is_empty() {
                first.push(Card { rows: usual, note });
            }
            if !extra.is_empty() {
                rest.push(Card { rows: extra, note: rest_note });
            }
        }
        // A click for one or two rows is not worth it.
        if rest.iter().map(|card| card.rows.len()).sum::<usize>() < 3 {
            return self.all_cards();
        }
        if !rest.is_empty() {
            first.push(Card { rows: vec![Row::More], note: None });
            if self.shows_all() {
                first.append(&mut rest);
            }
        }
        first
    }

    fn shows_all(&self) -> bool {
        if self.settings.list.is_some() { self.settings.has_parts } else { self.settings.is_open }
    }

    fn is_extra(&self, row: &Row) -> bool {
        let act = match row {
            Row::Switch(_, _, act) | Row::Pick(_, _, act) | Row::Slide(_, _, _, act) => *act,
            Row::List(_, _, act) | Row::Ask(_, _, act) => *act,
            Row::Fact(..) => return self.settings.page == Page::Windows,
            _ => return false,
        };
        match self.settings.page {
            _ if matches!(act, Act::FormPart(_)) => true,
            Page::Look => matches!(act, Act::Corners | Act::Solid | Act::Animations | Act::Reset),
            Page::Desk => matches!(act, Act::Dim | Act::Change | Act::Outline),
            Page::Bar => {
                matches!(act, Act::Solid | Act::BarNames | Act::BarPercent | Act::Seconds | Act::BarForm)
            }
            Page::Windows => {
                !matches!(act, Act::Tiling | Act::Snap | Act::Spaces | Act::EachScreen | Act::Buttons)
            }
            Page::Display => matches!(act, Act::Turn | Act::VariableRate | Act::Warmth),
            Page::Mouse => {
                matches!(act, Act::Faster | Act::Double | Act::Middle | Act::Wheel | Act::Typing)
            }
            Page::Keyboard => matches!(act, Act::Caps | Act::Numbers | Act::Rate | Act::Delay),
            Page::Time => {
                matches!(act, Act::Seconds | Act::WeekStart | Act::WeekNumbers | Act::YearCount)
            }
            _ => false,
        }
    }

    fn all_cards(&self) -> Vec<Card> {
        let own = &self.settings;
        if let Some(act @ (Act::DateForm | Act::BarForm)) = own.list {
            return self.form_cards(act);
        }
        let mut cards = Vec::new();
        let mut card = |rows: Vec<Row>, note: Option<Word>| cards.push(Card { rows, note });
        let percent = |value: u32| format!("{value}%");
        let pick = |words: &[Word], now: usize| -> Vec<(String, bool)> {
            words.iter().enumerate().map(|(index, word)| (self.name(*word), index == now)).collect()
        };
        let slide = |word: Word, value: u32, text: String, act: Act| {
            let (least, most) = self.span(act);
            Row::Slide(word, (value as f32 - least) / (most - least), text, act)
        };
        let minutes = |value: u32| {
            if value == 0 { self.say(Word::Never).to_string() } else { self.minutes(value) }
        };
        let gigabytes = |bytes: u64| format!("{:.1} GB", bytes as f64 / 1_073_741_824.0);
        let part = |(used, all): (u64, u64)| used as f32 / all.max(1) as f32;
        match own.page {
            Page::Look => {
                card(vec![Row::Looks], None);
                card(
                    vec![
                        Row::Colors(Word::Accent, ACCENTS, self.style.accent, Act::Accent),
                        Row::List(self.name(Word::Font), self.style.font.clone(), Act::Font),
                    ],
                    None,
                );
                let corners = format!("{} px", self.style.corners);
                card(
                    vec![
                        slide(Word::Corners, self.style.corners, corners, Act::Corners),
                        slide(Word::Solid, self.style.solid, percent(self.style.solid), Act::Solid),
                    ],
                    None,
                );
                card(vec![Row::Switch(Word::Animations, !self.still, Act::Animations)], None);
                let evening = Row::Switch(Word::DarkEvening, self.style.dark_evening, Act::DarkEvening);
                card(vec![evening], Some(Word::EveningNote));
                let reset = Row::Ask(Word::Reset, String::new(), Act::Reset);
                card(vec![reset], Some(Word::ResetNote));
            }
            Page::Desk => {
                let style = &self.style;
                let now = match &style.picture {
                    Some(picture) => usize::from(!picture.starts_with(PAPERS_FOLDER)),
                    None => style.ground.map_or(0, |_| 2),
                };
                let pictures = pick(&[Word::Ours, Word::OwnPicture, Word::PlainColor], now);
                let mut rows = vec![Row::Pick(Word::Wallpaper, pictures, Act::Picture), Row::Papers];
                if now == 1 {
                    let ways = pick(&[Word::Fills, Word::Whole], usize::from(style.whole));
                    rows.push(Row::Pick(Word::PictureFit, ways, Act::Fit));
                }
                if now == 2 || (now == 1 && style.whole) {
                    let ground = style.ground.unwrap_or(GROUNDS[0]);
                    rows.push(Row::Colors(Word::GroundColor, GROUNDS, ground, Act::Ground));
                }
                rows.push(slide(Word::Darker, style.dim, percent(style.dim), Act::Dim));
                card(rows, None);
                if style.picture.is_some() {
                    let times = CHANGES_OF_PICTURE.map(|(time, name)| {
                        let name = if time == 0 { self.name(Word::Never) } else { name.to_string() };
                        (name, time == style.change)
                    });
                    let row = Row::Pick(Word::ChangeAfter, times.to_vec(), Act::Change);
                    card(vec![row], Some(Word::ChangeNote));
                }
                let icons = pick(&[Word::Hidden, Word::Small, Word::Medium, Word::Large], own.icons);
                card(vec![Row::Pick(Word::DeskIcons, icons, Act::Icons)], None);
                let mut rows = vec![Row::Switch(Word::DeskClock, style.clock, Act::DeskClock)];
                if style.clock {
                    rows.push(Row::Switch(Word::Outline, style.outline, Act::Outline));
                }
                card(rows, None);
            }
            Page::Bar => {
                let style = &self.style;
                let edges = pick(&[Word::Below, Word::Above], usize::from(style.bar_above));
                let places = pick(&[Word::AtStart, Word::InMiddle], usize::from(style.bar_middle));
                card(
                    vec![
                        Row::Pick(Word::BarPlace, edges, Act::BarPlace),
                        Row::Pick(Word::BarApps, places, Act::BarApps),
                        slide(Word::Solid, style.solid, percent(style.solid), Act::Solid),
                    ],
                    None,
                );
                let hides = Row::Switch(Word::BarHides, style.bar_hides, Act::BarHides);
                card(vec![hides], Some(Word::BarHidesNote));
                let mut rows = vec![
                    Row::Switch(Word::BarNames, style.bar_names, Act::BarNames),
                    Row::Switch(Word::BarPercent, style.bar_percent, Act::BarPercent),
                    Row::Switch(Word::Seconds, style.seconds, Act::Seconds),
                    Row::Switch(Word::BarDate, style.bar_date, Act::BarDate),
                ];
                if style.bar_date {
                    let form = Now::read().date(&style.bar_form, &self.language);
                    rows.push(Row::List(self.name(Word::BarForm), form, Act::BarForm));
                }
                card(rows, None);
            }
            Page::Keys => {
                let key = |(index, id): (usize, &String)| {
                    let name = if id.is_empty() { self.name(Word::Nothing) } else { self.app_name(id) };
                    Row::List(format!("Super+F{}", index + 1), name, Act::Key(index))
                };
                card(own.hands.keys.iter().enumerate().map(key).collect(), Some(Word::KeysNote));
                let known = [
                    (Word::Settings, "Super+I"),
                    (Word::Files, "Super+E"),
                    (Word::Lock, "Super+L"),
                    (Word::ClipboardKept, "Super+V"),
                    (Word::Arranged, "Super+T"),
                    (Word::JustClosed, "Super+Z"),
                    (Word::Close, "Alt+F4"),
                    (Word::Magnifier, MAGNIFIER),
                    (Word::WindowsPage, "Super+1 \u{2013} 9"),
                ];
                let known = known.map(|(word, key)| Row::Fact(self.name(word), key.to_string()));
                card(known.into(), None);
            }
            Page::Notifications => {
                card(vec![Row::Switch(Word::DoNotDisturb, self.quiet, Act::Quiet)], Some(Word::QuietNote));
                let seconds = format!("{} s", own.message_time);
                card(
                    vec![
                        slide(Word::MessageTime, own.message_time, seconds, Act::MessageTime),
                        Row::Pick(
                            Word::MessageCorner,
                            ["\u{2196}", "\u{2197}", "\u{2199}", "\u{2198}"]
                                .into_iter()
                                .enumerate()
                                .map(|(index, sign)| (sign.to_string(), index == own.message_corner))
                                .collect(),
                            Act::MessageCorner,
                        ),
                    ],
                    None,
                );
            }
            Page::Windows => {
                let style = &self.style;
                let names = [Word::Free, Word::Halves, Word::MainAndSide].into_iter().enumerate();
                let ways = names.map(|(index, word)| (self.name(word), index == style.tiling)).collect();
                card(
                    vec![
                        Row::Pick(Word::Arranged, ways, Act::Tiling),
                        slide(Word::Gap, style.gap, format!("{} px", style.gap), Act::Gap),
                    ],
                    Some(Word::ArrangedNote),
                );
                let places =
                    pick(&[Word::Stepped, Word::InMiddle, Word::FreePlace, Word::AtPointer], style.place);
                let sides = pick(&[Word::AtLeft, Word::AtRight], usize::from(!style.buttons_left));
                card(
                    vec![
                        Row::Pick(Word::NewPlace, places, Act::NewPlace),
                        Row::Pick(Word::Buttons, sides, Act::Buttons),
                        Row::Switch(Word::SnapEdge, style.snap, Act::Snap),
                        Row::Switch(Word::FollowMouse, style.follow, Act::Follow),
                    ],
                    None,
                );
                let frame = format!("{} px", style.frame);
                card(
                    vec![
                        slide(Word::Others, style.others, percent(style.others), Act::Others),
                        slide(Word::Frame, style.frame, frame, Act::Frame),
                        Row::Switch(Word::Shadows, style.shadows, Act::Shadows),
                    ],
                    None,
                );
                card(
                    vec![
                        slide(Word::Workspaces, style.spaces, style.spaces.to_string(), Act::Spaces),
                        Row::Switch(Word::Swipe, style.swipe, Act::Swipe),
                    ],
                    Some(Word::StashNote),
                );
                card(
                    vec![Row::Switch(Word::EachScreen, style.screens, Act::EachScreen)],
                    Some(Word::EachScreenNote),
                );
                let keys = [
                    (Word::SwapScreens, "Super+Shift+O"),
                    (Word::Stage, "Super+P"),
                    (Word::Frozen, "Super+Shift+P"),
                ];
                let keys = keys.map(|(word, key)| Row::Fact(self.name(word), key.to_string()));
                card(keys.into(), Some(Word::StageNote));
            }
            Page::Accessibility => {
                let text = percent(own.text_size);
                card(vec![slide(Word::TextSize, own.text_size, text, Act::TextSize)], Some(Word::TextNote));
                let size = format!("{} px", own.hands.pointer);
                card(
                    vec![
                        slide(Word::PointerSize, own.hands.pointer, size, Act::PointerSize),
                        Row::Fact(self.name(Word::Magnifier), MAGNIFIER.to_string()),
                        Row::Switch(Word::Contrast, own.contrast, Act::Contrast),
                        Row::Switch(Word::Animations, !self.still, Act::Animations),
                    ],
                    None,
                );
            }
            Page::Language => {}
            Page::Display => {
                if let Some((_, since)) = &own.before {
                    let left = TRIAL.saturating_sub(since.elapsed()).as_secs() + 1;
                    card(vec![Row::Keep(left)], None);
                }
                if own.screens.len() > 1 {
                    card(vec![Row::Screens], Some(Word::ScreensNote));
                }
                if let Some(screen) = own.screens.get(own.screen) {
                    let mut rows = Vec::new();
                    if own.screens.len() > 1 {
                        rows.push(Row::Switch(Word::UseScreen, screen.on, Act::UseScreen));
                    }
                    if screen.on {
                        let mode = screen.mode.map(|mode| mode.name()).unwrap_or_default();
                        if !screen.modes.is_empty() {
                            rows.push(Row::List(self.say(Word::Resolution).to_string(), mode, Act::Mode));
                        }
                        let scale = own.scale.unwrap_or(screen.scale);
                        rows.push(slide(Word::Scale, scale, percent(scale), Act::Scale));
                        let turns = (0..4).map(|turn| (format!("{}°", turn * 90), turn == screen.turn));
                        rows.push(Row::Pick(Word::Turned, turns.collect(), Act::Turn));
                        if own.screens.iter().filter(|screen| screen.on).count() > 1 {
                            let ways = [Word::ToLeft, Word::ToRight];
                            let ways = ways.map(|word| (self.say(word).to_string(), false)).to_vec();
                            rows.push(Row::Pick(Word::Place, ways, Act::Order));
                        }
                    }
                    card(rows, None);
                }
                let mut rows = Vec::new();
                if own.screens.iter().filter(|screen| screen.on).count() > 1 {
                    rows.push(Row::Switch(Word::Mirror, own.mirrors, Act::Mirror));
                }
                rows.push(Row::Switch(Word::VariableRate, self.style.variable_rate, Act::VariableRate));
                if let Some(brightness) = self.brightness {
                    rows.push(Row::Slide(
                        Word::Brightness,
                        brightness,
                        percent((brightness * 100.0).round() as u32),
                        Act::Brightness,
                    ));
                }
                card(rows, None);
                let warmth = self.style.warmth;
                card(
                    vec![
                        Row::Switch(Word::NightLight, self.warm, Act::Night),
                        // To the right it becomes warmer, which are fewer kelvin.
                        Row::Slide(
                            Word::Warmth,
                            (5500 - warmth.min(5500)) as f32 / 3000.0,
                            format!("{warmth} K"),
                            Act::Warmth,
                        ),
                        Row::Switch(Word::WarmEvening, self.style.warm_evening, Act::WarmEvening),
                    ],
                    Some(Word::EveningNote),
                );
            }
            Page::Sound => {
                let name = |devices: &[Device]| {
                    let chosen = devices.iter().find(|device| device.chosen);
                    chosen.map_or(self.say(Word::Missing).to_string(), |device| device.name.clone())
                };
                let out = self.say(Word::PlayOn).to_string();
                card(
                    vec![
                        Row::Slide(
                            Word::Volume,
                            self.volume,
                            percent((self.volume * 100.0).round() as u32),
                            Act::Volume,
                        ),
                        Row::List(out, name(&own.sound[0]), Act::Output),
                    ],
                    None,
                );
                let with = self.say(Word::ListenWith).to_string();
                let mut rows = vec![Row::List(with, name(&own.sound[1]), Act::Input)];
                if let Some(hearing) = own.hearing {
                    rows.insert(
                        0,
                        Row::Slide(
                            Word::Microphone,
                            hearing,
                            percent((hearing * 100.0).round() as u32),
                            Act::Hearing,
                        ),
                    );
                }
                card(rows, None);
                card(vec![Row::Switch(Word::SystemSounds, own.sounds, Act::Sounds), Row::Door(2)], None);
            }
            Page::Mouse => {
                let hands = &own.hands;
                let size = format!("{} px", hands.pointer);
                card(
                    vec![
                        Row::Colors(Word::PointerColor, POINTERS, self.style.pointer, Act::PointerColor),
                        slide(Word::PointerSize, hands.pointer, size, Act::PointerSize),
                    ],
                    None,
                );
                card(
                    vec![
                        Row::Slide(
                            Word::PointerSpeed,
                            (hands.speed + 1.0) / 2.0,
                            format!("{:+.0}", hands.speed * 100.0),
                            Act::Speed,
                        ),
                        Row::Switch(Word::Faster, hands.faster, Act::Faster),
                        slide(Word::DoubleClick, hands.double, format!("{} ms", hands.double), Act::Double),
                        Row::Switch(Word::LeftHanded, hands.left, Act::Left),
                        Row::Switch(Word::MiddleClick, hands.middle, Act::Middle),
                    ],
                    None,
                );
                card(
                    vec![
                        slide(Word::WheelSpeed, hands.wheel, percent(hands.wheel), Act::Wheel),
                        Row::Switch(Word::Natural, hands.natural, Act::Natural),
                    ],
                    Some(Word::NaturalNote),
                );
                card(
                    vec![
                        Row::Switch(Word::Tap, hands.tap, Act::Tap),
                        Row::Switch(Word::WhileTyping, hands.typing, Act::Typing),
                    ],
                    None,
                );
            }
            Page::Keyboard => {
                let hands = &own.hands;
                let layouts = self.say(Word::Layouts).to_string();
                let names = hands.layouts.join(", ").to_uppercase();
                // It names the usual key.
                let note = (hands.change == 0).then_some(Word::LayoutNote);
                card(vec![Row::List(layouts, names, Act::Layout)], note);
                card(vec![Row::Below(Page::Keys)], None);
                let named = |all: &[(&str, &str)], now: usize| -> Vec<(String, bool)> {
                    let names = all.iter().enumerate();
                    names.map(|(index, (_, name))| (name.to_string(), index == now)).collect()
                };
                card(
                    vec![
                        Row::Pick(Word::ChangeKeys, named(&CHANGES, hands.change), Act::ChangeKeys),
                        Row::Pick(Word::CapsLock, named(&CAPS, hands.caps), Act::Caps),
                        Row::Switch(Word::NumLock, hands.numbers, Act::Numbers),
                    ],
                    None,
                );
                card(
                    vec![
                        slide(Word::RepeatRate, hands.rate, format!("{} / s", hands.rate), Act::Rate),
                        slide(Word::RepeatDelay, hands.delay, format!("{} ms", hands.delay), Act::Delay),
                    ],
                    None,
                );
            }
            Page::Connections => {
                card(vec![Row::Door(0), Row::Door(1), Row::Door(3)], None);
                card(vec![Row::Below(Page::Phones)], None);
            }
            Page::Phones => {
                let mut rows = vec![Row::Switch(Word::ConnectDevices, own.phones == Some(true), Act::Phones)];
                if own.phones == Some(true) {
                    rows.push(Row::Door(13));
                }
                card(rows, Some(Word::PhonesNote));
            }
            Page::Power => {
                let there = Power::ALL.iter().filter(|(power, ..)| own.powers.contains(power));
                let names: Vec<_> = there
                    .map(|(power, _, word)| (self.say(*word).to_string(), Some(*power) == self.power))
                    .collect();
                let mut rows = Vec::new();
                if names.is_empty() {
                    rows.push(Row::Fact(self.name(Word::Power), self.name(Word::Missing)));
                } else {
                    rows.push(Row::Pick(Word::Power, names, Act::Power));
                }
                if let Some((level, _)) = self.battery {
                    rows.push(Row::Level(Word::Battery, level as f32 / 100.0, format!("{level}%")));
                }
                card(rows, None);
                let words = [Word::ScreenOff, Word::LockAfter, Word::SleepAfter];
                let row = |(index, word): (usize, &Word)| {
                    let value = own.idle[index];
                    Row::Slide(*word, idle_place(value), minutes(value), Act::Idle(index))
                };
                card(words.iter().enumerate().map(row).collect(), None);
                let button = |place: usize| {
                    let ways = BUTTONS[place].1.iter();
                    ways.map(|(way, word)| (self.name(*word), own.buttons[place] == *way)).collect()
                };
                let mut rows = vec![Row::Pick(Word::PowerButton, button(1), Act::PowerButton)];
                if own.has_lid {
                    rows.insert(0, Row::Pick(Word::LidClosed, button(0), Act::Lid));
                }
                card(rows, None);
            }
            Page::Apps => {
                let words = [
                    Word::Browser,
                    Word::Mail,
                    Word::Pictures,
                    Word::Video,
                    Word::Music,
                    Word::TextFiles,
                    Word::Pdf,
                ];
                let rows = words.iter().zip(&own.openers).enumerate().map(|(index, (word, (now, _)))| {
                    let name = now.as_ref().map_or(self.name(Word::Missing), |id| self.app_name(id));
                    Row::List(self.name(*word), name, Act::Opener(index))
                });
                card(rows.collect(), None);
                let count = own.startup.len().to_string();
                card(vec![Row::List(self.name(Word::AtLogin), count, Act::Startup), Row::Door(5)], None);
            }
            Page::Storage => {
                if let Some((used, all)) = own.disk {
                    let text = format!("{} / {}", gigabytes(all.saturating_sub(used)), gigabytes(all));
                    card(vec![Row::Level(Word::Disk, part((used, all)), text)], None);
                }
                card(vec![Row::Door(12), Row::Switch(Word::OldTrash, own.old_trash, Act::OldTrash)], None);
                card(vec![Row::Below(Page::Resources), Row::Door(7)], None);
            }
            Page::Resources => {
                card(vec![Row::Switch(Word::Smart, self.smart, Act::Smart)], Some(Word::SmartNote));
                if let Some((used, all)) = own.memory {
                    let text = format!("{} / {}", gigabytes(used), gigabytes(all));
                    card(vec![Row::Level(Word::Memory, part((used, all)), text)], None);
                }
                let rows = own.largest.iter();
                let rows = rows.map(|(name, memory)| Row::Fact(name.clone(), format!("{} MB", memory >> 20)));
                card(rows.chain([Row::Door(11)]).collect(), None);
            }
            Page::Time => {
                let now = Now::read();
                let style = &self.style;
                let written = |form: &str| now.date(form, &self.language);
                let time = format!("{} · {}", now.time(style.half_days), written(dates::FULL));
                card(vec![Row::Fact(self.name(Word::DateTime), time)], None);
                let zone = own.zone.replace('_', " ");
                card(
                    vec![
                        Row::Switch(Word::AutoTime, own.auto_time, Act::AutoTime),
                        Row::List(self.name(Word::TimeZone), zone, Act::Zone),
                    ],
                    None,
                );
                card(
                    vec![
                        Row::List(self.name(Word::DateForm), written(&style.date), Act::DateForm),
                        Row::List(self.name(Word::BarForm), written(&style.bar_form), Act::BarForm),
                        Row::Switch(Word::HalfDays, style.half_days, Act::HalfDays),
                        Row::Switch(Word::Seconds, style.seconds, Act::Seconds),
                    ],
                    None,
                );
                let day =
                    |day: usize| (self.language.long_day(day).to_string(), day == self.language.first_day);
                let mut rows = vec![
                    Row::Pick(Word::WeekStart, WEEK_STARTS.map(day).to_vec(), Act::WeekStart),
                    Row::Switch(Word::WeekNumbers, style.weeks, Act::WeekNumbers),
                ];
                if self.language.has_two_years() {
                    let year = |since_christ: bool| {
                        let mut language = self.language.clone();
                        language.since_christ = since_christ;
                        (now.date("yyyy", &language), since_christ == style.since_christ)
                    };
                    let years = [false, true].map(year).to_vec();
                    rows.push(Row::Pick(Word::YearCount, years, Act::YearCount));
                }
                card(rows, None);
            }
            Page::Account => {
                let name = std::env::var("USER").unwrap_or_default();
                card(vec![Row::Fact(self.name(Word::Account), name), Row::Door(16), Row::Door(10)], None);
                card(
                    vec![Row::Switch(Word::AutoLogin, own.auto_login, Act::AutoLogin)],
                    Some(Word::AutoLoginNote),
                );
                card(vec![Row::Door(15)], None);
                card(vec![Row::Switch(Word::Guest, own.guest, Act::Guest)], Some(Word::NoPassword));
            }
            Page::Privacy => {
                card(
                    vec![Row::Switch(Word::Firewall, own.firewall, Act::Firewall)],
                    Some(Word::FirewallNote),
                );
                card(
                    vec![
                        Row::Switch(Word::RecentFiles, own.recent, Act::Recent),
                        Row::Switch(Word::ClipboardKept, own.clipboard, Act::Clipboard),
                    ],
                    Some(Word::ClipboardNote),
                );
                card(vec![Row::Door(9)], None);
            }
            Page::Ai => {
                if let Some(task) = &own.ai_task {
                    let sign = |index: usize| match index.cmp(&task.step) {
                        std::cmp::Ordering::Less => "✓",
                        std::cmp::Ordering::Equal => "…",
                        std::cmp::Ordering::Greater => "",
                    };
                    let steps = task.steps.iter().enumerate();
                    let mut rows = vec![Row::Ask(Word::StopAi, task.goal.clone(), Act::StopAi)];
                    rows.extend(steps.map(|(index, step)| {
                        Row::Fact(format!("{}. {step}", index + 1), sign(index).to_string())
                    }));
                    card(rows, None);
                }
                let connect = vec![Row::Switch(Word::AiConnect, own.ai, Act::AiConnect)];
                card(connect, Some(Word::AiConnectNote));
                let state = if own.copied { "✓" } else { "MCP" };
                let copy = Row::Ask(Word::CopyConnection, state.to_string(), Act::CopyConnection);
                card(vec![copy], Some(Word::CopyConnectionNote));
                if own.ai {
                    let (level, until) = own.ai_level;
                    let names = [Word::AskFirst, Word::Helper, Word::Automatic].into_iter().enumerate();
                    let names = names.map(|(index, word)| (self.name(word), index == level)).collect();
                    let abouts = [Word::AskFirstAbout, Word::HelperAbout, Word::AutomaticAbout];
                    let mut rows = vec![Row::Pick(Word::AiLevel, names, Act::AiLevel)];
                    if level > 0 {
                        let end = Now::at(until as i64).time(self.style.half_days);
                        rows.push(Row::Ask(
                            Word::StopAi,
                            self.say(Word::Until).replace("{}", &end),
                            Act::StopAi,
                        ));
                    }
                    card(rows, Some(abouts[level]));
                }
                if !own.ai_done.is_empty() {
                    let done = own.ai_done.iter();
                    card(done.map(|(what, time)| Row::Fact(what.clone(), time.clone())).collect(), None);
                }
            }
            Page::Care => card(vec![Row::Door(6), Row::Door(8), Row::Door(7)], None),
            Page::About => {
                card(vec![Row::Logo], None);
                let facts = own.facts.iter();
                let facts = facts.map(|(word, fact)| {
                    Row::Fact(word.map_or("Linux".to_string(), |word| self.name(word)), fact.clone())
                });
                card(facts.collect(), None);
                card(vec![Row::Ask(Word::ComputerName, own.host.clone(), Act::HostName)], None);
                card(vec![Row::Door(14)], None);
            }
        }
        cards
    }

    fn name(&self, word: Word) -> String {
        self.say(word).to_string()
    }

    fn minutes(&self, minutes: u32) -> String {
        format!("{minutes} {}", self.say(Word::Minutes))
    }

    /// The name of a program by that of its file.
    fn app_name(&self, file: &str) -> String {
        let id = file.trim_end_matches(".desktop");
        self.apps.iter().find(|app| app.id == id).map_or(id, |app| &app.name).to_string()
    }

    fn show_page(&mut self, ui: &mut Ui) {
        let cards = self.cards();
        let width = ui.available_width();
        let heights = |card: &Card| card.rows.iter().map(|row| row_height(row, width)).sum::<f32>();
        let all = |card: &Card| heights(card) + if card.note.is_some() { NOTE } else { 0.0 } + GAP;
        let area = ui.allocate(vec2(width, cards.iter().map(all).sum()));
        // The bar for scrolling stands beside them.
        let area = rect(area.min.x, area.min.y, area.width() - 10.0, area.height());
        let mut top = area.min.y;
        for (number, card) in cards.into_iter().enumerate() {
            let height = heights(&card);
            let ground = rect(area.min.x, top, area.width(), height);
            if !matches!(card.rows[..], [] | [Row::Looks | Row::Logo | Row::DatePreview | Row::Forms(_)]) {
                let color = ui.surface.fill().fade(0.5);
                ui.painter().fill(ground, 14.0, color);
            }
            for (index, row) in card.rows.into_iter().enumerate() {
                let place = rect(area.min.x, top, area.width(), row_height(&row, width));
                if index > 0 {
                    let line = ui.surface.separator();
                    ui.painter().line(
                        vec2(place.min.x + 16.0, top),
                        vec2(place.max.x - 16.0, top),
                        1.0,
                        line,
                    );
                }
                self.show_row(ui, place, (number, index), row);
                top = place.max.y;
            }
            if let Some(note) = card.note {
                let place = rect(area.min.x + 16.0, top + 2.0, area.width() - 32.0, NOTE - 2.0);
                let quiet = ui.surface.secondary();
                self.write(ui, place, self.say(note), TextStyle::new(12.0).max_lines(2), quiet);
                top += NOTE;
            }
            top += GAP;
        }
    }

    fn show_row(&mut self, ui: &mut Ui, place: Rect, number: (usize, usize), row: Row) {
        let color = ui.surface.text();
        match row {
            Row::Looks => self.looks(ui, place),
            Row::Papers => self.papers(ui, place),
            Row::Colors(word, colors, now, act) => self.colors(ui, place, word, &colors, now, act),
            Row::Screens => self.show_screens(ui, place),
            Row::DatePreview => self.date_preview(ui, place),
            Row::More => self.more(ui, place),
            Row::Below(page) => {
                let r = spot(ui, ("below", number), place, false);
                let all = SECTIONS.iter().flat_map(|(_, pages)| pages.iter());
                let Some((_, drawing, word)) = all.clone().find(|(known, ..)| *known == page) else { return };
                let sign = rect(place.min.x + 14.0, place.min.y + 11.0, 30.0, 30.0);
                show_drawing(ui, self.turn(place, sign), drawing);
                let text = rect(place.min.x + 58.0, place.min.y, place.width() * 0.6, place.height());
                let style = TextStyle::new(13.5).max_lines(1);
                self.write(ui, self.turn(place, text), self.say(*word), style, color);
                self.arrow(ui, place);
                if r.clicked {
                    self.turn_to(page);
                }
            }
            Row::Forms(act) => self.forms(ui, place, act),
            Row::Logo => {
                let logo = self.turn(place, rect(place.min.x, place.min.y, 64.0, 64.0));
                if let Some(picture) = picture(ui, Path::new("/usr/share/undora/logo/undora-128.png")) {
                    ui.painter().image(logo, 0.0, picture);
                }
                let name =
                    self.turn(place, rect(place.min.x + 80.0, place.min.y, place.width() - 80.0, 64.0));
                let bold = TextStyle::new(20.0).weight(Weight::Bold).max_lines(1);
                self.write(ui, name, concat!("Undora OS ", env!("CARGO_PKG_VERSION")), bold, color);
            }
            Row::Switch(word, on, act) => {
                if self.switch(ui, place, word, on) {
                    self.act(act, 0);
                }
            }
            Row::Pick(word, choices, act) => {
                let end = self.name_of(ui, place, self.say(word));
                if let Some(index) = self.one_of(ui, end, number, &choices) {
                    self.act(act, index);
                }
            }
            Row::Slide(word, value, text, act) => {
                let end = self.name_of(ui, place, self.say(word));
                self.state_of(
                    ui,
                    self.turn(end, rect(end.max.x - 64.0, end.min.y, 64.0, end.height())),
                    &text,
                );
                let (mut now, label) = (value.clamp(0.0, 1.0), self.say(word));
                let before = now;
                let slider = self.turn(end, rect(end.min.x, end.min.y, end.width() - 74.0, end.height()));
                ui.at(Id::new(("slide", number)), slider, |ui| {
                    ui.add(Slider::new(label, &mut now, 0.0..=1.0))
                });
                if now != before {
                    self.slide(act, now);
                }
            }
            Row::List(name, now, act) => {
                let r = spot(ui, ("list", number), place, false);
                // What has a picture of its own shows it before its name.
                let drawing = match act {
                    Act::Opener(kind) => PICTURES_OF_OPENERS.get(kind).copied(),
                    Act::Startup => Some("startup"),
                    _ => None,
                };
                let end = if let Some(drawing) = drawing {
                    let sign = rect(place.min.x + 14.0, place.min.y + 11.0, 30.0, 30.0);
                    show_drawing(ui, self.turn(place, sign), drawing);
                    let rest = rect(place.min.x + 42.0, place.min.y, place.width() - 42.0, place.height());
                    self.name_of(ui, self.turn(place, rest), &name)
                } else {
                    self.name_of(ui, place, &name)
                };
                let state = rect(end.min.x, end.min.y, end.width() - 26.0, end.height());
                self.state_of(ui, self.turn(end, state), &now);
                self.arrow(ui, place);
                if r.clicked {
                    self.settings.list = Some(act);
                    self.settings.has_parts = false;
                }
            }
            Row::Ask(word, now, act) => {
                let r = spot(ui, ("ask", number), place, false);
                let end = self.name_of(ui, place, self.say(word));
                let state = rect(end.min.x, end.min.y, end.width() - 26.0, end.height());
                self.state_of(ui, self.turn(end, state), &now);
                self.arrow(ui, place);
                if r.clicked {
                    self.act(act, 0);
                }
            }
            Row::Door(door) => self.door(ui, place, door),
            Row::Fact(name, fact) => {
                let end = self.name_of(ui, place, &name);
                self.state_of(ui, end, &fact);
            }
            Row::Level(word, part, text) => {
                let end = self.name_of(ui, place, self.say(word));
                let state = self.turn(end, rect(end.max.x - 130.0, end.min.y, 130.0, end.height()));
                self.state_of(ui, state, &text);
                let bar = self.turn(end, rect(end.min.x, end.center().y - 4.0, end.width() - 142.0, 8.0));
                let (ground, accent) = (ui.surface.strong_fill(), ui.ctx.theme.accent);
                ui.painter().fill(bar, 4.0, ground);
                let full = rect(bar.min.x, bar.min.y, (bar.width() * part.clamp(0.0, 1.0)).max(8.0), 8.0);
                ui.painter().fill(self.turn(bar, full), 4.0, accent);
            }
            Row::Keep(seconds) => {
                let text = format!("{} ({seconds})", self.say(Word::KeepScreen));
                let text_place = rect(place.min.x + 16.0, place.min.y, place.width() - 260.0, place.height());
                let style = TextStyle::new(13.5).max_lines(2);
                self.write(ui, self.turn(place, text_place), &text, style, color);
                let end = self.turn(place, rect(place.max.x - 230.0, place.min.y + 10.0, 216.0, ROW - 20.0));
                let words = [(self.name(Word::Keep), true), (self.name(Word::Undo), false)];
                match self.one_of(ui, end, number, &words) {
                    Some(0) => {
                        self.settings.before = None;
                        system::keep_screens(&self.settings.screens);
                    }
                    Some(_) => self.undo_screens(),
                    None => {}
                }
            }
        }
    }

    /// The light and the dark desktop, small.
    fn looks(&mut self, ui: &mut Ui, area: Rect) {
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
                self.press_button(0);
            }
        }
    }

    /// The sky that follows the time of day, and then all others.
    fn papers(&mut self, ui: &mut Ui, row: Rect) {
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
    fn colors(&mut self, ui: &mut Ui, row: Rect, word: Word, colors: &[u32], now: u32, act: Act) {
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
    fn choose_color(&mut self, ui: &mut Ui, area: Rect, act: Act) {
        let before = self.settings.color;
        let now = to_hex(Color::from_hsv(before[0], before[1], before[2]));
        let place = rect(area.min.x, area.min.y, area.width(), 110.0);
        ui.painter().fill(place, 14.0, Color::hex(now));
        let ink = Color::hex(now).contrasting();
        let bold = TextStyle::new(26.0).weight(Weight::Bold);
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

    /// The screens as they stand, small. The one that is clicked is changed below.
    fn show_screens(&mut self, ui: &mut Ui, area: Rect) {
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

    /// Writes the name of a row, and returns the room at its end.
    fn name_of(&self, ui: &mut Ui, row: Rect, name: &str) -> Rect {
        let color = ui.surface.text();
        let half = row.width() * 0.4;
        let text = self.turn(row, rect(row.min.x + 16.0, row.min.y, half - 20.0, row.height()));
        self.write(ui, text, name, TextStyle::new(13.5).max_lines(2), color);
        self.turn(
            row,
            rect(row.min.x + half, row.min.y + 10.0, row.width() - half - 14.0, row.height() - 20.0),
        )
    }

    /// What is so, at the end of a row.
    fn state_of(&self, ui: &mut Ui, place: Rect, text: &str) {
        let quiet = ui.surface.secondary();
        let side = if self.language.starts_right() { 0.0 } else { 1.0 };
        write(ui, place, text, TextStyle::new(13.0).max_lines(1), quiet, side);
    }

    fn arrow(&self, ui: &mut Ui, row: Rect) {
        let color = ui.surface.text();
        let sign = self.turn(row, rect(row.max.x - 38.0, row.min.y, 24.0, row.height())).center();
        let way = if self.language.starts_right() { icons::CHEVRON_LEFT } else { icons::CHEVRON_RIGHT };
        ui.painter().icon(sign, 16.0, way, color);
    }

    fn switch(&self, ui: &mut Ui, row: Rect, word: Word, on: bool) -> bool {
        let r = spot(ui, ("switch", word as usize), row, false);
        let color = ui.surface.text();
        let text = self.turn(row, rect(row.min.x + 16.0, row.min.y, row.width() - 90.0, row.height()));
        self.write(ui, text, self.say(word), TextStyle::new(13.5).max_lines(2), color);
        let place = self.turn(row, rect(row.max.x - 58.0, row.center().y - 12.0, 44.0, 24.0));
        self.show_switch(ui, r.id, place, on);
        r.clicked
    }

    fn show_switch(&self, ui: &mut Ui, id: Id, place: Rect, on: bool) {
        let ground = if on { ui.ctx.theme.accent } else { ui.surface.secondary().fade(0.5) };
        ui.painter().fill(place, 12.0, ground);
        let along = ui.ctx.animate(id.with("along"), if on { 1.0 } else { 0.0 }, Motion::SMOOTH);
        let knob = self.turn(place, rect(place.min.x + 3.0 + 20.0 * along, place.min.y + 3.0, 18.0, 18.0));
        ui.painter().fill(knob, 9.0, Color::WHITE);
    }

    /// Buttons side by side, of which one is on. Returns the one that was clicked.
    fn one_of(
        &self,
        ui: &mut Ui,
        place: Rect,
        name: impl std::hash::Hash + Copy,
        choices: &[(String, bool)],
    ) -> Option<usize> {
        let width = (place.width() + 6.0) / choices.len().max(1) as f32 - 6.0;
        let mut clicked = None;
        for (index, (text, on)) in choices.iter().enumerate() {
            let x = place.min.x + (width + 6.0) * index as f32;
            let place = self.turn(place, rect(x, place.min.y, width, place.height()));
            let (r, ink) = tile(ui, ("one of", name, index), place, *on);
            // A sign alone is drawn larger than a word.
            let size = if text.chars().count() == 1 { 20.0 } else { 12.5 };
            write(ui, place.shrink(3.0), text, TextStyle::new(size).max_lines(1), ink, 0.5);
            if r.clicked {
                clicked = Some(index);
            }
        }
        clicked
    }

    fn more(&mut self, ui: &mut Ui, row: Rect) {
        let r = spot(ui, "more", row, false);
        let accent = ui.ctx.theme.accent;
        let is_date = self.settings.list.is_some();
        let word = if is_date { Word::OwnForm } else { Word::More };
        let bold = TextStyle::new(13.5).weight(Weight::Bold).max_lines(1);
        let text = rect(row.min.x + 16.0, row.min.y, row.width() - 70.0, row.height());
        self.write(ui, self.turn(row, text), self.say(word), bold, accent);
        let way = if self.shows_all() { icons::CHEVRON_UP } else { icons::CHEVRON_DOWN };
        let sign = self.turn(row, rect(row.max.x - 38.0, row.min.y, 24.0, row.height())).center();
        ui.painter().icon(sign, 16.0, way, accent);
        if r.clicked {
            let own = &mut self.settings;
            let open = if own.list.is_some() { &mut own.has_parts } else { &mut own.is_open };
            *open = !*open;
        }
    }

    /// The way to a program that changes the rest.
    fn door(&mut self, ui: &mut Ui, row: Rect, door: usize) {
        let (drawing, word, command) = PAGES[door];
        let color = ui.surface.text();
        let r = spot(ui, ("door", door), row, false);
        show_drawing(ui, self.turn(row, rect(row.min.x + 14.0, row.min.y + 11.0, 30.0, 30.0)), drawing);
        let text = self.turn(row, rect(row.min.x + 58.0, row.min.y, row.width() * 0.5, row.height()));
        self.write(ui, text, self.say(word), TextStyle::new(13.5).max_lines(1), color);
        let state = match word {
            Word::Network => Some(if self.connected { Word::Connected } else { Word::NotConnected }),
            Word::Bluetooth => Some(match self.bluetooth {
                Some(true) => Word::On,
                Some(false) => Word::Off,
                None => Word::Missing,
            }),
            _ => None,
        };
        if word == Word::MadeBy {
            let end = self.turn(row, rect(row.max.x - 220.0, row.min.y, 176.0, row.height()));
            self.state_of(ui, end, "Thirawat27");
        }
        if let Some(state) = state {
            let end = self.turn(row, rect(row.max.x - 220.0, row.min.y, 176.0, row.height()));
            self.state_of(ui, end, self.say(state));
        }
        self.arrow(ui, row);
        if r.clicked {
            self.open = None;
            run(command);
        }
    }

    // ---- Lists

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

    // ---- Changes

    /// Does what a row is for, with the place of what was chosen.
    pub(super) fn act(&mut self, act: Act, index: usize) {
        match act {
            Act::Night => self.press_button(1),
            Act::AiConnect => {
                let way = if self.settings.ai { "off" } else { "on" };
                self.ask_right(&["pkexec", "undora", "ai", way]);
            }
            Act::CopyConnection => {
                run(&["sh", "-c", "exec wl-copy --type text/plain < /usr/share/undora/mcp.json"]);
                self.settings.copied = true;
            }
            // Fewer rights need no password.
            Act::StopAi => run(&["undora", "ai", "stop"]),
            Act::AiLevel if index == 0 => run(&["undora", "ai", "stop"]),
            Act::AiLevel => self.ask_right(&["pkexec", "undora", "ai", "level", ai::LEVELS[index]]),
            Act::Animations => self.set_still(!self.still),
            Act::Accent | Act::PointerColor | Act::Ground => {
                let (offered, now) = match act {
                    Act::Accent => (&ACCENTS, &mut self.style.accent),
                    Act::Ground => (&GROUNDS, self.style.ground.get_or_insert(GROUNDS[0])),
                    _ => (&POINTERS, &mut self.style.pointer),
                };
                match offered.get(index) {
                    Some(color) => {
                        *now = *color;
                        self.later(act);
                    }
                    None => {
                        self.settings.color = Color::hex(*now).to_hsv();
                        self.settings.color_name = write_color(*now);
                        self.settings.list = Some(act);
                    }
                }
            }
            Act::Picture if index != 1 => {
                self.style.ground = (index == 2).then(|| self.style.ground.unwrap_or(GROUNDS[0]));
                self.set_picture("");
            }
            Act::Fit => {
                self.style.whole = index == 1;
                self.show_paper();
            }
            Act::Change => {
                self.style.change = CHANGES_OF_PICTURE[index].0;
                self.changed = None;
                self.style.keep();
            }
            Act::Icons => {
                self.settings.icons = index;
                system::set_icons(index);
            }
            Act::WarmEvening => {
                self.style.warm_evening = !self.style.warm_evening;
                self.style.keep();
                self.evening = None;
            }
            Act::DarkEvening => {
                self.style.dark_evening = !self.style.dark_evening;
                self.style.keep();
                self.evening = None;
            }
            Act::BarPlace => {
                self.style.bar_above = index == 1;
                self.style.keep();
            }
            Act::BarApps => {
                self.style.bar_middle = index == 1;
                self.style.keep();
            }
            Act::BarHides | Act::BarNames | Act::BarDate | Act::BarPercent => {
                let known = match act {
                    Act::BarHides => &mut self.style.bar_hides,
                    Act::BarNames => &mut self.style.bar_names,
                    Act::BarDate => &mut self.style.bar_date,
                    _ => &mut self.style.bar_percent,
                };
                *known = !*known;
                self.style.keep();
            }
            Act::Buttons => {
                self.style.buttons_left = index == 0;
                self.later(act);
            }
            Act::NewPlace => {
                self.style.place = index;
                self.later(act);
            }
            Act::Shadows | Act::Snap | Act::Follow => {
                let known = match act {
                    Act::Shadows => &mut self.style.shadows,
                    Act::Snap => &mut self.style.snap,
                    _ => &mut self.style.follow,
                };
                *known = !*known;
                self.later(act);
            }
            Act::MessageCorner => {
                self.settings.message_corner = index;
                keep("message-corner", &format!("{}\n", CORNERS[index]));
                run(&["undora-notify"]);
            }
            Act::HostName => {
                // Its window would be behind this one.
                self.open = None;
                let words = "name=$(zenity --entry --title=\"$1\" --text=\"$1\" --entry-text=\"$2\") \
                             && exec hostnamectl set-hostname -- \"$name\"";
                run(&["sh", "-c", words, "sh", self.say(Word::ComputerName), &self.settings.host]);
            }
            Act::Picture => {
                // Its window would be behind this one.
                self.open = None;
                let title = format!("--title={}", self.say(Word::OwnPicture));
                let filter =
                    "--file-filter=PNG, JPEG, WebP, GIF | *.png *.jpg *.jpeg *.webp *.gif *.PNG *.JPG *.JPEG";
                let words =
                    "file=$(zenity --file-selection \"$@\") && exec undora-desktop wallpaper \"$file\"";
                run(&["sh", "-c", words, "sh", &title, filter]);
            }
            Act::Font => {
                if let Some(font) = fonts().into_iter().nth(index) {
                    self.style.font = font;
                    self.later(act);
                }
            }
            Act::Tiling => {
                self.style.tiling = index;
                self.later(act);
            }
            Act::EachScreen => {
                self.style.screens = !self.style.screens;
                self.later(act);
            }
            Act::Swipe => {
                self.style.swipe = !self.style.swipe;
                self.later(act);
            }
            Act::DeskClock => {
                self.style.clock = !self.style.clock;
                self.style.keep();
            }
            Act::Outline => {
                self.style.outline = !self.style.outline;
                self.style.keep();
            }
            Act::HalfDays => {
                self.style.half_days = !self.style.half_days;
                self.style.keep();
            }
            Act::FormPart(part) => self.set_form_part(part, index),
            Act::Seconds => {
                self.style.seconds = !self.style.seconds;
                self.style.keep();
            }
            Act::WeekStart => {
                self.style.week_start = WEEK_STARTS.get(index).copied();
                self.style.keep();
                self.follow_calendar();
            }
            Act::WeekNumbers => {
                self.style.weeks = !self.style.weeks;
                self.style.keep();
            }
            Act::YearCount => {
                self.style.since_christ = index == 1;
                self.style.keep();
                self.follow_calendar();
            }
            Act::Lid | Act::PowerButton => {
                let (name, ways) = BUTTONS[usize::from(act == Act::PowerButton)];
                if let Some((way, _)) = ways.get(index) {
                    self.ask_right(&["pkexec", "undora", "button", name, way]);
                }
            }
            Act::OldTrash => {
                self.settings.old_trash = !self.settings.old_trash;
                keep("old-trash", if self.settings.old_trash { "delete\n" } else { "keep\n" });
                system::delete_old_trash();
            }
            Act::VariableRate => {
                self.style.variable_rate = !self.style.variable_rate;
                self.later(act);
            }
            Act::AutoLogin => {
                let name = std::env::var("USER").unwrap_or_default();
                let on = ["pkexec", "undora", "auto-login", "on", &name];
                self.ask_right(if self.settings.auto_login {
                    &["pkexec", "undora", "auto-login", "off"]
                } else {
                    &on
                });
            }
            Act::Reset => {
                // Its window would be behind this one.
                self.open = None;
                let words = "zenity --question --width=330 --icon=undora-settings --title=\"$1\" --text=\"$2\" \
                             --ok-label=\"$1\" --cancel-label=\"$3\" && exec undora-desktop usual";
                let texts = [Word::Reset, Word::ResetNote, Word::Close].map(|word| self.say(word));
                run(&["sh", "-c", words, "sh", texts[0], texts[1], texts[2]]);
            }
            Act::Quiet => {
                self.quiet = !self.quiet;
                run(&["makoctl", "mode", if self.quiet { "-a" } else { "-r" }, "do-not-disturb"]);
            }
            Act::Sounds => {
                self.settings.sounds = !self.settings.sounds;
                let value = if self.settings.sounds { "true" } else { "false" };
                run(&["gsettings", "set", SOUND, "event-sounds", value]);
            }
            Act::Contrast => {
                self.settings.contrast = !self.settings.contrast;
                self.contrast = self.settings.contrast;
                let value = if self.contrast { "true" } else { "false" };
                run(&["gsettings", "set", ACCESS, "high-contrast", value]);
            }
            Act::UseScreen => self.change_screen(|screen| screen.on = !screen.on),
            Act::Mode => self.change_screen(|screen| screen.mode = screen.modes.get(index).copied()),
            Act::Turn => self.change_screen(|screen| screen.turn = index),
            Act::Order => {
                let last = self.settings.screens.iter().filter(|screen| screen.on).count().saturating_sub(1);
                let now = self.settings.screen;
                let next = if index == 0 { now.saturating_sub(1) } else { (now + 1).min(last) };
                if next != now && now <= last {
                    let before = self.settings.screens.clone();
                    self.settings.screens.swap(now, next);
                    self.settings.screen = next;
                    self.show_new_screens(before);
                }
            }
            Act::Mirror => self.mirror(),
            Act::Output | Act::Input => {
                let devices = &mut self.settings.sound[usize::from(act == Act::Input)];
                let Some(number) = devices.get(index).map(|device| device.number.clone()) else { return };
                devices.iter_mut().enumerate().for_each(|(place, device)| device.chosen = place == index);
                _ = system::ask(&["wpctl", "set-default", &number]);
                self.listen();
                self.settings.hearing = system::hearing();
            }
            Act::Natural => self.change_hands(|hands| hands.natural = !hands.natural),
            Act::Left => self.change_hands(|hands| hands.left = !hands.left),
            Act::Tap => self.change_hands(|hands| hands.tap = !hands.tap),
            Act::Faster => self.change_hands(|hands| hands.faster = !hands.faster),
            Act::Typing => self.change_hands(|hands| hands.typing = !hands.typing),
            Act::Middle => self.change_hands(|hands| hands.middle = !hands.middle),
            Act::Numbers => self.change_hands(|hands| hands.numbers = !hands.numbers),
            Act::Caps => self.change_hands(|hands| hands.caps = index),
            Act::ChangeKeys => self.change_hands(|hands| hands.change = index),
            Act::Key(key) => {
                let app = index.checked_sub(1).and_then(|index| self.apps.get(index));
                let id = app.map(|app| app.id.clone()).unwrap_or_default();
                self.change_hands(|hands| hands.keys[key] = id);
            }
            Act::Layout => {
                let Some((code, _)) = system::known_layouts().into_iter().nth(index) else { return };
                self.change_hands(|hands| toggle_layout(&mut hands.layouts, &code));
            }
            Act::Power => {
                let there = Power::ALL.iter().filter(|(power, ..)| self.settings.powers.contains(power));
                if let Some((power, ..)) = there.collect::<Vec<_>>().get(index) {
                    self.set_power(*power);
                }
            }
            Act::Opener(kind) => {
                let Some((now, all)) = self.settings.openers.get_mut(kind) else { return };
                if let Some(id) = all.get(index).cloned() {
                    system::set_opener(system::KINDS[kind], &id);
                    *now = Some(id);
                }
            }
            Act::Startup => {
                let Some(id) = self.apps.get(index).map(|app| app.id.clone()) else { return };
                let startup = &mut self.settings.startup;
                match startup.iter().position(|known| *known == id) {
                    Some(place) => _ = startup.remove(place),
                    None => startup.push(id),
                }
                keep("startup", &(startup.join("\n") + "\n"));
            }
            Act::Smart => {
                self.smart = !self.smart;
                keep("smart", if self.smart { "on\n" } else { "off\n" });
                self.share();
            }
            Act::Phones => self.connect_phones(self.settings.phones != Some(true)),
            Act::AutoTime => {
                let on = !self.settings.auto_time;
                self.ask_right(&["timedatectl", "set-ntp", if on { "true" } else { "false" }]);
            }
            Act::Zone => {
                if let Some(zone) = system::zones().into_iter().nth(index) {
                    self.ask_right(&["timedatectl", "set-timezone", &zone]);
                }
            }
            Act::Guest => {
                let way = if self.settings.guest { "off" } else { "on" };
                self.ask_right(&["pkexec", "undora", "guest", way]);
            }
            Act::Firewall => {
                let way = if self.settings.firewall { "off" } else { "on" };
                self.ask_right(&["pkexec", "undora", "firewall", way]);
            }
            Act::Recent => {
                self.settings.recent = !self.settings.recent;
                let value = if self.settings.recent { "true" } else { "false" };
                run(&["gsettings", "set", PRIVACY, "remember-recent-files", value]);
            }
            Act::Clipboard => {
                self.settings.clipboard = !self.settings.clipboard;
                keep("clipboard", if self.settings.clipboard { "on\n" } else { "off\n" });
                if !self.settings.clipboard {
                    run(&["cliphist", "wipe"]);
                }
            }
            // These are slid.
            _ => {}
        }
    }

    /// The least and the most that a slider gives.
    fn span(&self, act: Act) -> (f32, f32) {
        match act {
            Act::TextSize => (75.0, 250.0),
            Act::PointerSize => (16.0, 96.0),
            Act::MessageTime => (2.0, 60.0),
            Act::Corners => (0.0, 24.0),
            Act::Gap => (0.0, 40.0),
            Act::Others => (30.0, 100.0),
            Act::Frame => (0.0, 6.0),
            Act::Spaces => (1.0, 9.0),
            Act::Solid => (40.0, 100.0),
            Act::Rate => (10.0, 60.0),
            Act::Dim => (0.0, 80.0),
            Act::Wheel => (25.0, 300.0),
            Act::Double => (200.0, 1000.0),
            Act::Delay => (150.0, 1000.0),
            Act::Scale => {
                let screen = self.settings.screens.get(self.settings.screen);
                (75.0, screen.map_or(100, most_scale) as f32)
            }
            _ => (0.0, 1.0),
        }
    }

    fn slide(&mut self, act: Act, place: f32) {
        let (least, most) = self.span(act);
        let value = (least + place * (most - least)).round() as u32;
        let own = &mut self.settings;
        let known = match act {
            Act::Volume => return self.set_volume(place),
            // A black screen would hide the way back.
            Act::Brightness => return self.set_brightness(place.max(0.05)),
            Act::Hearing => {
                own.hearing = Some(place);
                return run(&["wpctl", "set-volume", "@DEFAULT_AUDIO_SOURCE@", &format!("{place:.2}")]);
            }
            Act::Speed => {
                own.hands.speed = place * 2.0 - 1.0;
                return self.later(act);
            }
            Act::Scale => {
                // In steps, in which most sizes stay whole.
                let value = (value + 2) / 5 * 5;
                if own.scale.replace(value) == Some(value) {
                    return;
                }
                return self.later(act);
            }
            Act::Idle(index) => {
                let value = idle_minutes(place);
                if std::mem::replace(&mut own.idle[index], value) == value {
                    return;
                }
                return self.later(act);
            }
            Act::TextSize => &mut own.text_size,
            Act::PointerSize => &mut own.hands.pointer,
            Act::MessageTime => &mut own.message_time,
            Act::Rate => &mut own.hands.rate,
            Act::Delay => &mut own.hands.delay,
            Act::Corners => &mut self.style.corners,
            Act::Gap => &mut self.style.gap,
            Act::Others => &mut self.style.others,
            Act::Frame => &mut self.style.frame,
            Act::Spaces => &mut self.style.spaces,
            Act::Solid => &mut self.style.solid,
            Act::Dim => &mut self.style.dim,
            Act::Wheel => &mut own.hands.wheel,
            Act::Double => &mut own.hands.double,
            Act::Warmth => {
                // In steps of a hundred.
                let value = 5500 - (place * 30.0).round() as u32 * 100;
                if std::mem::replace(&mut self.style.warmth, value) != value {
                    self.later(act);
                }
                return;
            }
            _ => return,
        };
        // The hand can hold still between two values.
        if std::mem::replace(known, value) != value {
            self.later(act);
        }
    }

    fn change_hands(&mut self, change: impl FnOnce(&mut Hands)) {
        change(&mut self.settings.hands);
        self.later(Act::Left);
    }

    /// A slider says something new many times in a second. The others hear it when the hand rests.
    pub(super) fn later(&mut self, act: Act) {
        if !self.settings.waiting.contains(&act) {
            self.settings.waiting.push(act);
        }
        // A screen that changes takes the slider away from below the pointer.
        let rest = if act == Act::Scale { 700 } else { 250 };
        self.settings_due = Some(Instant::now() + Duration::from_millis(rest));
    }

    /// Hands over what was changed, once the hand rests or the window is closed.
    pub(super) fn settle(&mut self, now: bool) -> Option<Duration> {
        let due = self.settings_due?;
        if !now && due > Instant::now() {
            return Some(due - Instant::now());
        }
        self.settings_due = None;
        let (mut hands, mut windows) = (false, false);
        for act in std::mem::take(&mut self.settings.waiting) {
            match act {
                Act::TextSize => {
                    let factor = format!("{:.2}", self.settings.text_size as f32 / 100.0);
                    run(&["gsettings", "set", INTERFACE, "text-scaling-factor", &factor]);
                }
                Act::MessageTime => {
                    keep("message-time", &format!("{}\n", self.settings.message_time));
                    run(&["undora-notify"]);
                }
                Act::Idle(_) => system::set_idle(self.settings.idle),
                Act::Scale => {
                    if let Some(scale) = self.settings.scale.take() {
                        self.change_screen(|screen| screen.scale = scale);
                    }
                }
                Act::Accent => {
                    self.style.keep();
                    look::tell_accent(&self.style, self.dark);
                    windows = true;
                }
                Act::Solid => self.style.keep(),
                Act::Dim | Act::Ground => self.show_paper(),
                Act::Warmth => {
                    self.style.keep();
                    if self.warm {
                        self.set_warm(true);
                    }
                }
                Act::Corners
                | Act::Font
                | Act::PointerColor
                | Act::Tiling
                | Act::Gap
                | Act::Others
                | Act::Frame
                | Act::Spaces
                | Act::Swipe
                | Act::EachScreen
                | Act::Buttons
                | Act::NewPlace
                | Act::Shadows
                | Act::Snap
                | Act::Follow
                | Act::VariableRate
                | Act::Animations => windows = true,
                _ => hands = true,
            }
        }
        if hands {
            self.settings.hands.set();
        }
        if windows {
            self.style.keep();
            self.style.tell_windows(self.dark);
        }
        None
    }

    /// Keeps what was changed about the wallpaper, and draws it again.
    fn show_paper(&mut self) {
        self.style.keep();
        self.paper += 1;
    }

    /// Something for which the system asks who one is. The question would be behind this window.
    fn ask_right(&mut self, words: &[&str]) {
        self.open = None;
        run(words);
    }

    fn change_screen(&mut self, change: impl FnOnce(&mut Screen)) {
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

    fn show_new_screens(&mut self, before: Vec<Screen>) {
        if system::set_screens(&mut self.settings.screens) {
            // The first of several changes is the one that goes back to something known.
            let first = self.settings.before.take().map_or(before, |(first, _)| first);
            self.settings.before = Some((first, Instant::now()));
        } else {
            self.settings.screens = before;
        }
        let name = self.settings.screens.get(self.settings.screen).map(|screen| screen.name.clone());
        self.settings.screens = system::screens();
        let place = self.settings.screens.iter().position(|screen| Some(&screen.name) == name.as_ref());
        self.settings.screen = place.unwrap_or(0);
    }

    fn undo_screens(&mut self) {
        if let Some((mut before, _)) = self.settings.before.take() {
            system::set_screens(&mut before);
            self.settings.screens = system::screens();
            self.settings.screen = self.settings.screen.min(self.settings.screens.len().saturating_sub(1));
        }
    }

    /// A screen that shows nothing has nobody who answers: then all is as before.
    fn wait_for_answer(&mut self, ui: &mut Ui) {
        let Some((_, since)) = &self.settings.before else { return };
        if since.elapsed() >= TRIAL {
            self.undo_screens();
        }
        ui.ctx.request_repaint_after(Duration::from_millis(500));
    }

    /// What has to be done when the window closes, in whatever way.
    pub fn end_settings(&mut self) {
        self.settle(true);
        self.undo_screens();
        self.settings.scale = None;
        self.settings.list = None;
        self.settings.search.clear();
    }

    /// Shows the first screen on the others too, or ends that.
    fn mirror(&mut self) {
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

    fn connect_phones(&mut self, on: bool) {
        if self.settings.phones.is_none() {
            return;
        }
        self.settings.phones = Some(on);
        keep("phones", if on { "on\n" } else { "off\n" });
        run(if on { &["kdeconnectd"] } else { &["pkill", "-x", "kdeconnectd"] });
    }

    /// What the page shows and nothing else tells: read when it opens.
    pub(super) fn read_settings(&mut self) {
        let is_on = |name: &str| kept(name).is_none_or(|text| text.trim() != "off");
        let own = &mut self.settings;
        match own.page {
            Page::Look | Page::Bar | Page::Windows | Page::Language | Page::Connections | Page::Care => {}
            Page::Desk => own.icons = system::icons(),
            Page::Notifications => {
                own.sounds = system::setting(SOUND, "event-sounds") != "false";
                own.message_time =
                    kept("message-time").and_then(|text| text.trim().parse().ok()).unwrap_or(6);
                let corner = kept("message-corner").unwrap_or_default();
                own.message_corner = CORNERS.iter().position(|name| *name == corner.trim()).unwrap_or(1);
                self.quiet = is_quiet();
            }
            Page::Accessibility => {
                own.hands = Hands::read();
                let factor = system::setting(INTERFACE, "text-scaling-factor").parse::<f32>().unwrap_or(1.0);
                own.text_size = (factor * 100.0).round() as u32;
                own.contrast = self.contrast;
            }
            Page::Display => {
                if own.before.is_none() {
                    own.screens = system::screens();
                    own.screen = own.screen.min(own.screens.len().saturating_sub(1));
                }
                own.mirrors = is_running("wl-mirror");
            }
            Page::Sound => {
                own.sound = system::sound_devices();
                own.hearing = system::hearing().filter(|_| !own.sound[1].is_empty());
                own.sounds = system::setting(SOUND, "event-sounds") != "false";
            }
            Page::Mouse | Page::Keyboard | Page::Keys => own.hands = Hands::read(),
            Page::Phones => {
                let there = Path::new("/usr/bin/kdeconnectd").exists();
                own.phones = there.then(|| is_running("kdeconnectd"));
            }
            Page::Power => {
                (own.powers, own.idle) = (powers(), system::idle());
                (own.buttons, own.has_lid) = (system::buttons(), system::has_lid());
            }
            Page::Apps => {
                own.openers = system::KINDS.iter().map(|kinds| system::openers(kinds[0])).collect();
                own.startup = startup();
            }
            Page::Storage => (own.disk, own.old_trash) = (room(), system::is_old_trash_deleted()),
            Page::Resources => {
                (own.memory, own.largest) = (resources::memory(), resources::largest(&self.apps));
            }
            Page::Time => (own.auto_time, own.zone) = (system::is_clock_right(), system::zone()),
            Page::Account => {
                let people = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
                own.guest = people.lines().any(|line| line.starts_with("undora-guest:"));
                let name = format!("user = \"{}\"", std::env::var("USER").unwrap_or_default());
                own.auto_login = std::fs::read_to_string("/etc/undora/greetd.toml")
                    .is_ok_and(|text| text.lines().any(|line| line == name));
            }
            Page::Privacy => {
                own.recent = system::setting(PRIVACY, "remember-recent-files") != "false";
                own.clipboard = is_on("clipboard");
                own.firewall = Path::new("/run/undora-firewall").exists();
            }
            Page::Ai => {
                (own.ai, own.ai_level) = (ai::is_on(), ai::level());
                (own.ai_task, own.ai_done) = (ai::task(), ai::done());
                own.copied = false;
            }
            Page::About => {
                own.facts = facts();
                let host = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
                own.host = host.trim().to_string();
            }
        }
    }

    /// A screen was plugged in. While somebody tries something, only that counts.
    pub fn screen_came(&mut self) {
        if self.settings.before.is_none() && self.login.is_none() {
            system::restore_screens();
        }
    }

    pub fn forget_screen(&mut self, screen: u32) {
        self.places.remove(&screen);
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
        self.apps.iter().filter(|app| ids.contains(&app.id)).for_each(App::start);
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

/// After how many minutes the next picture can come.
const CHANGES_OF_PICTURE: [(u32, &str); 5] =
    [(0, ""), (10, "10 min"), (60, "1 h"), (360, "6 h"), (1440, "24 h")];
/// Where messages can appear, in the words of mako.
pub(super) const CORNERS: [&str; 4] = ["top-left", "top-right", "bottom-left", "bottom-right"];

pub(super) const INTERFACE: &str = "org.gnome.desktop.interface";
pub(super) const ACCESS: &str = "org.gnome.desktop.a11y.interface";
const PRIVACY: &str = "org.gnome.desktop.privacy";
pub(super) const SOUND: &str = "org.gnome.desktop.sound";

/// The small picture of a wallpaper, with room around it for the mark.
fn paper_size(width: f32) -> Vec2 {
    let wide = (width - 24.0 + BETWEEN) / IN_A_ROW as f32 - BETWEEN;
    vec2(wide, (wide - 8.0) * 9.0 / 16.0 + 8.0)
}

fn row_height(row: &Row, width: f32) -> f32 {
    match row {
        Row::Looks => (width - 18.0) / 2.0 * 9.0 / 16.0 + 40.0,
        Row::Papers => {
            let lines = (PAPERS.len() + 1).div_ceil(IN_A_ROW) as f32;
            24.0 + lines * (paper_size(width).y + BETWEEN) - BETWEEN
        }
        Row::Screens => 170.0,
        Row::DatePreview => Shell::PREVIEW,
        Row::Forms(_) => Shell::height_of_forms(),
        Row::Logo => 68.0,
        _ => ROW,
    }
}

/// Adds a keyboard or takes it away. One always stays, and the compositor knows at most four.
fn toggle_layout(layouts: &mut Vec<String>, code: &str) {
    match layouts.iter().position(|layout| layout.split('(').next() == Some(code)) {
        Some(_) if layouts.len() == 1 => {}
        Some(place) => _ = layouts.remove(place),
        None if layouts.len() < 4 => layouts.push(code.to_string()),
        None => {}
    }
}

fn startup() -> Vec<String> {
    let text = kept("startup").unwrap_or_default();
    text.lines().filter(|line| !line.is_empty()).map(str::to_string).collect()
}

/// What is in use on the disk, and its size, in bytes.
fn room() -> Option<(u64, u64)> {
    let text = system::ask(&["df", "-B1", "--output=avail,size", "/"])?;
    let mut numbers = text.lines().last()?.split_whitespace().map(|number| number.parse::<u64>().ok());
    let (free, all) = (numbers.next()??, numbers.next()??);
    Some((all.saturating_sub(free), all))
}

/// The name of the processor, from the kernel or from `lscpu`.
fn processor(text: &str) -> Option<String> {
    let name = text.lines().find_map(|line| {
        let line = line.trim_start();
        line.strip_prefix("model name").or_else(|| line.strip_prefix("Model name"))?.split_once(':')
    })?;
    Some(name.1.trim().to_string()).filter(|name| name != "-")
}

/// The parts of the computer.
fn facts() -> Vec<(Option<Word>, String)> {
    let read = |file: &str| std::fs::read_to_string(file).unwrap_or_default();
    // On ARM the kernel gives only numbers, for which `lscpu` knows the names.
    let processor = processor(&read("/proc/cpuinfo")).or_else(|| processor(&system::ask(&["lscpu"])?));
    let gigabytes = |bytes: u64| format!("{:.1} GB", bytes as f64 / 1_073_741_824.0);
    let name = ["sys_vendor", "product_name"].map(|name| read(&format!("/sys/class/dmi/id/{name}")));
    [
        (Some(Word::Computer), Some(name.map(|name| name.trim().to_string()).join(" "))),
        (Some(Word::Processor), processor),
        (Some(Word::Memory), resources::memory().map(|(_, all)| gigabytes(all))),
        (Some(Word::Storage), room().map(|(_, all)| gigabytes(all))),
        (None, Some(read("/proc/sys/kernel/osrelease").trim().to_string())),
    ]
    .into_iter()
    .filter_map(|(word, fact)| Some((word, fact.filter(|fact| !fact.trim().is_empty())?)))
    .collect()
}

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

/// The scale with which a window still has room on this screen.
fn most_scale(screen: &Screen) -> u32 {
    let high = screen.mode.map_or(1080, |mode| if screen.turn % 2 == 1 { mode.size.0 } else { mode.size.1 });
    (high / 6 / 5 * 5).clamp(100, 300).max(screen.scale)
}

/// Few minutes need more room on the slider than many. At its end it never happens.
fn idle_minutes(place: f32) -> u32 {
    if place > 0.985 { 0 } else { ((place / 0.985).powi(2) * 240.0).round().max(1.0) as u32 }
}

fn idle_place(minutes: u32) -> f32 {
    if minutes == 0 { 1.0 } else { (minutes as f32 / 240.0).sqrt().min(1.0) * 0.985 }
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
    use crate::system::Mode;

    fn all_rows() -> Vec<Row> {
        let mut shell = Shell { language: Language::new(0), ..Default::default() };
        shell.settings.phones = Some(true);
        shell.settings.ai = true;
        shell.style.picture = Some("/a.png".into());
        shell.style.whole = true;
        let pages = SECTIONS.iter().flat_map(|(_, pages)| pages.iter());
        let mut rows = Vec::new();
        for (page, ..) in pages {
            shell.settings.page = *page;
            rows.extend(shell.all_cards().into_iter().flat_map(|card| card.rows));
        }
        rows
    }

    #[test]
    fn the_processor_has_a_name() {
        let name = |text| processor(text).unwrap_or_default();
        assert_eq!(
            name("processor\t: 0\nmodel\t\t: 97\nmodel name\t: AMD Ryzen 7: 8 cores\n"),
            "AMD Ryzen 7: 8 cores"
        );
        assert_eq!(name("processor\t: 0\nCPU part\t: 0xd0b\n"), "");
        assert_eq!(name("Vendor ID:     ARM\n  Model name:  Cortex-A76\n    Model:     1\n"), "Cortex-A76");
        assert_eq!(name("  Model name:  -\n"), "");
    }

    #[test]
    fn every_program_has_a_page() {
        let doors: Vec<usize> = all_rows()
            .iter()
            .filter_map(|row| if let Row::Door(door) = row { Some(*door) } else { None })
            .collect();
        // The languages have a page of their own.
        let missing: Vec<_> =
            (0..PAGES.len()).filter(|page| !doors.contains(page)).map(|page| PAGES[page].1).collect();
        assert_eq!(missing, [Word::Language]);
    }

    #[test]
    fn a_page_begins_with_what_most_people_come_for() {
        let mut shell = Shell { language: Language::new(0), ..Default::default() };
        let count = |shell: &Shell| shell.cards().iter().map(|card| card.rows.len()).sum::<usize>();
        for (page, ..) in SECTIONS.iter().flat_map(|(_, pages)| pages.iter()) {
            shell.turn_to(*page);
            let few = count(&shell);
            let all: usize = shell.all_cards().iter().map(|card| card.rows.len()).sum();
            shell.settings.is_open = true;
            let has_more = shell.cards().iter().any(|card| matches!(card.rows[..], [Row::More]));
            // Nothing is lost, and nobody opens a rest of one or two.
            assert_eq!(count(&shell), all + usize::from(has_more), "{page:?}");
            assert!(few == all || few + 1 < all, "{page:?}: {few} of {all}");
            // The shortcuts are a list to read.
            assert!(few <= 13 || *page == Page::Keys, "{page:?} begins with {few} rows");
        }
        // The search opens the rest.
        shell.settings.search = "shadow".to_string();
        shell.turn_to(Page::Windows);
        assert!(shell.settings.is_open);
    }

    #[test]
    fn everything_can_be_found() {
        let shell = Shell::default();
        let found = |text: &str| shell.pages_for(text).iter().map(|(page, ..)| *page).collect::<Vec<_>>();
        assert_eq!(found("time zone"), [Page::Time]);
        assert_eq!(found("mirror"), [Page::Display]);
        assert!(found("no such thing").is_empty());
        // Every switch and every choice, by its own name.
        for row in all_rows() {
            if let Row::Switch(word, ..)
            | Row::Pick(word, ..)
            | Row::Slide(word, ..)
            | Row::Colors(word, ..) = row
            {
                assert!(!shell.pages_for(&shell.say(word).to_lowercase()).is_empty(), "{word:?}");
            }
        }
    }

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

    #[test]
    fn a_slider_can_give_every_minute_again() {
        for minutes in (1..=240).chain([0]) {
            assert_eq!(idle_minutes(idle_place(minutes)), minutes);
        }
        assert_eq!(idle_minutes(0.0), 1);
    }

    #[test]
    fn a_wallpaper_of_the_system_is_not_an_own_picture() {
        let mut shell = Shell { language: Language::new(0), ..Default::default() };
        shell.settings.page = Page::Desk;
        let mut chosen = |picture: Option<&str>| {
            shell.style.picture = picture.map(Into::into);
            let mut rows = shell.cards().into_iter().flat_map(|card| card.rows);
            rows.find_map(|row| match row {
                Row::Pick(Word::Wallpaper, choices, _) => choices.iter().position(|choice| choice.1),
                _ => None,
            })
        };
        assert_eq!(chosen(None), Some(0));
        assert_eq!(chosen(Some(&format!("{PAPERS_FOLDER}/{}.png", PAPERS[2]))), Some(0));
        assert_eq!(chosen(Some("/home/mali/cat.png")), Some(1));
    }

    #[test]
    fn one_keyboard_always_stays() {
        let mut layouts = vec!["us".to_string()];
        toggle_layout(&mut layouts, "us");
        assert_eq!(layouts, ["us"]);
        layouts.push("de(nodeadkeys)".to_string());
        toggle_layout(&mut layouts, "th");
        toggle_layout(&mut layouts, "de");
        assert_eq!(layouts, ["us", "th"]);
        for code in ["a", "b", "c"] {
            toggle_layout(&mut layouts, code);
        }
        assert_eq!(layouts, ["us", "th", "a", "b"]);
    }
}
