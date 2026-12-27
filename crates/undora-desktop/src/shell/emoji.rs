//! The emoji, of which one is typed into the window below.

use super::*;
use crate::shell::kept::keep_whole;
use alovira::input::Key;
use std::process::Command;

/// The sign of each group and what is in it: common ones up to Unicode 15, which the font of Debian 13 has.
#[rustfmt::skip]
const GROUPS: [(&str, &str); 9] = [
    (
        "😀",
        "😀 😃 😄 😁 😆 😅 🤣 😂 🙂 🙃 🫠 😉 😊 😇 🥰 😍 🤩 😘 🥲 😋 😛 😜 🤪 🤑 🤗 🤭 \
         🫣 🤫 🤔 🫡 🤐 🤨 😐 😑 😶 🫥 😏 😒 🙄 😬 😌 😔 🤤 😴 😷 🤒 🤕 🤢 🤮 🤧 🥵 🥶 \
         🥴 🤯 🤠 🥳 😎 🤓 🧐 😕 😮 😳 🥺 🥹 😨 😰 😥 😢 😭 😱 😣 😩 😫 🥱 😤 😡 😠 🤬 \
         😈 👿 💀 💩 🤡 👻 🤖 😺 😻",
    ),
    (
        "👋",
        "👋 ✋ 👌 🤌 🤏 ✌️ 🤞 🤟 🤘 🤙 👈 👉 ☝️ 👍 👎 ✊ 👏 🙌 🫶 🤲 🤝 🙏 ✍️ 💅 💪 🧠 \
         👀 👁️ 👶 🧒 👦 👧 🧑 👨 👩 👴 👵 💁 🙋 🙇 🤦 🤷 👮 🎅 🚶 🏃 💃 🕺 👪 👤 👥 👣",
    ),
    (
        "🐶",
        "🐶 🐱 🐭 🐰 🦊 🐻 🐼 🐨 🐯 🦁 🐮 🐷 🐸 🐵 🙈 🐔 🐧 🐦 🦉 🐴 🦄 🐝 🦋 🐌 🐞 🐢 \
         🐍 🐙 🦀 🐠 🐬 🐳 🦈 🐘 🦒 🦘 🐎 🐑 🐕 🐈 🦜 🕊️ 🐇 🐾 🌵 🎄 🌲 🌴 🌱 🍀 🍃 🍁 \
         💐 🌷 🌹 🌺 🌸 🌻 🌞 🌙 🌍 ⭐ 🌟 ✨ ⚡ 🔥 🌈 ☀️ ⛅ ☁️ ⛈️ ❄️ ⛄ 💧 💦 ☔ 🌊",
    ),
    (
        "🍎",
        "🍎 🍐 🍊 🍋 🍌 🍉 🍇 🍓 🍒 🍑 🥭 🍍 🥥 🥝 🍅 🥑 🌽 🥔 🥐 🍞 🥖 🧀 🥚 🍳 🥞 🥩 \
         🍗 🌭 🍔 🍟 🍕 🌮 🥗 🍝 🍜 🍛 🍣 🥟 🍚 🍨 🍦 🧁 🍰 🎂 🍫 🍿 🍩 🍪 🥛 ☕ 🍵 🥤 \
         🧋 🍺 🍻 🥂 🍷 🍸 🍴",
    ),
    (
        "🎮",
        "⚽ 🏀 🏈 ⚾ 🎾 🏐 🏉 🎱 🏓 🏸 ⛳ 🏹 🎣 🥊 🎿 🏋️ 🏄 🏊 🚴 🏆 🥇 🥈 🥉 🎭 🎨 🎬 \
         🎤 🎧 🎹 🥁 🎸 🎻 🎲 🎯 🎮 🧩 🎉 🎊 🎈 🎁 🎀 🎃 🎆",
    ),
    (
        "🚗",
        "🚗 🚕 🚌 🚑 🚒 🚜 🛵 🛺 🚲 🚨 🚄 🚇 ✈️ 🚁 🚀 ⛵ 🚢 ⚓ ⛽ 🚦 🗺️ 🗽 🏰 🎡 🏖️ 🌋 \
         ⛺ 🏠 🏡 🏢 🏥 🏦 🏫 ⛪ 🕌 🌅 🌃",
    ),
    (
        "💡",
        "💡 ⌚ 📱 💻 💾 📷 🎥 📞 📺 ⏰ 🔋 🔦 🗑️ 💸 💰 💳 💎 🔧 🔨 ⚙️ 💣 🔭 💊 💉 🚿 🔑 \
         🛏️ 🧸 🛒 ✉️ 📦 📄 📊 📈 📅 📁 📚 🔗 📎 ✂️ 📌 📍 ✏️ 📝 🔍 🔒 👓 👔 👕 👗 👟 👠 \
         👑 🎓 💍 🎒 ☂️",
    ),
    (
        "💯",
        "❤️ 🧡 💛 💚 💙 💜 🖤 🤍 💔 💕 💖 💯 💢 💥 💫 💬 💤 ✅ ❌ ⭕ 🚫 ⛔ ❓ ❗ ⚠️ ♻️ \
         ✔️ ➕ ➖ ✖️ ©️ ®️ ™️ ⬆️ ➡️ ⬇️ ⬅️ 🔄 🆗 🆕 🆘 ℹ️ 🔴 🟡 🟢 🔵 ⚫ ⚪ ⬛ ⬜ 🔔 🔊 \
         🎵 🎶 ▶️ ⏸️ ♿ ☮️ ☯️ ♈ ♉ ♊ ♋ ♌ ♍ ♎ ♏ ♐ ♑ ♒ ♓",
    ),
    (
        "🏁",
        "🏁 🚩 🏴 🏳️ 🇹🇭 🇦🇺 🇧🇩 🇧🇷 🇨🇦 🇨🇭 🇨🇳 🇩🇪 🇩🇰 🇪🇬 🇪🇸 🇪🇺 🇫🇷 🇬🇧 🇮🇩 🇮🇱 🇮🇳 🇮🇹 🇯🇵 🇰🇭 🇰🇷 🇱🇦 \
         🇲🇲 🇲🇽 🇲🇾 🇳🇱 🇳🇿 🇵🇭 🇵🇰 🇵🇱 🇵🇹 🇷🇺 🇸🇦 🇸🇪 🇸🇬 🇹🇷 🇹🇼 🇺🇦 🇺🇸 🇻🇳 🇿🇦",
    ),
];

const COLUMNS: usize = 8;
const CELL: f32 = 48.0;
const TABS: f32 = 40.0;
/// How many of those that were used last are kept.
const MOST: usize = 24;

/// What the view needs while it is there.
#[derive(Clone)]
struct Picker {
    /// 0 are those that were used last, and then come the groups.
    group: usize,
    /// The one that Enter takes.
    marked: usize,
    recent: Rc<Vec<&'static str>>,
}

impl Picker {
    fn new(recent: Vec<&'static str>) -> Self {
        Self { group: usize::from(recent.is_empty()), marked: 0, recent: Rc::new(recent) }
    }

    fn list(&self) -> Vec<&'static str> {
        match self.group.checked_sub(1) {
            None => self.recent.to_vec(),
            Some(group) => GROUPS[group].1.split_whitespace().collect(),
        }
    }
}

impl Shell {
    pub(super) fn show_emoji(&mut self, ui: &mut Ui) {
        if let Some((emoji, recent)) = self.pick_emoji(ui) {
            self.open = None;
            self.type_emoji(emoji, recent.join(" "));
        }
    }

    /// Draws them. Returns the one that was chosen, and those that were used last with it.
    fn pick_emoji(&self, ui: &mut Ui) -> Option<(&'static str, Vec<&'static str>)> {
        let id = Id::new("emoji-picker");
        let known = ui.ctx.try_get::<Picker>(id);
        let mut picker =
            known.unwrap_or_else(|| Picker::new(read_recent(&kept("emoji").unwrap_or_default())));
        let area = ui.area();
        self.emoji_groups(ui, rect(area.min.x, area.min.y, area.width(), TABS - 4.0), &mut picker);
        let emoji = picker.list();
        let marked = self.marked_by_key(ui, picker.marked, emoji.len());
        let has_moved = marked != picker.marked;
        picker.marked = marked;
        // Enter also presses the button that the Tab key has reached.
        let is_elsewhere = ui.ctx.focus().is_some_and(|focus| ui.ctx.shows_focus(focus));
        let mut chosen = None;
        if !is_elsewhere && ui.ctx.input.take_key(Key::Enter) {
            chosen = emoji.get(marked).copied();
        }
        let list = Rect::from_min_max(vec2(area.min.x, area.min.y + TABS + 8.0), area.max);
        if emoji.is_empty() {
            let quiet = ui.surface.secondary();
            write(ui, list, self.say(Word::Recent), TextStyle::new(13.5).max_lines(1), quiet, 0.5);
        }
        ui.at(Id::new(("emoji-group", picker.group)), list, |ui| {
            ui.spacing = 0.0;
            let scroll = Scroll::vertical().height(list.height());
            if has_moved {
                let (top, now) = (CELL * (marked / COLUMNS) as f32, scroll.offset(ui).y);
                let wanted = now.min(top).max(top + CELL - list.height());
                if wanted != now {
                    scroll.scroll_to(ui, vec2(0.0, wanted));
                }
            }
            scroll.show_rows(ui, CELL, emoji.len().div_ceil(COLUMNS), |ui, rows| {
                let all = ui.allocate(vec2(ui.available_width(), CELL * rows.len() as f32));
                // The bar for scrolling stands beside them.
                let wide = (all.width() - 14.0) / COLUMNS as f32;
                let (color, accent) = (ui.surface.text(), ui.ctx.theme.accent);
                let seen = emoji.iter().enumerate().take(rows.end * COLUMNS).skip(rows.start * COLUMNS);
                for (index, emoji) in seen {
                    let (row, column) = (index / COLUMNS - rows.start, index % COLUMNS);
                    let corner = all.min + vec2(wide * column as f32, CELL * row as f32);
                    let place = self.turn(all, rect(corner.x, corner.y, wide, CELL).shrink(2.0));
                    let r = spot(ui, ("emoji", index), place, index == marked);
                    if index == marked {
                        ui.painter().stroke(place, 12.0, 2.0, accent);
                    }
                    write(ui, place, emoji, TextStyle::new(26.0).max_lines(1), color, 0.5);
                    if r.clicked {
                        chosen = Some(*emoji);
                    }
                }
            });
        });
        let recent = chosen.map(|emoji| used(&picker.recent, emoji));
        ui.ctx.set(id, picker);
        chosen.zip(recent)
    }

    /// The signs of the groups, side by side.
    fn emoji_groups(&self, ui: &mut Ui, row: Rect, picker: &mut Picker) {
        let wide = row.width() / (GROUPS.len() + 1) as f32;
        let (color, tint) = (ui.surface.text(), self.tint());
        for group in 0..=GROUPS.len() {
            let left = row.min.x + wide * group as f32;
            let place = self.turn(row, rect(left + 1.0, row.min.y, wide - 2.0, row.height()));
            let r = spot(ui, ("group", group), place, false);
            if r.clicked {
                (picker.group, picker.marked) = (group, 0);
            }
            if picker.group == group {
                ui.painter().fill(place, 10.0, tint);
            }
            match group.checked_sub(1) {
                None => ui.painter().icon(place.center(), 20.0, icons::HISTORY, color),
                Some(group) => {
                    write(ui, place, GROUPS[group].0, TextStyle::new(19.0).max_lines(1), color, 0.5);
                }
            }
        }
    }

    /// Which one is marked after the arrows that were pressed.
    fn marked_by_key(&self, ui: &mut Ui, mut marked: usize, count: usize) -> usize {
        let (back, on) =
            if self.language.starts_right() { (Key::Right, Key::Left) } else { (Key::Left, Key::Right) };
        for (key, by) in [(back, -1), (on, 1), (Key::Up, -(COLUMNS as isize)), (Key::Down, COLUMNS as isize)]
        {
            while ui.ctx.input.take_key(key) {
                marked = moved(marked, by, count);
                // The keyboard is back in the list.
                ui.ctx.set_focus(None);
            }
        }
        marked
    }

    /// Types one into the window that had the keyboard before, and keeps those that were used last.
    fn type_emoji(&self, emoji: &'static str, recent: String) {
        self.worker.tell("emoji", move || {
            // That window gets the keyboard back first, and the key that has chosen may still be held.
            std::thread::sleep(Duration::from_millis(250));
            match Command::new("wtype").args(["--", emoji]).status() {
                Ok(status) if status.success() => {}
                Ok(status) => eprintln!("{emoji} was not typed: {status}"),
                Err(error) => eprintln!("wtype: {error}"),
            }
            keep_whole("emoji", &recent);
        });
    }
}

/// The place that is `by` further. Above the first row and below the last one there is none.
fn moved(marked: usize, by: isize, count: usize) -> usize {
    let last = count.saturating_sub(1);
    match marked.checked_add_signed(by) {
        Some(next) if next <= last => next,
        // The last row can be shorter than the one above it.
        Some(_) if marked / COLUMNS < last / COLUMNS => last,
        _ => marked,
    }
}

/// Those that were used last, after one was used.
fn used(recent: &[&'static str], emoji: &'static str) -> Vec<&'static str> {
    let others = recent.iter().copied().filter(|other| *other != emoji);
    std::iter::once(emoji).chain(others).take(MOST).collect()
}

/// What is in the file is typed later: only what stands in our list counts.
fn read_recent(text: &str) -> Vec<&'static str> {
    let all = || GROUPS.iter().flat_map(|(_, emoji)| emoji.split_whitespace());
    let mut recent = Vec::new();
    for emoji in text.split_whitespace().filter_map(|word| all().find(|emoji| *emoji == word)) {
        if recent.len() < MOST && !recent.contains(&emoji) {
            recent.push(emoji);
        }
    }
    recent
}

#[cfg(test)]
mod tests {
    use super::*;
    use alovira::context::Viewport;
    use alovira::input::Event;

    /// Shows the emoji once for each key, and returns what was chosen.
    fn pick(shell: &Shell, ctx: &mut Context, keys: &[Key]) -> Option<(&'static str, Vec<&'static str>)> {
        let mut chosen = None;
        for key in keys {
            ctx.run(Viewport::new(vec2(398.0, 408.0), 1.0), 0.0, [Event::Key(*key)], |ctx| {
                // A new view can be laid out twice, and the key counts only once.
                Ui::root(ctx, |ui| chosen = shell.pick_emoji(ui).or(chosen.take()));
            });
        }
        chosen
    }

    fn open(recent: Vec<&'static str>) -> Context {
        let mut ctx = Context::default();
        ctx.set(Id::new("emoji-picker"), Picker::new(recent));
        ctx
    }

    #[test]
    fn every_emoji_is_there_once() {
        let all: Vec<&str> = GROUPS.iter().flat_map(|(_, emoji)| emoji.split_whitespace()).collect();
        assert!((450..600).contains(&all.len()), "{}", all.len());
        for (index, emoji) in all.iter().enumerate() {
            assert!(!all[..index].contains(emoji), "{emoji} is there twice");
            // One sign, with a mark that asks for its color or a second letter of a flag.
            let letters: Vec<char> = emoji.chars().collect();
            let is_flag = letters.iter().all(|c| ('\u{1F1E6}'..='\u{1F1FF}').contains(c));
            assert!(
                letters.len() == 1 && !is_flag || letters.len() == 2 && (is_flag || letters[1] == '\u{FE0F}'),
                "{emoji} is {letters:x?}"
            );
        }
        for (sign, emoji) in GROUPS {
            assert!(emoji.split_whitespace().any(|emoji| emoji == sign), "{sign}");
        }
    }

    #[test]
    fn those_used_last_come_first() {
        let all: Vec<&'static str> = GROUPS[0].1.split_whitespace().take(30).collect();
        let recent = all.iter().fold(Vec::new(), |recent, emoji| used(&recent, emoji));
        assert_eq!((recent.len(), recent[0], recent[MOST - 1]), (MOST, all[29], all[6]));
        assert_eq!(used(&recent, all[10])[..2], [all[10], all[29]]);
        assert_eq!(read_recent(&recent.join(" ")), recent);
        // Only what we know is typed, whatever is in the file.
        assert!(read_recent("").is_empty() && read_recent("rm -rf \0 $(x)\n--").is_empty());
        assert_eq!(read_recent("🔥 x 🔥\n🍕"), ["🔥", "🍕"]);
    }

    #[test]
    fn arrows_stay_in_the_list() {
        assert_eq!([moved(0, -1, 20), moved(0, 1, 20), moved(19, 1, 20)], [0, 1, 19]);
        assert_eq!([moved(3, -8, 20), moved(11, -8, 20), moved(3, 8, 20)], [3, 3, 11]);
        // Below the last one of a row there may be nothing, but the last row can be reached.
        assert_eq!([moved(15, 8, 20), moved(17, 8, 20), moved(0, 8, 0)], [19, 17, 0]);
    }

    #[test]
    fn the_keyboard_chooses_one() {
        let shell = Shell { language: Language::new(0), ..Default::default() };
        let faces: Vec<&str> = GROUPS[0].1.split_whitespace().collect();
        let mut ctx = open(Vec::new());
        assert!(pick(&shell, &mut ctx, &[Key::Right, Key::Down]).is_none());
        let (emoji, recent) = pick(&shell, &mut ctx, &[Key::Enter]).unwrap();
        assert_eq!((emoji, recent), (faces[9], vec![faces[9]]));
        // The list begins with those that were used last, and an empty one has nothing to choose.
        assert_eq!(pick(&shell, &mut open(vec!["🔥"]), &[Key::Enter]).unwrap().0, "🔥");
        let mut empty = open(Vec::new());
        empty.set(Id::new("emoji-picker"), Picker { group: 0, ..Picker::new(Vec::new()) });
        assert!(pick(&shell, &mut empty, &[Key::Down, Key::Enter]).is_none());
        // Languages that are read from the right have the next one at the left.
        let arabic = Shell { language: Language::new(2), ..Default::default() };
        assert_eq!(pick(&arabic, &mut open(Vec::new()), &[Key::Left, Key::Enter]).unwrap().0, faces[1]);
    }

    #[test]
    fn only_what_is_visible_is_drawn() {
        let shell = Shell { language: Language::new(0), ..Default::default() };
        let mut ctx = open(Vec::new());
        // The last row is reached, and the list goes with it.
        assert!(pick(&shell, &mut ctx, &[Key::Down; 40]).is_none());
        let faces: Vec<&str> = GROUPS[0].1.split_whitespace().collect();
        let last_row = (faces.len() - 1) / COLUMNS * COLUMNS;
        assert_eq!(pick(&shell, &mut ctx, &[Key::Enter]).unwrap().0, faces[last_row]);
        assert!(ctx.text.cached_layouts() < 100, "{}", ctx.text.cached_layouts());
    }
}
