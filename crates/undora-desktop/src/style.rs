//! What the person has made their own about the look, kept in ~/.config/undora/style.

use crate::dates;
use crate::setting::Place::{First, More};
use crate::setting::{self, About, Kind, Label, Limits, Setting, Then, settings};
use crate::shell::{Act, Page, keep, kept, run};
use crate::system::Hands;
use crate::words::Word;
use alovira::prelude::Color;
use std::path::{Path, PathBuf};

/// The colors to begin with; every other one can be chosen too.
pub const ACCENTS: [u32; 7] = [0x6A57D5, 0x2F6FE0, 0x0A7F83, 0x2C8547, 0xC2560C, 0xC83A74, 0x5C6170];
pub const POINTERS: [u32; 7] = [0xFF7A1D, 0xF0353D, 0xE0389A, 0x7A5CFF, 0x1E88F0, 0x1FBF75, 0xF5C211];
pub const GROUNDS: [u32; 7] = [0x2B2C35, 0x3A2E6E, 0x1F3A5F, 0x1F4D45, 0x6E3A2A, 0x8FA3B8, 0xEDE7DB];
pub const FONT: &str = "Noto Sans";
/// The theme of the pointers as the system has it, in the color of fire.
const POINTER_THEME: &str = "Undora-Pointer";

/// How the windows arrange themselves, in the names that our labwc has: as the person puts them, each in
/// half of what is left, a large one with the others beside it, a row of which the screen shows a part,
/// and one at a time.
pub const TILINGS: [(&str, Label); 5] = [
    ("none", Label::Say(Word::Free)),
    ("halves", Label::Say(Word::Halves)),
    ("main", Label::Say(Word::MainAndSide)),
    ("row", Label::Say(Word::InRow)),
    ("one", Label::Say(Word::OneAtATime)),
];

/// The names that labwc has for the places of new windows.
pub const PLACES: [(&str, Label); 4] = [
    ("cascade", Label::Say(Word::Stepped)),
    ("center", Label::Say(Word::InMiddle)),
    ("automatic", Label::Say(Word::FreePlace)),
    ("cursor", Label::Say(Word::AtPointer)),
];

/// How large the icons on the desktop are, if there are any.
pub const ICONS: [(&str, Label); 4] = [
    ("hidden", Label::Say(Word::Hidden)),
    ("small", Label::Say(Word::Small)),
    ("medium", Label::Say(Word::Medium)),
    ("large", Label::Say(Word::Large)),
];

settings! {
    #[derive(Clone, Debug, Eq, PartialEq)]
    Style, LOOK;

    accent: u32 = ACCENTS[0] => "accent",
        own(
            |all, value| all.accent = read_color(value).unwrap_or(all.accent),
            |all| write_color(all.accent)
        ),
        Word::Accent, Act::Accent, [First(Page::Look)], Then::Accent;
    pointer: u32 = POINTERS[0] => "pointer",
        own(
            |all, value| all.pointer = read_color(value).unwrap_or(all.pointer),
            |all| write_color(all.pointer)
        ),
        Word::PointerColor, Act::PointerColor, [First(Page::Mouse)], Then::Windows;
    /// The radius of the corners of the windows.
    corners: u32 = 12 => "corners", number(0..=24, " px"),
        Word::Corners, Act::Corners, [More(Page::Look)], Then::Windows;
    /// How solid the bar and the panels are, in percent.
    solid: u32 = 72 => "solid", number(40..=100, "%"),
        Word::Solid, Act::Solid, [More(Page::Look), More(Page::Bar)], Then::Nothing;
    font: String = FONT.to_string() => "font",
        own(|all, value| if is_font(value) { all.font = value.to_string() }, |all| all.font.clone()),
        Word::Font, Act::Font, [First(Page::Look)], Then::Windows;
    /// Whether the large clock stands on the desktop.
    clock: bool = true => "clock", switch,
        Word::DeskClock, Act::DeskClock, [First(Page::Desk)], Then::Nothing;
    /// Whether its letters have an edge, in the color that fits what is behind them.
    outline: bool = true => "outline", switch,
        Word::Outline, Act::Outline, [More(Page::Desk)], Then::Nothing;
    /// The icons on the desktop: a place in `ICONS`.
    icons: usize = 2 => "icons", choice(ICONS),
        Word::DeskIcons, Act::Icons, [First(Page::Desk)], Then::Icons;
    /// Whether the program of Xfce shows them, as it did before Plumora had its own.
    old_icons: bool = false => "old-icons", switch,
        Word::OldIcons, Act::OldIcons, [More(Page::Desk)], Then::Icons;
    /// Whether a day has twice twelve hours.
    half_days: bool = false => "half-days", switch,
        Word::HalfDays, Act::HalfDays, [First(Page::Time)], Then::Nothing;
    /// How the windows arrange themselves: a place in `TILINGS`.
    tiling: usize = 0 => "tiling", choice(TILINGS),
        Word::Arranged, Act::Tiling, [First(Page::Windows)], Then::Windows;
    /// Between windows, and between them and the edge of the screen.
    gap: u32 = 8 => "gap", number(0..=40, " px"),
        Word::Gap, Act::Gap, [More(Page::Windows)], Then::Windows;
    /// How solid the windows are that nobody works with, in percent.
    others: u32 = 100 => "others", number(30..=100, "%"),
        Word::Others, Act::Others, [More(Page::Windows)], Then::Windows;
    /// The width of the frame in the color of the accent around the window that is worked with.
    frame: u32 = 0 => "frame", number(0..=6, " px"),
        Word::Frame, Act::Frame, [More(Page::Windows)], Then::Windows;
    /// How many workspaces there are.
    spaces: u32 = 4 => "spaces", number(1..=9, ""),
        Word::Workspaces, Act::Spaces, [First(Page::Windows)], Then::Windows;
    /// Whether every screen has workspaces of its own.
    screens: bool = true => "screens", switch,
        Word::EachScreen, Act::EachScreen, [First(Page::Windows)], Then::Windows;
    /// Whether three fingers on the touchpad change the workspace.
    swipe: bool = true => "swipe", switch,
        Word::Swipe, Act::Swipe, [More(Page::Windows)], Then::Windows;
    /// Whether the screens may draw as often as a game or a video has pictures.
    variable_rate: bool = false => "variable-rate", switch,
        Word::VariableRate, Act::VariableRate, [More(Page::Display)], Then::Windows;
    /// Whether the wallpaper shines through the bar and the panels like through frosted glass, or
    /// everything behind them as it is.
    frosted: bool = true => "frosted", switch,
        Word::Frosted, Act::Frosted, [More(Page::Look)], Then::Nothing;
    /// Whether the accent follows the picture of the wallpaper.
    accent_of_picture: bool = false => "accent-of-picture", switch,
        Word::AccentOfPicture, Act::AccentOfPicture, [First(Page::Look)], Then::FollowPicture;
    /// Whether the pointer in the first corner of a screen opens the overview.
    hot_corner: bool = false => "hot-corner", switch,
        Word::HotCorner, Act::HotCorner, [More(Page::Windows)], Then::Windows;
    /// Whether a program that fills the screen may show a picture before the last one is over.
    games: bool = false => "games", switch,
        Word::Games, Act::Games, [More(Page::Windows)], Then::Windows;
    /// Whether the programs of the last session come back after the login.
    reopen: bool = false => "reopen", switch,
        Word::Reopen, Act::Reopen, [First(Page::Apps)], Then::Programs;
    /// One color in the place of every picture.
    ground: Option<u32> = None => "ground",
        own(|all, value| all.ground = read_color(value), |all| all.ground.map(write_color).unwrap_or_default()),
        Word::GroundColor, Act::Ground, [First(Page::Desk)], Then::Paper;
    /// How much darker the wallpaper is, in percent.
    dim: u32 = 0 => "dim", number(0..=80, "%"),
        Word::Darker, Act::Dim, [More(Page::Desk)], Then::Paper;
    /// Whether a picture is seen as a whole, with a border, or fills the screen.
    whole: bool = false => "whole", either((false, Word::Fills), (true, Word::Whole)),
        Word::PictureFit, Act::Fit, [First(Page::Desk)], Then::Paper;
    /// After how many minutes the next picture of the folder comes. 0 is never.
    change: u32 = 0 => "change", number(0..=1440, " min"),
        Word::ChangeAfter, Act::Change, [More(Page::Desk)], Then::NextPicture;
    /// How warm the light of the night is, in kelvin.
    warmth: u32 = 3800 => "warmth", number(2500..=5500, " K"),
        Word::Warmth, Act::Warmth, [More(Page::Display)], Then::Light;
    /// Whether that light comes in the evening.
    warm_evening: bool = false => "warm-evening", switch,
        Word::WarmEvening, Act::WarmEvening, [First(Page::Display)], Then::Evening;
    /// Whether the dark look comes in the evening.
    dark_evening: bool = false => "dark-evening", switch,
        Word::DarkEvening, Act::DarkEvening, [First(Page::Look)], Then::Evening;
    bar_above: bool = false => "bar-above", either((false, Word::Below), (true, Word::Above)),
        Word::BarPlace, Act::BarPlace, [First(Page::Bar)], Then::Nothing;
    /// Whether the bar has the programs in the middle.
    bar_middle: bool = false => "bar-middle", either((false, Word::AtStart), (true, Word::InMiddle)),
        Word::BarApps, Act::BarApps, [First(Page::Bar)], Then::Nothing;
    /// Whether the bar goes away while nobody uses it.
    bar_hides: bool = false => "bar-hides", switch,
        Word::BarHides, Act::BarHides, [First(Page::Bar)], Then::Nothing;
    /// What the bar shows: the names of the windows, the date, and how full the battery is.
    bar_names: bool = true => "bar-names", switch,
        Word::BarNames, Act::BarNames, [More(Page::Bar)], Then::Nothing;
    bar_date: bool = true => "bar-date", switch,
        Word::BarDate, Act::BarDate, [First(Page::Bar)], Then::Nothing;
    bar_percent: bool = true => "bar-percent", switch,
        Word::BarPercent, Act::BarPercent, [More(Page::Bar)], Then::Nothing;
    /// Whether the windows have their buttons at the left.
    buttons_left: bool = false => "buttons-left", either((true, Word::AtLeft), (false, Word::AtRight)),
        Word::Buttons, Act::Buttons, [First(Page::Windows)], Then::Windows;
    shadows: bool = true => "shadows", switch,
        Word::Shadows, Act::Shadows, [More(Page::Windows)], Then::Windows;
    /// Whether a window fills a half when it is dragged to an edge.
    snap: bool = true => "snap", switch,
        Word::SnapEdge, Act::Snap, [First(Page::Windows)], Then::Windows;
    /// Whether the keyboard belongs to the window below the pointer.
    follow: bool = false => "follow", switch,
        Word::FollowMouse, Act::Follow, [More(Page::Windows)], Then::Windows;
    /// Where a new window comes: a place in `PLACES`.
    place: usize = 0 => "place", choice(PLACES),
        Word::NewPlace, Act::NewPlace, [More(Page::Windows)], Then::Windows;
    /// How the date is written on the desktop: a form of `dates`.
    date: String = dates::FULL.to_string() => "date",
        own(|all, value| if is_form(value) { all.date = value.to_string() }, |all| all.date.clone()),
        Word::DateForm, Act::DateForm, [First(Page::Time)], Then::Nothing;
    /// The same on the bar.
    bar_form: String = dates::FULL.to_string() => "bar-form",
        own(|all, value| if is_form(value) { all.bar_form = value.to_string() }, |all| all.bar_form.clone()),
        Word::BarForm, Act::BarForm, [More(Page::Bar), First(Page::Time)], Then::Nothing;
    /// Whether the clock on the bar shows seconds.
    seconds: bool = false => "seconds", switch,
        Word::Seconds, Act::Seconds, [More(Page::Bar), More(Page::Time)], Then::Nothing;
    /// Whether the calendar shows the numbers of the weeks.
    weeks: bool = false => "weeks", switch,
        Word::WeekNumbers, Act::WeekNumbers, [More(Page::Time)], Then::Nothing;
    /// The day on which weeks start, from Monday; without one it is that of the language.
    week_start: Option<usize> = None => "week-start",
        own(
            |all, value| all.week_start = value.parse().ok().filter(|day| *day < 7),
            |all| all.week_start.map(|day| day.to_string()).unwrap_or_default()
        ),
        Word::WeekStart, Act::WeekStart, [More(Page::Time)], Then::Calendar;
    /// Whether years are counted since Christ where they usually are since the Buddha.
    since_christ: bool = false => "since-christ",
        own(
            |all, value| all.since_christ = value == "yes",
            |all| if all.since_christ { "yes" } else { "no" }.to_string()
        ),
        Word::YearCount, Act::YearCount, [More(Page::Time)], Then::Calendar;
    /// A picture in the place of our wallpaper.
    picture: Option<PathBuf> = None => "picture",
        own(
            |all, value| all.picture = (!value.is_empty()).then(|| PathBuf::from(value)),
            |all| all.picture.as_ref().map(|path| path.display().to_string()).unwrap_or_default()
        ),
        Word::Wallpaper, Act::Picture, [First(Page::Desk)], Then::Paper;
}

/// `#2f6fe0`, also without the sign or in the short form `#26e`.
pub fn read_color(text: &str) -> Option<u32> {
    let text = text.trim().trim_start_matches('#');
    if !text.bytes().all(|letter| letter.is_ascii_hexdigit()) {
        return None;
    }
    match text.len() {
        3 => text.chars().try_fold(0, |all, letter| Some((all << 8) | (letter.to_digit(16)? * 17))),
        6 => u32::from_str_radix(text, 16).ok(),
        _ => None,
    }
}

pub fn write_color(color: u32) -> String {
    format!("#{color:06x}")
}

pub fn to_hex(color: Color) -> u32 {
    [color.r, color.g, color.b].iter().fold(0, |all, part| (all << 8) | (part * 255.0).round() as u32)
}

impl Style {
    pub fn read() -> Self {
        Self::from_text(&kept("style").unwrap_or_default())
    }

    fn from_text(text: &str) -> Self {
        setting::from_text(LOOK, text)
    }

    /// With another value for one of them, if that is possible.
    pub fn with(&self, name: &str, value: &str) -> Option<Self> {
        setting::with(LOOK, self, name, value)
    }

    pub fn text(&self) -> String {
        setting::text(LOOK, self)
    }

    pub fn keep(&self) {
        keep("style", &self.text());
    }

    /// The accent on a light or a dark ground.
    pub fn accent(&self, dark: bool) -> Color {
        match (self.accent, dark) {
            (color, false) => Color::hex(color),
            (color, true) if color == ACCENTS[0] => Color::hex(0x8576EA),
            (color, true) => Color::hex(color).lerp(Color::WHITE, 0.16),
        }
    }

    /// Behind what is chosen.
    pub fn tint(&self, dark: bool) -> Color {
        match (self.accent, dark) {
            (color, false) => Color::hex(color).lerp(Color::WHITE, 0.85),
            (color, true) => Color::hex(0x42434E).lerp(Color::hex(color), 0.5),
        }
    }

    /// Gives the pointer its color and the windows their look and their places.
    pub fn tell_windows(&self, dark: bool) {
        let theme = pointer_theme(self.pointer);
        if let Err(error) = paint_pointers(self.pointer, &theme) {
            eprintln!("the pointer keeps its color: {error}");
        }
        run(&["gsettings", "set", "org.gnome.desktop.interface", "cursor-theme", &theme]);
        run(&["gsettings", "set", "org.gnome.desktop.interface", "font-name", &format!("{} 10", self.font)]);
        if let Err(error) = crate::look::write_frames(self, dark) {
            eprintln!("the frames of the windows keep their look: {error}");
        }
        Hands::read().set();
    }
}

/// A date in one line, and not without anything to see.
pub fn is_form(form: &str) -> bool {
    !form.trim().is_empty() && form.chars().count() <= dates::LONGEST && !form.contains(char::is_control)
}

/// The name goes into files of others.
pub fn is_font(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || " -_.+".contains(c))
}

/// Signs in the places of letters: nobody could read the settings in them.
const SIGNS: [&str; 2] = ["D050000L", "Standard Symbols PS"];

/// All families of letters, without those that are only for one script beside another.
pub fn fonts() -> Vec<String> {
    let text = crate::system::ask(&["fc-list", ":lang=en", "--format", "%{family[0]}\n"]).unwrap_or_default();
    read_fonts(&text)
}

fn read_fonts(text: &str) -> Vec<String> {
    let is_part = |name: &str| {
        ["Noto Sans ", "Noto Serif "].iter().any(|family| name.starts_with(family)) && !name.contains("Mono")
    };
    let mut fonts: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|name| is_font(name) && !name.starts_with('.') && !is_part(name) && !SIGNS.contains(name))
        .map(str::to_string)
        .collect();
    fonts.sort_unstable();
    fonts.dedup();
    fonts
}

// ---- The pointer

pub fn pointer_theme(color: u32) -> String {
    if color == POINTERS[0] { POINTER_THEME.to_string() } else { format!("{POINTER_THEME}-{color:06x}") }
}

/// Paints the pointers of the system in another color. The name of the theme has the color, because
/// programs do not read a theme again that they know.
fn paint_pointers(color: u32, theme: &str) -> std::io::Result<()> {
    let Some(home) = std::env::var_os("HOME") else { return Ok(()) };
    let own = Path::new(&home).join(".local/share/icons");
    if theme != POINTER_THEME && !own.join(theme).exists() {
        let from = Path::new("/usr/share/icons").join(POINTER_THEME);
        let new = own.join(format!(".{theme}"));
        _ = std::fs::remove_dir_all(&new);
        std::fs::create_dir_all(new.join("cursors"))?;
        std::fs::write(
            new.join("index.theme"),
            format!("[Icon Theme]\nName={theme}\nInherits={POINTER_THEME}\n"),
        )?;
        for file in std::fs::read_dir(from.join("cursors"))? {
            let file = file?;
            let place = new.join("cursors").join(file.file_name());
            if file.file_type()?.is_symlink() {
                std::os::unix::fs::symlink(std::fs::read_link(file.path())?, place)?;
            } else {
                std::fs::write(place, paint(std::fs::read(file.path())?, color))?;
            }
        }
        std::fs::rename(new, own.join(theme))?;
    }
    forget_others(&own, POINTER_THEME, theme)
}

/// Takes away the themes that we made for the colors before this one. Their names are ours: that of
/// the theme of the system and six digits.
pub fn forget_others(folder: &Path, base: &str, now: &str) -> std::io::Result<()> {
    for file in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = file.file_name().to_string_lossy().into_owned();
        if name != now && is_made_from(&name, base) {
            std::fs::remove_dir_all(file.path())?;
        }
    }
    Ok(())
}

fn is_made_from(name: &str, base: &str) -> bool {
    let code = name.strip_prefix(base).and_then(|rest| rest.strip_prefix('-'));
    let code = code.map(|code| code.strip_suffix("-Dark").unwrap_or(code));
    code.is_some_and(|code| code.len() == 6 && read_color(code).is_some())
}

/// The format of libXcursor: a table that says where each picture starts, and 36 bytes before its
/// pixels.
fn paint(mut file: Vec<u8>, color: u32) -> Vec<u8> {
    let word = |file: &[u8], at: usize| {
        file.get(at..at + 4).map_or(0, |bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    };
    let [hue, strength, light] = Color::hex(color).to_hsv();
    for index in 0..word(&file, 12) as usize {
        let at = word(&file, 16 + 12 * index + 8) as usize;
        let size = word(&file, at + 16) as usize * word(&file, at + 20) as usize;
        for pixel in file.get_mut(at + 36..at + 36 + size * 4).unwrap_or_default().as_chunks_mut::<4>().0 {
            let alpha = f32::from(pixel[3]) / 255.0;
            if alpha == 0.0 {
                continue;
            }
            let part = |value: u8| (f32::from(value) / 255.0 / alpha).min(1.0);
            let [old_hue, old_strength, old_light] =
                Color { r: part(pixel[2]), g: part(pixel[1]), b: part(pixel[0]), a: 1.0 }.to_hsv();
            // The fire: from red-orange to yellow. The lines and the other colors stay.
            if !(0.015..0.16).contains(&old_hue) || old_strength < 0.04 {
                continue;
            }
            let new = Color::from_hsv(hue, strength * old_strength.min(1.0), light * old_light);
            for (byte, value) in pixel.iter_mut().zip([new.b, new.g, new.r]) {
                *byte = (value * alpha * 255.0).round() as u8;
            }
        }
    }
    file
}

// ---- The wallpaper

/// A drawing that shows only this picture, as large as it has to be. The program that draws
/// ours reads the usual kinds of pictures too, but no other files.
pub fn frame(
    picture: &Path,
    (width, height): (u32, u32),
    style: &Style,
) -> Result<String, Box<dyn std::error::Error>> {
    const MOST: u64 = 100 << 20;
    if std::fs::metadata(picture)?.len() > MOST {
        return Err("the picture is too large".into());
    }
    let bytes = std::fs::read(picture)?;
    let kind = match &bytes[..] {
        [0x89, b'P', b'N', b'G', ..] => "png",
        [0xFF, 0xD8, ..] => "jpeg",
        [b'G', b'I', b'F', ..] => "gif",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "webp",
        _ => return Err("this is not a PNG, JPEG, GIF or WebP picture".into()),
    };
    let ground = style.ground.unwrap_or(0x2B2C35);
    let fit = if style.whole { "meet" } else { "slice" };
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width} {height}\" width=\"{width}\" \
         height=\"{height}\"><rect width=\"100%\" height=\"100%\" fill=\"#{ground:06x}\"/>\
         <image width=\"{width}\" height=\"{height}\" \
         preserveAspectRatio=\"xMidYMid {fit}\" href=\"data:image/{kind};base64,{}\"/></svg>",
        base64(&bytes)
    ))
}

/// The picture that comes after this one in its folder, and the first one after the last.
pub fn after(picture: &Path) -> Option<PathBuf> {
    let is_picture = |path: &PathBuf| {
        let end = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        // Some names cannot be kept in a file with lines.
        let can_be_kept = path.to_str().is_some_and(|path| !path.contains(char::is_control));
        can_be_kept && ["png", "jpg", "jpeg", "webp", "gif"].contains(&end.as_str())
    };
    let files = std::fs::read_dir(picture.parent()?).ok()?;
    let mut all: Vec<PathBuf> = files.flatten().map(|file| file.path()).filter(is_picture).collect();
    all.sort_unstable();
    let next = all.iter().find(|path| path.as_path() > picture).or(all.first())?;
    (next != picture).then(|| next.clone())
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for part in bytes.chunks(3) {
        let all = part.iter().chain(&[0; 2]).take(3).fold(0_u32, |all, byte| (all << 8) | u32::from(*byte));
        for place in 0..4 {
            let letter = LETTERS[(all >> (18 - 6 * place)) as usize & 63];
            text.push(if place <= part.len() { letter as char } else { '=' });
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_style_comes_back() {
        let style = Style {
            accent: 0x12AB34,
            pointer: 0x000001,
            corners: 0,
            solid: 55,
            frosted: false,
            accent_of_picture: true,
            font: "Loma".to_string(),
            clock: false,
            outline: false,
            icons: 0,
            old_icons: true,
            half_days: true,
            date: "dd/MM/yyyy = 'x'".to_string(),
            bar_form: dates::SHORT.to_string(),
            seconds: true,
            weeks: true,
            week_start: Some(5),
            since_christ: true,
            picture: Some(PathBuf::from("/home/a/My = picture.png")),
            ground: Some(0x00FF10),
            dim: 80,
            whole: true,
            change: 60,
            warmth: 2500,
            warm_evening: true,
            dark_evening: true,
            bar_above: true,
            bar_middle: true,
            bar_hides: true,
            bar_names: false,
            bar_date: false,
            bar_percent: false,
            buttons_left: true,
            shadows: false,
            snap: false,
            follow: true,
            place: 3,
            tiling: 4,
            gap: 0,
            others: 70,
            frame: 3,
            spaces: 9,
            screens: false,
            hot_corner: true,
            games: true,
            reopen: true,
            swipe: false,
            variable_rate: true,
        };
        assert_eq!(Style::from_text(&style.text()), style);
        assert_eq!(Style::from_text(""), Style::default());
        let odd =
            "accent=red\ncorners=900\nsolid=0\nfont=<a>\npicture=\nelse\ntiling=odd\nspaces=0\nothers=1";
        let usual = Style { corners: 24, solid: 40, spaces: 1, others: 30, ..Style::default() };
        assert_eq!(Style::from_text(odd), usual);
    }

    /// People have these files already. The first one was written by version 0.1.0.
    #[test]
    fn a_file_of_the_first_version_is_read_as_before() {
        let file = "accent=#12ab34\npointer=#000001\ncorners=3\nsolid=55\nfont=Loma\nclock=no\noutline=no\n\
             half-days=yes\ntiling=main\ngap=5\nothers=70\nframe=3\nspaces=9\nscreens=no\nswipe=no\n\
             variable-rate=yes\nfrosted=no\naccent-of-picture=yes\nhot-corner=yes\ngames=yes\nreopen=yes\n\
             ground=#00ff10\ndim=40\nwhole=yes\nchange=60\nwarmth=2500\nwarm-evening=yes\ndark-evening=yes\n\
             bar-above=yes\nbar-middle=yes\nbar-hides=yes\nbar-names=no\nbar-date=no\nbar-percent=no\n\
             buttons-left=yes\nshadows=no\nsnap=no\nfollow=yes\nplace=cursor\ndate=dd/MM/yyyy = 'x'\n\
             bar-form=dd.MM.\nseconds=yes\nweeks=yes\nweek-start=5\nsince-christ=yes\npicture=/home/a/My = b.png\n";
        let style = Style::from_text(file);
        // Every line says something else than usual, so that none can be lost without being seen.
        let usual = Style::default().text();
        assert!(file.lines().all(|line| !usual.lines().any(|known| known == line)));
        // Only what came later is new, and says what it says without a file.
        let later = "icons=medium\nold-icons=no\n";
        assert_eq!(style.text(), file.replace("half-days", &format!("{later}half-days")));
        assert!(usual.contains(later));
        assert_eq!((style.tiling, style.place, style.week_start), (2, 3, Some(5)));
        assert_eq!((style.ground, style.picture), (Some(0x00FF10), Some("/home/a/My = b.png".into())));

        // One that is older has fewer lines, and one of a later version has more. A person can write it too.
        let few = Style::from_text("gap=0\n# mine\nof-later=yes\n\ncorners=900\nshadows=no\nspaces=0\n");
        let wanted = Style { gap: 0, corners: 24, shadows: false, spaces: 1, ..Style::default() };
        assert_eq!(few, wanted);
        let odd = "clock=perhaps\nweeks=perhaps\ngap=-1\nwarmth=9999\ndim=x\nweek-start=7\nplace=\nfont=\ndate= \nground=x\n";
        assert_eq!(Style::from_text(odd), Style { warmth: 5500, ..Style::default() });
    }

    #[test]
    fn pictures_follow_each_other() {
        let folder = std::env::temp_dir().join(format!("undora-pictures-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = |name: &str| folder.join(name);
        std::fs::write(file("a.png"), "").unwrap();
        assert_eq!(after(&file("a.png")), None);
        for name in ["b.txt", "c.JPG", "d.webp"] {
            std::fs::write(file(name), "").unwrap();
        }
        assert_eq!(after(&file("a.png")), Some(file("c.JPG")));
        assert_eq!(after(&file("d.webp")), Some(file("a.png")));
        // One that is gone is followed by the one after its name.
        assert_eq!(after(&file("cc.png")), Some(file("d.webp")));
        assert_eq!(after(Path::new("/no/such/folder/a.png")), None);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn colors_are_read() {
        assert_eq!(read_color(" #2F6fe0 "), Some(0x2F6FE0));
        assert_eq!(read_color("2ae"), Some(0x22AAEE));
        for wrong in ["", "#", "12345", "red", "+12345", "ไทย", "#12345g"] {
            assert_eq!(read_color(wrong), None, "{wrong}");
        }
        assert_eq!(write_color(0x00000A), "#00000a");
    }

    /// What we offer has to be readable below white text.
    #[test]
    fn our_accents_are_dark_enough() {
        for accent in ACCENTS {
            assert!(Color::hex(accent).contrast(Color::WHITE) >= 4.5, "{accent:06x}");
        }
    }

    #[test]
    fn only_our_own_themes_are_forgotten() {
        assert!(is_made_from("Undora-12ab34", "Undora") && is_made_from("Undora-12ab34-Dark", "Undora"));
        assert!(is_made_from("Undora-Pointer-12ab34", "Undora-Pointer"));
        for name in ["Undora", "Undora-Dark", "Undora-Pointer", "Undora-Pointer-12ab34", "Undora-abc", "Mine"]
        {
            assert!(!is_made_from(name, "Undora"), "{name}");
        }
    }

    #[test]
    fn base64_is_right() {
        let text = ["", "f", "fo", "foo", "foob", "fooba", "foobar"].map(|text| base64(text.as_bytes()));
        assert_eq!(text, ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg==", "Zm9vYmE=", "Zm9vYmFy"]);
    }

    #[test]
    fn only_the_fire_is_painted() {
        let pixel = |[red, green, blue]: [u8; 3]| [blue, green, red, 255];
        let mut file: Vec<u8> = b"Xcur".to_vec();
        file.extend(
            [16_u32, 1, 1, 0xFFFD_0002, 2, 28, 36, 0xFFFD_0002, 2, 1, 2, 2, 0, 0, 0]
                .map(u32::to_le_bytes)
                .concat(),
        );
        file.extend(
            [[0xFF, 0x7A, 0x1D], [255; 3], [0x7A, 0x5C, 0xFF], [0xF0, 0x35, 0x3D]].map(pixel).concat(),
        );
        let new = paint(file.clone(), 0x0000FF);
        assert_eq!(new[..64], file[..64]);
        assert_eq!(new[68..], file[68..]);
        assert!(new[64] > 240 && new[65] < 40 && new[66] < 40 && new[67] == 255, "{:?}", &new[64..68]);
        // A file that is cut does no harm.
        paint(file[..60].to_vec(), 0);
        paint(file[..20].to_vec(), 0);
    }

    #[test]
    fn fonts_are_listed_once() {
        let text = "Noto Sans Thai\nLoma\nNoto Sans\nLoma\nNoto Sans Mono\n.hidden\n<odd>\n";
        assert_eq!(read_fonts(text), ["Loma", "Noto Sans", "Noto Sans Mono"]);
    }
}
