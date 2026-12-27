//! What stands on each page.

use super::*;

/// Puts rows that stand together on a page, with what there is to say about them.
type Add<'a> = &'a mut dyn FnMut(Vec<Row>, Option<Word>);

/// Monday, Saturday and Sunday: somewhere in the world weeks start on them.
pub(super) const WEEK_STARTS: [usize; 3] = [0, 5, 6];

/// What the lid and the power button can do: in the words of `undora` and logind, and in ours.
pub(super) type Button = (&'static str, [(&'static str, Word); 3]);

pub(super) const BUTTONS: [Button; 2] = [
    ("lid", [("suspend", Word::Sleep), ("lock", Word::Lock), ("ignore", Word::Nothing)]),
    ("power", [("poweroff", Word::ShutDown), ("suspend", Word::Sleep), ("ignore", Word::Nothing)]),
];

/// After how many minutes the next picture can come.
pub(super) const CHANGES_OF_PICTURE: [(u32, &str); 5] =
    [(0, ""), (10, "10 min"), (60, "1 h"), (360, "6 h"), (1440, "24 h")];

pub(super) const PAPERS_FOLDER: &str = "/usr/share/backgrounds/undora/more";

impl Shell {
    /// What most people come for, and after a click the rest: a long list of choices makes tired.
    pub(super) fn cards(&self) -> Vec<Card> {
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

    pub(super) fn shows_all(&self) -> bool {
        if self.settings.list.is_some() { self.settings.has_parts } else { self.settings.is_open }
    }

    fn is_extra(&self, row: &Row) -> bool {
        let act = match row {
            Row::Switch(_, _, act) | Row::Pick(_, _, act) | Row::Slide(_, _, _, act) => *act,
            Row::List(_, _, act) | Row::Ask(_, _, act) => *act,
            Row::Fact(..) | Row::Keys(_) => return self.settings.page == Page::Windows,
            _ => return false,
        };
        match self.settings.page {
            _ if matches!(act, Act::FormPart(_)) => true,
            Page::Look => {
                matches!(act, Act::Corners | Act::Solid | Act::Frosted | Act::Animations | Act::Reset)
            }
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
        if let Some(act @ (Act::DateForm | Act::BarForm)) = self.settings.list {
            return self.form_cards(act);
        }
        let mut cards = Vec::new();
        let mut card = |mut rows: Vec<Row>, note: Option<Word>| {
            let count = rows.len();
            rows.retain(|row| self.has_row(row));
            // Nothing is left to say about rows that are not there.
            if !rows.is_empty() || count == 0 {
                cards.push(Card { rows, note });
            }
        };
        match self.settings.page {
            Page::Look => self.look_page(&mut card),
            Page::Desk => self.desk_page(&mut card),
            Page::Bar => self.bar_page(&mut card),
            Page::Keys => self.keys_page(&mut card),
            Page::Notifications => self.notifications_page(&mut card),
            Page::Windows => self.windows_page(&mut card),
            Page::Accessibility => self.accessibility_page(&mut card),
            Page::Language => {}
            Page::Display => self.display_page(&mut card),
            Page::Sound => self.sound_page(&mut card),
            Page::Mouse => self.mouse_page(&mut card),
            Page::Keyboard => self.keyboard_page(&mut card),
            Page::Connections => self.connections_page(&mut card),
            Page::Phones => self.phones_page(&mut card),
            Page::Power => self.power_page(&mut card),
            Page::Apps => self.apps_page(&mut card),
            Page::Storage => self.storage_page(&mut card),
            Page::Resources => self.resources_page(&mut card),
            Page::Time => self.time_page(&mut card),
            Page::Account => self.account_page(&mut card),
            Page::Privacy => self.privacy_page(&mut card),
            Page::Ai => self.ai_page(&mut card),
            Page::Care => self.care_page(&mut card),
            Page::About => self.about_page(&mut card),
        }
        cards
    }

    fn has_row(&self, row: &Row) -> bool {
        match row {
            Row::Switch(word, ..) | Row::Pick(word, ..) => self.is_there(*word),
            Row::Door(door) => self.is_there(PAGES[*door].1),
            _ => true,
        }
    }

    fn look_page(&self, card: Add) {
        card(vec![Row::Looks], None);
        card(
            vec![
                Row::Colors(Word::Accent, ACCENTS, self.style.accent, Act::Accent),
                Row::Switch(Word::AccentOfPicture, self.style.accent_of_picture, Act::AccentOfPicture),
                Row::List(self.name(Word::Font), self.style.font.clone(), Act::Font),
            ],
            None,
        );
        let corners = format!("{} px", self.style.corners);
        card(
            vec![
                self.slider(Word::Corners, self.style.corners, corners, Act::Corners),
                self.slider(Word::Solid, self.style.solid, percent(self.style.solid), Act::Solid),
                Row::Switch(Word::Frosted, self.style.frosted, Act::Frosted),
            ],
            Some(Word::FrostedNote),
        );
        card(vec![Row::Switch(Word::Animations, !self.still, Act::Animations)], None);
        let evening = Row::Switch(Word::DarkEvening, self.style.dark_evening, Act::DarkEvening);
        card(vec![evening], Some(Word::EveningNote));
        let reset = Row::Ask(Word::Reset, String::new(), Act::Reset);
        card(vec![reset], Some(Word::ResetNote));
    }

    fn desk_page(&self, card: Add) {
        let own = &self.settings;
        let style = &self.style;
        let now = match &style.picture {
            Some(picture) => usize::from(!picture.starts_with(PAPERS_FOLDER)),
            None => style.ground.map_or(0, |_| 2),
        };
        let pictures = self.words(&[Word::Ours, Word::OwnPicture, Word::PlainColor], now);
        let mut rows = vec![Row::Pick(Word::Wallpaper, pictures, Act::Picture), Row::Papers];
        if now == 1 {
            let ways = self.words(&[Word::Fills, Word::Whole], usize::from(style.whole));
            rows.push(Row::Pick(Word::PictureFit, ways, Act::Fit));
        }
        if now == 2 || (now == 1 && style.whole) {
            let ground = style.ground.unwrap_or(GROUNDS[0]);
            rows.push(Row::Colors(Word::GroundColor, GROUNDS, ground, Act::Ground));
        }
        rows.push(self.slider(Word::Darker, style.dim, percent(style.dim), Act::Dim));
        card(rows, None);
        if style.picture.is_some() {
            let times = CHANGES_OF_PICTURE.map(|(time, name)| {
                let name = if time == 0 { self.name(Word::Never) } else { name.to_string() };
                (name, time == style.change)
            });
            let row = Row::Pick(Word::ChangeAfter, times.to_vec(), Act::Change);
            card(vec![row], Some(Word::ChangeNote));
        }
        let icons = self.words(&[Word::Hidden, Word::Small, Word::Medium, Word::Large], own.icons);
        card(vec![Row::Pick(Word::DeskIcons, icons, Act::Icons)], None);
        let mut rows = vec![Row::Switch(Word::DeskClock, style.clock, Act::DeskClock)];
        if style.clock {
            rows.push(Row::Switch(Word::Outline, style.outline, Act::Outline));
        }
        card(rows, None);
    }

    fn bar_page(&self, card: Add) {
        let style = &self.style;
        let edges = self.words(&[Word::Below, Word::Above], usize::from(style.bar_above));
        let places = self.words(&[Word::AtStart, Word::InMiddle], usize::from(style.bar_middle));
        card(
            vec![
                Row::Pick(Word::BarPlace, edges, Act::BarPlace),
                Row::Pick(Word::BarApps, places, Act::BarApps),
                self.slider(Word::Solid, style.solid, percent(style.solid), Act::Solid),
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

    fn keys_page(&self, card: Add) {
        let own = &self.settings;
        let key = |(index, id): (usize, &String)| {
            let name = if id.is_empty() { self.name(Word::Nothing) } else { self.app_name(id) };
            Row::List(format!("Super+F{}", index + 1), name, Act::Key(index))
        };
        card(own.hands.keys.iter().enumerate().map(key).collect(), Some(Word::KeysNote));
        for (_, parts) in &sheet::GROUPS {
            card(parts.iter().flat_map(|part| part.iter()).map(Row::Keys).collect(), None);
        }
    }

    fn notifications_page(&self, card: Add) {
        let own = &self.settings;
        card(vec![Row::Switch(Word::DoNotDisturb, self.quiet, Act::Quiet)], Some(Word::QuietNote));
        let seconds = format!("{} s", own.message_time);
        card(
            vec![
                self.slider(Word::MessageTime, own.message_time, seconds, Act::MessageTime),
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

    fn windows_page(&self, card: Add) {
        let style = &self.style;
        let ways = [Word::Free, Word::Halves, Word::MainAndSide, Word::InRow, Word::OneAtATime];
        let ways = self.words(&ways, style.tiling);
        card(
            vec![
                Row::Pick(Word::Arranged, ways, Act::Tiling),
                self.slider(Word::Gap, style.gap, format!("{} px", style.gap), Act::Gap),
            ],
            Some(Word::ArrangedNote),
        );
        let places =
            self.words(&[Word::Stepped, Word::InMiddle, Word::FreePlace, Word::AtPointer], style.place);
        let sides = self.words(&[Word::AtLeft, Word::AtRight], usize::from(!style.buttons_left));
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
                self.slider(Word::Others, style.others, percent(style.others), Act::Others),
                self.slider(Word::Frame, style.frame, frame, Act::Frame),
                Row::Switch(Word::Shadows, style.shadows, Act::Shadows),
            ],
            None,
        );
        card(
            vec![
                self.slider(Word::Workspaces, style.spaces, style.spaces.to_string(), Act::Spaces),
                Row::Switch(Word::Swipe, style.swipe, Act::Swipe),
            ],
            Some(Word::StashNote),
        );
        card(vec![Row::Switch(Word::EachScreen, style.screens, Act::EachScreen)], Some(Word::EachScreenNote));
        card(vec![Row::Switch(Word::HotCorner, style.hot_corner, Act::HotCorner)], Some(Word::HotCornerNote));
        card(vec![Row::Switch(Word::Games, style.games, Act::Games)], Some(Word::GamesNote));
        card(sheet::STAGE.iter().map(Row::Keys).collect(), Some(Word::StageNote));
    }

    fn accessibility_page(&self, card: Add) {
        let own = &self.settings;
        let text = percent(own.text_size);
        card(vec![self.slider(Word::TextSize, own.text_size, text, Act::TextSize)], Some(Word::TextNote));
        let size = format!("{} px", own.hands.pointer);
        card(
            vec![
                self.slider(Word::PointerSize, own.hands.pointer, size, Act::PointerSize),
                Row::Keys(&sheet::MAGNIFIER),
                Row::Switch(Word::Contrast, own.contrast, Act::Contrast),
                Row::Switch(Word::Animations, !self.still, Act::Animations),
            ],
            None,
        );
        if self.can_type {
            card(vec![Row::Switch(Word::ScreenKeys, self.board.is_some(), Act::Board)], None);
        }
    }

    fn display_page(&self, card: Add) {
        let own = &self.settings;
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
                rows.push(self.slider(Word::Scale, scale, percent(scale), Act::Scale));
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

    fn sound_page(&self, card: Add) {
        let own = &self.settings;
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

    fn mouse_page(&self, card: Add) {
        let own = &self.settings;
        let hands = &own.hands;
        let size = format!("{} px", hands.pointer);
        card(
            vec![
                Row::Colors(Word::PointerColor, POINTERS, self.style.pointer, Act::PointerColor),
                self.slider(Word::PointerSize, hands.pointer, size, Act::PointerSize),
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
                self.slider(Word::DoubleClick, hands.double, format!("{} ms", hands.double), Act::Double),
                Row::Switch(Word::LeftHanded, hands.left, Act::Left),
                Row::Switch(Word::MiddleClick, hands.middle, Act::Middle),
            ],
            None,
        );
        card(
            vec![
                self.slider(Word::WheelSpeed, hands.wheel, percent(hands.wheel), Act::Wheel),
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

    fn keyboard_page(&self, card: Add) {
        let own = &self.settings;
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
                self.slider(Word::RepeatRate, hands.rate, format!("{} / s", hands.rate), Act::Rate),
                self.slider(Word::RepeatDelay, hands.delay, format!("{} ms", hands.delay), Act::Delay),
            ],
            None,
        );
    }

    fn connections_page(&self, card: Add) {
        card(vec![Row::Door(0), Row::Door(1), Row::Door(3)], None);
        card(vec![Row::Below(Page::Phones)], None);
    }

    fn phones_page(&self, card: Add) {
        let own = &self.settings;
        let mut rows = vec![Row::Switch(Word::ConnectDevices, own.phones == Some(true), Act::Phones)];
        if own.phones == Some(true) {
            rows.push(Row::Door(13));
        }
        card(rows, Some(Word::PhonesNote));
    }

    fn power_page(&self, card: Add) {
        let own = &self.settings;
        let there = Power::ALL.iter().filter(|(power, ..)| own.powers.contains(power));
        let names: Vec<_> =
            there.map(|(power, _, word)| (self.say(*word).to_string(), Some(*power) == self.power)).collect();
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
            Row::Slide(*word, idle_place(value), self.minutes_or_never(value), Act::Idle(index))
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

    fn apps_page(&self, card: Add) {
        let own = &self.settings;
        let words =
            [Word::Browser, Word::Mail, Word::Pictures, Word::Video, Word::Music, Word::TextFiles, Word::Pdf];
        let rows = words.iter().zip(&own.openers).enumerate().map(|(index, (word, (now, _)))| {
            let name = now.as_ref().map_or(self.name(Word::Missing), |id| self.app_name(id));
            Row::List(self.name(*word), name, Act::Opener(index))
        });
        card(rows.collect(), None);
        let count = own.startup.len().to_string();
        card(
            vec![
                Row::List(self.name(Word::AtLogin), count, Act::Startup),
                Row::Switch(Word::Reopen, self.style.reopen, Act::Reopen),
                Row::Door(5),
            ],
            None,
        );
    }

    fn storage_page(&self, card: Add) {
        let own = &self.settings;
        if let Some((used, all)) = own.disk {
            let text = format!("{} / {}", gigabytes(all.saturating_sub(used)), gigabytes(all));
            card(vec![Row::Level(Word::Disk, part((used, all)), text)], None);
        }
        card(vec![Row::Door(12), Row::Switch(Word::OldTrash, own.old_trash, Act::OldTrash)], None);
        card(vec![Row::Below(Page::Resources), Row::Door(7)], None);
    }

    fn resources_page(&self, card: Add) {
        let own = &self.settings;
        card(vec![Row::Switch(Word::Smart, self.smart, Act::Smart)], Some(Word::SmartNote));
        if let Some((used, all)) = own.memory {
            let text = format!("{} / {}", gigabytes(used), gigabytes(all));
            card(vec![Row::Level(Word::Memory, part((used, all)), text)], None);
        }
        let rows = own.largest.iter();
        let rows = rows.map(|(name, memory)| Row::Fact(name.clone(), format!("{} MB", memory >> 20)));
        card(rows.chain([Row::Door(11)]).collect(), None);
    }

    fn time_page(&self, card: Add) {
        let own = &self.settings;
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
        let day = |day: usize| (self.language.long_day(day).to_string(), day == self.language.first_day);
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

    fn account_page(&self, card: Add) {
        let own = &self.settings;
        let name = std::env::var("USER").unwrap_or_default();
        card(vec![Row::Fact(self.name(Word::Account), name), Row::Door(16), Row::Door(10)], None);
        card(vec![Row::Switch(Word::AutoLogin, own.auto_login, Act::AutoLogin)], Some(Word::AutoLoginNote));
        card(vec![Row::Door(15)], None);
        card(vec![Row::Switch(Word::Guest, own.guest, Act::Guest)], Some(Word::NoPassword));
    }

    fn privacy_page(&self, card: Add) {
        let own = &self.settings;
        card(vec![Row::Switch(Word::Firewall, own.firewall, Act::Firewall)], Some(Word::FirewallNote));
        card(
            vec![
                Row::Switch(Word::RecentFiles, own.recent, Act::Recent),
                Row::Switch(Word::ClipboardKept, own.clipboard, Act::Clipboard),
            ],
            Some(Word::ClipboardNote),
        );
        card(vec![Row::Door(9)], None);
    }

    fn ai_page(&self, card: Add) {
        let own = &self.settings;
        if let Some(task) = &own.ai_task {
            let sign = |index: usize| match index.cmp(&task.step) {
                std::cmp::Ordering::Less => "✓",
                std::cmp::Ordering::Equal => "…",
                std::cmp::Ordering::Greater => "",
            };
            let steps = task.steps.iter().enumerate();
            let mut rows = vec![Row::Ask(Word::StopAi, task.goal.clone(), Act::StopAi)];
            rows.extend(
                steps.map(|(index, step)| {
                    Row::Fact(format!("{}. {step}", index + 1), sign(index).to_string())
                }),
            );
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
                rows.push(Row::Ask(Word::StopAi, self.say(Word::Until).replace("{}", &end), Act::StopAi));
            }
            card(rows, Some(abouts[level]));
        }
        if !own.ai_done.is_empty() {
            let done = own.ai_done.iter();
            card(done.map(|(what, time)| Row::Fact(what.clone(), time.clone())).collect(), None);
        }
    }

    fn care_page(&self, card: Add) {
        card(vec![Row::Door(6), Row::Door(8), Row::Door(7)], None);
    }

    fn about_page(&self, card: Add) {
        let own = &self.settings;
        card(vec![Row::Logo], None);
        let facts = own.facts.iter();
        let facts = facts.map(|(word, fact)| {
            Row::Fact(word.map_or("Linux".to_string(), |word| self.name(word)), fact.clone())
        });
        card(facts.collect(), None);
        card(vec![Row::Ask(Word::ComputerName, own.host.clone(), Act::HostName)], None);
        card(vec![Row::Door(14)], None);
    }

    /// A few words side by side, of which one is on.
    fn words(&self, words: &[Word], now: usize) -> Vec<(String, bool)> {
        words.iter().enumerate().map(|(index, word)| (self.name(*word), index == now)).collect()
    }

    fn slider(&self, word: Word, value: u32, text: String, act: Act) -> Row {
        let (least, most) = self.span(act);
        Row::Slide(word, (value as f32 - least) / (most - least), text, act)
    }

    fn minutes_or_never(&self, value: u32) -> String {
        if value == 0 { self.say(Word::Never).to_string() } else { self.minutes(value) }
    }

    fn minutes(&self, minutes: u32) -> String {
        format!("{minutes} {}", self.say(Word::Minutes))
    }
}

fn percent(value: u32) -> String {
    format!("{value}%")
}

pub(super) fn gigabytes(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / 1_073_741_824.0)
}

/// How much of all there is is in use.
fn part((used, all): (u64, u64)) -> f32 {
    used as f32 / all.max(1) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_rows(whole: bool) -> Vec<Row> {
        let mut shell = Shell { language: Language::new(0), whole, ..Default::default() };
        shell.settings.phones = Some(true);
        shell.settings.ai = true;
        shell.can_type = true;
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
    fn a_page_begins_with_what_most_people_come_for() {
        let mut shell = Shell { language: Language::new(0), whole: true, ..Default::default() };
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
    fn every_program_has_a_page() {
        let doors: Vec<usize> = all_rows(true)
            .iter()
            .filter_map(|row| if let Row::Door(door) = row { Some(*door) } else { None })
            .collect();
        // The languages have a page of their own.
        let missing: Vec<_> =
            (0..PAGES.len()).filter(|page| !doors.contains(page)).map(|page| PAGES[page].1).collect();
        assert_eq!(missing, [Word::Language]);
    }

    #[test]
    fn the_desktop_alone_hides_what_needs_the_system() {
        let mut shell = Shell { language: Language::new(0), ..Default::default() };
        let names = |rows: &[Row]| -> Vec<Word> {
            let name = |row: &Row| match row {
                Row::Switch(word, ..) | Row::Pick(word, ..) => Some(*word),
                Row::Door(door) => Some(PAGES[*door].1),
                _ => None,
            };
            rows.iter().filter_map(name).collect()
        };
        let (alone, whole) = (names(&all_rows(false)), names(&all_rows(true)));
        let mut hidden: Vec<Word> = whole.into_iter().filter(|word| !alone.contains(word)).collect();
        hidden.dedup();
        let wanted = [
            Word::PowerButton,
            Word::Tools,
            Word::AutoLogin,
            Word::People,
            Word::Guest,
            Word::Firewall,
            Word::Security,
            Word::AiConnect,
            Word::AiLevel,
        ];
        assert_eq!(hidden.iter().filter(|word| !wanted.contains(word)).collect::<Vec<_>>(), [&Word::Health]);
        assert!(wanted.iter().all(|word| hidden.contains(word)));
        assert!(alone.contains(&Word::ChangePassword) && alone.contains(&Word::MyPicture));
        // The search finds none of them, and still everything else.
        for text in ["guest", "firewall", "ai programs", "lid", "power button", "without a password"] {
            shell.whole = true;
            let all = shell.pages_for(text).len();
            shell.whole = false;
            assert!(shell.pages_for(text).len() < all, "{text}");
        }
        assert!(shell.pages_for("").iter().all(|(page, ..)| *page != Page::Ai));
        assert_eq!(shell.pages_for("time zone").len(), 1);
        // A command cannot open the page either.
        shell.turn_to(Page::Ai);
        assert!(shell.settings.is_at(Page::Look));
    }

    #[test]
    fn a_setting_is_found_by_its_english_name_too() {
        for index in 0..crate::words::LANGUAGES.len() {
            let shell = Shell { language: Language::new(index), whole: true, ..Default::default() };
            let found = |text: &str| {
                let groups = shell.groups_for(&text.to_lowercase());
                groups.into_iter().flat_map(|(_, pages)| pages).map(|page| page.0).collect::<Vec<_>>()
            };
            assert_eq!(found("firewall"), [Page::Privacy], "{index}");
            assert_eq!(found(shell.say(Word::TimeZone)), [Page::Time], "{index}");
            assert!(found("no such thing").is_empty());
        }
    }

    #[test]
    fn everything_can_be_found() {
        let shell = Shell { whole: true, ..Default::default() };
        let found = |text: &str| shell.pages_for(text).iter().map(|(page, ..)| *page).collect::<Vec<_>>();
        assert_eq!(found("time zone"), [Page::Time]);
        assert_eq!(found("mirror"), [Page::Display]);
        assert!(found("no such thing").is_empty());
        // Every switch and every choice, by its own name.
        for row in all_rows(true) {
            if let Row::Switch(word, ..)
            | Row::Pick(word, ..)
            | Row::Slide(word, ..)
            | Row::Colors(word, ..) = row
            {
                assert!(!shell.pages_for(&shell.say(word).to_lowercase()).is_empty(), "{word:?}");
            }
        }
    }
}
