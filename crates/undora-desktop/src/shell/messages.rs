//! The messages that went by, in the panel.

use super::*;

pub(super) struct Message {
    title: String,
    text: String,
}

impl Shell {
    /// Whether messages wait without showing up.
    pub(super) fn set_quiet(&mut self, on: bool) {
        self.quiet = on;
        self.worker.tell("quiet", move || silence(on));
    }

    /// Another program may have changed that.
    pub(super) fn ask_quiet(&mut self) {
        if !self.worker.is_busy("quiet") {
            self.worker.ask("quiet", is_quiet, |shell, quiet| shell.quiet = quiet);
        }
    }

    /// The last messages, the newest first, and a way back to the calendar.
    pub(super) fn read(&mut self, ui: &mut Ui, area: Rect, has_back: bool) {
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        if has_back {
            let back = self.turn(area, rect(area.min.x, area.min.y, 32.0, 32.0));
            let r = spot(ui, "back", back, false);
            let turned = self.language.starts_right();
            let icon = if turned { icons::CHEVRON_RIGHT } else { icons::CHEVRON_LEFT };
            ui.painter().icon(back.center(), 17.0, icon, color);
            if r.clicked {
                self.reading = false;
            }
        }
        let start = if has_back { 38.0 } else { 6.0 };
        let title = self.turn(area, rect(area.min.x + start, area.min.y, area.width() - 42.0 - start, 32.0));
        let bold = TextStyle::new(14.0).weight(Weight::Bold).max_lines(1);
        self.write(ui, title, self.say(Word::Messages), bold, color);
        if !self.messages.is_empty() {
            let place = self.turn(area, rect(area.max.x - 34.0, area.min.y, 32.0, 32.0));
            let r = spot(ui, "clear", place, false);
            ui.painter().icon(place.center(), 17.0, icons::TRASH, color);
            if r.clicked {
                self.messages.clear();
                self.worker.forget("messages");
                // Mako has no other way to forget them.
                run(&["undora-notify"]);
            }
        }

        let switch = rect(area.min.x, area.max.y - 40.0, area.width(), 40.0);
        let (r, on) = tile(ui, "quiet", switch, self.quiet);
        let icon = if self.quiet { icons::BELL_OFF } else { icons::BELL };
        let sign = self.turn(switch, rect(switch.min.x + 12.0, switch.min.y, 18.0, 40.0));
        ui.painter().icon(sign.center(), 18.0, icon, on);
        let text = rect(switch.min.x + 42.0, switch.min.y, switch.width() - 54.0, 40.0);
        let style = TextStyle::new(13.5).max_lines(1);
        self.write(ui, self.turn(switch, text), self.say(Word::DoNotDisturb), style, on);
        if r.clicked {
            self.set_quiet(!self.quiet);
        }

        let list = Rect::from_min_max(area.min + vec2(0.0, 38.0), vec2(area.max.x, switch.min.y - 8.0));
        if self.messages.is_empty() {
            let place = rect(list.min.x, list.min.y, list.width(), list.height().min(120.0));
            return write(ui, place, self.say(Word::NothingNew), TextStyle::new(13.0), quiet, 0.5);
        }
        ui.at(Id::new("messages"), list, |ui| {
            Scroll::vertical().height(list.height()).show(ui, |ui| {
                const ROW: f32 = 54.0;
                let place = ui.allocate(vec2(ui.available_width(), ROW * self.messages.len() as f32));
                for (index, message) in self.messages.iter().enumerate() {
                    let row = rect(place.min.x, place.min.y + ROW * index as f32, place.width(), ROW - 6.0);
                    let ground = ui.surface.fill().fade(0.6);
                    ui.painter().fill(row, 10.0, ground);
                    let line = |top: f32| rect(row.min.x + 12.0, row.min.y + top, row.width() - 24.0, 19.0);
                    let bold = TextStyle::new(13.0).weight(Weight::Bold).max_lines(1);
                    self.write(ui, line(5.0), &message.title, bold, color);
                    self.write(ui, line(24.0), &message.text, TextStyle::new(12.0).max_lines(1), quiet);
                }
            });
        });
    }
}

/// What mako has shown, the newest first. `makoctl` leaves out the text.
pub(super) fn messages() -> Vec<Message> {
    let mut command = std::process::Command::new("busctl");
    command.args(["--user", "--json=short", "--timeout=1", "call", "org.freedesktop.Notifications"]);
    let output = command.args(["/fr/emersion/Mako", "fr.emersion.Mako", "ListHistory"]).output();
    output.map(|output| read_messages(&output.stdout)).unwrap_or_default()
}

fn read_messages(answer: &[u8]) -> Vec<Message> {
    let answer: serde_json::Value = serde_json::from_slice(answer).unwrap_or_default();
    let messages = answer["data"][0].as_array().map(Vec::as_slice).unwrap_or_default();
    let text = |message: &serde_json::Value, key: &str| {
        let text = message[key]["data"].as_str().unwrap_or_default();
        // Programs may make parts of it bold.
        let text = ["<b>", "</b>", "<i>", "</i>", "<u>", "</u>"]
            .iter()
            .fold(text.to_string(), |text, mark| text.replace(mark, ""));
        let text = text.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&");
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    messages
        .iter()
        .map(|message| Message { title: text(message, "summary"), text: text(message, "body") })
        .collect()
}

/// For the worker: it waits until mako knows it.
pub(super) fn silence(on: bool) {
    apps::call(&["makoctl", "mode", if on { "-a" } else { "-r" }, "do-not-disturb"]);
}

pub(super) fn is_quiet() -> bool {
    let output = std::process::Command::new("makoctl").arg("mode").output();
    output.is_ok_and(|output| {
        String::from_utf8_lossy(&output.stdout).lines().any(|mode| mode == "do-not-disturb")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_are_read() {
        let answer = r#"{"type":"aa{sv}","data":[[
            {"summary":{"type":"s","data":"สำรองแล้ว"},"body":{"type":"s","data":"<b>2</b>\nfiles &amp; more"}},
            {"summary":{"type":"s","data":"Second"}}]]}"#;
        let messages = read_messages(answer.as_bytes());
        assert_eq!(messages.len(), 2);
        assert_eq!((messages[0].title.as_str(), messages[0].text.as_str()), ("สำรองแล้ว", "2 files & more"));
        assert_eq!((messages[1].title.as_str(), messages[1].text.as_str()), ("Second", ""));
        assert!(read_messages(b"").is_empty());
        assert!(read_messages(b"[]").is_empty());
    }
}
