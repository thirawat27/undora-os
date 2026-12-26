//! The login screen: who are you, and the password. greetd asks PAM and starts the session.

use crate::shell::{self, Now, Shell, View};
use crate::words::Word;
use alovira::icons;
use alovira::prelude::*;
use serde_json::{Value, json};
use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

/// Someone who may log in.
#[derive(Clone, Debug, PartialEq)]
struct Person {
    name: String,
    /// The one that people read, if there is one.
    full: String,
}

#[derive(Default)]
pub struct Login {
    people: Vec<Person>,
    chosen: usize,
    password: String,
    /// What greetd says, while it checks a password.
    answer: Option<Receiver<Result<(), Failure>>>,
    failure: Option<Failure>,
    /// The name of the keyboard layout that is on, if there is more than one.
    pub layout: Option<String>,
    /// The session may start, so this program ends.
    pub done: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Failure {
    Wrong,
    Other(String),
}

impl Login {
    pub fn new() -> Self {
        let people = people(&std::fs::read_to_string("/etc/passwd").unwrap_or_default());
        Self { people, ..Default::default() }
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

fn people(passwd: &str) -> Vec<Person> {
    passwd
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split(':').collect();
            let [name, _, number, _, full, _, shell] = fields[..] else { return None };
            let is_person = (1000..60_000).contains(&number.parse::<u32>().ok()?);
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
        if let Some(answer) = login.answer.as_ref().and_then(|answer| answer.try_recv().ok()) {
            login.answer = None;
            match answer {
                Ok(()) => login.done = true,
                Err(failure) => login.failure = Some(failure),
            }
        }
        let screen = ui.ctx.screen();
        let rows = if login.people.len() > 1 { login.people.len().min(4) as f32 } else { 0.0 };
        let size = vec2(
            380.0_f32.min(screen.width() - 32.0),
            452.0 + 50.0 * rows - if rows > 0.0 { 96.0 } else { 0.0 },
        );
        let card = Rect::from_center_size(screen.center(), size.min(screen.size() - Vec2::splat(20.0)));
        Panel::new("login", card).corners(20.0).padding(28.0).show(ui, |ui| self.card_of(&mut login, ui));

        const WAYS: [(Icon, &str); 3] =
            [(icons::MOON, "suspend"), (icons::REFRESH, "reboot"), (icons::POWER, "poweroff")];
        let place = rect(screen.max.x - 170.0, screen.max.y - 76.0, 150.0, 56.0);
        let place = self.turn(screen, place);
        Panel::new("ways", place).corners(16.0).padding(6.0).show(ui, |ui| {
            let (area, color) = (ui.area(), ui.surface.text());
            for (index, (icon, way)) in WAYS.into_iter().enumerate() {
                let button = rect(area.min.x + 47.0 * index as f32, area.min.y, 44.0, 44.0);
                let r = shell::spot(ui, ("way", index), button, false);
                ui.painter().icon(button.center(), 19.0, icon, color);
                if r.clicked {
                    shell::run(&["systemctl", way]);
                }
            }
        });
        let wait = if login.answer.is_some() { Duration::from_millis(80) } else { Now::read().rest() };
        ui.ctx.request_repaint_after(wait);
        self.login = Some(login);
    }

    fn card_of(&mut self, login: &mut Login, ui: &mut Ui) {
        let area = ui.area();
        let (color, quiet, accent) = (ui.surface.text(), ui.surface.secondary(), ui.ctx.theme.accent);
        let row = |top: f32, height: f32| rect(area.min.x, area.min.y + top, area.width(), height);
        let now = Now::read();
        shell::write(ui, row(0.0, 60.0), &now.time(), TextStyle::new(46.0).weight(Weight::Bold), color, 0.5);
        let date = now.date(&self.language);
        shell::write(ui, row(60.0, 24.0), &date, TextStyle::new(14.5), quiet, 0.5);

        let mut top = 104.0;
        let count = login.people.len();
        if count > 1 {
            // One row for each of them; more than four can be scrolled.
            let list = row(top, 50.0 * count.min(4) as f32);
            ui.at(Id::new("people"), list, |ui| {
                Scroll::vertical().height(list.height()).show(ui, |ui| {
                    let place = ui.allocate(vec2(ui.available_width(), 50.0 * count as f32));
                    for index in 0..count {
                        let top = place.min.y + 50.0 * index as f32;
                        let row = rect(place.min.x, top, place.width(), 46.0);
                        let r = shell::spot(ui, ("person", index), row, false);
                        if index == login.chosen {
                            ui.painter().fill(row, 12.0, crate::look::tint(self.dark));
                        }
                        let person = login.people[index].clone();
                        let face = self.turn(row, rect(row.min.x + 8.0, row.min.y + 6.0, 34.0, 34.0));
                        show_face(ui, face, &person, accent);
                        let text = rect(row.min.x + 54.0, row.min.y, row.width() - 60.0, 46.0);
                        let style = TextStyle::new(14.5).max_lines(1);
                        self.write(ui, self.turn(row, text), &person.full, style, color);
                        if r.clicked && login.answer.is_none() {
                            login.chosen = index;
                            (login.failure, login.password) = (None, String::new());
                            ui.ctx.set(Id::new("login-was-focused"), false);
                        }
                    }
                });
            });
            top += list.height() + 12.0;
        } else if let Some(person) = login.people.first() {
            let center = vec2(area.center().x, area.min.y + top + 36.0);
            show_face(ui, Rect::from_center_size(center, Vec2::splat(72.0)), person, accent);
            let bold = TextStyle::new(17.0).weight(Weight::Bold).max_lines(1);
            shell::write(ui, row(top + 78.0, 30.0), &person.full, bold, color, 0.5);
            top += 120.0;
        }

        let hint = self.say(Word::Password);
        let mut entered = false;
        ui.at(Id::new("field"), row(top, 48.0), |ui| {
            let field = TextField::new(hint, &mut login.password).password().width(area.width());
            let field = ui.add(field);
            // After a wrong password too, the next keys belong to this field.
            let seen = Id::new("login-was-focused");
            if !ui.ctx.get::<bool>(seen) {
                ui.ctx.set(seen, true);
                ui.ctx.set_focus(Some(field.id));
            }
            entered = field.submitted(ui);
        });
        top += 60.0;
        let place = row(top, 44.0);
        let busy = login.answer.is_some();
        let r = shell::spot(ui, "enter", place, false);
        ui.painter().fill(
            place,
            12.0,
            accent.fade(if busy {
                0.55
            } else if r.hovered {
                0.9
            } else {
                1.0
            }),
        );
        let word = self.say(if busy { Word::Checking } else { Word::LogIn });
        shell::write(ui, place, word, TextStyle::new(14.5).weight(Weight::Bold), Color::WHITE, 0.5);
        if (entered || r.clicked) && !busy {
            login.enter();
            ui.ctx.set(Id::new("login-was-focused"), false);
        }
        top += 54.0;
        let (text, color) = match &login.failure {
            Some(Failure::Wrong) => (self.say(Word::WrongPassword).to_string(), ui.ctx.theme.danger),
            Some(Failure::Other(error)) => (error.clone(), ui.ctx.theme.danger),
            // Which letters the keys type: a password in the wrong layout is the usual mistake.
            None => (login.layout.clone().unwrap_or_default(), quiet),
        };
        shell::write(ui, row(top, 40.0), &text, TextStyle::new(13.0).max_lines(2), color, 0.5);
    }
}

fn show_face(ui: &mut Ui, place: Rect, person: &Person, accent: Color) {
    // The picture that the person has chosen, as every desktop finds it.
    let path = format!("/var/lib/AccountsService/icons/{}", person.name);
    if Path::new(&path).exists()
        && let Some(picture) = shell::picture(ui, Path::new(&path))
    {
        ui.painter().image(place, place.width() / 2.0, picture);
        return;
    }
    ui.painter().fill(place, Corners::Capsule, accent);
    let first: String = person.full.chars().take(1).flat_map(char::to_uppercase).collect();
    let style = TextStyle::new(place.height() * 0.45).weight(Weight::Bold);
    shell::write(ui, place, &first, style, Color::WHITE, 0.5);
}

/// Shows the login on the whole screen, until the session may start.
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut shell = Shell::new();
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
