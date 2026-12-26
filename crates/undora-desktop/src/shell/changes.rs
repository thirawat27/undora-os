//! The settings by their names, for programs: `undora-desktop setting <name> <value>`.

use super::settings::{ACCESS, Act, CORNERS, INTERFACE, SOUND, TEXT_SIZES};
use super::*;
use crate::system::{self, Hands};

/// Before the names of the settings of mouse and keyboard.
const INPUT: &str = "input-";
/// Those that are not in a file of ours.
const OTHERS: [&str; 7] =
    ["quiet", "night", "animations", "sounds", "contrast", "text-size", "message-corner"];

/// Those that are in one.
fn kept_text() -> String {
    let hands = Hands::read().text();
    let hands: String = hands.lines().map(|line| format!("{INPUT}{line}\n")).collect();
    Style::read().text() + &hands
}

fn other(name: &str) -> String {
    let yes = |on: bool| if on { "yes" } else { "no" }.to_string();
    match name {
        "quiet" => yes(is_quiet()),
        "night" => yes(is_running("gammastep")),
        "animations" => yes(!is_still()),
        "sounds" => yes(system::setting(SOUND, "event-sounds") != "false"),
        "contrast" => yes(system::setting(ACCESS, "high-contrast") == "true"),
        "text-size" => {
            let factor = system::setting(INTERFACE, "text-scaling-factor").parse::<f32>().unwrap_or(1.0);
            format!("{:.0}", factor * 100.0)
        }
        _ => kept("message-corner").map_or(CORNERS[1].to_string(), |text| text.trim().to_string()),
    }
}

/// Each as `name=value`.
pub fn all() -> String {
    let others: String = OTHERS.iter().map(|name| format!("{name}={}\n", other(name))).collect();
    kept_text() + &others
}

/// The text with another value at a name that it has. `read` gives back what is understood of it.
pub fn replaced(text: &str, name: &str, value: &str, read: impl Fn(&str) -> String) -> Option<String> {
    let start = format!("{name}=");
    let is_there = text.lines().any(|line| line.starts_with(&start));
    if !is_there || value.chars().any(char::is_control) {
        return None;
    }
    let lines = text.lines().filter(|line| !line.starts_with(&start));
    let new = read(&(lines.collect::<Vec<_>>().join("\n") + &format!("\n{start}{value}\n")));
    // What is not possible becomes something else on the way.
    let now = new.lines().find_map(|line| line.strip_prefix(&start))?;
    let number = |text: &str| text.parse::<f32>().ok();
    let is_same =
        now.eq_ignore_ascii_case(value) || number(now).is_some_and(|now| number(value) == Some(now));
    is_same.then_some(new)
}

/// Whether a setting can have this value.
pub fn check(name: &str, value: &str) -> Result<(), String> {
    // Not `all`: the desktop, which draws meanwhile, would wait for the programs that know the others.
    let is_kept =
        || kept_text().lines().any(|line| line.split_once('=').is_some_and(|(known, _)| known == name));
    if !OTHERS.contains(&name) && !is_kept() {
        return Err(format!("there is no setting {name}"));
    }
    let is_possible = match name {
        "picture" => value.is_empty() || (value.starts_with('/') && Path::new(value).is_file()),
        "text-size" => value.parse().is_ok_and(|size| TEXT_SIZES.contains(&size)),
        "message-corner" => CORNERS.contains(&value),
        _ if OTHERS.contains(&name) => matches!(value, "yes" | "no"),
        _ => true,
    };
    let is_taken = match name.strip_prefix(INPUT) {
        Some(name) => Hands::read().with(name, value).is_some(),
        None => OTHERS.contains(&name) || Style::read().with(name, value).is_some(),
    };
    if is_possible && is_taken { Ok(()) } else { Err(format!("{name} cannot be {value:?}")) }
}

impl Shell {
    pub fn change_setting(&mut self, name: &str, value: &str) {
        if check(name, value).is_err() {
            return;
        }
        if let Some(name) = name.strip_prefix(INPUT) {
            if let Some(hands) = Hands::read().with(name, value) {
                hands.set();
            }
        } else if !OTHERS.contains(&name) {
            if let Some(style) = self.style.with(name, value) {
                self.take_style(style);
            }
        } else {
            let on = value == "yes";
            match name {
                "night" => self.set_warm(on),
                "animations" => self.set_still(!on),
                "text-size" => {
                    self.settings.text_size = value.parse().unwrap_or(100);
                    self.later(Act::TextSize);
                }
                "message-corner" => {
                    self.act(
                        Act::MessageCorner,
                        CORNERS.iter().position(|corner| *corner == value).unwrap_or(1),
                    );
                }
                "quiet" => self.set_quiet(on),
                "sounds" => {
                    self.settings.sounds = !on;
                    self.act(Act::Sounds, 0);
                }
                "contrast" => {
                    self.settings.contrast = !on;
                    self.act(Act::Contrast, 0);
                }
                _ => {}
            }
        }
        // The window for the settings shows what is so now.
        if self.open == Some(View::Settings) {
            self.read_settings();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_takes_only_what_is_possible() {
        let style = Style::default();
        assert_eq!(style.with("gap", "12").unwrap().gap, 12);
        assert_eq!(style.with("accent", "#2F6FE0").unwrap().accent, 0x2f6fe0);
        assert_eq!(style.with("tiling", "halves").unwrap().tiling, 1);
        assert_eq!(Hands::default().with("speed", "0.5").unwrap().speed, 0.5);
        for (name, value) in [
            ("gap", "400"),
            ("gap", "-1"),
            ("gap", "many"),
            ("clock", "maybe"),
            ("tiling", "spiral"),
            ("accent", "blue"),
            ("nothing", "yes"),
            ("gap", "1\npicture=/etc/passwd"),
            ("font", "a\"/><b"),
        ] {
            assert_eq!(style.with(name, value), None, "{name}={value}");
        }
        assert_eq!(Hands::default().with("caps", "caps:super"), None);
        assert_eq!(Hands::default().with("layouts", "us,$(x)"), None);
    }

    #[test]
    fn every_setting_takes_its_own_value() {
        let style = Style::default();
        for (name, value) in style.text().lines().filter_map(|line| line.split_once('=')) {
            assert_eq!(style.with(name, value).as_ref(), Some(&style), "{name}={value}");
        }
        let hands = Hands { layouts: vec!["us".to_string()], ..Hands::default() };
        for (name, value) in hands.text().lines().filter_map(|line| line.split_once('=')) {
            assert_eq!(hands.with(name, value).as_ref(), Some(&hands), "{name}={value}");
        }
    }
}
