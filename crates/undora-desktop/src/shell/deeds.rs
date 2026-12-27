//! What the search of the start menu can do at once, besides opening something.

use super::*;

/// More would hide the files below.
const MOST: usize = 4;

#[derive(Clone, Copy)]
enum What {
    Dark,
    Night,
    Quiet,
    Open(View),
    Board,
    Run(&'static [&'static str]),
    /// The foot of the menu asks how to end, so that nobody ends anything by typing a word.
    End,
}

#[derive(Clone, Copy)]
pub(super) struct Deed {
    pub(super) icon: Icon,
    pub(super) name: Word,
    what: What,
}

const fn deed(icon: Icon, name: Word, what: What) -> Deed {
    Deed { icon, name, what }
}

const DEEDS: [Deed; 17] = [
    deed(icons::MOON, Word::DarkMode, What::Dark),
    deed(icons::SUNSET, Word::NightLight, What::Night),
    deed(icons::BELL_OFF, Word::DoNotDisturb, What::Quiet),
    deed(icons::CAMERA, Word::Screenshot, What::Run(&["undora", "picture"])),
    deed(icons::PENCIL, Word::DrawOnPicture, What::Run(&["undora", "draw"])),
    deed(icons::RECORD, Word::Record, What::Run(&["undora", "record"])),
    deed(icons::SCAN, Word::CopyText, What::Run(&["undora", "copy-text"])),
    deed(icons::PIPETTE, Word::PickColor, What::Run(&["undora", "color"])),
    deed(icons::SMILE, Word::Emoji, What::Open(View::Emoji)),
    deed(icons::KEYBOARD, Word::ScreenKeys, What::Board),
    deed(icons::KEYBOARD, Word::KeysPage, What::Open(View::Sheet)),
    deed(icons::WINDOW, Word::AllWindows, What::Open(View::Overview)),
    deed(icons::LOCK, Word::Lock, What::Run(&["undora-lock"])),
    deed(icons::MOON, Word::Sleep, What::End),
    deed(icons::SIGN_OUT, Word::LogOut, What::End),
    deed(icons::REFRESH, Word::Restart, What::End),
    deed(icons::POWER, Word::ShutDown, What::End),
];

impl Shell {
    /// Those whose name has what is wanted, also in English, which many know from other computers.
    pub(super) fn deeds_for(&self, wanted: &str) -> Vec<Deed> {
        let fits = |deed: &&Deed| {
            let names = [self.say(deed.name), deed.name.english()];
            names.iter().any(|name| name.to_lowercase().contains(wanted))
        };
        DEEDS.iter().filter(fits).take(MOST).copied().collect()
    }

    /// Whether it is switched on, for what can be.
    pub(super) fn is_done(&self, deed: &Deed) -> Option<bool> {
        match deed.what {
            What::Dark => Some(self.dark),
            What::Night => Some(self.warm),
            What::Quiet => Some(self.quiet),
            What::Board => Some(self.board.is_some()),
            _ => None,
        }
    }

    pub(super) fn do_deed(&mut self, deed: &Deed) {
        match deed.what {
            What::Dark => self.set_dark(!self.dark),
            What::Night => self.set_warm(!self.warm),
            What::Quiet => self.set_quiet(!self.quiet),
            What::Board => self.toggle_board(),
            What::Open(view) => self.toggle(view),
            What::Run(words) => run(words),
            What::End => {
                self.search.clear();
                (self.open, self.ending, self.asked) = (Some(View::Start), true, None);
            }
        }
    }

    /// The open windows with it in their title or in the name of their program.
    pub(super) fn windows_for(&self, wanted: &str) -> Vec<(u32, String, App)> {
        let all = self.windows.iter().map(|window| (window, self.app_of(window)));
        let has = |text: &str| text.to_lowercase().contains(wanted);
        all.filter(|(window, app)| has(&window.title) || has(&app.name))
            .take(MOST)
            .map(|(window, app)| (window.number, window.title.clone(), app))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deeds_are_found_by_both_names() {
        let thai = LANGUAGES.iter().position(|(locale, ..)| locale.starts_with("th")).unwrap();
        let shell = Shell { language: Language::new(thai), ..Default::default() };
        for wanted in ["โหมดมืด", "dark"] {
            assert!(shell.deeds_for(wanted).iter().any(|deed| matches!(deed.what, What::Dark)), "{wanted}");
        }
        assert!(shell.deeds_for("no such thing").is_empty());
        assert!(shell.deeds_for("e").len() <= MOST);
    }

    #[test]
    fn nothing_ends_by_a_word_alone() {
        let mut shell = Shell { search: "restart".to_string(), ..Default::default() };
        let deed = shell.deeds_for("restart")[0];
        shell.do_deed(&deed);
        assert!(shell.ending && shell.open == Some(View::Start) && shell.search.is_empty());
    }

    #[test]
    fn a_window_is_found_by_its_title() {
        let window = |number, title: &str| Window { number, title: title.to_string(), ..Default::default() };
        let windows = vec![window(3, "Letter to Mali"), window(5, "Accounts")];
        let shell = Shell { windows, ..Default::default() };
        let found: Vec<u32> = shell.windows_for("mali").iter().map(|(number, ..)| *number).collect();
        assert_eq!(found, [3]);
    }
}
