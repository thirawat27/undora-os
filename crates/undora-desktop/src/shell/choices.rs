//! What a program on the bar or something on the desktop offers after a click with the other button, and
//! which programs are always there.

use super::*;
use crate::desk::{Item, Kind};

pub enum Choices {
    /// Those of a program, above its place on the bar.
    App {
        app: App,
        /// Its windows, or the one that was clicked.
        windows: Vec<u32>,
        /// Where the middle of its place is, from the left.
        middle: f32,
    },
    /// Those of something on the desktop, where the pointer is in the room that the bar leaves.
    Item { item: Item, at: Vec2 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Choice {
    Open,
    Pin,
    Unpin,
    Close,
    OpenIt,
    OpenWith,
    Trust,
    Rename,
    ToTrash,
    EmptyTrash,
    Eject,
    Properties,
}

const WIDTH: f32 = 250.0;
const LINE: f32 = 40.0;

impl Shell {
    pub(super) fn offer(&mut self, app: &App, window: Option<&Window>, middle: f32) {
        let windows = window.iter().map(|window| window.number).collect();
        self.show_these(Choices::App { app: app.clone(), windows, middle });
    }

    pub(super) fn show_these(&mut self, choices: Choices) {
        self.choices = Some(choices);
        self.open = Some(View::Choices);
        self.moved = true;
    }

    fn choices_of(&self, choices: &Choices) -> Vec<(Icon, Word, Choice)> {
        let (app, windows) = match choices {
            Choices::App { app, windows, .. } => (app, windows),
            Choices::Item { item, .. } => return choices_of_item(item, crate::desk::has_trash),
        };
        // A window whose program has no file can only be closed.
        let known = !app.command.is_empty();
        let pinned = self.pins.contains(&app.id);
        let pin = if pinned {
            (icons::PIN, Word::Unpin, Choice::Unpin)
        } else {
            (icons::PIN, Word::Pin, Choice::Pin)
        };
        let all = [
            (known, (icons::WINDOW_PLUS, Word::NewWindow, Choice::Open)),
            (known, pin),
            (!windows.is_empty(), (icons::CLOSE, Word::Close, Choice::Close)),
        ];
        all.into_iter().filter(|(there, _)| *there).map(|(_, choice)| choice).collect()
    }

    pub(super) fn choices_size(&self) -> (f32, f32) {
        let lines = self.choices.as_ref().map_or(0, |choices| self.choices_of(choices).len());
        (WIDTH, 34.0 + LINE * lines as f32 + 16.0)
    }

    /// How far from the left edge the choices stand, so that they are above what was clicked.
    pub fn choices_left(&self) -> i32 {
        let width = WIDTH + 2.0 * MARGIN;
        let left = match &self.choices {
            Some(Choices::App { middle, .. }) => middle - width / 2.0,
            Some(Choices::Item { at, .. }) => at.x - MARGIN,
            None => 0.0,
        };
        left.clamp(0.0, (self.screen.0 as f32 - width).max(0.0)) as i32
    }

    /// The same from above, for something on the desktop. The bar offers next to itself.
    pub fn choices_top(&self) -> Option<i32> {
        let Some(Choices::Item { at, .. }) = &self.choices else { return None };
        let height = self.size(View::Choices).1 as f32;
        Some((at.y - MARGIN).clamp(0.0, (self.icons_room().y - height).max(0.0)) as i32)
    }

    /// Where the choices are on the screen; those of the bar are this far from above.
    pub(super) fn choices_corner(&self, beside: f32) -> Vec2 {
        let above = if self.style.bar_above && !self.style.bar_hides { BAR_ZONE } else { 0.0 };
        vec2(self.choices_left() as f32, self.choices_top().map_or(beside, |top| top as f32 + above))
    }

    pub(super) fn show_choices(&mut self, ui: &mut Ui) {
        let Some(choices) = &self.choices else { return };
        let area = ui.area();
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let name = match choices {
            Choices::App { app, .. } => app.name.clone(),
            Choices::Item { item, .. } => self.name_of_item(item),
        };
        let title = rect(area.min.x + 12.0, area.min.y, area.width() - 24.0, 32.0);
        let bold = TextStyle::new(13.0).weight(Weight::Bold).max_lines(1);
        self.write(ui, title, &name, bold, quiet);
        let mut chosen = None;
        for (index, (icon, word, choice)) in self.choices_of(choices).into_iter().enumerate() {
            let top = area.min.y + 34.0 + LINE * index as f32;
            let place = rect(area.min.x, top, area.width(), LINE - 2.0);
            let r = spot(ui, ("choice", index), place, false);
            self.line(ui, place, icon, self.say(word), color);
            if r.clicked {
                chosen = Some(choice);
            }
        }
        let Some(choice) = chosen else { return };
        self.open = None;
        match self.choices.take() {
            Some(Choices::App { app, windows, .. }) => match choice {
                Choice::Open => self.begin(&app),
                Choice::Pin | Choice::Unpin => self.pin(&app.id, choice == Choice::Pin),
                _ => self.wishes.extend(windows.into_iter().map(Wish::Close)),
            },
            Some(Choices::Item { item, .. }) => self.use_item(&item, choice),
            None => {}
        }
    }

    /// A picture and a word, from the side where the language starts.
    pub(super) fn line(&self, ui: &mut Ui, place: Rect, icon: Icon, text: &str, color: Color) {
        let sign = self.turn(place, rect(place.min.x + 12.0, place.min.y, 18.0, place.height()));
        ui.painter().icon(sign.center(), 18.0, icon, color);
        let text_place = rect(place.min.x + 42.0, place.min.y, place.width() - 50.0, place.height());
        self.write(ui, self.turn(place, text_place), text, TextStyle::new(13.5).max_lines(1), color);
    }

    /// Keeps a program on the bar, or no longer.
    pub(super) fn pin(&mut self, id: &str, on: bool) {
        self.pins.retain(|known| known != id);
        if on {
            self.pins.push(id.to_string());
        }
        let text: String = self.pins.iter().map(|id| format!("{id}\n")).collect();
        keep("bar", &text);
    }
}

/// What can be done with something on the desktop.
fn choices_of_item(item: &Item, has_trash: fn() -> bool) -> Vec<(Icon, Word, Choice)> {
    let open = (icons::OPEN_OUTSIDE, Word::OpenIt, Choice::OpenIt);
    let of_file = [
        (icons::PENCIL, Word::Rename, Choice::Rename),
        (icons::TRASH, Word::ToTrash, Choice::ToTrash),
        (icons::INFO, Word::Properties, Choice::Properties),
    ];
    let mut all = match item.kind {
        Kind::Stranger => vec![(icons::SHIELD, Word::TrustAndOpen, Choice::Trust)],
        Kind::File => vec![open, (icons::APPS, Word::OpenWith, Choice::OpenWith)],
        Kind::Drive => vec![open, (icons::EJECT, Word::Eject, Choice::Eject)],
        Kind::Trash if has_trash() => vec![open, (icons::TRASH, Word::EmptyTrash, Choice::EmptyTrash)],
        _ => vec![open],
    };
    if item.is_file() {
        all.extend(of_file);
    }
    all
}

/// The programs of the bar: those that the person chose, or those of Undora.
pub fn pins() -> Vec<String> {
    read_pins(kept("bar"))
}

fn read_pins(text: Option<String>) -> Vec<String> {
    let Some(text) = text else { return PINNED.map(str::to_string).to_vec() };
    text.lines().map(str::trim).filter(|id| !id.is_empty()).map(str::to_string).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_bar_stays_empty() {
        assert_eq!(read_pins(None), PINNED);
        assert!(read_pins(Some(String::new())).is_empty());
        assert_eq!(read_pins(Some("foot\n\n thunar \n".to_string())), ["foot", "thunar"]);
    }

    #[test]
    fn choices_fit_the_program() {
        let app = |command: &[&str]| {
            let mut app = App::unknown("foot", "Foot", None);
            app.command = command.iter().map(|word| word.to_string()).collect();
            app
        };
        let mut shell = Shell { pins: vec!["foot".to_string()], screen: (800, 600), ..Default::default() };
        let words = |shell: &Shell| -> Vec<Word> {
            let choices = shell.choices.as_ref().unwrap();
            shell.choices_of(choices).into_iter().map(|(_, word, _)| word).collect()
        };
        shell.offer(&app(&["foot"]), None, 10.0);
        assert_eq!(words(&shell), [Word::NewWindow, Word::Unpin]);
        assert_eq!(shell.choices_left(), 0);
        shell.pins.clear();
        shell.offer(&app(&["foot"]), Some(&Window { number: 3, ..Default::default() }), 795.0);
        assert_eq!(words(&shell), [Word::NewWindow, Word::Pin, Word::Close]);
        assert_eq!(shell.choices_left(), 800 - 270);
        shell.offer(&app(&[]), Some(&Window::default()), 400.0);
        assert_eq!(words(&shell), [Word::Close]);
    }

    #[test]
    fn choices_fit_what_is_on_the_desktop() {
        let item = |key: &str, kind: Kind| Item {
            key: key.to_string(),
            name: Some("name".to_string()),
            path: PathBuf::new(),
            kind,
            picture: None,
            since: None,
            wish: None,
        };
        let words = |item: Item, has_trash: fn() -> bool| -> Vec<Word> {
            choices_of_item(&item, has_trash).into_iter().map(|(_, word, _)| word).collect()
        };
        let of_file = [Word::Rename, Word::ToTrash, Word::Properties];
        assert_eq!(words(item("/home", Kind::Home), || true), [Word::OpenIt]);
        assert_eq!(words(item("/trash", Kind::Trash), || false), [Word::OpenIt]);
        assert_eq!(words(item("/trash", Kind::Trash), || true), [Word::OpenIt, Word::EmptyTrash]);
        assert_eq!(words(item("/drive/a", Kind::Drive), || true), [Word::OpenIt, Word::Eject]);
        assert_eq!(words(item("a", Kind::File), || true)[..2], [Word::OpenIt, Word::OpenWith]);
        assert_eq!(words(item("a", Kind::Folder), || true)[1..], of_file);
        // Nothing opens it without saying what that means.
        assert_eq!(words(item("a.desktop", Kind::Stranger), || true)[0], Word::TrustAndOpen);
        assert!(!words(item("a.desktop", Kind::Stranger), || true).contains(&Word::OpenIt));

        // They stay on the screen, wherever the pointer was.
        let mut shell = Shell { screen: (800, 600), ..Default::default() };
        shell.give_icons_room(800, 540);
        for at in [Vec2::ZERO, vec2(400.0, 200.0), vec2(799.0, 539.0)] {
            shell.show_these(Choices::Item { item: item("a", Kind::File), at });
            let (width, height) = shell.size(View::Choices);
            let (left, top) = (shell.choices_left(), shell.choices_top().unwrap());
            assert!(left >= 0 && left + width as i32 <= 800, "{left}");
            assert!(top >= 0 && top + height as i32 <= 540, "{top}");
        }
    }
}
