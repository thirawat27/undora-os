//! The panel: the switches and the sound.

use super::*;

/// The small ones below the four large switches.
#[derive(Clone, Copy)]
enum Button {
    Dark,
    Night,
    Airplane,
    Health,
    Picture,
    Record,
    CopyText,
}

impl Shell {
    pub(super) fn quick(&mut self, ui: &mut Ui) {
        let area = ui.area();
        self.tiles(ui, area);
        self.buttons(ui, area, area.min.y + 122.0);
        let top = self.sliders(ui, area, area.min.y + 258.0) + 36.0;
        self.follow_media(ui);
        self.show_media(ui, area, top);
        let top = top + self.media_height() + 12.0;
        let line = ui.surface.separator();
        ui.painter().line(vec2(area.min.x, top), vec2(area.max.x, top), 1.0, line);
        let rest = Rect::from_min_max(vec2(area.min.x, top + 10.0), area.max);
        // On a low screen the calendar has no room, and the messages are there from the start.
        let has_room = rest.height() > 210.0;
        if self.reading || !has_room {
            self.read(ui, rest, has_room);
        } else {
            self.month(ui, rest);
        }
    }

    /// How the computer uses its energy, and how much the battery still has.
    fn energy(&self) -> String {
        let power = Power::ALL.iter().find(|(power, ..)| Some(*power) == self.power);
        let energy = self.say(power.map_or(Word::Missing, |(.., word)| *word));
        match self.battery {
            // A line begins in its own direction: a number in front would fall off its edge.
            Some((level, _)) if power.is_some() && self.language.starts_right() => {
                format!("{energy} · {level}%")
            }
            Some((level, _)) if power.is_some() => format!("{level}% · {energy}"),
            Some((level, _)) => format!("{level}%"),
            None => energy.to_string(),
        }
    }

    /// The four large switches.
    fn tiles(&mut self, ui: &mut Ui, area: Rect) {
        let on = |on: bool| if on { Word::On } else { Word::Off };
        let connected = if self.network.is_some() { Word::Connected } else { Word::NotConnected };
        let energy = self.energy();
        let tiles = [
            (self.network_icon(), Word::Network, self.say(connected), self.network.is_some()),
            (
                if self.bluetooth == Some(true) { icons::BLUETOOTH } else { icons::BLUETOOTH_OFF },
                Word::Bluetooth,
                self.say(self.bluetooth.map_or(Word::Missing, on)),
                self.bluetooth == Some(true),
            ),
            (icons::BOLT, Word::Power, &energy, self.power.is_some_and(|power| power != Power::Balanced)),
            (
                if self.quiet { icons::BELL_OFF } else { icons::BELL },
                Word::DoNotDisturb,
                self.say(on(self.quiet)),
                self.quiet,
            ),
        ];
        let width = (area.width() - 8.0) / 2.0;
        for (index, (icon, name, state, on)) in tiles.into_iter().enumerate() {
            let corner = area.min + vec2((width + 8.0) * (index % 2) as f32, 60.0 * (index / 2) as f32);
            let place = self.turn(area, rect(corner.x, corner.y, width, 52.0));
            let (r, color) = tile(ui, ("tile", index), place, on);
            let sign = self.turn(place, rect(place.min.x + 12.0, place.min.y, 18.0, 52.0));
            ui.painter().icon(sign.center(), 18.0, icon, color);
            let text = |top: f32| rect(place.min.x + 42.0, place.min.y + top, width - 50.0, 19.0);
            let bold = TextStyle::new(13.5).weight(Weight::Bold).max_lines(1);
            self.write(ui, self.turn(place, text(7.0)), self.say(name), bold, color);
            let small = TextStyle::new(12.0).max_lines(1);
            self.write(ui, self.turn(place, text(26.0)), state, small, color);
            if r.clicked {
                self.press(index);
            }
        }
    }

    /// The small ones, from `top` on.
    fn buttons(&mut self, ui: &mut Ui, area: Rect, top: f32) {
        let record = if self.recording { Word::StopRecording } else { Word::Record };
        // A computer without a radio has nothing to turn off before a flight.
        let third = match self.flying {
            Some(on) => Some((icons::AIRPLANE, Word::AirplaneMode, on, Button::Airplane)),
            None => self.whole.then_some((icons::HEART_PULSE, Word::Health, false, Button::Health)),
        };
        let buttons = [
            Some((icons::MOON, Word::DarkMode, self.dark, Button::Dark)),
            Some((icons::SUNSET, Word::NightLight, self.warm, Button::Night)),
            third,
            Some((icons::CAMERA, Word::Screenshot, false, Button::Picture)),
            Some((icons::RECORD, record, self.recording, Button::Record)),
            Some((icons::SCAN, Word::CopyText, false, Button::CopyText)),
        ];
        let width = (area.width() - 16.0) / 3.0;
        for (index, (icon, name, on, button)) in buttons.into_iter().flatten().enumerate() {
            let corner = vec2((width + 8.0) * (index % 3) as f32, 66.0 * (index / 3) as f32);
            let place = self.turn(area, rect(area.min.x + corner.x, top + corner.y, width, 58.0));
            let (r, color) = tile(ui, ("button", index), place, on);
            ui.painter().icon(vec2(place.center().x, place.min.y + 20.0), 19.0, icon, color);
            let text = rect(place.min.x + 4.0, place.min.y + 34.0, width - 8.0, 18.0);
            write(ui, text, self.say(name), TextStyle::new(12.0).max_lines(1), color, 0.5);
            if r.clicked {
                self.press_button(button);
            }
        }
    }

    /// The sound, and the light if the computer can change it. Tells where the last one begins.
    fn sliders(&mut self, ui: &mut Ui, area: Rect, mut top: f32) -> f32 {
        let color = ui.surface.text();
        let sign = self.turn(area, rect(area.min.x, top, 36.0, 36.0));
        let r = spot(ui, "sound", sign, false);
        ui.painter().icon(sign.center(), 19.0, self.volume_icon(), color);
        if r.clicked {
            self.open = None;
            run(&["pavucontrol"]);
        }
        let place = self.turn(area, rect(area.min.x + 44.0, top + 2.0, area.width() - 48.0, 32.0));
        self.slide_volume(ui, place);
        if self.brightness.is_some() {
            top += 44.0;
            let sign = self.turn(area, rect(area.min.x, top, 36.0, 36.0));
            ui.painter().icon(sign.center(), 19.0, icons::SUN, color);
            let place = self.turn(area, rect(area.min.x + 44.0, top + 2.0, area.width() - 48.0, 32.0));
            self.slide_brightness(ui, place);
        }
        top
    }

    fn press(&mut self, tile: usize) {
        match tile {
            0 | 1 => {
                self.open = None;
                run(if tile == 0 { &["nm-connection-editor"] } else { &["blueman-manager"] });
            }
            2 => {
                let now = self.power;
                let next = move || {
                    // Not every computer has all three.
                    let there = powers();
                    let now = there.iter().position(|power| Some(*power) == now)?;
                    Some(there[(now + 1) % there.len()]).filter(|next| tell_power(*next))
                };
                self.worker.ask("power", next, |shell, next| shell.power = next.or(shell.power));
            }
            _ => self.set_quiet(!self.quiet),
        }
    }

    fn slide_volume(&mut self, ui: &mut Ui, place: Rect) {
        let (mut level, label) = (self.volume, self.say(Word::Volume));
        ui.at(Id::new("slider"), place, |ui| ui.add(Slider::new(label, &mut level, 0.0..=1.0)));
        if level != self.volume {
            self.set_volume(level);
        }
    }

    fn slide_brightness(&mut self, ui: &mut Ui, place: Rect) {
        let Some(before) = self.brightness else { return };
        let (mut level, label) = (before, self.say(Word::Brightness));
        // A black screen would hide the way back.
        ui.at(Id::new("brightness"), place, |ui| ui.add(Slider::new(label, &mut level, DARKEST..=1.0)));
        if level != before {
            self.set_brightness(level);
        }
    }

    fn press_button(&mut self, button: Button) {
        let tool: &[&str] = match button {
            Button::Dark => return self.set_dark(!self.dark),
            Button::Night => return self.set_warm(!self.warm),
            Button::Airplane => return self.set_flying(self.flying != Some(true)),
            Button::Health => &["undora", "doctor", "--window"],
            Button::Picture => &["undora", "picture"],
            Button::Record => &["undora", "record"],
            Button::CopyText => &["undora", "copy-text"],
        };
        self.open = None;
        run(tool);
    }
}
