//! All shortcuts on one sheet. The settings show the same list.

use super::*;
use crate::system::Hands;
use alovira::input::Key;

/// What some keys do, with the names that the compositor has for them in `rc.xml`.
pub(super) struct Shortcut {
    pub word: Word,
    keys: &'static [&'static str],
}

const fn on(word: Word, keys: &'static [&'static str]) -> Shortcut {
    Shortcut { word, keys }
}

pub(super) static MAGNIFIER: Shortcut = on(Word::Magnifier, &["W-plus", "W-minus"]);
pub(super) static STAGE: [Shortcut; 3] =
    [on(Word::SwapScreens, &["W-S-o"]), on(Word::Stage, &["W-p"]), on(Word::Frozen, &["W-S-p"])];

static WINDOWS: [Shortcut; 10] = [
    on(Word::NextWindow, &["A-Tab"]),
    on(Word::AllWindows, &["W-Tab"]),
    on(Word::Close, &["A-F4"]),
    on(Word::HalfOrQuarter, &["W-Left", "W-Right", "W-Up", "W-Down"]),
    on(Word::FillOrHide, &["W-Up", "W-Down"]),
    on(Word::WindowBeside, &["W-A-Left", "W-A-Right", "W-A-Up", "W-A-Down"]),
    on(Word::Arranged, &["W-t"]),
    on(Word::LetFloat, &["W-f"]),
    on(Word::PutAside, &["W-A-s", "W-s"]),
    on(Word::JustClosed, &["W-z"]),
];
static SPACES: [Shortcut; 5] = [
    on(Word::ToSpace, &["W-1", "W-2", "W-3", "W-4", "W-5", "W-6", "W-7", "W-8", "W-9"]),
    on(Word::ToSpace, &["C-W-Left", "C-W-Right"]),
    on(Word::SendToSpace, &["W-S-1", "W-S-2", "W-S-3", "W-S-4", "W-S-5", "W-S-6", "W-S-7", "W-S-8", "W-S-9"]),
    on(Word::NextScreen, &["W-grave"]),
    on(Word::WindowToScreen, &["W-o"]),
];
static DESKTOP: [Shortcut; 7] = [
    on(Word::StartMenu, &["Super_L"]),
    on(Word::QuickPanel, &["W-a"]),
    on(Word::Settings, &["W-i"]),
    on(Word::Files, &["W-e"]),
    on(Word::Terminal, &["C-A-t"]),
    on(Word::Lock, &["W-l"]),
    on(Word::KeysPage, &["W-slash"]),
];
static TOOLS: [Shortcut; 9] = [
    on(Word::Emoji, &["W-period"]),
    on(Word::ScreenKeys, &["C-W-o"]),
    on(Word::ClipboardKept, &["W-v"]),
    on(Word::FixTyping, &["W-BackSpace"]),
    on(Word::CopyText, &["W-S-t"]),
    on(Word::Screenshot, &["W-S-s", "Print"]),
    on(Word::DrawOnPicture, &["W-S-d"]),
    on(Word::PickColor, &["W-S-c"]),
    on(Word::Record, &["W-S-r"]),
];

/// All of them. A group can have more than one part.
pub(super) static GROUPS: [(Word, &[&[Shortcut]]); 4] = [
    (Word::WindowKeys, &[&WINDOWS]),
    (Word::SpaceKeys, &[&SPACES, &STAGE]),
    (Word::DesktopPage, &[&DESKTOP]),
    (Word::Tools, &[&TOOLS, std::slice::from_ref(&MAGNIFIER)]),
];
/// Behind this group come the programs that the person has given a key.
const OWN: usize = 2;

const HEAD: f32 = 36.0;
const TITLE: f32 = 27.0;
const LINE: f32 = 24.0;
const GAP: f32 = 10.0;
/// Between two columns, and the least width of both with which there are two.
const BETWEEN: f32 = 32.0;
const TWO: f32 = 700.0;
const CAP: f32 = 20.0;

/// What stands on a sheet in place of the names of the compositor.
#[derive(Debug, Eq, PartialEq)]
pub(super) enum Cap {
    Key(String),
    /// Between keys: another way, or all that are between two.
    Sign(&'static str),
}

impl Shortcut {
    pub(super) fn caps(&self) -> Vec<Cap> {
        caps(self.keys)
    }
}

/// Keys that are held together stand side by side, once for all that follow with them.
fn caps(keys: &[&str]) -> Vec<Cap> {
    let parts = |key: &&str| -> (String, String) {
        let (held, last) = key.rsplit_once('-').unwrap_or(("", key));
        (held.to_string(), last.to_string())
    };
    let all: Vec<(String, String)> = keys.iter().map(parts).collect();
    let mut caps = Vec::new();
    for same in all.chunk_by(|one, other| one.0 == other.0) {
        if !caps.is_empty() {
            caps.push(Cap::Sign("/"));
        }
        caps.extend(same[0].0.split('-').filter(|held| !held.is_empty()).map(cap));
        match same {
            // More than there are arrows.
            [first, .., last] if same.len() > 4 => {
                caps.extend([cap(&first.1), Cap::Sign("\u{2013}"), cap(&last.1)]);
            }
            _ => caps.extend(same.iter().map(|(_, last)| cap(last))),
        }
    }
    caps
}

/// What is printed on a key.
fn cap(name: &str) -> Cap {
    Cap::Key(match name {
        "W" | "Super_L" => "Super".to_string(),
        "C" => "Ctrl".to_string(),
        "A" => "Alt".to_string(),
        "S" => "Shift".to_string(),
        "Left" => "\u{2190}".to_string(),
        "Right" => "\u{2192}".to_string(),
        "Up" => "\u{2191}".to_string(),
        "Down" => "\u{2193}".to_string(),
        "BackSpace" => "Backspace".to_string(),
        "period" => ".".to_string(),
        "slash" => "/".to_string(),
        "grave" => "`".to_string(),
        "plus" => "+".to_string(),
        "minus" => "\u{2212}".to_string(),
        _ if name.len() == 1 => name.to_uppercase(),
        _ => name.to_string(),
    })
}

/// A name and its keys.
type Line = (String, Vec<Cap>);

impl Shell {
    pub(super) fn show_sheet(&mut self, ui: &mut Ui) {
        let area = ui.area();
        let color = ui.surface.text();
        let bold = TextStyle::new(17.0).weight(Weight::Bold).max_lines(1);
        let title = rect(area.min.x, area.min.y - 4.0, area.width() - 44.0, 32.0);
        self.write(ui, self.turn(area, title), self.say(Word::KeysPage), bold, color);
        let place = self.turn(area, rect(area.max.x - 34.0, area.min.y - 6.0, 34.0, 34.0));
        let close = spot(ui, "close", place, false);
        ui.painter().icon(place.center(), 18.0, icons::CLOSE, color);
        if close.clicked {
            self.open = None;
        }

        let groups = self.groups_of_keys(ui);
        let list = Rect::from_min_max(vec2(area.min.x, area.min.y + HEAD), area.max);
        // One below the other where there is no room for two.
        let columns: Vec<&[(Word, Vec<Line>)]> =
            if list.width() < TWO { vec![&groups] } else { groups.chunks(2).collect() };
        let high = columns.iter().map(|groups| height(groups)).fold(0.0, f32::max);
        ui.at(Id::new("shortcuts"), list, |ui| {
            let scroll = Scroll::vertical().height(list.height());
            self.scroll_by_key(ui, &scroll, high - list.height());
            scroll.show(ui, |ui| {
                let all = ui.allocate(vec2(ui.available_width(), high));
                // The bar for scrolling stands beside them.
                let room = all.width() - 12.0;
                let wide = (room + BETWEEN) / columns.len() as f32 - BETWEEN;
                for (index, groups) in columns.iter().enumerate() {
                    let left = all.min.x + (wide + BETWEEN) * index as f32;
                    self.show_keys(ui, self.turn(all, rect(left, all.min.y, wide, high)), groups);
                }
            });
        });
    }

    fn scroll_by_key(&self, ui: &mut Ui, scroll: &Scroll, most: f32) {
        let mut by = 0.0;
        while ui.ctx.input.take_key(Key::Up) {
            by -= 3.0 * LINE;
        }
        while ui.ctx.input.take_key(Key::Down) {
            by += 3.0 * LINE;
        }
        if by != 0.0 {
            let wanted = (scroll.offset(ui).y + by).min(most).max(0.0);
            scroll.scroll_to(ui, vec2(0.0, wanted));
        }
    }

    /// The shortcuts of the system, and those that the person has made in the settings.
    fn groups_of_keys(&self, ui: &mut Ui) -> Vec<(Word, Vec<Line>)> {
        let id = Id::new("own-keys");
        let own = ui.ctx.try_get::<Rc<[String; 6]>>(id).unwrap_or_else(|| {
            let own = Rc::new(Hands::read().keys);
            ui.ctx.set(id, own.clone());
            own
        });
        let line = |shortcut: &Shortcut| (self.say(shortcut.word).to_string(), shortcut.caps());
        let mut groups: Vec<(Word, Vec<Line>)> = GROUPS
            .iter()
            .map(|(word, parts)| (*word, parts.iter().flat_map(|part| part.iter()).map(line).collect()))
            .collect();
        for (index, id) in own.iter().enumerate().filter(|(_, id)| !id.is_empty()) {
            groups[OWN].1.push((self.app_name(id), caps(&[&format!("W-F{}", index + 1)])));
        }
        groups
    }

    /// One column of groups.
    fn show_keys(&self, ui: &mut Ui, column: Rect, groups: &[(Word, Vec<Line>)]) {
        let (color, accent) = (ui.surface.text(), ui.ctx.theme.accent);
        let mut top = column.min.y;
        for (word, lines) in groups {
            let title = rect(column.min.x, top, column.width(), TITLE);
            let bold = TextStyle::new(13.0).weight(Weight::Bold).max_lines(1);
            self.write(ui, title, self.say(*word), bold, color);
            ui.painter().line(
                vec2(column.min.x, title.max.y - 2.0),
                vec2(column.max.x, title.max.y - 2.0),
                1.0,
                accent.fade(0.5),
            );
            top = title.max.y;
            for (name, caps) in lines {
                let row = rect(column.min.x, top, column.width(), LINE);
                let free = row.width() - self.show_caps(ui, row, caps) - 12.0;
                let place = self.turn(row, rect(row.min.x, row.min.y, free, LINE));
                let style = fitting(ui, name, free);
                self.write(ui, place, name, style, color);
                top = row.max.y;
            }
            top += GAP;
        }
    }

    /// Draws keys at the end of a row, and returns how much of it they need. They stand in the order in
    /// which they are pressed, in every language.
    pub(super) fn show_caps(&self, ui: &mut Ui, row: Rect, caps: &[Cap]) -> f32 {
        const SPACE: f32 = 4.0;
        let style = TextStyle::new(11.5).weight(Weight::Medium).max_lines(1);
        let wide: Vec<f32> = caps
            .iter()
            .map(|cap| match cap {
                Cap::Key(name) => (width_of(ui, name, &style, 120.0) + 12.0).max(CAP + 2.0),
                Cap::Sign(sign) => width_of(ui, sign, &style, 40.0),
            })
            .collect();
        let all = wide.iter().map(|wide| wide + SPACE).sum::<f32>() - SPACE;
        let place = self.turn(row, rect(row.max.x - all, row.center().y - CAP / 2.0, all, CAP));
        let (ground, edge) = (ui.surface.fill(), ui.surface.separator());
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let mut left = place.min.x;
        for (cap, wide) in caps.iter().zip(wide) {
            let place = rect(left, place.min.y, wide, CAP);
            match cap {
                Cap::Key(name) => {
                    ui.painter().fill(place, 6.0, ground);
                    ui.painter().stroke(place, 6.0, 1.0, edge);
                    write(ui, place, name, style, color, 0.5);
                }
                Cap::Sign(sign) => write(ui, place, sign, style, quiet, 0.5),
            }
            left += wide + SPACE;
        }
        all
    }
}

/// A little smaller where a long word would else lose its end.
fn fitting(ui: &mut Ui, text: &str, free: f32) -> TextStyle {
    let style = TextStyle::new(13.0).max_lines(1);
    let wide = width_of(ui, text, &style, f32::MAX);
    TextStyle::new((13.0 * free / wide.max(1.0)).clamp(10.5, 13.0)).max_lines(1)
}

fn height(groups: &[(Word, Vec<Line>)]) -> f32 {
    groups.iter().map(|(_, lines)| TITLE + LINE * lines.len() as f32 + GAP).sum::<f32>() - GAP
}

#[cfg(test)]
mod tests {
    use super::super::tests::frame;
    use super::*;

    const SETTINGS: &str = include_str!("../../../../image/mkosi.extra/etc/xdg/undora/labwc/rc.xml");

    fn all() -> impl Iterator<Item = &'static Shortcut> {
        GROUPS.iter().flat_map(|(_, parts)| parts.iter()).flat_map(|part| part.iter())
    }

    #[test]
    fn every_shortcut_on_the_sheet_works() {
        for key in all().flat_map(|shortcut| shortcut.keys) {
            let bound = format!("<keybind key=\"{key}\"");
            assert_eq!(SETTINGS.matches(&bound).count(), 1, "{key}");
        }
    }

    #[test]
    fn keys_are_written_as_people_know_them() {
        let text = |keys: &[&str]| {
            let caps = caps(keys).into_iter().map(|cap| match cap {
                Cap::Key(name) => name,
                Cap::Sign(sign) => sign.to_string(),
            });
            caps.collect::<Vec<_>>().join(" ")
        };
        assert_eq!(text(&["Super_L"]), "Super");
        assert_eq!(text(&["C-W-o"]), "Ctrl Super O");
        assert_eq!(text(&["W-plus", "W-minus"]), "Super + \u{2212}");
        assert_eq!(text(&["W-Left", "W-Right", "W-Up", "W-Down"]), "Super ← → ↑ ↓");
        assert_eq!(text(&["W-A-s", "W-s"]), "Super Alt S / Super S");
        assert_eq!(text(&["W-S-s", "Print"]), "Super Shift S / Print");
        assert_eq!(text(&["W-1", "W-2", "W-3", "W-4", "W-5"]), "Super 1 \u{2013} 5");
        // No name of the compositor is left over.
        for cap in all().flat_map(Shortcut::caps) {
            let Cap::Key(name) = cap else { continue };
            assert!(!name.contains(['_', '-']) && !["period", "slash", "grave"].contains(&&*name), "{name}");
        }
    }

    #[test]
    fn everything_is_seen_at_once_on_a_usual_screen() {
        let shell = Shell { language: Language::new(0), screen: (1024, 768), ..Default::default() };
        let (_, high) = shell.size(View::Sheet);
        let room = high as f32 - 2.0 * MARGIN - 48.0 - HEAD;
        let lines = |parts: &[&[Shortcut]]| {
            parts.iter().flat_map(|part| part.iter()).map(|_| (String::new(), Vec::new())).collect()
        };
        let groups: Vec<(Word, Vec<Line>)> =
            GROUPS.iter().map(|(word, parts)| (*word, lines(parts))).collect();
        for column in groups.chunks(2) {
            assert!(height(column) <= room, "{} of {room}", height(column));
        }
    }

    #[test]
    fn the_sheet_is_drawn_in_every_language_and_size() {
        for index in 0..LANGUAGES.len() {
            for screen in [(640, 480), (1024, 768), (3840, 2160)] {
                let mut shell = Shell { language: Language::new(index), screen, ..Default::default() };
                let mut ctx = Context::default();
                ctx.set(Id::new("own-keys"), Rc::new(["foot"; 6].map(str::to_string)));
                let down = vec![alovira::input::Event::Key(Key::Down); 50];
                frame(&mut shell, &mut ctx, View::Sheet, Vec::new());
                frame(&mut shell, &mut ctx, View::Sheet, down);
            }
        }
    }
}
