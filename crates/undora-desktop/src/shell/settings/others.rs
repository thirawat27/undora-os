//! The settings that are not in the files `style` and `hands`, and what the pages take from all tables.

use super::*;
use crate::setting::Place::{First, More};
use crate::setting::{About, Kind, Label, Limits, Place, Setting, Then, find};
use crate::style::LOOK;
use crate::system::INPUT;

/// A setting whose value is in the shell. To give it another one does what follows from it.
pub(in crate::shell) struct Other {
    pub setting: Setting<Shell>,
    /// What it is now, for a program that asks without the desktop. Without it programs do not hear of it.
    pub now: Option<fn() -> String>,
}

/// Where messages can appear, in the words of mako.
pub(super) const CORNERS: [(&str, Label); 4] = [
    ("top-left", Label::Sign("\u{2196}")),
    ("top-right", Label::Sign("\u{2197}")),
    ("bottom-left", Label::Sign("\u{2199}")),
    ("bottom-right", Label::Sign("\u{2198}")),
];

/// The place in `CORNERS` that is kept, or the usual one.
pub(super) fn message_corner() -> usize {
    let kept = kept("message-corner").unwrap_or_default();
    CORNERS.iter().position(|(name, _)| *name == kept.trim()).unwrap_or(1)
}

const fn about(name: &'static str, word: Word, act: Act, places: &'static [Place]) -> About {
    About { name, word, act, places, then: Then::Nothing }
}

fn yes(on: bool) -> String {
    if on { "yes" } else { "no" }.to_string()
}

pub(in crate::shell) static OTHERS: &[Other] = &[
    Other {
        setting: Setting {
            about: about("quiet", Word::DoNotDisturb, Act::Quiet, &[First(Page::Notifications)]),
            kind: Kind::Switch(|shell| shell.quiet, Shell::set_quiet),
        },
        now: Some(|| yes(is_quiet())),
    },
    Other {
        setting: Setting {
            about: about("night", Word::NightLight, Act::Night, &[First(Page::Display)]),
            kind: Kind::Switch(|shell| shell.warm, Shell::set_warm),
        },
        now: Some(|| yes(is_running("gammastep"))),
    },
    Other {
        setting: Setting {
            about: about(
                "animations",
                Word::Animations,
                Act::Animations,
                &[More(Page::Look), First(Page::Accessibility)],
            ),
            kind: Kind::Switch(|shell| !shell.still, |shell, on| shell.set_still(!on)),
        },
        now: Some(|| yes(!is_still())),
    },
    Other {
        setting: Setting {
            about: about("sounds", Word::SystemSounds, Act::Sounds, &[First(Page::Sound)]),
            kind: Kind::Switch(
                |shell| shell.settings.sounds,
                |shell, on| {
                    shell.settings.sounds = on;
                    run(&["gsettings", "set", SOUND, "event-sounds", if on { "true" } else { "false" }]);
                },
            ),
        },
        now: Some(|| yes(has_sounds())),
    },
    Other {
        setting: Setting {
            about: about("contrast", Word::Contrast, Act::Contrast, &[First(Page::Accessibility)]),
            kind: Kind::Switch(
                |shell| shell.settings.contrast,
                |shell, on| {
                    (shell.settings.contrast, shell.contrast) = (on, on);
                    run(&["gsettings", "set", ACCESS, "high-contrast", if on { "true" } else { "false" }]);
                },
            ),
        },
        now: Some(|| yes(is_strong())),
    },
    Other {
        setting: Setting {
            about: about("text-size", Word::TextSize, Act::TextSize, &[First(Page::Accessibility)]),
            kind: Kind::Number(
                |shell| shell.settings.text_size,
                |shell, size| shell.settings.text_size = size,
                Limits { possible: 75..=250, slider: 75..=250, unit: "%" },
            ),
        },
        now: Some(|| text_size().to_string()),
    },
    Other {
        setting: Setting {
            about: about(
                "message-corner",
                Word::MessageCorner,
                Act::MessageCorner,
                &[First(Page::Notifications)],
            ),
            kind: Kind::Choice(
                |shell| shell.settings.message_corner,
                |shell, index| {
                    shell.settings.message_corner = index;
                    keep("message-corner", &format!("{}\n", CORNERS[index].0));
                    run(&["undora-notify"]);
                },
                &CORNERS,
            ),
        },
        now: Some(|| CORNERS[message_corner()].0.to_string()),
    },
    Other {
        setting: Setting {
            about: about("message-time", Word::MessageTime, Act::MessageTime, &[First(Page::Notifications)]),
            kind: Kind::Number(
                |shell| shell.settings.message_time,
                |shell, seconds| shell.settings.message_time = seconds,
                Limits { possible: 2..=60, slider: 2..=60, unit: " s" },
            ),
        },
        now: None,
    },
    Other {
        setting: Setting {
            about: about("smart", Word::Smart, Act::Smart, &[First(Page::Resources)]),
            kind: Kind::Switch(
                |shell| shell.smart,
                |shell, on| {
                    shell.smart = on;
                    keep("smart", if on { "on\n" } else { "off\n" });
                    shell.share();
                },
            ),
        },
        now: None,
    },
    Other {
        setting: Setting {
            about: about("old-trash", Word::OldTrash, Act::OldTrash, &[First(Page::Storage)]),
            kind: Kind::Switch(
                |shell| shell.settings.old_trash,
                |shell, on| {
                    shell.settings.old_trash = on;
                    keep("old-trash", if on { "delete\n" } else { "keep\n" });
                    system::delete_old_trash();
                },
            ),
        },
        now: None,
    },
    Other {
        setting: Setting {
            about: about("clipboard", Word::ClipboardKept, Act::Clipboard, &[First(Page::Privacy)]),
            kind: Kind::Switch(
                |shell| shell.settings.clipboard,
                |shell, on| {
                    shell.settings.clipboard = on;
                    keep("clipboard", if on { "on\n" } else { "off\n" });
                    if !on {
                        run(&["cliphist", "wipe"]);
                    }
                },
            ),
        },
        now: None,
    },
];

/// What there is to know about every setting of the three tables.
pub(super) fn abouts() -> impl Iterator<Item = &'static About> {
    let kept = LOOK.iter().map(|setting| &setting.about).chain(INPUT.iter().map(|setting| &setting.about));
    kept.chain(OTHERS.iter().map(|other| &other.setting.about))
}

pub(super) fn about_of(act: Act) -> Option<&'static About> {
    // Each of these keys has a row, and together they are one setting.
    let act = if matches!(act, Act::Key(_)) { Act::Key(0) } else { act };
    abouts().find(|about| about.act == act)
}

fn other(act: Act) -> Option<&'static Setting<Shell>> {
    OTHERS.iter().map(|other| &other.setting).find(|setting| setting.about.act == act)
}

/// What a slider gives, if the row is one of a table.
pub(super) fn slider_of(act: Act) -> Option<(f32, f32)> {
    fn ends<T>(setting: Option<&'static Setting<T>>) -> Option<(f32, f32)> {
        match &setting?.kind {
            Kind::Number(_, _, limits) => Some((*limits.slider.start() as f32, *limits.slider.end() as f32)),
            _ => None,
        }
    }
    ends(find(LOOK, act)).or_else(|| ends(find(INPUT, act))).or_else(|| ends(other(act)))
}

impl Shell {
    /// The rows of these settings, as their kinds want them.
    pub(super) fn rows<const N: usize>(&self, acts: [Act; N]) -> Vec<Row> {
        acts.into_iter().filter_map(|act| self.row(act)).collect()
    }

    pub(super) fn row(&self, act: Act) -> Option<Row> {
        let look = find(LOOK, act).and_then(|setting| self.row_of(setting, &self.style));
        look.or_else(|| find(INPUT, act).and_then(|setting| self.row_of(setting, &self.settings.hands)))
            .or_else(|| other(act).and_then(|setting| self.row_of(setting, self)))
    }

    fn row_of<T>(&self, setting: &Setting<T>, all: &T) -> Option<Row> {
        let (word, act) = (setting.about.word, setting.about.act);
        Some(match &setting.kind {
            Kind::Switch(now, _) => Row::Switch(word, now(all), act),
            Kind::Either(now, _, words) => {
                let now = now(all);
                let choices = words.iter().map(|(on, word)| (self.name(*word), *on == now));
                Row::Pick(word, choices.collect(), act)
            }
            Kind::Choice(now, _, names) => {
                let now = now(all);
                let name = |label: &Label| match label {
                    Label::Say(word) => self.name(*word),
                    Label::Sign(sign) => sign.to_string(),
                };
                let choices = names.iter().enumerate();
                let choices = choices.map(|(index, (_, label))| (name(label), index == now));
                Row::Pick(word, choices.collect(), act)
            }
            Kind::Number(now, _, limits) => {
                let value = now(all);
                self.slider(word, value, format!("{value}{}", limits.unit), act)
            }
            // A font or a date has a row of its own.
            Kind::Own(..) => return None,
        })
    }

    /// Turns a switch or takes a choice, if the row is one of a table. Returns whether it was.
    pub(super) fn choose(&mut self, act: Act, index: usize) -> bool {
        if let Some(setting) = find(LOOK, act) {
            let is_done = setting.choose(&mut self.style, index);
            if is_done {
                match setting.about.then {
                    // The windows hear of it when the hand rests.
                    Then::Windows | Then::Accent => self.later(act),
                    then => self.follow(then),
                }
            }
            return is_done;
        }
        if let Some(setting) = find(INPUT, act) {
            let is_done = setting.choose(&mut self.settings.hands, index);
            if is_done {
                self.later(act);
            }
            return is_done;
        }
        other(act).is_some_and(|setting| setting.choose(self, index))
    }

    /// What the hand puts on a slider of a table.
    pub(super) fn slide_to(&mut self, act: Act, value: u32) {
        let is_new = find(LOOK, act).is_some_and(|setting| setting.slide(&mut self.style, value))
            || find(INPUT, act).is_some_and(|setting| setting.slide(&mut self.settings.hands, value))
            || other(act).is_some_and(|setting| setting.slide(self, value));
        // The hand can hold still between two values.
        if is_new {
            self.later(act);
        }
    }

    /// Keeps the style, and does what follows from a change of it.
    pub(super) fn follow(&mut self, then: Then) {
        match then {
            Then::Evening => self.evening = None,
            Then::NextPicture => self.changed = None,
            Then::Programs => self.follow_programs(),
            _ => {}
        }
        self.style.keep();
        match then {
            Then::Accent => look::tell_accent(&self.style, self.dark),
            Then::Paper => self.turn_of_paper += 1,
            Then::FollowPicture => self.follow_picture(),
            Then::Calendar => self.follow_calendar(),
            Then::Light if self.warm => self.set_warm(true),
            Then::Icons => self.tell_old_icons(),
            _ => {}
        }
    }

    /// A program gives one of `OTHERS` another value.
    pub(in crate::shell) fn change_other(&mut self, name: &str, value: &str) {
        let Some(other) = OTHERS.iter().find(|other| other.setting.about.name == name) else { return };
        if other.setting.take(self, value) && matches!(other.setting.kind, Kind::Number(..)) {
            self.later(other.setting.about.act);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_a_word_and_a_row_belong_to_one_setting() {
        for (index, about) in abouts().enumerate() {
            let is_other = |other: &About| {
                other.act != about.act && other.word != about.word && !std::ptr::eq(about, other)
            };
            assert!(abouts().skip(index + 1).all(is_other), "{} is there twice", about.name);
        }
        for names in
            [names_of(LOOK), names_of(INPUT), OTHERS.iter().map(|it| it.setting.about.name).collect()]
        {
            for (index, name) in names.iter().enumerate() {
                assert!(!names[index + 1..].contains(name), "{name} is there twice");
                assert!(name.bytes().all(|c| c.is_ascii_lowercase() || c == b'-'), "{name}");
            }
        }
    }

    fn names_of<T>(table: &[Setting<T>]) -> Vec<&'static str> {
        table.iter().map(|setting| setting.about.name).collect()
    }

    #[test]
    fn every_value_of_a_table_can_be_chosen_and_kept() {
        fn try_all<T: Default + Clone + PartialEq + std::fmt::Debug>(table: &'static [Setting<T>]) {
            for setting in table {
                let name = setting.about.name;
                let values: Vec<String> = match &setting.kind {
                    Kind::Switch(..) | Kind::Either(..) => vec!["yes".to_string(), "no".to_string()],
                    Kind::Choice(_, _, names) => names.iter().map(|(name, _)| name.to_string()).collect(),
                    Kind::Number(_, _, limits) => {
                        let (possible, slider) = (&limits.possible, &limits.slider);
                        assert!(
                            possible.contains(slider.start()) && possible.contains(slider.end()),
                            "{name}"
                        );
                        [possible.start(), slider.start(), slider.end(), possible.end()]
                            .map(u32::to_string)
                            .to_vec()
                    }
                    Kind::Own(..) => continue,
                };
                for value in values {
                    let new = crate::setting::with(table, &T::default(), name, &value);
                    let new = new.unwrap_or_else(|| panic!("{name} cannot be {value}"));
                    assert_eq!(setting.text(&new), value);
                    let text = crate::setting::text(table, &new);
                    assert_eq!(crate::setting::from_text::<T>(table, &text), new, "{name}={value}");
                }
            }
        }
        try_all(LOOK);
        try_all(INPUT);
    }
}
