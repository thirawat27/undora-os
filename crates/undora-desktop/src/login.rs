//! The login screen: who are you, and the password. greetd asks PAM and starts the session.

use crate::shell::{self, Now, Shell, View};
use crate::words::Word;
use alovira::icons;
use alovira::input::Key;
use alovira::prelude::*;
use serde_json::{Value, json};
use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

/// Someone who may log in.
#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    pub name: String,
    /// The one that people read, if there is one.
    pub full: String,
}

#[derive(Default)]
pub struct Login {
    people: Vec<Person>,
    chosen: usize,
    password: String,
    /// What greetd says, while it checks a password.
    answer: Option<Receiver<Result<(), Failure>>>,
    failure: Option<Failure>,
    /// The name of this computer.
    computer: String,
    /// The name of the keyboard layout that is on, if there is more than one.
    pub layout: Option<String>,
    /// Whether Caps Lock is on.
    pub capitals: bool,
    /// Whether the password can be read.
    is_shown: bool,
    /// The session may start, so this program ends.
    pub done: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Failure {
    Wrong,
    Other(String),
}

/// The account of `undora guest on`. It has no password.
const GUEST: &str = "undora-guest";

/// The face stands on the upper edge of the card, half of it outside.
const FACE: f32 = 46.0;
const PADDING: f32 = 26.0;
/// A row in the list of people, with the gap below it.
const PERSON: f32 = 50.0;

impl Login {
    pub fn new() -> Self {
        let people = people(&std::fs::read_to_string("/etc/passwd").unwrap_or_default());
        let computer = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
        Self { people, computer: computer.trim().to_string(), ..Default::default() }
    }

    fn choose(&mut self, person: usize) {
        self.chosen = person;
        (self.failure, self.password) = (None, String::new());
    }

    fn enter(&mut self) {
        let Some(person) = self.people.get(self.chosen) else { return };
        let (name, password) = (person.name.clone(), std::mem::take(&mut self.password));
        let (sender, answer) = channel();
        (self.answer, self.failure) = (Some(answer), None);
        // PAM waits for some seconds after a wrong password.
        std::thread::spawn(move || sender.send(log_in(&name, &password)));
    }
}

pub fn people(passwd: &str) -> Vec<Person> {
    passwd
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split(':').collect();
            let [name, _, number, _, full, _, shell] = fields[..] else { return None };
            let is_person = (1000..=60_000).contains(&number.parse::<u32>().ok()?);
            if !is_person || shell.ends_with("nologin") || shell.ends_with("false") {
                return None;
            }
            let full = full.split(',').next().filter(|full| !full.is_empty()).unwrap_or(name);
            Some(Person { name: name.to_string(), full: full.to_string() })
        })
        .collect()
}

fn log_in(name: &str, password: &str) -> Result<(), Failure> {
    let path = std::env::var_os("GREETD_SOCK").ok_or_else(|| Failure::Other("greetd does not run".into()))?;
    let mut greetd = UnixStream::connect(path).map_err(|error| Failure::Other(error.to_string()))?;
    let result = talk(&mut greetd, name, password);
    if result.is_err() {
        // The next attempt starts anew.
        _ = ask(&mut greetd, &json!({ "type": "cancel_session" }));
    }
    result
}

fn talk(greetd: &mut (impl Read + Write), name: &str, password: &str) -> Result<(), Failure> {
    let mut password = Some(password);
    let mut answer = ask(greetd, &json!({ "type": "create_session", "username": name }))?;
    while answer["type"] == "auth_message" {
        let response = match answer["auth_message_type"].as_str() {
            Some("secret") => match password.take() {
                Some(password) => Some(password),
                // Such as a second factor, for which there is no field.
                None => return Err(Failure::Other(text(&answer["auth_message"]))),
            },
            Some("info" | "error") => None,
            _ => return Err(Failure::Other(text(&answer["auth_message"]))),
        };
        answer = ask(greetd, &json!({ "type": "post_auth_message_response", "response": response }))?;
    }
    ask(greetd, &json!({ "type": "start_session", "cmd": ["undora-session"], "env": [] })).map(|_| ())
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}

/// One message is its length, in the byte order of the computer, and then JSON.
fn ask(greetd: &mut (impl Read + Write), message: &Value) -> Result<Value, Failure> {
    let mut work = || -> io::Result<Value> {
        let message = message.to_string();
        greetd.write_all(&[&(message.len() as u32).to_ne_bytes(), message.as_bytes()].concat())?;
        let mut length = [0; 4];
        greetd.read_exact(&mut length)?;
        let mut answer = Vec::new();
        greetd.take(u32::from_ne_bytes(length).into()).read_to_end(&mut answer)?;
        Ok(serde_json::from_slice(&answer)?)
    };
    let answer = work().map_err(|error| Failure::Other(error.to_string()))?;
    match (answer["type"].as_str(), answer["error_type"].as_str()) {
        (Some("error"), Some("auth_error")) => Err(Failure::Wrong),
        (Some("error"), _) => Err(Failure::Other(text(&answer["description"]))),
        _ => Ok(answer),
    }
}

impl Shell {
    pub fn log_in(&mut self, ui: &mut Ui) {
        let Some(mut login) = self.login.take() else { return };
        for person in login.people.iter_mut().filter(|person| person.name == GUEST) {
            person.full = self.say(Word::Guest).to_string();
        }
        if let Some(answer) = login.answer.as_ref().and_then(|answer| answer.try_recv().ok()) {
            login.answer = None;
            match answer {
                Ok(()) => login.done = true,
                Err(failure) => login.failure = Some(failure),
            }
        }
        let screen = ui.ctx.screen();
        let several = login.people.len() > 1;
        let height = if several { 182.0 + PERSON * login.people.len().min(4) as f32 } else { 256.0 };
        // The clock is above the card, on the wallpaper, unless the screen is too low for both.
        let above = if several { 150.0 } else { 150.0 + FACE };
        let has_clock = above + height + 24.0 < screen.height();
        let top = (screen.height() - height + if has_clock { above } else { 0.0 }) / 2.0;
        let width = 380.0_f32.min(screen.width() - 32.0);
        // It grows downwards for a message.
        let more = if login.failure.is_some() || login.capitals { 40.0 } else { 0.0 };
        let more = ui.ctx.animate(Id::new("login-more"), more, Motion::SMOOTH);
        let card = rect(screen.center().x - width / 2.0, top, width, height + more);
        if has_clock {
            self.show_time(ui, rect(screen.min.x, top - above, screen.width(), 140.0));
        }
        Panel::new("login", card).corners(26.0).padding(PADDING).show(ui, |ui| self.card_of(&mut login, ui));

        const WAYS: [(Icon, Word, &str); 3] = [
            (icons::MOON, Word::Sleep, "suspend"),
            (icons::REFRESH, Word::Restart, "reboot"),
            (icons::POWER, Word::ShutDown, "poweroff"),
        ];
        const WAY: f32 = 84.0;
        let place = rect(screen.max.x - 3.0 * WAY - 32.0, screen.max.y - 88.0, 3.0 * WAY + 12.0, 68.0);
        let place = self.turn(screen, place);
        Panel::new("ways", place).corners(18.0).padding(6.0).show(ui, |ui| {
            let (area, color) = (ui.area(), ui.surface.text());
            for (index, (icon, name, way)) in WAYS.into_iter().enumerate() {
                let button = rect(area.min.x + WAY * index as f32, area.min.y, WAY, 56.0);
                let button = self.turn(area, button);
                let r = shell::spot(ui, ("way", index), button, false);
                ui.painter().icon(button.center() - vec2(0.0, 9.0), 19.0, icon, color);
                let text = rect(button.min.x + 3.0, button.min.y + 33.0, WAY - 6.0, 18.0);
                shell::write(ui, text, self.say(name), TextStyle::new(11.5).max_lines(1), color, 0.5);
                if r.clicked {
                    shell::run(&["systemctl", way]);
                }
            }
        });
        self.show_facts(&login, ui, screen);
        let wait = if login.answer.is_some() { Duration::from_millis(80) } else { Now::read().rest() };
        ui.ctx.request_repaint_after(wait);
        self.login = Some(login);
    }

    fn card_of(&mut self, login: &mut Login, ui: &mut Ui) {
        let area = ui.area();
        let row = |top: f32, height: f32| rect(area.min.x, area.min.y + top, area.width(), height);
        let mut top = 0.0;
        if login.people.len() > 1 {
            // More than four can be scrolled.
            let list = row(top, PERSON * login.people.len().min(4) as f32);
            self.show_people(login, ui, list);
            top += list.height() + 12.0;
        } else if let Some(person) = login.people.first() {
            self.show_person(person, ui, area);
            top = 92.0;
        }
        let guest = login.people.get(login.chosen).is_some_and(|person| person.name == GUEST);
        let entered = self.password_field(login, ui, row(top, 48.0), guest);
        top += 56.0;
        let clicked = self.enter_button(ui, row(top, 44.0), login.answer.is_some());
        if (entered || clicked) && login.answer.is_none() {
            login.enter();
        }
        top += 54.0;
        let (text, color) = match &login.failure {
            Some(Failure::Other(error)) => (error.clone(), ui.ctx.theme.danger),
            // This is why a password is wrong, if it is.
            _ if login.capitals && !guest => (self.say(Word::CapsLockOn).to_string(), ui.surface.text()),
            Some(Failure::Wrong) => (self.say(Word::WrongPassword).to_string(), ui.ctx.theme.danger),
            None => return,
        };
        shell::write(ui, row(top, 36.0), &text, TextStyle::new(13.0).max_lines(2), color, 0.5);
    }

    /// Everybody who may log in, one below the other.
    fn show_people(&self, login: &mut Login, ui: &mut Ui, list: Rect) {
        let (color, accent, count) = (ui.surface.text(), ui.ctx.theme.accent, login.people.len());
        ui.at(Id::new("people"), list, |ui| {
            let scroll = Scroll::vertical().height(list.height());
            if login.answer.is_none()
                && let Some(next) = next_person(ui, login.chosen, count)
            {
                login.choose(next);
                // As far down as it takes to see the whole row.
                let offset = PERSON * (next + 1) as f32 - list.height();
                scroll.scroll_to(ui, vec2(0.0, offset.max(0.0)));
            }
            scroll.show(ui, |ui| {
                let place = ui.allocate(vec2(ui.available_width(), PERSON * count as f32));
                for index in 0..count {
                    let top = place.min.y + PERSON * index as f32;
                    let row = rect(place.min.x, top, place.width(), PERSON - 4.0);
                    let r = shell::spot(ui, ("person", index), row, false);
                    if index == login.chosen {
                        ui.painter().fill(row, 12.0, self.tint());
                    }
                    let person = &login.people[index];
                    let face = self.turn(row, rect(row.min.x + 8.0, row.min.y + 6.0, 34.0, 34.0));
                    show_face(ui, face, [&person.name, &person.full], accent);
                    let text = rect(row.min.x + 54.0, row.min.y, row.width() - 60.0, row.height());
                    let style = TextStyle::new(14.5).max_lines(1);
                    self.write(ui, self.turn(row, text), &person.full, style, color);
                    if r.clicked && login.answer.is_none() {
                        login.choose(index);
                    }
                }
            });
        });
    }

    /// The only one who may log in, large, with a greeting.
    fn show_person(&self, person: &Person, ui: &mut Ui, area: Rect) {
        let (color, quiet, accent) = (ui.surface.text(), ui.surface.secondary(), ui.ctx.theme.accent);
        // A ring with the colors of the phoenix.
        let center = vec2(area.center().x, area.min.y - PADDING);
        let circle = |radius: f32| Rect::from_center_size(center, Vec2::splat(2.0 * radius));
        ui.painter().shadow(circle(FACE), Corners::Capsule, 16.0, Color::BLACK.fade(0.25));
        let ring = Paint::diagonal(Color::hex(0xFFB347), Color::hex(0x6A57D5));
        ui.painter().fill(circle(FACE), Corners::Capsule, ring);
        ui.painter().fill(circle(FACE - 3.5), Corners::Capsule, Color::WHITE);
        show_face(ui, circle(FACE - 6.0), [&person.name, &person.full], accent);
        let line = |top: f32, height: f32| rect(area.min.x, area.min.y + top, area.width(), height);
        let greeting = self.say(Now::read().greeting());
        shell::write(ui, line(28.0, 22.0), greeting, TextStyle::new(13.5).max_lines(1), quiet, 0.5);
        let bold = TextStyle::new(20.0).weight(Weight::Bold).max_lines(1);
        shell::write(ui, line(49.0, 30.0), &person.full, bold, color, 0.5);
    }

    /// The password, and an eye that shows it. The guest has none. Says whether Enter was pressed.
    fn password_field(&self, login: &mut Login, ui: &mut Ui, row: Rect, guest: bool) -> bool {
        let hint = self.say(if guest { Word::NoPassword } else { Word::Password });
        let mut entered = false;
        let width = row.width() - if guest { 0.0 } else { 50.0 };
        let place = self.turn(row, rect(row.min.x, row.min.y, width, row.height()));
        ui.at(Id::new("field"), place, |ui| {
            let field = TextField::new(hint, &mut login.password)
                .icon(if guest { icons::USER } else { icons::LOCK })
                .width(width);
            let field = if login.is_shown { field } else { field.password() };
            let field = ui.add(field);
            // There is nothing else to type into, also after a click somewhere else.
            if ui.ctx.focus().is_none() {
                ui.ctx.set_focus(Some(field.id));
            }
            entered = field.submitted(ui);
        });
        if !guest {
            let eye = self.turn(row, rect(row.max.x - 42.0, row.min.y - 2.0, 42.0, 42.0));
            let r = shell::spot(ui, "eye", eye, login.is_shown);
            let icon = if login.is_shown { icons::EYE_OFF } else { icons::EYE };
            let quiet = ui.surface.secondary();
            ui.painter().icon(eye.center(), 19.0, icon, quiet);
            if r.clicked {
                login.is_shown = !login.is_shown;
            }
        }
        entered
    }

    /// Says whether it was clicked. While a password is checked, it is `busy`.
    fn enter_button(&self, ui: &mut Ui, place: Rect, busy: bool) -> bool {
        let accent = ui.ctx.theme.accent;
        let r = shell::spot(ui, "enter", place, false);
        let strength = if busy { 0.55 } else { 1.0 };
        if r.hovered && !busy {
            ui.painter().shadow(place, 14.0, 14.0, accent.fade(0.45));
        }
        let light = accent.lerp(Color::WHITE, if r.hovered { 0.24 } else { 0.14 });
        ui.painter().fill(place, 14.0, Paint::vertical(light.fade(strength), accent.fade(strength)));
        let word = self.say(if busy { Word::Checking } else { Word::LogIn });
        shell::write(ui, place, word, TextStyle::new(14.5).weight(Weight::Bold), Color::WHITE, 0.5);
        if !busy {
            let turned = self.language.starts_right();
            let icon = if turned { icons::ARROW_LEFT } else { icons::ARROW_RIGHT };
            // It leans forward when the pointer is there.
            let lean = ui.ctx.animate(r.id.with("lean"), if r.hovered { 4.0 } else { 0.0 }, Motion::SMOOTH);
            let sign = self.turn(place, rect(place.max.x - 40.0 + lean, place.min.y, 24.0, 44.0));
            ui.painter().icon(sign.center(), 18.0, icon, Color::WHITE);
        }
        r.clicked
    }

    /// The time and the date, large and without a card.
    fn show_time(&self, ui: &mut Ui, place: Rect) {
        let now = Now::read();
        let color = if self.dark { Color::WHITE } else { Color::hex(0x2B2154) };
        let line = |top: f32, height: f32| rect(place.min.x, place.min.y + top, place.width(), height);
        let bold = TextStyle::new(84.0).weight(Weight::Bold).max_lines(1);
        shell::write(ui, line(0.0, 98.0), &now.time(self.style.half_days), bold, color, 0.5);
        let style = TextStyle::new(18.0).weight(Weight::Bold).max_lines(1);
        shell::write(
            ui,
            line(98.0, 28.0),
            &now.date(&self.style.date, &self.language),
            style,
            color.fade(0.8),
            0.5,
        );
    }

    /// Which letters the keys type, because a password in the wrong layout is the usual mistake, how
    /// full the battery is, and which computer this is.
    fn show_facts(&mut self, login: &Login, ui: &mut Ui, screen: Rect) {
        let style = TextStyle::new(12.5).max_lines(1);
        let battery = self.look_at_battery();
        let mut facts = Vec::new();
        if !login.computer.is_empty() {
            facts.push((Some(icons::DISPLAY), login.computer.clone()));
        }
        if let Some(layout) = &login.layout {
            facts.push((Some(icons::KEYBOARD), layout.clone()));
        }
        if let Some((level, _)) = battery {
            facts.push((None, format!("{level}%")));
        }
        if facts.is_empty() {
            return;
        }
        const SIGN: f32 = 28.0;
        const GAP: f32 = 18.0;
        let widths: Vec<f32> =
            facts.iter().map(|(_, text)| shell::width_of(ui, text, &style, 150.0) + 1.0).collect();
        let all = widths.iter().map(|width| SIGN + width + GAP).sum::<f32>() - GAP;
        let place = rect(screen.min.x + 20.0, screen.max.y - 64.0, all + 32.0, 44.0);
        // On a narrow screen the buttons at the other side need the room.
        if place.max.x > screen.max.x - 300.0 {
            return;
        }
        Panel::new("facts", self.turn(screen, place)).corners(18.0).padding(0.0).show(ui, |ui| {
            let (area, color) = (ui.area(), ui.surface.text());
            let mut left = area.min.x + 16.0;
            for ((icon, text), width) in facts.into_iter().zip(widths) {
                let sign = self.turn(area, rect(left, area.min.y, 20.0, area.height()));
                match (icon, battery) {
                    (Some(icon), _) => ui.painter().icon(sign.center(), 17.0, icon, color),
                    (None, Some((level, charging))) => shell::show_battery(ui, sign, level, charging),
                    _ => {}
                }
                let words = self.turn(area, rect(left + SIGN, area.min.y, width, area.height()));
                let side = if self.language.starts_right() { 1.0 } else { 0.0 };
                shell::write(ui, words, &text, style, color, side);
                left += SIGN + width + GAP;
            }
        });
    }
}

/// Whom the arrows up and down have reached, if one was pressed.
fn next_person(ui: &mut Ui, chosen: usize, count: usize) -> Option<usize> {
    let mut next = chosen;
    while ui.ctx.input.take_key(Key::Up) {
        next = next.saturating_sub(1);
    }
    while ui.ctx.input.take_key(Key::Down) {
        next = (next + 1).min(count - 1);
    }
    (next != chosen).then_some(next)
}

/// The picture that somebody has chosen, as every desktop finds it.
pub fn face_of(name: &str) -> Option<PathBuf> {
    let path = Path::new("/var/lib/AccountsService/icons").join(name);
    path.is_file().then_some(path)
}

/// The picture of somebody with this name for the login, or the first letter of the one that people read.
pub fn show_face(ui: &mut Ui, place: Rect, [name, full]: [&str; 2], accent: Color) {
    if let Some(path) = face_of(name)
        && let Some(picture) = shell::picture(ui, &path)
    {
        ui.painter().image(place, place.width() / 2.0, picture);
        return;
    }
    ui.painter().fill(place, Corners::Capsule, accent);
    let first: String = full.chars().take(1).flat_map(char::to_uppercase).collect();
    let style = TextStyle::new(place.height() * 0.45).weight(Weight::Bold);
    shell::write(ui, place, &first, style, Color::WHITE, 0.5);
}

/// Shows the login on the whole screen, until the session may start.
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut shell = Shell::before_login();
    shell.login = Some(Login::new());
    shell.open = Some(View::Login);
    crate::wayland::run(shell)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_people_can_be_chosen() {
        let passwd = "root:x:0:0:root:/root:/bin/bash\nsomchai:x:1000:1000:Somchai Jaidee,,,:/home/somchai:/bin/bash\n\
                      a:x:1001:1001::/home/a:/bin/sh\nb:x:1002:1002::/:/usr/sbin/nologin\nnobody:x:65534:65534::/:/bin/sh\n";
        let person = |name: &str, full: &str| Person { name: name.into(), full: full.into() };
        assert_eq!(people(passwd), [person("somchai", "Somchai Jaidee"), person("a", "a")]);
    }

    /// Answers like greetd, and keeps what it was asked.
    struct Greetd {
        answers: Vec<Value>,
        asked: Vec<u8>,
        left: Vec<u8>,
    }

    impl Write for Greetd {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.asked.extend(bytes);
            let answer = self.answers.remove(0).to_string();
            self.left = [&(answer.len() as u32).to_ne_bytes(), answer.as_bytes()].concat();
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Read for Greetd {
        fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
            let count = bytes.len().min(self.left.len());
            bytes[..count].copy_from_slice(&self.left.drain(..count).collect::<Vec<_>>());
            Ok(count)
        }
    }

    #[test]
    fn a_password_is_checked_before_the_session_starts() {
        let secret =
            json!({ "type": "auth_message", "auth_message_type": "secret", "auth_message": "Password:" });
        let good = json!({ "type": "success" });
        let wrong = json!({ "type": "error", "error_type": "auth_error", "description": "" });
        let try_with = |answers: Vec<Value>| {
            let mut greetd = Greetd { answers, asked: Vec::new(), left: Vec::new() };
            let result = talk(&mut greetd, "a", "\"ก");
            (result, String::from_utf8_lossy(&greetd.asked).into_owned())
        };
        let (result, asked) = try_with(vec![secret.clone(), good.clone(), good.clone()]);
        assert!(
            result.is_ok() && asked.contains("\"response\":\"\\\"ก\"") && asked.contains("undora-session")
        );
        let (result, asked) = try_with(vec![secret.clone(), wrong]);
        assert!(result == Err(Failure::Wrong) && !asked.contains("start_session"));
        let (result, asked) = try_with(vec![secret.clone(), secret]);
        assert!(result == Err(Failure::Other("Password:".into())) && !asked.contains("start_session"));
        assert!(try_with(vec![good.clone(), good]).0.is_ok());
    }
}
