//! What the settings read from the system, and what they change in it. The work is done by the
//! programs that the system has for it; what they do not remember is kept in ~/.config/undora.

use crate::shell::{keep, kept, run};
use crate::style::{PLACES, Style, TILINGS, pointer_theme};
use crate::words::LANGUAGES;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

/// What a program answers, in the words that it has for other programs.
pub fn ask(words: &[&str]) -> Option<String> {
    let output = Command::new(words[0]).args(&words[1..]).env("LC_ALL", "C").output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Whether the rest of Undora OS is there, and not only its desktop on another Debian. The package
/// `undora` brings this file.
pub fn is_whole() -> bool {
    static WHOLE: LazyLock<bool> = LazyLock::new(|| Path::new("/usr/share/undora/system").exists());
    *WHOLE
}

fn is_done(command: &mut Command) -> bool {
    command.status().is_ok_and(|status| status.success())
}

fn home(path: &str) -> Option<PathBuf> {
    Some(Path::new(&std::env::var_os("HOME")?).join(path))
}

// ---- Screens

/// How a screen can be turned, as `wlr-randr` calls it.
pub const TURNS: [&str; 4] = ["normal", "90", "180", "270"];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Mode {
    pub size: (u32, u32),
    /// Pictures in a second, in thousandths.
    pub rate: u32,
}

impl Mode {
    pub fn name(&self) -> String {
        format!("{} × {} · {} Hz", self.size.0, self.size.1, (self.rate + 500) / 1000)
    }

    fn word(&self) -> String {
        format!("{}x{}@{}.{:03}Hz", self.size.0, self.size.1, self.rate / 1000, self.rate % 1000)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Screen {
    pub name: String,
    pub title: String,
    pub on: bool,
    pub modes: Vec<Mode>,
    pub mode: Option<Mode>,
    /// In percent.
    pub scale: u32,
    pub turn: usize,
    pub at: (i32, i32),
}

impl Screen {
    /// Its size on the desktop.
    pub fn size(&self) -> (i32, i32) {
        let (width, height) = self.mode.map_or((1920, 1080), |mode| mode.size);
        let scaled = |side: u32| (side * 100 / self.scale.max(1)) as i32;
        let (width, height) = (scaled(width), scaled(height));
        if self.turn % 2 == 1 { (height, width) } else { (width, height) }
    }
}

/// The screens from the left to the right.
pub fn screens() -> Vec<Screen> {
    let mut screens = ask(&["wlr-randr"]).map(|text| read_screens(&text)).unwrap_or_default();
    screens.sort_by_key(|screen| (!screen.on, screen.at));
    screens
}

fn read_screens(text: &str) -> Vec<Screen> {
    let mut screens: Vec<Screen> = Vec::new();
    for line in text.lines() {
        if !line.starts_with(' ') {
            let (name, title) = line.split_once(' ').unwrap_or((line, ""));
            // The name stands behind the title once more, in brackets.
            let title = title.trim_matches('"').split(" (").next().unwrap_or_default().trim();
            let title = if title.is_empty() { name } else { title }.to_string();
            screens.push(Screen { name: name.to_string(), title, scale: 100, ..Default::default() });
            continue;
        }
        let Some(screen) = screens.last_mut() else { continue };
        let line = line.trim();
        if let Some(mode) = read_mode(line) {
            if line.contains("current") {
                screen.mode = Some(mode);
            }
            if !screen.modes.iter().any(|known| known.name() == mode.name()) {
                screen.modes.push(mode);
            }
        } else if let Some((key, value)) = line.split_once(": ") {
            match key {
                "Enabled" => screen.on = value == "yes",
                "Scale" => {
                    screen.scale = value.parse::<f32>().map_or(100, |scale| (scale * 100.0).round() as u32)
                }
                "Transform" => screen.turn = TURNS.iter().position(|turn| *turn == value).unwrap_or(0),
                "Position" => {
                    let numbers = value.split_once(',').map(|(x, y)| (x.parse(), y.parse()));
                    if let Some((Ok(x), Ok(y))) = numbers {
                        screen.at = (x, y);
                    }
                }
                _ => {}
            }
        }
    }
    screens
}

/// `1366x768 px, 75.000000 Hz (preferred, current)`
fn read_mode(line: &str) -> Option<Mode> {
    let (size, rest) = line.split_once(" px")?;
    let (width, height) = size.split_once('x')?;
    let rate = rest.trim_start_matches(", ").split(' ').next()?.parse::<f64>().unwrap_or(60.0);
    Some(Mode { size: (width.parse().ok()?, height.parse().ok()?), rate: (rate * 1000.0).round() as u32 })
}

/// Makes the screens as they are here, one beside the other in this order without a gap.
pub fn set_screens(screens: &mut [Screen]) -> bool {
    let mut left = 0;
    for screen in screens.iter_mut().filter(|screen| screen.on) {
        screen.at = (left, 0);
        left += screen.size().0;
    }
    let mut command = Command::new("wlr-randr");
    for screen in screens.iter() {
        command.args(["--output", &screen.name]);
        if !screen.on {
            command.arg("--off");
            continue;
        }
        command.arg("--on");
        if let Some(mode) = screen.mode.filter(|mode| screen.modes.contains(mode)) {
            command.args(["--mode", &mode.word()]);
        }
        command.args(["--scale", &format!("{:.2}", screen.scale as f32 / 100.0)]);
        command.args(["--transform", TURNS[screen.turn]]);
        command.args(["--pos", &format!("{},{}", screen.at.0, screen.at.1)]);
    }
    is_done(&mut command)
}

/// One line for each screen. Those that are not there now keep theirs.
pub fn keep_screens(screens: &[Screen]) {
    let line = |screen: &Screen| {
        let mode = screen.mode.map(|mode| format!("{}x{}@{}", mode.size.0, mode.size.1, mode.rate));
        let on = if screen.on { "on" } else { "off" };
        let (scale, turn, at) = (screen.scale, TURNS[screen.turn], screen.at.0);
        format!("{} {} {scale} {turn} {at} {on}", screen.name, mode.unwrap_or("-".to_string()))
    };
    let before = kept("screens").unwrap_or_default();
    let is_gone = |line: &&str| !screens.iter().any(|screen| line.split(' ').next() == Some(&screen.name));
    let lines: Vec<String> =
        before.lines().filter(is_gone).map(str::to_string).chain(screens.iter().map(line)).collect();
    keep("screens", &(lines.join("\n") + "\n"));
}

/// The screens as they were kept, if that changes something.
fn as_kept(screens: &[Screen], text: &str) -> Option<Vec<Screen>> {
    let mut new = screens.to_vec();
    for screen in &mut new {
        let words = text.lines().map(|line| line.split(' ').collect::<Vec<_>>());
        let Some(words) = words.into_iter().find(|words| words.len() == 6 && words[0] == screen.name) else {
            continue;
        };
        let wanted = |mode: &&Mode| format!("{}x{}@{}", mode.size.0, mode.size.1, mode.rate) == words[1];
        screen.mode = screen.modes.iter().find(wanted).copied().or(screen.mode);
        screen.scale = words[2].parse().ok().filter(|scale| (50..=300).contains(scale)).unwrap_or(100);
        screen.turn = TURNS.iter().position(|turn| *turn == words[3]).unwrap_or(0);
        screen.at.0 = words[4].parse().unwrap_or(screen.at.0);
        screen.on = words[5] == "on";
    }
    // Somebody has to be able to see something.
    if !new.iter().any(|screen| screen.on) {
        new.iter_mut().for_each(|screen| screen.on = true);
    }
    new.sort_by_key(|screen| (!screen.on, screen.at));
    let mut before = screens.to_vec();
    before.sort_by_key(|screen| (!screen.on, screen.at));
    (new != before).then_some(new)
}

/// Gives the screens what was chosen in an earlier session, or before they were unplugged.
pub fn restore_screens() {
    if let Some(text) = kept("screens")
        && let Some(mut wanted) = as_kept(&screens(), &text)
    {
        set_screens(&mut wanted);
    }
}

// ---- Sound

/// A way for sound out of the computer, or into it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Device {
    pub number: String,
    pub name: String,
    pub chosen: bool,
}

/// What the computer can play on, and what it can hear with.
pub fn sound_devices() -> [Vec<Device>; 2] {
    ask(&["wpctl", "status"]).map(|text| read_devices(&text)).unwrap_or_default()
}

fn read_devices(text: &str) -> [Vec<Device>; 2] {
    let mut found = [Vec::new(), Vec::new()];
    let (mut is_audio, mut into) = (false, None);
    for line in text.lines() {
        // The lines hang on a tree, which `wpctl` draws in Unicode or in ASCII.
        let text = line.trim_start_matches(|letter: char| !letter.is_ascii_alphanumeric() && letter != '*');
        match text.trim_end() {
            "Audio" => is_audio = true,
            "Video" | "Settings" => is_audio = false,
            "Sinks:" => into = Some(0),
            "Sources:" => into = Some(1),
            other if other.ends_with(':') => into = None,
            other => {
                let (chosen, other) = (other.starts_with('*'), other.trim_start_matches(['*', ' ']));
                let Some((number, name)) = other.split_once(". ") else { continue };
                if let (true, Some(into)) = (is_audio && number.parse::<u32>().is_ok(), into) {
                    let name = name.split(" [vol").next().unwrap_or(name).trim().to_string();
                    found[into].push(Device { number: number.to_string(), name, chosen });
                }
            }
        }
    }
    found
}

/// How loud the microphone is.
pub fn hearing() -> Option<f32> {
    let answer = ask(&["wpctl", "get-volume", "@DEFAULT_AUDIO_SOURCE@"])?;
    answer.split_whitespace().nth(1)?.parse().ok()
}

// ---- Mouse and keyboard

/// How the mouse, the touchpad and the keyboard behave.
#[derive(Clone, Debug, PartialEq)]
pub struct Hands {
    /// From -1 to 1.
    pub speed: f32,
    pub natural: bool,
    pub left: bool,
    pub tap: bool,
    /// How often a held key comes in a second, and after how many thousandths of one.
    pub rate: u32,
    pub delay: u32,
    /// The size of the pointer.
    pub pointer: u32,
    /// How far the wheel turns the page, in percent.
    pub wheel: u32,
    /// Whether the pointer goes further when the mouse is moved quickly.
    pub faster: bool,
    /// Whether the touchpad rests while somebody types.
    pub typing: bool,
    /// Whether both buttons at once are the one in the middle.
    pub middle: bool,
    /// The longest time between the two parts of a double click, in thousandths of a second.
    pub double: u32,
    pub numbers: bool,
    /// Places in `CAPS` and `CHANGES`.
    pub caps: usize,
    pub change: usize,
    /// The programs that Super+F1 and the keys after it start, by their identifiers.
    pub keys: [String; 6],
    /// The keyboards with their variants, such as `us` and `de(nodeadkeys)`.
    pub layouts: Vec<String>,
}

impl Default for Hands {
    fn default() -> Self {
        Self {
            speed: 0.0,
            natural: false,
            left: false,
            tap: true,
            rate: 25,
            delay: 600,
            pointer: 30,
            wheel: 100,
            faster: true,
            typing: true,
            middle: false,
            double: 500,
            numbers: false,
            caps: 0,
            change: 0,
            keys: Default::default(),
            layouts: Vec::new(),
        }
    }
}

/// What Caps Lock can be, in the words of the keyboard rules and for people.
pub const CAPS: [(&str, &str); 4] =
    [("", "Caps Lock"), ("ctrl:nocaps", "Ctrl"), ("caps:escape", "Esc"), ("caps:none", "\u{2014}")];
/// The keys that change between the keyboards.
pub const CHANGES: [(&str, &str); 4] = [
    ("grp:win_space_toggle", "Super+Space"),
    ("grp:alt_shift_toggle", "Alt+Shift"),
    ("grp:ctrl_shift_toggle", "Ctrl+Shift"),
    ("grp:caps_toggle", "Caps Lock"),
];

/// Whether the name of a program can stand in the files of others.
fn is_program(name: &str) -> bool {
    name.chars().all(|c| c.is_ascii_alphanumeric() || "_-.+".contains(c))
}

const OURS: &str = "<!-- Written by the settings of Undora; delete this line to keep your own. -->";
const OUR_BLOCK: [&str; 2] = ["# Undora settings", "# End of the Undora settings"];

impl Hands {
    pub fn read() -> Self {
        let mut hands = Self::from_text(&kept("hands").unwrap_or_default());
        if hands.layouts.is_empty() {
            let value = |name: &str| std::env::var(name).unwrap_or_default();
            hands.layouts = layouts(&value("XKB_DEFAULT_LAYOUT"), &value("XKB_DEFAULT_VARIANT"));
        }
        hands
    }

    fn from_text(text: &str) -> Self {
        let mut hands = Self::default();
        for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
            let yes = value == "yes";
            match key {
                "speed" => hands.speed = value.parse().unwrap_or(0.0_f32).clamp(-1.0, 1.0),
                "natural" => hands.natural = yes,
                "left" => hands.left = yes,
                "tap" => hands.tap = yes,
                "rate" => hands.rate = value.parse().unwrap_or(25).clamp(1, 100),
                "delay" => hands.delay = value.parse().unwrap_or(600).clamp(100, 2000),
                "pointer" => hands.pointer = value.parse().unwrap_or(30).clamp(16, 96),
                "wheel" => hands.wheel = value.parse().unwrap_or(100).clamp(25, 300),
                "faster" => hands.faster = value != "no",
                "typing" => hands.typing = value != "no",
                "middle" => hands.middle = yes,
                "double" => hands.double = value.parse().unwrap_or(500).clamp(200, 1000),
                "numbers" => hands.numbers = yes,
                "caps" => hands.caps = CAPS.iter().position(|(name, _)| *name == value).unwrap_or(0),
                "change" => {
                    hands.change = CHANGES.iter().position(|(name, _)| *name == value).unwrap_or(0);
                }
                "keys" => {
                    for (key, name) in hands.keys.iter_mut().zip(value.split(',')) {
                        *key = if is_program(name) { name.to_string() } else { String::new() };
                    }
                }
                "layouts" => {
                    let is_safe = |name: &&str| {
                        !name.is_empty()
                            && name.chars().all(|c| c.is_ascii_alphanumeric() || "_-()".contains(c))
                    };
                    hands.layouts = value.split(',').filter(is_safe).map(str::to_string).collect();
                }
                _ => {}
            }
        }
        hands
    }

    /// With another value for one of them, if that is possible.
    pub fn with(&self, name: &str, value: &str) -> Option<Self> {
        let read = |text: &str| Self::from_text(text).text();
        crate::shell::changes::replaced(&self.text(), name, value, read).map(|text| Self::from_text(&text))
    }

    pub fn text(&self) -> String {
        let yes = |on: bool| if on { "yes" } else { "no" };
        format!(
            "speed={:.2}\nnatural={}\nleft={}\ntap={}\nrate={}\ndelay={}\npointer={}\nwheel={}\n\
             faster={}\ntyping={}\nmiddle={}\ndouble={}\nnumbers={}\ncaps={}\nchange={}\nkeys={}\nlayouts={}\n",
            self.speed,
            yes(self.natural),
            yes(self.left),
            yes(self.tap),
            self.rate,
            self.delay,
            self.pointer,
            self.wheel,
            yes(self.faster),
            yes(self.typing),
            yes(self.middle),
            self.double,
            yes(self.numbers),
            CAPS[self.caps].0,
            CHANGES[self.change].0,
            self.keys.join(","),
            self.layouts.join(",")
        )
    }

    /// The part of the settings of labwc that belongs to the hands. It is read together with that
    /// of the system.
    fn window_settings(&self, style: &Style) -> String {
        let yes = |on: bool| if on { "yes" } else { "no" };
        // A touchpad with settings of its own does not look at those of all devices.
        let device = |name: &str| {
            format!(
                "    <device category=\"{name}\">\n      <pointerSpeed>{:.2}</pointerSpeed>\n      \
                 <naturalScroll>{}</naturalScroll>\n      <leftHanded>{}</leftHanded>\n      \
                 <tap>{}</tap>\n      <scrollFactor>{:.2}</scrollFactor>\n      \
                 <accelProfile>{}</accelProfile>\n      <disableWhileTyping>{}</disableWhileTyping>\n      \
                 <middleEmulation>{}</middleEmulation>\n    </device>\n",
                self.speed,
                yes(self.natural),
                yes(self.left),
                yes(self.tap),
                self.wheel as f32 / 100.0,
                if self.faster { "adaptive" } else { "flat" },
                yes(self.typing),
                yes(self.middle)
            )
        };
        let mut keys = String::new();
        for (index, name) in
            self.keys.iter().enumerate().filter(|(_, name)| !name.is_empty() && is_program(name))
        {
            let key = index + 1;
            keys += &format!(
                "    <keybind key=\"W-F{key}\"><action name=\"Execute\" command=\"undora-desktop start \
                 {name}\"/></keybind>\n"
            );
        }
        let numbers = if self.numbers { "    <numlock>on</numlock>\n" } else { "" };
        let buttons = if style.buttons_left { "close,iconify,max:icon" } else { "icon:iconify,max,close" };
        let range = if style.snap { 10 } else { 0 };
        format!(
            "<?xml version=\"1.0\"?>\n{OURS}\n<labwc_config>\n  <core><gap>{}</gap><adaptiveSync>{}</adaptiveSync></core>\n  \
             <desktops number=\"{}\"/>\n  \
             <placement><policy>{}</policy></placement>\n  \
             <focus><followMouse>{}</followMouse></focus>\n  \
             <snapping><range>{range}</range></snapping>\n  \
             <mouse><doubleClickTime>{}</doubleClickTime></mouse>\n  <undora>\n    <tiling>{}</tiling>\n    \
             <animations>{}</animations>\n    <solid>{}</solid>\n    <screens>{}</screens>\n    <swipe>{}</swipe>\n  </undora>\n  \
             <keyboard>\n    \
             <repeatRate>{}</repeatRate>\n    <repeatDelay>{}</repeatDelay>\n{numbers}{keys}  </keyboard>\n  \
             <theme>\n    <titlebar><layout>{buttons}</layout></titlebar>\n    \
             <dropShadows>{}</dropShadows>\n    <cornerRadius>{}</cornerRadius>\n    \
             <font><name>{}</name><size>10</size></font>\n  </theme>\n  <libinput>\n{}{}  </libinput>\n</labwc_config>\n",
            style.gap,
            yes(style.variable_rate),
            style.spaces,
            PLACES[style.place],
            yes(style.follow),
            self.double,
            TILINGS[style.tiling],
            yes(!crate::shell::is_still()),
            style.others,
            yes(style.screens),
            yes(style.swipe),
            self.rate,
            self.delay,
            yes(style.shadows),
            style.corners,
            style.font,
            device("default"),
            device("touchpad")
        )
    }

    /// The names for the compositor, which knows two lists instead of one. `own` are the options of the
    /// keyboard that the person has chosen for the whole computer.
    fn environment(&self, style: &Style, own: &str) -> String {
        let split = |name: &String| {
            let (name, variant) = name.split_once('(').unwrap_or((name, ""));
            (name.to_string(), variant.trim_end_matches(')').to_string())
        };
        let (names, variants): (Vec<_>, Vec<_>) = self.layouts.iter().map(split).unzip();
        let theme = pointer_theme(style.pointer);
        let mut lines = vec![format!("XCURSOR_SIZE={}", self.pointer), format!("XCURSOR_THEME={theme}")];
        // What was chosen in the settings takes the place of what does the same.
        let is_replaced = |name: &str| {
            let is_caps = name.starts_with("caps:") || name.starts_with("ctrl:") && name.contains("caps");
            (self.change > 0 && name.starts_with("grp:")) || (self.caps > 0 && is_caps)
        };
        let chosen = [CHANGES[self.change].0, CAPS[self.caps].0];
        let own = own.split(',').filter(|name| !chosen.contains(name) && !is_replaced(name));
        let options: Vec<_> = chosen.into_iter().chain(own).filter(|name| !name.is_empty()).collect();
        lines.push(format!("XKB_DEFAULT_OPTIONS={}", options.join(",")));
        if !names.is_empty() {
            lines.push(format!("XKB_DEFAULT_LAYOUT={}", names.join(",")));
            lines.push(format!("XKB_DEFAULT_VARIANT={}", variants.join(",")));
        }
        lines.join("\n")
    }

    /// Keeps them, and lets the compositor read them at once.
    pub fn set(&self) {
        let style = Style::read();
        keep("hands", &self.text());
        let Some(folder) = home(".config/labwc") else { return };
        let written = std::fs::create_dir_all(&folder).and_then(|()| {
            let own = folder.join("rc.xml");
            let there = std::fs::read_to_string(&own).unwrap_or_default();
            // Somebody who writes this file does not want it to be replaced.
            if there.is_empty() || there.contains(OURS) {
                std::fs::write(&own, self.window_settings(&style))?;
            }
            let file = folder.join("environment");
            let there = std::fs::read_to_string(&file).unwrap_or_default();
            let options = own_options(&std::fs::read_to_string(KEYBOARD).unwrap_or_default());
            std::fs::write(&file, with_block(&there, &self.environment(&style, &options)))
        });
        if let Err(error) = written {
            eprintln!("the settings of the mouse and the keyboard were not kept: {error}");
        }
        let size = self.pointer.to_string();
        run(&["gsettings", "set", "org.gnome.desktop.interface", "cursor-size", &size]);
        run(&[
            "gsettings",
            "set",
            "org.gnome.desktop.peripherals.mouse",
            "double-click",
            &self.double.to_string(),
        ]);
        run(&["labwc", "--reconfigure"]);
    }
}

/// Where Debian keeps the keyboard. `undora-session` begins with it, but the file of the compositor
/// comes later and replaces that.
const KEYBOARD: &str = "/etc/default/keyboard";

/// The options in that file, without what could be more than a name for the compositor.
fn own_options(text: &str) -> String {
    let line = text.lines().rev().find_map(|line| line.trim().strip_prefix("XKBOPTIONS="));
    let is_safe = |name: &&str| name.chars().all(|c| c.is_ascii_alphanumeric() || "_-:.+()".contains(c));
    let names = line.unwrap_or_default().trim_matches(['"', '\'']).split(',').map(str::trim);
    names.filter(is_safe).collect::<Vec<_>>().join(",")
}

/// A text with our lines in it, in the place of those of the last time.
fn with_block(text: &str, block: &str) -> String {
    let mut rest = String::new();
    let mut inside = false;
    for line in text.lines() {
        if line == OUR_BLOCK[0] {
            inside = true;
        } else if line == OUR_BLOCK[1] {
            inside = false;
        } else if !inside {
            rest = rest + line + "\n";
        }
    }
    format!("{rest}{}\n{block}\n{}\n", OUR_BLOCK[0], OUR_BLOCK[1])
}

/// `us,de` and `,nodeadkeys` as `us` and `de(nodeadkeys)`.
fn layouts(names: &str, variants: &str) -> Vec<String> {
    let variants: Vec<&str> = variants.split(',').collect();
    let names = names.split(',').enumerate().filter(|(_, name)| !name.is_empty());
    names
        .map(|(index, name)| match variants.get(index) {
            Some(variant) if !variant.is_empty() => format!("{name}({variant})"),
            _ => name.to_string(),
        })
        .collect()
}

/// All keyboards that the system knows, with their names.
pub fn known_layouts() -> Vec<(String, String)> {
    let text = std::fs::read_to_string("/usr/share/X11/xkb/rules/evdev.lst").unwrap_or_default();
    read_layouts(&text)
}

fn read_layouts(text: &str) -> Vec<(String, String)> {
    let lines = text.lines().skip_while(|line| !line.starts_with("! layout")).skip(1);
    let lines = lines.take_while(|line| !line.starts_with('!'));
    let mut found: Vec<(String, String)> = lines
        .filter_map(|line| line.trim().split_once(char::is_whitespace))
        .filter(|(code, _)| *code != "custom")
        .map(|(code, name)| (code.to_string(), name.trim().to_string()))
        .collect();
    found.sort_by(|a, b| a.1.cmp(&b.1));
    found
}

// ---- Time

pub fn zones() -> Vec<String> {
    let text = std::fs::read_to_string("/usr/share/zoneinfo/zone1970.tab").unwrap_or_default();
    let mut zones: Vec<String> = text
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split('\t').nth(2))
        .map(str::to_string)
        .collect();
    zones.sort();
    zones
}

pub fn zone() -> String {
    let link = std::fs::read_link("/etc/localtime").unwrap_or_default();
    let text = link.to_string_lossy();
    text.split_once("zoneinfo/").map_or(String::new(), |(_, zone)| zone.to_string())
}

/// How many seconds a zone is away from Greenwich now.
pub fn offset_of(zone: &str) -> Option<i64> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    read_offset(&std::fs::read(Path::new("/usr/share/zoneinfo").join(zone)).ok()?, now as i64)
}

/// From a file as RFC 8536 describes it: the times of all changes, and what is so from then on.
fn read_offset(file: &[u8], now: i64) -> Option<i64> {
    const HEAD: usize = 44;
    let counts = |head: &[u8]| -> Option<[usize; 6]> {
        let head = head.get(..HEAD).filter(|head| head.starts_with(b"TZif"))?;
        Some(std::array::from_fn(|at| {
            u32::from_be_bytes(head[20 + 4 * at..24 + 4 * at].try_into().unwrap_or_default()) as usize
        }))
    };
    // The first part has times of 32 bits, for programs of long ago; the second one has 64.
    let [utc, standard, leaps, times, kinds, letters] = counts(file)?;
    let data = file.get(HEAD + times * 5 + kinds * 6 + letters + leaps * 8 + standard + utc..)?;
    let [.., times, kinds, _] = counts(data)?;
    let data = &data[HEAD..];
    let time = |at: usize| Some(i64::from_be_bytes(data.get(at * 8..at * 8 + 8)?.try_into().ok()?));
    let last = (0..times).rev().find(|at| time(*at).is_some_and(|time| time <= now));
    let kind = last.map_or(Some(0), |at| data.get(times * 8 + at).copied())? as usize;
    let place = times * 9 + 6 * kind.min(kinds.checked_sub(1)?);
    Some(i32::from_be_bytes(data.get(place..place + 4)?.try_into().ok()?).into())
}

/// Whether the clock follows the network.
pub fn is_clock_right() -> bool {
    ask(&["timedatectl", "show", "--property=NTP", "--value"]).is_some_and(|text| text.trim() == "yes")
}

// ---- Languages

/// The places in `LANGUAGES` of those that the system has built. The list of the languages needs it
/// where there is only the desktop: Undora OS has them all.
#[cfg_attr(not(test), expect(dead_code, reason = "the page of the languages does not ask yet"))]
pub fn languages() -> Vec<usize> {
    read_languages(&ask(&["locale", "-a"]).unwrap_or_default())
}

/// `locale` writes `th_TH.utf8` for `th_TH.UTF-8`.
fn read_languages(text: &str) -> Vec<usize> {
    let is_built = |name: &str| text.lines().any(|line| line.trim() == name.replace(".UTF-8", ".utf8"));
    (0..LANGUAGES.len()).filter(|index| is_built(LANGUAGES[*index].0)).collect()
}

// ---- Programs

/// What people open, and the kinds of files that belong to it. The first one tells who does it now.
pub const KINDS: [&[&str]; 7] = [
    &["x-scheme-handler/https", "x-scheme-handler/http", "text/html"],
    &["x-scheme-handler/mailto"],
    &["image/png", "image/jpeg", "image/gif", "image/webp", "image/bmp", "image/svg+xml"],
    &["video/mp4", "video/x-matroska", "video/webm", "video/quicktime", "video/x-msvideo"],
    &["audio/mpeg", "audio/flac", "audio/ogg", "audio/x-wav", "audio/mp4"],
    &["text/plain", "text/markdown"],
    &["application/pdf"],
];

/// Who opens a kind of file, and who else could, by the names of their files.
pub fn openers(kind: &str) -> (Option<String>, Vec<String>) {
    ask(&["gio", "mime", kind]).map(|text| read_openers(&text)).unwrap_or_default()
}

fn read_openers(text: &str) -> (Option<String>, Vec<String>) {
    let mut lines = text.lines();
    let first = lines.next().filter(|line| line.starts_with("Default"));
    let now = first.and_then(|line| line.rsplit_once(": ")).map(|(_, name)| name.trim().to_string());
    let mut all: Vec<String> = Vec::new();
    for name in lines.filter(|line| line.starts_with(char::is_whitespace)).map(str::trim) {
        if name.ends_with(".desktop") && !all.iter().any(|known| known == name) {
            all.push(name.to_string());
        }
    }
    (now, all)
}

pub fn set_opener(kinds: &[&str], name: &str) {
    for kind in kinds {
        _ = ask(&["gio", "mime", kind, name]);
    }
}

// ---- When nobody is there

/// After how many minutes the screen goes dark, locks, and the computer sleeps. 0 is never.
pub fn idle() -> [u32; 3] {
    read_idle(&kept("idle").unwrap_or_default())
}

fn read_idle(text: &str) -> [u32; 3] {
    let value = |name: &str, usual: u32| {
        let line = text.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix('='));
        line.and_then(|value| value.parse().ok()).unwrap_or(usual)
    };
    [value("dark", 0), value("lock", 10), value("sleep", 0)]
}

pub fn set_idle([dark, lock, sleep]: [u32; 3]) {
    keep("idle", &format!("dark={dark}\nlock={lock}\nsleep={sleep}\n"));
    run(&["/usr/libexec/undora-idle"]);
}

/// What the lid and the power button do, in the words of logind, which has these two to begin with.
pub fn buttons() -> [String; 2] {
    let text = std::fs::read_to_string("/etc/systemd/logind.conf.d/undora-buttons.conf").unwrap_or_default();
    [("HandleLidSwitch=", "suspend"), ("HandlePowerKey=", "poweroff")]
        .map(|(key, usual)| text.lines().find_map(|line| line.strip_prefix(key)).unwrap_or(usual).to_string())
}

/// Whether one of the devices says when a lid is closed: that is the first bit of its switches.
pub fn has_lid() -> bool {
    let devices = std::fs::read_dir("/sys/class/input").into_iter().flatten().flatten();
    devices
        .filter_map(|device| std::fs::read_to_string(device.path().join("device/capabilities/sw")).ok())
        .filter_map(|text| u64::from_str_radix(text.split_whitespace().last()?, 16).ok())
        .any(|switches| switches & 1 == 1)
}

// ---- The trash

/// How many days something stays in the trash when the person wants it to go by itself.
const DAYS_IN_TRASH: i64 = 30;

pub fn is_old_trash_deleted() -> bool {
    kept("old-trash").is_some_and(|text| text.trim() == "delete")
}

/// Deletes what has been in the trash for long, if the person wants that.
pub fn delete_old_trash() {
    let Some(trash) = home(".local/share/Trash").filter(|_| is_old_trash_deleted()) else { return };
    let today = crate::shell::Now::read().number();
    std::thread::spawn(move || clean_trash(&trash, today));
}

fn clean_trash(trash: &Path, today: i64) {
    for note in std::fs::read_dir(trash.join("info")).into_iter().flatten().flatten() {
        let note = note.path();
        if note.extension().is_none_or(|kind| kind != "trashinfo") {
            continue;
        }
        let Some(name) = note.file_stem() else { continue };
        let text = std::fs::read_to_string(&note).unwrap_or_default();
        // Without a day nobody knows how long it is there, so it stays.
        if !deleted_on(&text).is_some_and(|day| today - day >= DAYS_IN_TRASH) {
            continue;
        }
        let file = trash.join("files").join(name);
        let gone = match std::fs::symlink_metadata(&file) {
            Ok(what) if what.is_dir() => std::fs::remove_dir_all(&file),
            Ok(_) => std::fs::remove_file(&file),
            Err(_) => Ok(()),
        };
        if let Err(error) = gone.and_then(|()| std::fs::remove_file(&note)) {
            eprintln!("{}: {error}", file.display());
        }
    }
}

/// The day in a note such as `DeletionDate=2026-12-06T10:20:30`.
fn deleted_on(note: &str) -> Option<i64> {
    let line = note.lines().find_map(|line| line.strip_prefix("DeletionDate="))?;
    let mut parts = line.split('T').next()?.split('-');
    let (year, month, day) =
        (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    ((1..=12).contains(&month) && (1..=31).contains(&day)).then(|| crate::dates::days(year, month, day))
}

// ---- The icons on the desktop

/// Hidden, and then as large as in `ICONS`: small, medium and large.
const ICONS: [u32; 3] = [40, 52, 72];
const DESK: [&str; 3] = ["xfconf-query", "-c", "xfce4-desktop"];

pub fn icons() -> usize {
    let value = |name: &str| {
        let answer = ask(&[&DESK[..], &["-p", name]].concat())?;
        answer.trim().parse::<u32>().ok()
    };
    if value("/desktop-icons/style") == Some(0) {
        return 0;
    }
    let size = value("/desktop-icons/icon-size").unwrap_or(ICONS[1]);
    1 + (0..ICONS.len()).min_by_key(|index| ICONS[*index].abs_diff(size)).unwrap_or(1)
}

pub fn set_icons(way: usize) {
    let set = |name: &str, kind: &str, value: &str| {
        run(&[&DESK[..], &["-p", name, "-n", "-t", kind, "-s", value]].concat());
    };
    if let Some(size) = way.checked_sub(1).and_then(|index| ICONS.get(index)) {
        set("/desktop-icons/icon-size", "uint", &size.to_string());
    }
    set("/desktop-icons/style", "int", if way == 0 { "0" } else { "2" });
    // It breaks long names into lines only when it starts, and does that again by itself.
    run(&["pkill", "-x", "xfdesktop"]);
}

// ---- Settings of GTK

pub fn setting(schema: &str, key: &str) -> String {
    let answer = ask(&["gsettings", "get", schema, key]).unwrap_or_default();
    answer.trim().trim_matches('\'').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zone_tells_how_far_away_it_is() {
        let read = |zone: &str, now: i64| {
            read_offset(&std::fs::read(Path::new("/usr/share/zoneinfo").join(zone)).unwrap(), now)
        };
        // In the winter and the summer of 2026.
        let (winter, summer) = (1_767_225_600, 1_782_864_000);
        assert_eq!(read("Asia/Bangkok", winter), Some(7 * 3600));
        assert_eq!([read("Europe/Berlin", winter), read("Europe/Berlin", summer)], [Some(3600), Some(7200)]);
        assert_eq!(read("America/St_Johns", winter), Some(-12_600));
        assert_eq!(read_offset(b"TZif2", 0), None);
    }

    #[test]
    fn only_what_is_old_leaves_the_trash() {
        let trash = std::env::temp_dir().join(format!("undora-trash-{}", std::process::id()));
        let note = |name: &str, text: &str| std::fs::write(trash.join("info").join(name), text).unwrap();
        std::fs::create_dir_all(trash.join("files/old/inside")).unwrap();
        std::fs::create_dir_all(trash.join("info")).unwrap();
        for name in ["new.txt", "unknown"] {
            std::fs::write(trash.join("files").join(name), "x").unwrap();
        }
        note("old.trashinfo", "[Trash Info]\nPath=/home/a/old\nDeletionDate=2026-11-06T10:20:30\n");
        note("new.txt.trashinfo", "[Trash Info]\nPath=/home/a/new.txt\nDeletionDate=2026-11-07T10:20:30\n");
        note("unknown.trashinfo", "[Trash Info]\nPath=/home/a/unknown\n");
        clean_trash(&trash, crate::dates::days(2026, 12, 6));
        let names = |folder: &str| {
            let files = std::fs::read_dir(trash.join(folder)).unwrap().flatten();
            let mut names: Vec<String> = files.map(|file| file.file_name().into_string().unwrap()).collect();
            names.sort();
            names
        };
        let left = (names("files"), names("info"));
        std::fs::remove_dir_all(&trash).unwrap();
        assert_eq!(left.0, ["new.txt", "unknown"]);
        assert_eq!(left.1, ["new.txt.trashinfo", "unknown.trashinfo"]);
        assert_eq!(deleted_on("DeletionDate=2026-13-01T00:00:00"), None);
    }

    const SCREENS: &str = "Virtual-1 \"Red Hat, Inc. QEMU Monitor (Virtual-1)\"\n  Make: Red Hat, Inc.\n  \
        Enabled: yes\n  Modes:\n    1366x768 px, 75.000000 Hz (preferred, current)\n    \
        1920x1080 px, 60.000000 Hz\n    1920x1080 px, 59.939999 Hz\n    1920x1080 px, 50.000000 Hz\n  \
        Position: 0,0\n  Transform: normal\n  Scale: 1.250000\n  Adaptive Sync: disabled\n\
        HDMI-A-1 \"(null)\"\n  Enabled: no\n  Modes:\n    1280x1024 px, 60.020000 Hz\n";

    #[test]
    fn screens_are_read() {
        let screens = read_screens(SCREENS);
        assert_eq!(screens.len(), 2);
        assert_eq!(screens[0].title, "Red Hat, Inc. QEMU Monitor");
        assert_eq!((screens[0].on, screens[0].scale, screens[0].turn, screens[0].at), (true, 125, 0, (0, 0)));
        // Two that look the same are one.
        let names: Vec<String> = screens[0].modes.iter().map(Mode::name).collect();
        assert_eq!(names, ["1366 × 768 · 75 Hz", "1920 × 1080 · 60 Hz", "1920 × 1080 · 50 Hz"]);
        assert_eq!(screens[0].mode.unwrap().word(), "1366x768@75.000Hz");
        assert_eq!(screens[0].size(), (1092, 614));
        assert_eq!((screens[1].on, screens[1].mode), (false, None));
        assert!(read_screens("").is_empty());
        assert!(read_screens("  Scale: 1.0\n").is_empty());
    }

    #[test]
    fn screens_come_back_as_they_were() {
        let screens = read_screens(SCREENS);
        let kept = "HDMI-A-1 1280x1024@60020 100 90 0 on\nVirtual-1 1920x1080@50000 100 normal 1024 on\n";
        let new = as_kept(&screens, kept).unwrap();
        assert_eq!([&new[0].name, &new[1].name], ["HDMI-A-1", "Virtual-1"]);
        assert_eq!((new[0].turn, new[0].on, new[0].size()), (1, true, (1024, 1280)));
        assert_eq!(new[1].mode.unwrap().rate, 50_000);
        // Nothing to do, and nothing that anybody could see.
        assert_eq!(as_kept(&new, kept), None);
        assert_eq!(as_kept(&screens, ""), None);
        let dark = as_kept(&screens[..1], "Virtual-1 - 100 normal 0 off\n").unwrap();
        assert!(dark[0].on);
        // What nobody would write.
        let odd = as_kept(&screens, "Virtual-1 9x9@1 9999 sideways x on\n").unwrap();
        assert_eq!((odd[0].mode, odd[0].scale, odd[0].turn), (screens[0].mode, 100, 0));
    }

    #[test]
    fn devices_are_read() {
        let text = "PipeWire 'pipewire-0'\n └─ Clients:\n        33. WirePlumber [1.4.2]\n\nAudio\n ├─ Devices:\n \
            │      40. Card [alsa]\n │  \n ├─ Sinks:\n │  *   35. Built-in Audio Analog Stereo [vol: 0.40]\n │      \
            61. HDMI. Left [vol: 1.00 MUTED]\n │  \n ├─ Sources:\n │  *   36. Microphone [vol: 1.00]\n ├─ Filters:\n \
            │      70. Echo [vol: 1.00]\n └─ Streams:\n        80. Firefox\n\nVideo\n ├─ Sources:\n │  *   50. Camera\n";
        let [outputs, inputs] = read_devices(text);
        let short = |device: &Device| (device.number.clone(), device.name.clone(), device.chosen);
        assert_eq!(
            outputs.iter().map(short).collect::<Vec<_>>(),
            [
                ("35".to_string(), "Built-in Audio Analog Stereo".to_string(), true),
                ("61".to_string(), "HDMI. Left".to_string(), false)
            ]
        );
        assert_eq!(
            inputs.iter().map(short).collect::<Vec<_>>(),
            [("36".to_string(), "Microphone".to_string(), true)]
        );
        assert_eq!(read_devices(""), [vec![], vec![]]);
    }

    #[test]
    fn hands_are_kept_as_they_are() {
        let hands = Hands {
            speed: -0.5,
            natural: true,
            left: true,
            tap: false,
            rate: 40,
            delay: 300,
            pointer: 48,
            wheel: 250,
            faster: false,
            typing: false,
            middle: true,
            double: 300,
            numbers: true,
            caps: 2,
            change: 1,
            keys: ["foot.desktop", "", "a-b_c.d", "", "", ""].map(str::to_string),
            layouts: layouts("us,de,th", ",nodeadkeys"),
        };
        assert_eq!(hands.layouts, ["us", "de(nodeadkeys)", "th"]);
        assert_eq!(Hands::from_text(&hands.text()), hands);
        assert_eq!(Hands::from_text("nonsense\nrate=x\n"), Hands::default());
        // What is kept becomes a command of the compositor.
        assert!(Hands::from_text("layouts=us$(x),`y`,\n").layouts.is_empty());
        let text = hands.environment(&Style::default(), "");
        assert!(text.contains("XKB_DEFAULT_LAYOUT=us,de,th\nXKB_DEFAULT_VARIANT=,nodeadkeys,"));
        assert_eq!(
            hands.window_settings(&Style::default()).matches("<leftHanded>yes</leftHanded>").count(),
            2
        );
        assert!(text.contains("XKB_DEFAULT_OPTIONS=grp:alt_shift_toggle,caps:escape"));
        let style = Style { buttons_left: true, snap: false, place: 1, ..Style::default() };
        let text = hands.window_settings(&style);
        for part in [
            "<keybind key=\"W-F1\"><action name=\"Execute\" command=\"undora-desktop start foot.desktop\"/>",
            "<keybind key=\"W-F3\">",
            "<layout>close,iconify,max:icon</layout>",
            "<range>0</range>",
            "<policy>center</policy>",
            "<numlock>on</numlock>",
            "<accelProfile>flat</accelProfile>",
        ] {
            assert!(text.contains(part), "{part} is not in {text}");
        }
        assert!(!text.contains("W-F2"));
        // The name of a program comes from a file, and goes into one that starts programs.
        let odd = Hands { keys: ["a\"/><b", "", "", "", "", ""].map(str::to_string), ..Hands::default() };
        assert!(!odd.window_settings(&style).contains("W-F1"));
        assert_eq!(Hands::from_text(&odd.text()).keys[0], "");
    }

    #[test]
    fn options_of_the_keyboard_stay() {
        let options = |hands: Hands, file: &str| {
            let text = hands.environment(&Style::default(), &own_options(file));
            text.lines().find_map(|line| line.strip_prefix("XKB_DEFAULT_OPTIONS=")).unwrap().to_string()
        };
        let file = "XKBLAYOUT=\"us\"\nXKBOPTIONS=\"ctrl:nocaps,compose:ralt,grp:win_space_toggle\"\n";
        assert_eq!(options(Hands::default(), file), "grp:win_space_toggle,ctrl:nocaps,compose:ralt");
        // Two ways to change, or two meanings of one key, are not what somebody has chosen.
        let chosen = Hands { change: 1, caps: 2, ..Hands::default() };
        assert_eq!(options(chosen, file), "grp:alt_shift_toggle,caps:escape,compose:ralt");
        for nothing in
            ["", "XKBOPTIONS=\n", "XKBOPTIONS=\"\"\n", "#XKBOPTIONS=a:b\n", "XKBOPTIONS=$(x),`y`\n"]
        {
            assert_eq!(options(Hands::default(), nothing), "grp:win_space_toggle", "{nothing}");
        }
    }

    #[test]
    fn lines_of_the_person_stay() {
        let own = "GTK_THEME=x\n";
        let first = with_block(own, "A=1");
        assert_eq!(first, "GTK_THEME=x\n# Undora settings\nA=1\n# End of the Undora settings\n");
        assert_eq!(with_block(&first, "A=2"), first.replace("A=1", "A=2"));
    }

    #[test]
    fn keyboards_are_read() {
        let text = "! model\n  pc101 Generic\n\n! layout\n  us              English (US)\n  \
            ara             Arabic\n  custom          A user-defined custom Layout\n\n! variant\n  chr us: Cherokee\n";
        let names = [("ara", "Arabic"), ("us", "English (US)")];
        assert_eq!(read_layouts(text), names.map(|(a, b)| (a.to_string(), b.to_string())));
    }

    #[test]
    fn only_languages_of_the_system_are_known() {
        assert_eq!(read_languages("C\nC.utf8\nde_AT.utf8\nen_US.utf8\nPOSIX\nth_TH.utf8\n"), [0, 1]);
        assert!(read_languages("").is_empty());
        assert!(languages().iter().all(|index| *index < LANGUAGES.len()));
    }

    #[test]
    fn openers_are_read() {
        let text = "Default application for “image/png”: a.desktop\nRegistered applications:\n\ta.desktop\n\t\
            b.desktop\nRecommended applications:\n\ta.desktop\n";
        assert_eq!(
            read_openers(text),
            (Some("a.desktop".into()), vec!["a.desktop".into(), "b.desktop".into()])
        );
        assert_eq!(
            read_openers("No default applications for “x”\nNo registered applications\n"),
            (None, vec![])
        );
    }

    #[test]
    fn a_lock_after_ten_minutes_is_usual() {
        assert_eq!(read_idle(""), [0, 10, 0]);
        assert_eq!(read_idle("dark=5\nlock=0\nsleep=30\n"), [5, 0, 30]);
        assert_eq!(read_idle("lock=soon\n"), [0, 10, 0]);
    }
}
