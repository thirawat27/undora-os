//! How the rows of a page look, and what a click on them does.

use super::*;

/// For what opens a kind of file, in the order of `system::KINDS`.
const PICTURES_OF_OPENERS: [&str; 7] =
    ["browser", "mail", "file-picture", "file-video", "file-sound", "file-text", "file-pdf"];

const ROW: f32 = 52.0;

const NOTE: f32 = 40.0;

pub(super) const GAP: f32 = 12.0;

impl Shell {
    pub(super) fn show_page(&mut self, ui: &mut Ui) {
        let cards = self.cards();
        let width = ui.available_width();
        let heights = |card: &Card| card.rows.iter().map(|row| row_height(row, width)).sum::<f32>();
        let all = |card: &Card| heights(card) + if card.note.is_some() { NOTE } else { 0.0 } + GAP;
        let area = ui.allocate(vec2(width, cards.iter().map(all).sum()));
        // The bar for scrolling stands beside them.
        let area = rect(area.min.x, area.min.y, area.width() - 10.0, area.height());
        let mut top = area.min.y;
        for (number, card) in cards.into_iter().enumerate() {
            let height = heights(&card);
            let ground = rect(area.min.x, top, area.width(), height);
            if !matches!(card.rows[..], [] | [Row::Looks | Row::Logo | Row::DatePreview | Row::Forms(_)]) {
                let color = ui.surface.fill().fade(0.5);
                ui.painter().fill(ground, 14.0, color);
            }
            for (index, row) in card.rows.into_iter().enumerate() {
                let place = rect(area.min.x, top, area.width(), row_height(&row, width));
                if index > 0 {
                    let line = ui.surface.separator();
                    ui.painter().line(
                        vec2(place.min.x + 16.0, top),
                        vec2(place.max.x - 16.0, top),
                        1.0,
                        line,
                    );
                }
                self.show_row(ui, place, (number, index), row);
                top = place.max.y;
            }
            if let Some(note) = card.note {
                let place = rect(area.min.x + 16.0, top + 2.0, area.width() - 32.0, NOTE - 2.0);
                let quiet = ui.surface.secondary();
                self.write(ui, place, self.say(note), TextStyle::new(12.0).max_lines(2), quiet);
                top += NOTE;
            }
            top += GAP;
        }
    }

    fn show_row(&mut self, ui: &mut Ui, place: Rect, number: (usize, usize), row: Row) {
        match row {
            Row::Looks => self.looks(ui, place),
            Row::Papers => self.papers(ui, place),
            Row::Colors(word, colors, now, act) => self.colors(ui, place, word, &colors, now, act),
            Row::Screens => self.show_screens(ui, place),
            Row::DatePreview => self.date_preview(ui, place),
            Row::More => self.more(ui, place),
            Row::Below(page) => self.below(ui, place, number, page),
            Row::Forms(act) => self.forms(ui, place, act),
            Row::Logo => self.logo(ui, place),
            Row::Switch(word, on, act) => {
                if self.switch(ui, place, word, on) {
                    self.act(act, 0);
                }
            }
            Row::Pick(word, choices, act) => {
                let end = self.name_of(ui, place, self.say(word));
                if let Some(index) = self.one_of(ui, end, number, &choices) {
                    self.act(act, index);
                }
            }
            Row::Slide(word, value, text, act) => {
                if let Some(value) = self.show_slider(ui, place, number, (word, value, &text)) {
                    self.slide(act, value);
                }
            }
            Row::List(name, now, act) => self.show_way(ui, place, number, (&name, &now, act)),
            Row::Ask(word, now, act) => {
                let r = spot(ui, ("ask", number), place, false);
                let end = self.name_of(ui, place, self.say(word));
                self.state_and_arrow(ui, place, end, &now);
                if r.clicked {
                    self.act(act, 0);
                }
            }
            Row::Door(door) => self.door(ui, place, door),
            Row::Fact(name, fact) => {
                let end = self.name_of(ui, place, &name);
                self.state_of(ui, end, &fact);
            }
            Row::Keys(shortcut) => {
                let end = self.name_of(ui, place, self.say(shortcut.word));
                self.show_caps(ui, end, &shortcut.caps());
            }
            Row::Level(word, part, text) => self.how_full(ui, place, word, part, &text),
            Row::Keep(seconds) => self.ask_to_keep(ui, place, number, seconds),
        }
    }

    /// The way to a page below this one.
    fn below(&mut self, ui: &mut Ui, row: Rect, number: (usize, usize), page: Page) {
        let r = spot(ui, ("below", number), row, false);
        let mut all = SECTIONS.iter().flat_map(|(_, pages)| pages.iter());
        let Some((_, drawing, word)) = all.find(|(known, ..)| *known == page) else { return };
        show_drawing(ui, self.sign_of(row), drawing);
        let text = rect(row.min.x + 58.0, row.min.y, row.width() * 0.6, row.height());
        let (style, color) = (TextStyle::new(13.5).max_lines(1), ui.surface.text());
        self.write(ui, self.turn(row, text), self.say(*word), style, color);
        self.arrow(ui, row);
        if r.clicked {
            self.turn_to(page);
        }
    }

    fn logo(&self, ui: &mut Ui, row: Rect) {
        let color = ui.surface.text();
        let logo = self.turn(row, rect(row.min.x, row.min.y, 64.0, 64.0));
        if let Some(picture) = picture(ui, Path::new("/usr/share/undora/logo/undora-128.png")) {
            ui.painter().image(logo, 0.0, picture);
        }
        // On another Debian there is only the desktop of Undora OS.
        let names = if self.whole { ["Undora OS", "Plumora"] } else { ["Plumora", "Undora OS"] };
        let line = |top: f32, height: f32| {
            self.turn(row, rect(row.min.x + 80.0, row.min.y + top, row.width() - 80.0, height))
        };
        let bold = TextStyle::new(20.0).weight(Weight::Bold).max_lines(1);
        let first = format!("{} {}", names[0], env!("CARGO_PKG_VERSION"));
        self.write(ui, line(6.0, 28.0), &first, bold, color);
        let quiet = ui.surface.secondary();
        self.write(ui, line(36.0, 22.0), names[1], TextStyle::new(14.0).max_lines(1), quiet);
    }

    /// How far something is, with a text that says what that means. Returns where the hand has put it.
    fn show_slider(
        &self,
        ui: &mut Ui,
        row: Rect,
        number: (usize, usize),
        (word, value, text): (Word, f32, &str),
    ) -> Option<f32> {
        let end = self.name_of(ui, row, self.say(word));
        let state = self.turn(end, rect(end.max.x - 64.0, end.min.y, 64.0, end.height()));
        self.state_of(ui, state, text);
        let before = value.clamp(0.0, 1.0);
        let (mut now, label) = (before, self.say(word));
        let slider = self.turn(end, rect(end.min.x, end.min.y, end.width() - 74.0, end.height()));
        ui.at(Id::new(("slide", number)), slider, |ui| ui.add(Slider::new(label, &mut now, 0.0..=1.0)));
        (now != before).then_some(now)
    }

    /// The way to a list, with what is chosen in it.
    fn show_way(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        number: (usize, usize),
        (name, now, act): (&str, &str, Act),
    ) {
        let r = spot(ui, ("list", number), row, false);
        // What has a picture of its own shows it before its name.
        let drawing = match act {
            Act::Opener(kind) => PICTURES_OF_OPENERS.get(kind).copied(),
            Act::Startup => Some("startup"),
            _ => None,
        };
        let end = if let Some(drawing) = drawing {
            show_drawing(ui, self.sign_of(row), drawing);
            let rest = rect(row.min.x + 42.0, row.min.y, row.width() - 42.0, row.height());
            self.name_of(ui, self.turn(row, rest), name)
        } else {
            self.name_of(ui, row, name)
        };
        self.state_and_arrow(ui, row, end, now);
        if r.clicked {
            self.settings.list = Some(act);
            self.settings.has_parts = false;
        }
    }

    fn how_full(&self, ui: &mut Ui, row: Rect, word: Word, part: f32, text: &str) {
        let end = self.name_of(ui, row, self.say(word));
        let state = self.turn(end, rect(end.max.x - 130.0, end.min.y, 130.0, end.height()));
        self.state_of(ui, state, text);
        let bar = self.turn(end, rect(end.min.x, end.center().y - 4.0, end.width() - 142.0, 8.0));
        let (ground, accent) = (ui.surface.strong_fill(), ui.ctx.theme.accent);
        ui.painter().fill(bar, 4.0, ground);
        let full = rect(bar.min.x, bar.min.y, (bar.width() * part.clamp(0.0, 1.0)).max(8.0), 8.0);
        ui.painter().fill(self.turn(bar, full), 4.0, accent);
    }

    /// Whether the new picture of the screen is good, for so many seconds.
    fn ask_to_keep(&mut self, ui: &mut Ui, row: Rect, number: (usize, usize), seconds: u64) {
        let text = format!("{} ({seconds})", self.say(Word::KeepScreen));
        let place = rect(row.min.x + 16.0, row.min.y, row.width() - 260.0, row.height());
        let (style, color) = (TextStyle::new(13.5).max_lines(2), ui.surface.text());
        self.write(ui, self.turn(row, place), &text, style, color);
        let end = self.turn(row, rect(row.max.x - 230.0, row.min.y + 10.0, 216.0, ROW - 20.0));
        let words = [(self.name(Word::Keep), true), (self.name(Word::Undo), false)];
        match self.one_of(ui, end, number, &words) {
            Some(0) => {
                self.settings.before = None;
                system::keep_screens(&self.settings.screens);
            }
            Some(_) => self.undo_screens(),
            None => {}
        }
    }

    /// Where the picture of a row stands.
    fn sign_of(&self, row: Rect) -> Rect {
        self.turn(row, rect(row.min.x + 14.0, row.min.y + 11.0, 30.0, 30.0))
    }

    /// Writes the name of a row, and returns the room at its end.
    pub(super) fn name_of(&self, ui: &mut Ui, row: Rect, name: &str) -> Rect {
        let color = ui.surface.text();
        let half = row.width() * 0.4;
        let text = self.turn(row, rect(row.min.x + 16.0, row.min.y, half - 20.0, row.height()));
        self.write(ui, text, name, TextStyle::new(13.5).max_lines(2), color);
        self.turn(
            row,
            rect(row.min.x + half, row.min.y + 10.0, row.width() - half - 14.0, row.height() - 20.0),
        )
    }

    /// What is so, at the end of a row.
    pub(super) fn state_of(&self, ui: &mut Ui, place: Rect, text: &str) {
        let quiet = ui.surface.secondary();
        let side = if self.language.starts_right() { 0.0 } else { 1.0 };
        write(ui, place, text, TextStyle::new(13.0).max_lines(1), quiet, side);
    }

    /// What is so, in the room behind the name of a row that leads somewhere.
    fn state_and_arrow(&self, ui: &mut Ui, row: Rect, end: Rect, text: &str) {
        let state = rect(end.min.x, end.min.y, end.width() - 26.0, end.height());
        self.state_of(ui, self.turn(end, state), text);
        self.arrow(ui, row);
    }

    fn arrow(&self, ui: &mut Ui, row: Rect) {
        let color = ui.surface.text();
        let sign = self.turn(row, rect(row.max.x - 38.0, row.min.y, 24.0, row.height())).center();
        let way = if self.language.starts_right() { icons::CHEVRON_LEFT } else { icons::CHEVRON_RIGHT };
        ui.painter().icon(sign, 16.0, way, color);
    }

    fn switch(&self, ui: &mut Ui, row: Rect, word: Word, on: bool) -> bool {
        let r = spot(ui, ("switch", word as usize), row, false);
        let color = ui.surface.text();
        let text = self.turn(row, rect(row.min.x + 16.0, row.min.y, row.width() - 90.0, row.height()));
        self.write(ui, text, self.say(word), TextStyle::new(13.5).max_lines(2), color);
        let place = self.turn(row, rect(row.max.x - 58.0, row.center().y - 12.0, 44.0, 24.0));
        self.show_switch(ui, r.id, place, on);
        r.clicked
    }

    pub(super) fn show_switch(&self, ui: &mut Ui, id: Id, place: Rect, on: bool) {
        let ground = if on { ui.ctx.theme.accent } else { ui.surface.secondary().fade(0.5) };
        ui.painter().fill(place, 12.0, ground);
        let along = ui.ctx.animate(id.with("along"), if on { 1.0 } else { 0.0 }, Motion::SMOOTH);
        let knob = self.turn(place, rect(place.min.x + 3.0 + 20.0 * along, place.min.y + 3.0, 18.0, 18.0));
        ui.painter().fill(knob, 9.0, Color::WHITE);
    }

    /// Buttons side by side, of which one is on. Returns the one that was clicked.
    fn one_of(
        &self,
        ui: &mut Ui,
        place: Rect,
        name: impl std::hash::Hash + Copy,
        choices: &[(String, bool)],
    ) -> Option<usize> {
        let width = (place.width() + 6.0) / choices.len().max(1) as f32 - 6.0;
        let mut clicked = None;
        for (index, (text, on)) in choices.iter().enumerate() {
            let x = place.min.x + (width + 6.0) * index as f32;
            let place = self.turn(place, rect(x, place.min.y, width, place.height()));
            let (r, ink) = tile(ui, ("one of", name, index), place, *on);
            // A sign alone is drawn larger than a word.
            let size = if text.chars().count() == 1 { 20.0 } else { 12.5 };
            write(ui, place.shrink(3.0), text, TextStyle::new(size).max_lines(1), ink, 0.5);
            if r.clicked {
                clicked = Some(index);
            }
        }
        clicked
    }

    fn more(&mut self, ui: &mut Ui, row: Rect) {
        let r = spot(ui, "more", row, false);
        let accent = ui.ctx.theme.accent;
        let is_date = self.settings.list.is_some();
        let word = if is_date { Word::OwnForm } else { Word::More };
        let bold = TextStyle::new(13.5).weight(Weight::Bold).max_lines(1);
        let text = rect(row.min.x + 16.0, row.min.y, row.width() - 70.0, row.height());
        self.write(ui, self.turn(row, text), self.say(word), bold, accent);
        let way = if self.shows_all() { icons::CHEVRON_UP } else { icons::CHEVRON_DOWN };
        let sign = self.turn(row, rect(row.max.x - 38.0, row.min.y, 24.0, row.height())).center();
        ui.painter().icon(sign, 16.0, way, accent);
        if r.clicked {
            let own = &mut self.settings;
            let open = if own.list.is_some() { &mut own.has_parts } else { &mut own.is_open };
            *open = !*open;
        }
    }

    /// The way to a program that changes the rest.
    fn door(&mut self, ui: &mut Ui, row: Rect, door: usize) {
        let (drawing, word, command) = PAGES[door];
        let color = ui.surface.text();
        let r = spot(ui, ("door", door), row, false);
        show_drawing(ui, self.sign_of(row), drawing);
        let text = self.turn(row, rect(row.min.x + 58.0, row.min.y, row.width() * 0.5, row.height()));
        self.write(ui, text, self.say(word), TextStyle::new(13.5).max_lines(1), color);
        let state = match word {
            Word::Network => Some(if self.network.is_some() { Word::Connected } else { Word::NotConnected }),
            Word::Bluetooth => Some(match self.bluetooth {
                Some(true) => Word::On,
                Some(false) => Word::Off,
                None => Word::Missing,
            }),
            _ => None,
        };
        if word == Word::MadeBy {
            let end = self.turn(row, rect(row.max.x - 220.0, row.min.y, 176.0, row.height()));
            self.state_of(ui, end, "Thirawat27");
        }
        if let Some(state) = state {
            let end = self.turn(row, rect(row.max.x - 220.0, row.min.y, 176.0, row.height()));
            self.state_of(ui, end, self.say(state));
        }
        self.arrow(ui, row);
        if r.clicked {
            self.open = None;
            run(command);
        }
    }
}

fn row_height(row: &Row, width: f32) -> f32 {
    match row {
        Row::Looks => (width - 18.0) / 2.0 * 9.0 / 16.0 + 40.0,
        Row::Papers => {
            let lines = (PAPERS.len() + 1).div_ceil(IN_A_ROW) as f32;
            24.0 + lines * (paper_size(width).y + BETWEEN) - BETWEEN
        }
        Row::Screens => 170.0,
        Row::DatePreview => Shell::PREVIEW,
        Row::Forms(_) => Shell::height_of_forms(),
        Row::Logo => 68.0,
        _ => ROW,
    }
}
