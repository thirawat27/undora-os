//! The screens: how they stand, and how they come back in the next session.

use super::*;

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
    /// How large its glass is, in millimeters, if it says so.
    pub glass: (u32, u32),
}

impl Screen {
    /// With how many percent texts have their usual size: a screen with fine dots needs more.
    fn fitting_scale(&self) -> u32 {
        let Some(Mode { size: (wide, high), .. }) = self.mode else { return 100 };
        let long = |(a, b): (u32, u32)| f64::from(a).hypot(f64::from(b));
        // Projectors and televisions often say only their form, such as 160 to 90.
        if self.glass.0.max(self.glass.1) <= 160 || self.glass.0.min(self.glass.1) == 0 {
            return 100;
        }
        let inches = long(self.glass) / 25.4;
        // The eyes are nearer to a laptop than to a screen on the table.
        let usual = if inches < 20.0 { 120.0 } else { 96.0 };
        let percent = (long((wide, high)) / inches / usual * 4.0) as u32 * 25;
        // The settings need this much room.
        percent.min(wide.min(high) / 6 / 25 * 25).clamp(100, 300)
    }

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
                "Physical size" => {
                    let sides = value.strip_suffix(" mm").and_then(|value| value.split_once('x'));
                    if let Some((Ok(wide), Ok(high))) = sides.map(|(x, y)| (x.parse(), y.parse())) {
                        screen.glass = (wide, high);
                    }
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

/// The screens as they were kept, if that changes something. A new one gets the scale that fits it.
fn as_kept(screens: &[Screen], text: &str) -> Option<Vec<Screen>> {
    let mut new = screens.to_vec();
    for screen in &mut new {
        let words = text.lines().map(|line| line.split(' ').collect::<Vec<_>>());
        let Some(words) = words.into_iter().find(|words| words.len() == 6 && words[0] == screen.name) else {
            // One that has another scale got it from somebody.
            if screen.scale == 100 {
                screen.scale = screen.fitting_scale();
            }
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
    if let Some(mut wanted) = as_kept(&screens(), &kept("screens").unwrap_or_default()) {
        set_screens(&mut wanted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_screen_with_fine_dots_gets_larger_texts() {
        let screen = |size, glass| Screen {
            on: true,
            mode: Some(Mode { size, rate: 60_000 }),
            scale: 100,
            glass,
            ..Default::default()
        };
        for (size, glass, percent) in [
            // Laptops: usual ones, and those with fine dots.
            ((1366, 768), (344, 194), 100),
            ((1920, 1080), (344, 194), 100),
            ((2560, 1600), (286, 179), 175),
            ((2880, 1800), (302, 189), 200),
            ((3840, 2160), (344, 194), 225),
            // On the table.
            ((2560, 1440), (597, 336), 100),
            ((3840, 2160), (597, 336), 150),
            ((3840, 2160), (708, 399), 125),
            // Televisions, and what does not know its size.
            ((3840, 2160), (1600, 900), 100),
            ((3840, 2160), (160, 90), 100),
            ((3840, 2160), (0, 0), 100),
            // So small that the settings would not fit any more.
            ((1280, 800), (170, 106), 125),
        ] {
            assert_eq!(screen(size, glass).fitting_scale(), percent, "{size:?} on {glass:?}");
        }
        let fine = read_screens(
            "eDP-1 \"(null)\"\n  Physical size: 302x189 mm\n  Enabled: yes\n  Modes:\n    \
             2880x1800 px, 60.0 Hz (current)\n  Scale: 1.0\n",
        );
        assert_eq!(fine[0].glass, (302, 189));
        assert_eq!(as_kept(&fine, "").unwrap()[0].scale, 200);
        // What a person has chosen stays.
        assert_eq!(as_kept(&fine, "eDP-1 2880x1800@60000 100 normal 0 on\n"), None);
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
}
