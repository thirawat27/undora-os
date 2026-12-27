//! The keyboard on the screen, with the letters of the languages that the person types in.
//!
//! It only knows what stands on its keys and which of them are held. `wayland/typist.rs` types that.

use super::*;
use crate::keys::Keys;

/// Between two keys.
const GAP: f32 = 6.0;
/// How many letters every row is wide.
const WIDE: f32 = 15.0;

/// The number of the pointer among the fingers, which count from 0.
pub const POINTER: i32 = -1;

/// The modifiers of XKB as every keymap numbers them: Shift, and Mod5 for the third level.
const SHIFT: u32 = 1;
const MOD5: u32 = 1 << 7;

/// The codes of the kernel for the keys with a picture.
const BACKSPACE: u32 = 14;
const TAB: u32 = 15;
const ENTER: u32 = 28;
const SPACE: u32 = 57;
const ARROWS: [(u32, Icon); 4] =
    [(105, icons::ARROW_LEFT), (108, icons::ARROW_DOWN), (103, icons::ARROW_UP), (106, icons::ARROW_RIGHT)];
/// The key beside the left Shift, which American keyboards do not have.
const EXTRA: u32 = 86;

/// The keys that type letters.
fn letters() -> impl Iterator<Item = u32> {
    [41].into_iter().chain(2..=13).chain(16..=27).chain([43]).chain(30..=40).chain(44..=53)
}

/// What stands on the keys in one of the languages.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    name: String,
    /// By the code of the key: without a modifier, with Shift, with AltGr and with both.
    signs: HashMap<u32, [Option<String>; 4]>,
}

impl Layout {
    fn new(name: String, sign: impl Fn(u32, u32) -> Option<String>) -> Self {
        let codes = letters().chain([EXTRA]);
        let signs = codes.map(|code| (code, std::array::from_fn(|level| sign(code, level as u32))));
        Self { name, signs: signs.collect() }
    }

    /// The layouts of a real keyboard.
    pub fn all_of(keys: &Keys) -> Vec<Self> {
        let all = keys.names().into_iter().enumerate();
        all.map(|(index, name)| Self::new(name, |code, level| keys.sign(code, index as u32, level))).collect()
    }

    fn sign(&self, code: u32, level: usize) -> Option<&str> {
        self.signs.get(&code)?[level].as_deref()
    }

    /// Whether AltGr changes anything.
    fn has_third(&self) -> bool {
        letters().any(|code| {
            let sign = |level| self.sign(code, level);
            sign(2).is_some() && sign(2) != sign(0) || sign(3).is_some() && sign(3) != sign(1)
        })
    }

    /// Whether the key that not every keyboard has types something that no other one does.
    fn has_extra(&self) -> bool {
        let sign = self.sign(EXTRA, 0);
        sign.is_some() && !letters().any(|code| (0..2).any(|level| self.sign(code, level) == sign))
    }
}

/// A key such as Shift: for the next letter, or until it is tapped again.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum Hold {
    #[default]
    Off,
    Once,
    Locked,
}

impl Hold {
    fn next(self) -> Self {
        match self {
            Self::Off => Self::Once,
            Self::Once => Self::Locked,
            Self::Locked => Self::Off,
        }
    }

    /// After a letter.
    fn rest(self) -> Self {
        if self == Self::Once { Self::Off } else { self }
    }
}

/// What a key does.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Cap {
    Key(u32),
    Shift,
    /// The third level, which is AltGr on a real keyboard.
    Third,
    /// The next language.
    Next,
    /// Takes the keyboard away.
    Away,
}

/// What a real keyboard would tell the compositor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Typed {
    /// The modifiers that are held, and the number of the layout.
    State(u32, u32),
    /// The code of a key, and whether it goes down.
    Key(u32, bool),
}

/// What it needs while it is there.
#[derive(Default)]
pub struct Board {
    layouts: Vec<Layout>,
    layout: usize,
    shift: Hold,
    third: Hold,
    /// What is held by which finger, and the place that it must not leave.
    fingers: Vec<(i32, Rect, Cap)>,
    /// Where the keys were drawn last.
    places: Vec<(Rect, Cap)>,
    /// What the compositor was told last about modifiers and layout.
    told: Option<(u32, u32)>,
    /// What has to be typed.
    pub typed: Vec<Typed>,
    /// Whether the person has taken it away.
    pub is_over: bool,
}

impl Board {
    /// Takes over the layouts of the session, and begins with one of them. Nothing is held afterwards.
    pub fn begin(&mut self, layouts: Vec<Layout>, layout: u32) {
        *self = Self { layouts, ..Default::default() };
        self.turn_to(layout);
    }

    pub fn has(&self, layouts: &[Layout]) -> bool {
        self.layouts == layouts
    }

    /// The number of the layout that is on.
    pub fn layout(&self) -> u32 {
        self.layout as u32
    }

    /// Shows another layout. A number that there is not is the first one, as in XKB.
    pub fn turn_to(&mut self, layout: u32) {
        self.layout = if (layout as usize) < self.layouts.len() { layout as usize } else { 0 };
        if !self.now().is_some_and(Layout::has_third) {
            self.third = Hold::Off;
        }
    }

    fn now(&self) -> Option<&Layout> {
        self.layouts.get(self.layout)
    }

    /// What a key types now.
    fn sign(&self, code: u32) -> Option<&str> {
        let level = usize::from(self.shift != Hold::Off) + 2 * usize::from(self.third != Hold::Off);
        self.now()?.sign(code, level)
    }

    /// A finger or the pointer goes down. Like the next two it says whether something looks different.
    pub fn down(&mut self, finger: i32, at: Vec2) -> bool {
        // Between two keys one of them is meant.
        let found = self.places.iter().find(|(place, _)| place.expand(GAP / 2.0).contains(at));
        let Some((place, cap)) = found.copied() else { return false };
        if self.fingers.iter().any(|(known, _, held)| *known == finger || *held == cap) {
            return false;
        }
        match cap {
            Cap::Key(code) if letters().any(|known| known == code) && self.sign(code).is_none() => {
                return false;
            }
            Cap::Key(code) => self.press(code),
            Cap::Shift => self.shift = self.shift.next(),
            Cap::Third => self.third = self.third.next(),
            Cap::Next => self.turn_to(self.layout() + 1),
            // When it is let go: what lies below must not get the rest of the touch.
            Cap::Away => {}
        }
        self.fingers.push((finger, place, cap));
        true
    }

    /// It is let go.
    pub fn up(&mut self, finger: i32) -> bool {
        let cap = self.lift(finger);
        self.is_over |= cap == Some(Cap::Away);
        cap.is_some()
    }

    /// It moves, and lets go what it leaves.
    pub fn moved(&mut self, finger: i32, at: Vec2) -> bool {
        let left = |(known, place, _): &(i32, Rect, Cap)| *known == finger && !place.expand(GAP).contains(at);
        self.fingers.iter().any(left) && self.lift(finger).is_some()
    }

    /// The device is gone, or the compositor has taken the touch for itself.
    pub fn let_go(&mut self, is_meant: impl Fn(i32) -> bool) -> bool {
        let meant: Vec<i32> =
            self.fingers.iter().map(|(finger, ..)| *finger).filter(|finger| is_meant(*finger)).collect();
        meant.iter().for_each(|finger| _ = self.lift(*finger));
        !meant.is_empty()
    }

    fn lift(&mut self, finger: i32) -> Option<Cap> {
        let index = self.fingers.iter().position(|(known, ..)| *known == finger)?;
        let (.., cap) = self.fingers.remove(index);
        if let Cap::Key(code) = cap {
            self.typed.push(Typed::Key(code, false));
            // Shift rests between two letters, even when it is locked: a click would mean something
            // else with it. It stays as long as the letter, which can come again and again.
            if !self.fingers.iter().any(|(.., cap)| matches!(cap, Cap::Key(_))) {
                self.tell(0);
            }
        }
        Some(cap)
    }

    fn press(&mut self, code: u32) {
        let mask = |hold: Hold, mask: u32| if hold == Hold::Off { 0 } else { mask };
        self.tell(mask(self.shift, SHIFT) | mask(self.third, MOD5));
        self.typed.push(Typed::Key(code, true));
        (self.shift, self.third) = (self.shift.rest(), self.third.rest());
    }

    fn tell(&mut self, held: u32) {
        let state = (held, self.layout());
        if self.told.replace(state) != Some(state) {
            self.typed.push(Typed::State(state.0, state.1));
        }
    }

    /// The keys from above to below, with how many letters each is wide. One without a use is a gap.
    /// They stand like those of a real keyboard, also where the language starts at the right.
    fn rows(&self) -> [Vec<(Option<Cap>, f32)>; 5] {
        let key = |code: u32, width: f32| (Some(Cap::Key(code)), width);
        let keys = |codes: std::ops::RangeInclusive<u32>| codes.map(move |code| key(code, 1.0));
        let mut rows = [
            [key(41, 1.0)].into_iter().chain(keys(2..=13)).chain([key(BACKSPACE, 2.0)]).collect(),
            [key(TAB, 1.0)].into_iter().chain(keys(16..=27)).chain([key(43, 2.0)]).collect(),
            [(None, 1.25)].into_iter().chain(keys(30..=40)).chain([key(ENTER, 2.75)]).collect(),
            Vec::new(),
            vec![(Some(Cap::Away), 1.5)],
        ];
        // The letters stay where they are when the language changes.
        if self.layouts.iter().any(Layout::has_extra) {
            rows[3].extend([(Some(Cap::Shift), 0.75), key(EXTRA, 1.0)]);
        } else {
            rows[3].push((Some(Cap::Shift), 1.75));
        }
        rows[3].extend(keys(44..=53));
        rows[3].push((Some(Cap::Shift), 3.25));
        if self.layouts.len() > 1 {
            rows[4].push((Some(Cap::Next), 1.5));
        }
        if self.layouts.iter().any(Layout::has_third) {
            rows[4].push((Some(Cap::Third), 1.5));
        }
        let rest = WIDE - ARROWS.len() as f32 - rows[4].iter().map(|(_, width)| width).sum::<f32>();
        rows[4].push(key(SPACE, rest));
        rows[4].extend(ARROWS.map(|(code, _)| key(code, 1.0)));
        rows
    }

    fn show(&mut self, ui: &mut Ui) {
        let area = ui.area();
        let (wide, high) = ((area.width() + GAP) / WIDE, (area.height() + GAP) / 5.0);
        self.places.clear();
        for (index, row) in self.rows().into_iter().enumerate() {
            let (top, mut left) = (area.min.y + high * index as f32, area.min.x);
            for (cap, width) in row {
                if let Some(cap) = cap {
                    let place = rect(left, top, wide * width - GAP, high - GAP);
                    self.places.push((place, cap));
                    self.show_key(ui, place, cap);
                }
                left += wide * width;
            }
        }
    }

    fn show_key(&self, ui: &mut Ui, place: Rect, cap: Cap) {
        // Both keys for Shift have the same use, and each its own place.
        let id = ui.name((cap, place.min.x as i32));
        let r = ui.interact(id, place, Sense::Hover);
        let is_held = self.fingers.iter().any(|(_, held, _)| *held == place);
        let hold = match cap {
            Cap::Shift => self.shift,
            Cap::Third => self.third,
            _ => Hold::Off,
        };
        let (ground, accent) = (ui.surface.fill(), ui.ctx.theme.accent);
        let mut ink = ui.surface.text();
        ui.painter().fill(place, 9.0, ground);
        if hold == Hold::Locked {
            ui.painter().fill(place, 9.0, accent);
            ink = accent.contrasting();
        } else if is_held || hold == Hold::Once {
            ui.painter().fill(place, 9.0, accent.fade(0.4));
        } else if r.hovered {
            ui.painter().fill(place, 9.0, ground);
        }
        let size = (place.height() * 0.48).clamp(15.0, 30.0);
        let small = TextStyle::new((size * 0.62).max(12.0)).max_lines(1);
        let inner = place.shrink(3.0);
        let icon = match cap {
            Cap::Shift if hold == Hold::Locked => icons::CAPS_LOCK_SOLID,
            Cap::Shift if hold == Hold::Once => icons::BIG_ARROW_UP_SOLID,
            Cap::Shift => icons::BIG_ARROW_UP,
            Cap::Next => icons::GLOBE,
            Cap::Away => icons::CHEVRON_DOWN,
            Cap::Key(BACKSPACE) => icons::BACKSPACE,
            Cap::Key(TAB) => icons::ARROW_TO_RIGHT,
            Cap::Key(ENTER) => icons::ENTER,
            Cap::Third => return write(ui, inner, "AltGr", small, ink, 0.5),
            Cap::Key(SPACE) => {
                let quiet = ui.surface.secondary();
                let name = self.now().map_or("", |layout| &layout.name);
                return write(ui, inner, name, small, quiet, 0.5);
            }
            Cap::Key(code) => match ARROWS.iter().find(|(arrow, _)| *arrow == code) {
                Some((_, icon)) => *icon,
                None => {
                    let sign = self.sign(code).unwrap_or_default();
                    return write(ui, inner, sign, TextStyle::new(size).max_lines(1), ink, 0.5);
                }
            },
        };
        ui.painter().icon(place.center(), size, icon, ink);
    }
}

impl Shell {
    /// Shows it, or takes it away.
    pub fn toggle_board(&mut self) {
        if self.board.take().is_some() {
            return;
        }
        if self.can_type {
            self.board = Some(Board::default());
        } else {
            eprintln!("no keyboard on the screen: the compositor has no zwp_virtual_keyboard_manager_v1");
        }
    }

    pub(super) fn show_board(&mut self, ui: &mut Ui) {
        if let Some(board) = &mut self.board {
            board.show(ui);
        }
    }

    /// How much of the screen it takes from the others, with its margin.
    pub(super) fn board_height(&self) -> f32 {
        if self.board.is_some() { self.size(View::Board).1 as f32 } else { 0.0 }
    }

    /// Its keys are large enough for a finger, and the windows keep most of a low screen. Without its
    /// margin.
    pub(super) fn board_size(&self) -> (f32, f32) {
        let (width, height) = (self.screen.0 as f32, self.screen.1 as f32);
        let most = height * 0.4 - 2.0 * MARGIN;
        ((width / 2.0).max(1040.0), (height * 0.3).clamp(264.0, 420.0).min(most))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::frame;
    use super::*;
    use Typed::{Key, State};
    use alovira::input::Event;

    const Q: u32 = 16;
    const H: u32 = 35;

    /// A few keys of the American and the Thai keyboard, and AltGr on one of a third.
    fn layouts() -> Vec<Layout> {
        let layout = |name: &str, keys: &'static [(u32, [&str; 4])]| {
            Layout::new(name.to_string(), |code, level| {
                let (_, signs) = keys.iter().find(|(known, _)| *known == code)?;
                Some(signs[level as usize].to_string()).filter(|sign| !sign.is_empty())
            })
        };
        vec![
            layout("English (US)", &[(Q, ["q", "Q", "q", "Q"]), (H, ["h", "H", "h", "H"])]),
            layout("Thai", &[(Q, ["ๆ", "๐", "ๆ", "๐"]), (H, ["◌้", "◌็", "◌้", "◌็"])]),
            layout("German", &[(Q, ["q", "Q", "@", "Ω"]), (EXTRA, ["<", ">", "|", ""])]),
        ]
    }

    fn shell(screen: (u32, u32), layouts: Vec<Layout>) -> Shell {
        let language = Language::new(0);
        let mut shell = Shell { screen, language, can_type: true, still: true, ..Default::default() };
        shell.toggle_board();
        shell.board.as_mut().unwrap().begin(layouts, 0);
        _ = frame(&mut shell, &mut Context::default(), View::Board, Vec::new());
        shell
    }

    impl Board {
        fn place_of(&self, cap: Cap) -> Vec2 {
            self.places.iter().find(|(_, known)| *known == cap).expect("no such key").0.center()
        }

        /// Taps a key, and tells what was typed.
        fn tap(&mut self, cap: Cap) -> Vec<Typed> {
            let at = self.place_of(cap);
            assert!(self.down(0, at) && self.up(0));
            std::mem::take(&mut self.typed)
        }
    }

    #[test]
    fn every_key_shows_what_it_types_now() {
        let mut shell = shell((1024, 768), layouts());
        let board = shell.board.as_mut().unwrap();
        let signs = |board: &Board| [Q, H].map(|code| board.sign(code).unwrap_or_default().to_string());
        assert_eq!(signs(board), ["q", "h"]);
        assert_eq!(board.tap(Cap::Shift), []);
        assert_eq!(signs(board), ["Q", "H"]);
        assert_eq!(board.tap(Cap::Next), []);
        assert_eq!(signs(board), ["๐", "◌็"]);
        board.shift = Hold::Off;
        assert_eq!(signs(board), ["ๆ", "◌้"]);
        board.tap(Cap::Next);
        board.tap(Cap::Third);
        assert_eq!(signs(board), ["@", ""]);
        // AltGr goes where nothing would show that it is on, and after the last comes the first.
        board.tap(Cap::Next);
        assert_eq!((board.layout(), board.third), (0, Hold::Off));
    }

    #[test]
    fn shift_is_for_one_letter_or_until_it_is_tapped_again() {
        let mut shell = shell((1024, 768), layouts());
        let board = shell.board.as_mut().unwrap();
        let small = [State(0, 0), Key(Q, true), Key(Q, false)];
        assert_eq!(board.tap(Cap::Key(Q)), small);
        // The compositor hears of a state only once.
        assert_eq!(board.tap(Cap::Key(Q)), small[1..]);
        let large = [State(SHIFT, 0), Key(Q, true), Key(Q, false), State(0, 0)];
        board.tap(Cap::Shift);
        assert_eq!(board.tap(Cap::Key(Q)), large);
        assert_eq!(board.tap(Cap::Key(Q)), small[1..]);
        board.tap(Cap::Shift);
        board.tap(Cap::Shift);
        assert_eq!(board.shift, Hold::Locked);
        assert_eq!([board.tap(Cap::Key(Q)), board.tap(Cap::Key(Q))], [large, large]);
        board.tap(Cap::Shift);
        assert_eq!(board.tap(Cap::Key(Q)), small[1..]);
    }

    #[test]
    fn altgr_and_the_layout_are_told_with_the_letter() {
        let mut shell = shell((1024, 768), layouts());
        let board = shell.board.as_mut().unwrap();
        board.turn_to(2);
        board.tap(Cap::Third);
        let typed = board.tap(Cap::Key(Q));
        assert_eq!(typed, [State(MOD5, 2), Key(Q, true), Key(Q, false), State(0, 2)]);
        // A key without a sign types nothing.
        assert!(!board.down(0, board.place_of(Cap::Key(H))));
        assert!(board.typed.is_empty() && board.fingers.is_empty());
    }

    #[test]
    fn two_fingers_type_two_letters() {
        let mut shell = shell((1024, 768), layouts());
        let board = shell.board.as_mut().unwrap();
        let (q, h) = (board.place_of(Cap::Key(Q)), board.place_of(Cap::Key(H)));
        board.tap(Cap::Shift);
        assert!(board.down(0, q) && board.down(1, h));
        // A third one on a key that is held changes nothing, nor does the end of one that is not known.
        assert!(!board.down(2, q) && !board.up(2) && !board.moved(2, h));
        assert!(board.up(0) && board.up(1));
        let first = [State(SHIFT, 0), Key(Q, true), State(0, 0), Key(H, true)];
        assert_eq!(board.typed[..4], first);
        assert_eq!(board.typed[4..], [Key(Q, false), Key(H, false)]);
    }

    #[test]
    fn what_a_finger_leaves_is_let_go() {
        let mut shell = shell((1024, 768), layouts());
        let board = shell.board.as_mut().unwrap();
        let (q, h) = (board.place_of(Cap::Key(Q)), board.place_of(Cap::Key(H)));
        board.down(POINTER, q);
        assert!(!board.moved(POINTER, q + vec2(3.0, 3.0)));
        assert!(board.moved(POINTER, h));
        assert_eq!(board.typed.last(), Some(&Key(Q, false)));
        // The touchscreen goes, and the pointer stays.
        board.down(POINTER, q);
        board.down(4, h);
        assert!(board.let_go(|finger| finger != POINTER));
        assert_eq!(board.typed.last(), Some(&Key(H, false)));
        assert_eq!(board.fingers.len(), 1);
        // Somebody who changes their mind about the last key moves away from it.
        let away = board.place_of(Cap::Away);
        board.down(5, away);
        board.moved(5, h);
        assert!(!board.is_over);
        board.down(5, away);
        board.up(5);
        assert!(board.is_over);
    }

    #[test]
    fn only_the_keys_are_there_that_somebody_needs() {
        let has = |layouts: &[Layout], cap: Cap| {
            let shell = shell((1024, 768), layouts.to_vec());
            shell.board.unwrap().places.iter().any(|(_, known)| *known == cap)
        };
        let all = layouts();
        for cap in [Cap::Next, Cap::Third, Cap::Key(EXTRA)] {
            assert!(!has(&all[..1], cap) && has(&all, cap), "{cap:?}");
        }
        assert!(has(&all[..2], Cap::Next) && !has(&all[..2], Cap::Third));
        assert!(has(&all[2..], Cap::Third) && !has(&all[2..], Cap::Next));
    }

    #[test]
    fn it_fits_every_screen_and_every_finger() {
        for (screen, least) in [((1024, 768), 40.0), ((1280, 720), 40.0), ((3840, 2160), 60.0)] {
            let shell = shell(screen, layouts());
            let (width, height) = shell.size(View::Board);
            assert!(width <= screen.0 && height as f32 <= screen.1 as f32 * 0.4, "{width} x {height}");
            let area = rect(0.0, 0.0, width as f32, height as f32).shrink(MARGIN);
            let places = &shell.board.as_ref().unwrap().places;
            for (index, (place, cap)) in places.iter().enumerate() {
                assert!(area.contains_rect(*place), "{cap:?} {place:?}");
                assert!(place.height() >= least && place.width() >= 40.0, "{cap:?} {place:?}");
                let others = places[..index].iter();
                assert!(others.clone().all(|(other, _)| other.intersect(*place).width() <= 0.0
                    || other.intersect(*place).height() <= 0.0));
            }
        }
    }

    #[test]
    fn what_opens_stands_above_it() {
        for screen in [(1024, 768), (1280, 720), (3840, 2160)] {
            let mut shell = shell(screen, layouts());
            let board = shell.size(View::Board).1;
            for view in [View::Start, View::Quick, View::Settings, View::Emoji, View::Sheet] {
                let (width, height) = shell.size(view);
                assert!(width <= screen.0 && height + board + BAR_ZONE as u32 <= screen.1, "{view:?}");
                shell.open = Some(view);
                _ = frame(&mut shell, &mut Context::default(), view, Vec::new());
            }
            shell.toggle_board();
            assert!(shell.board.is_none() && shell.size(View::Start) == (640, 520));
        }
    }

    #[test]
    fn a_touchscreen_brings_a_button_on_the_bar() {
        // Where a click from the start of the bar to the signs at its end opens the keyboard.
        let found = |has_touch: bool, end: usize| {
            let language = Language::new(0);
            let mut shell = Shell { language, has_touch, can_type: true, still: true, ..Default::default() };
            let mut ctx = Context::default();
            (300..end).step_by(20).find(|left| {
                let at = vec2(*left as f32, MARGIN + 28.0);
                for events in
                    [vec![Event::PointerMoved(at)], vec![Event::PointerDown], vec![Event::PointerUp]]
                {
                    _ = frame(&mut shell, &mut ctx, View::Bar, events);
                }
                shell.board.is_some()
            })
        };
        let place = found(true, 1240).expect("no button");
        assert!(place > 640, "{place}");
        assert_eq!(found(false, place + 1), None);
    }

    #[test]
    fn without_a_way_to_type_there_is_no_keyboard() {
        let mut shell = Shell::default();
        shell.toggle_board();
        assert!(shell.board.is_none());
    }
}
