//! Which pages there are, and what is on each of them, for the side and the search.

use super::*;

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

/// A page, its picture and its name.
type Entry = (Page, &'static str, Word);

/// A group: its name and its pages.
type Section = (Word, &'static [Entry]);

pub(super) const SECTIONS: [Section; 3] = [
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
pub(super) const BELOW: [(Page, Page); 3] =
    [(Page::Keys, Page::Keyboard), (Page::Phones, Page::Connections), (Page::Resources, Page::Storage)];

/// What only the whole system can do, by the names of the pages and rows. The desktop alone hides it.
const OF_THE_SYSTEM: [Word; 14] = [
    Word::AiPrograms,
    Word::AiConnect,
    Word::CopyConnection,
    Word::AiLevel,
    Word::StopAi,
    Word::AutoLogin,
    Word::Guest,
    Word::People,
    Word::Firewall,
    Word::Security,
    Word::LidClosed,
    Word::PowerButton,
    Word::Tools,
    Word::Health,
];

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
            Word::HotCorner,
            Word::Games,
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
            Word::Frosted,
            Word::AccentOfPicture,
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
        &[
            Word::TextSize,
            Word::PointerSize,
            Word::Magnifier,
            Word::Contrast,
            Word::Scale,
            Word::Animations,
            Word::ScreenKeys,
        ],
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
    (
        Page::Apps,
        &[Word::Browser, Word::Mail, Word::Pictures, Word::Video, Word::Music, Word::AtLogin, Word::Reopen],
    ),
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

impl Shell {
    /// All pages, or those in which something has the name that is searched. The key Enter opens the
    /// first one that was found.
    pub(super) fn side(&mut self, ui: &mut Ui, entered: bool) {
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let wanted = self.settings.search.trim().to_lowercase();
        let shown = self.groups_for(&wanted);
        let count: usize = shown.iter().map(|(_, pages)| pages.len()).sum();
        let height = shown.len() as f32 * 34.0 + count as f32 * 36.0;
        let area = ui.allocate(vec2(ui.available_width(), height.max(30.0)));
        let mut top = area.min.y;
        let first = shown.first().map(|(_, pages)| pages[0].0);
        let mut chosen = first.filter(|_| entered && !wanted.is_empty());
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

    /// The groups at the side, with the pages for what is searched.
    pub(super) fn groups_for(&self, wanted: &str) -> Vec<(Word, Vec<&'static Entry>)> {
        let is_below = |page: Page| BELOW.iter().any(|(below, _)| *below == page);
        // Many know the English name of a setting, whatever language they read.
        let names = |word: Word| [self.say(word), word.english()];
        let fits =
            |page: &Entry| self.is_page_for(page, wanted, names) && !(wanted.is_empty() && is_below(page.0));
        SECTIONS
            .iter()
            .map(|(group, pages)| (*group, pages.iter().filter(|page| fits(page)).collect::<Vec<_>>()))
            .filter(|(_, pages)| !pages.is_empty())
            .collect()
    }

    fn is_page_for<const N: usize>(
        &self,
        (page, _, word): &Entry,
        wanted: &str,
        names: impl Fn(Word) -> [&'static str; N],
    ) -> bool {
        let inside = INSIDE.iter().find(|(known, _)| known == page).map_or(&[][..], |(_, words)| words);
        let mut words = std::iter::once(word).chain(inside).filter(|word| self.is_there(**word));
        self.is_there(*word)
            && words.any(|word| names(*word).iter().any(|name| name.to_lowercase().contains(wanted)))
    }

    /// Whether this computer has what a page or a row with this name is for.
    pub(super) fn is_there(&self, word: Word) -> bool {
        self.whole || !OF_THE_SYSTEM.contains(&word)
    }

    pub(super) fn has_page(&self, page: Page) -> bool {
        let mut all = SECTIONS.iter().flat_map(|(_, pages)| pages.iter());
        all.any(|(known, _, word)| *known == page && self.is_there(*word))
    }

    /// The pages for the search of the start menu: the picture and the name of each.
    pub(in crate::shell) fn pages_for(&self, wanted: &str) -> Vec<Entry> {
        let all = SECTIONS.iter().flat_map(|(_, pages)| pages.iter());
        all.filter(|page| self.is_page_for(page, wanted, |word| [self.say(word)])).copied().collect()
    }
}
