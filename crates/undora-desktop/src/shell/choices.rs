//! What a program on the bar offers after a click with the other button, and which programs are
//! always there.

use super::*;

/// The choices of a program, above its place on the bar.
pub struct Choices {
    app: App,
    /// Its windows, or the one that was clicked.
    windows: Vec<u32>,
    /// Where the middle of its place is, from the left.
    middle: f32,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Choice {
    Open,
    Pin,
    Unpin,
    Close,
}

const WIDTH: f32 = 250.0;
const LINE: f32 = 40.0;

impl Shell {
    pub(super) fn offer(&mut self, app: &App, window: Option<&Window>, middle: f32) {
        let windows = window.iter().map(|window| window.number).collect();
        self.choices = Some(Choices { app: app.clone(), windows, middle });
        self.open = Some(View::Choices);
        self.moved = true;
    }

    fn choices_of(&self, choices: &Choices) -> Vec<(Icon, Word, Choice)> {
        // A window whose program has no file can only be closed.
        let known = !choices.app.command.is_empty();
        let pinned = self.pins.contains(&choices.app.id);
        let pin = if pinned {
            (icons::PIN, Word::Unpin, Choice::Unpin)
        } else {
            (icons::PIN, Word::Pin, Choice::Pin)
        };
        let all = [
            (known, (icons::WINDOW_PLUS, Word::NewWindow, Choice::Open)),
            (known, pin),
            (!choices.windows.is_empty(), (icons::CLOSE, Word::Close, Choice::Close)),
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
        let middle = self.choices.as_ref().map_or(0.0, |choices| choices.middle);
        (middle - width / 2.0).clamp(0.0, (self.screen.0 as f32 - width).max(0.0)) as i32
    }

    pub(super) fn show_choices(&mut self, ui: &mut Ui) {
        let Some(choices) = &self.choices else { return };
        let area = ui.area();
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let title = rect(area.min.x + 12.0, area.min.y, area.width() - 24.0, 32.0);
        let bold = TextStyle::new(13.0).weight(Weight::Bold).max_lines(1);
        self.write(ui, title, &choices.app.name, bold, quiet);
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
        let (app, windows) = (choices.app.clone(), choices.windows.clone());
        self.open = None;
        match choice {
            Choice::Open => self.begin(&app),
            Choice::Pin | Choice::Unpin => self.pin(&app.id, choice == Choice::Pin),
            Choice::Close => self.wishes.extend(windows.into_iter().map(Wish::Close)),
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
}
