//! The settings by their names, for programs: `undora-desktop setting <name> <value>`.

use super::settings::OTHERS;
use super::*;
use crate::system::{self, Hands};

/// Before the names of the settings of mouse and keyboard.
const INPUT: &str = "input-";

/// Each as `name=value`.
pub fn all() -> String {
    let hands = Hands::read().text();
    let hands = hands.lines().map(|line| format!("{INPUT}{line}\n"));
    let others = OTHERS.iter().filter_map(|other| {
        let now = other.now?;
        Some(format!("{}={}\n", other.setting.about.name, now()))
    });
    Style::read().text() + &hands.chain(others).collect::<String>()
}

/// Whether a setting can have this value. This does not ask what the others are now: the desktop, which
/// draws meanwhile, would wait for the programs that know it.
pub fn check(name: &str, value: &str) -> Result<(), String> {
    let other = OTHERS.iter().find(|other| other.now.is_some() && other.setting.about.name == name);
    let (is_known, is_possible) = match (other, name.strip_prefix(INPUT)) {
        (Some(other), _) => (true, other.setting.can_be(value)),
        (None, Some(name)) => {
            let is_known = system::INPUT.iter().any(|setting| setting.about.name == name);
            (is_known, Hands::read().with(name, value).is_some())
        }
        (None, None) => {
            let is_known = style::LOOK.iter().any(|setting| setting.about.name == name);
            let is_there = name != "picture"
                || value.is_empty()
                || (value.starts_with('/') && Path::new(value).is_file());
            (is_known, is_there && Style::read().with(name, value).is_some())
        }
    };
    if !is_known {
        return Err(format!("there is no setting {name}"));
    }
    if is_possible { Ok(()) } else { Err(format!("{name} cannot be {value:?}")) }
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
        } else if let Some(style) = self.style.with(name, value) {
            self.take_style(style);
        } else {
            self.change_other(name, value);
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
