//! What a setting is. Each one is described once, in one of three tables: `LOOK` in `style`, `INPUT` in
//! `system::hands`, and `OTHERS` in the settings themselves for what is kept elsewhere. The files, the
//! rows of the pages, the search, `undora-desktop setting` and the tool for an AI come from them.

use crate::shell::{Act, Page};
use crate::words::Word;
use std::ops::RangeInclusive;

/// What there is to know about a setting, wherever its value is.
pub struct About {
    /// For files and programs.
    pub name: &'static str,
    /// For people.
    pub word: Word,
    pub act: Act,
    pub places: &'static [Place],
    pub then: Then,
}

/// A page with a row for a setting: among the first ones, or among those that a click shows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Place {
    First(Page),
    More(Page),
}

impl Place {
    pub fn page(self) -> Page {
        match self {
            Self::First(page) | Self::More(page) => page,
        }
    }
}

/// What has to be done after a change, beside keeping it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Then {
    /// Everything is drawn from it at once, or the setting does the rest itself.
    Nothing,
    /// The compositor hears of it.
    Windows,
    /// The programs hear of the new accent, and the windows too.
    Accent,
    /// The wallpaper is drawn again.
    Paper,
    /// The accent follows the picture from now on.
    FollowPicture,
    /// The time for the next picture begins anew.
    NextPicture,
    /// The light of the night becomes another one, if it is on.
    Light,
    /// What comes in the evening is looked at again.
    Evening,
    Calendar,
    /// The programs that are open are written down, or no longer.
    Programs,
    /// The files of the compositor for the mouse and the keyboard are written.
    Hands,
    /// Another program draws the icons on the desktop, or hears how large they are.
    Icons,
}

pub struct Setting<T: 'static> {
    pub about: About,
    pub kind: Kind<T>,
}

/// What a setting can be, and where its value is in `T`.
pub enum Kind<T: 'static> {
    Switch(fn(&T) -> bool, fn(&mut T, bool)),
    /// Yes or no as well, but people choose between two words. The first ones belong to the first word.
    Either(fn(&T) -> bool, fn(&mut T, bool), [(bool, Word); 2]),
    /// A place in a list.
    Choice(fn(&T) -> usize, fn(&mut T, usize), &'static [(&'static str, Label)]),
    Number(fn(&T) -> u32, fn(&mut T, u32), Limits),
    /// Anything else: how it is read, which leaves out what is not possible, and written.
    Own(fn(&mut T, &str), fn(&T) -> String),
}

/// What people read for one of several choices.
#[derive(Clone, Copy, Debug)]
pub enum Label {
    Say(Word),
    /// The same in every language.
    Sign(&'static str),
}

pub struct Limits {
    pub possible: RangeInclusive<u32>,
    /// What the slider gives, which can be less.
    pub slider: RangeInclusive<u32>,
    /// What stands behind the number.
    pub unit: &'static str,
}

fn yes(on: bool) -> &'static str {
    if on { "yes" } else { "no" }
}

fn is_yes(value: &str) -> Option<bool> {
    match value {
        "yes" => Some(true),
        "no" => Some(false),
        _ => None,
    }
}

impl<T> Setting<T> {
    pub fn text(&self, all: &T) -> String {
        match &self.kind {
            Kind::Switch(now, _) | Kind::Either(now, ..) => yes(now(all)).to_string(),
            Kind::Choice(now, _, names) => names[now(all)].0.to_string(),
            Kind::Number(now, ..) => now(all).to_string(),
            Kind::Own(_, text) => text(all),
        }
    }

    /// Takes a value from a file. A number that is too large becomes the largest one; what cannot be read
    /// is as `usual`.
    fn read(&self, all: &mut T, value: &str, usual: &T) {
        match &self.kind {
            Kind::Switch(now, set) | Kind::Either(now, set, _) => {
                set(all, is_yes(value).unwrap_or_else(|| now(usual)));
            }
            Kind::Choice(now, set, names) => {
                let known = names.iter().position(|(name, _)| *name == value);
                set(all, known.unwrap_or_else(|| now(usual)));
            }
            Kind::Number(now, set, limits) => {
                let value = value.parse().unwrap_or_else(|_| now(usual));
                set(all, value.clamp(*limits.possible.start(), *limits.possible.end()));
            }
            Kind::Own(read, _) => read(all, value),
        }
    }

    /// Takes a value from a program, which has to be exactly what is possible.
    pub fn take(&self, all: &mut T, value: &str) -> bool {
        match &self.kind {
            Kind::Switch(_, set) | Kind::Either(_, set, _) => is_yes(value).map(|on| set(all, on)).is_some(),
            Kind::Choice(_, set, names) => {
                let known = names.iter().position(|(name, _)| *name == value);
                known.map(|index| set(all, index)).is_some()
            }
            Kind::Number(_, set, limits) => {
                let number = value.parse().ok().filter(|number| limits.possible.contains(number));
                number.map(|number| set(all, number)).is_some()
            }
            Kind::Own(read, text) => {
                read(all, value);
                // What is not possible has become something else on the way.
                let now = text(all);
                let number = |text: &str| text.parse::<f32>().ok();
                now.eq_ignore_ascii_case(value) || number(&now).is_some_and(|now| number(value) == Some(now))
            }
        }
    }

    /// Whether a program can give it this value.
    pub fn can_be(&self, value: &str) -> bool {
        match &self.kind {
            Kind::Switch(..) | Kind::Either(..) => is_yes(value).is_some(),
            Kind::Choice(_, _, names) => names.iter().any(|(name, _)| *name == value),
            Kind::Number(_, _, limits) => value.parse().is_ok_and(|number| limits.possible.contains(&number)),
            Kind::Own(..) => true,
        }
    }

    /// Turns a switch, or takes the choice at this place. The others have a way of their own.
    pub fn choose(&self, all: &mut T, index: usize) -> bool {
        match &self.kind {
            Kind::Switch(now, set) => set(all, !now(all)),
            Kind::Either(_, set, words) if index < words.len() => set(all, words[index].0),
            Kind::Choice(_, set, names) if index < names.len() => set(all, index),
            _ => return false,
        }
        true
    }

    /// What the hand has put on the slider. Returns whether that is new.
    pub fn slide(&self, all: &mut T, value: u32) -> bool {
        let Kind::Number(now, set, _) = &self.kind else { return false };
        let is_new = now(all) != value;
        set(all, value);
        is_new
    }
}

pub fn find<T>(table: &'static [Setting<T>], act: Act) -> Option<&'static Setting<T>> {
    table.iter().find(|setting| setting.about.act == act)
}

/// The text of a file: a line for each setting.
pub fn text<T>(table: &[Setting<T>], all: &T) -> String {
    table.iter().map(|setting| format!("{}={}\n", setting.about.name, setting.text(all))).collect()
}

/// Reads such a file. What it does not say is as usual, and lines of a later version are left out.
pub fn from_text<T: Default>(table: &[Setting<T>], text: &str) -> T {
    let (mut all, usual) = (T::default(), T::default());
    for (name, value) in text.lines().filter_map(|line| line.split_once('=')) {
        if let Some(setting) = table.iter().find(|setting| setting.about.name == name) {
            setting.read(&mut all, value, &usual);
        }
    }
    all
}

/// With another value for one of them, if that is possible. Each is a line of a file.
pub fn with<T: Clone>(table: &[Setting<T>], all: &T, name: &str, value: &str) -> Option<T> {
    let setting = table.iter().find(|setting| setting.about.name == name)?;
    let mut new = all.clone();
    (!value.contains(char::is_control) && setting.take(&mut new, value)).then_some(new)
}

/// Makes a structure, its usual values and the table of its settings out of one list. A line has the field
/// with its type and usual value, then the name in the file, the kind with its limits, the word for
/// people, the row, the pages, and what follows from a change.
macro_rules! settings {
    (@switch $field:ident) => {
        Kind::Switch(|all| all.$field, |all, on| all.$field = on)
    };
    (@either $field:ident $first:expr, $second:expr) => {
        Kind::Either(|all| all.$field, |all, on| all.$field = on, [$first, $second])
    };
    (@choice $field:ident $names:expr) => {
        Kind::Choice(|all| all.$field, |all, index| all.$field = index, &$names)
    };
    (@number $field:ident $limits:expr, $unit:expr) => {
        settings!(@number $field $limits, $limits, $unit)
    };
    (@number $field:ident $possible:expr, $slider:expr, $unit:expr) => {
        Kind::Number(
            |all| all.$field,
            |all, value| all.$field = value,
            Limits { possible: $possible, slider: $slider, unit: $unit },
        )
    };
    (@own $field:ident $read:expr, $text:expr) => {
        Kind::Own($read, $text)
    };
    (
        $(#[$about:meta])*
        $name:ident, $table:ident;
        $(
            $(#[$doc:meta])*
            $field:ident: $type:ty = $usual:expr => $key:literal, $kind:ident $(($($limits:tt)*))?,
                $word:expr, $act:expr, [$($place:expr),+], $then:expr;
        )*
    ) => {
        $(#[$about])*
        pub struct $name {
            $($(#[$doc])* pub $field: $type,)*
        }

        impl Default for $name {
            fn default() -> Self {
                Self { $($field: $usual,)* }
            }
        }

        pub static $table: &[Setting<$name>] = &[$(
            Setting {
                about: About { name: $key, word: $word, act: $act, places: &[$($place),+], then: $then },
                kind: settings!(@$kind $field $($($limits)*)?),
            },
        )*];
    };
}
pub(crate) use settings;
