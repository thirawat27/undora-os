//! What the rows change.

use super::*;

/// How long the hand rests before the others hear of a change, and before a screen changes.
const REST: Duration = Duration::from_millis(250);
const LONG_REST: Duration = Duration::from_millis(700);

/// The most minutes on the slider for what happens when nobody is there, and the place on it from
/// which on that is never.
const LONGEST: f32 = 240.0;
const NEVER: f32 = 0.985;

impl Shell {
    /// First come those of the desktop, then all others of Debian.
    fn choose_language(&mut self, index: usize) {
        let ours = self.own_languages();
        let Some(index) = ours.get(index).copied() else {
            if let Some((locale, ..)) = self.settings.languages.get(index - ours.len()) {
                run(&["undora", "language", "use", locale]);
            }
            return;
        };
        self.worker.ask(
            "language",
            move || Language::new(index),
            |shell, language| {
                shell.language = language;
                shell.follow_calendar();
                shell.read_apps();
                remember_language(shell.language.locale());
                // Chinese, Japanese and Korean need more than a keyboard.
                run(&["undora", "input", shell.language.code()]);
            },
        );
    }

    /// Does what a row is for, with the place of what was chosen.
    pub(in crate::shell) fn act(&mut self, act: Act, index: usize) {
        if self.choose(act, index) {
            return;
        }
        match act {
            Act::AiConnect => {
                let way = if self.settings.ai { "off" } else { "on" };
                self.ask_right(&["pkexec", "undora", "as-admin", "ai", way]);
            }
            Act::CopyConnection => {
                run(&["sh", "-c", "exec wl-copy --type text/plain < /usr/share/undora/mcp.json"]);
                self.settings.copied = true;
            }
            // Fewer rights need no password.
            Act::StopAi => run(&["undora", "ai", "stop"]),
            Act::AiLevel if index == 0 => run(&["undora", "ai", "stop"]),
            Act::AiLevel => {
                self.ask_right(&["pkexec", "undora", "as-admin", "ai", "level", ai::LEVELS[index]])
            }
            Act::Accent | Act::PointerColor | Act::Ground => {
                let (offered, now) = match act {
                    Act::Accent => (&ACCENTS, &mut self.style.accent),
                    Act::Ground => (&GROUNDS, self.style.ground.get_or_insert(GROUNDS[0])),
                    _ => (&POINTERS, &mut self.style.pointer),
                };
                match offered.get(index) {
                    Some(color) => {
                        *now = *color;
                        self.style.accent_of_picture &= act != Act::Accent;
                        self.later(act);
                    }
                    None => {
                        self.settings.color = Color::hex(*now).to_hsv();
                        self.settings.color_name = write_color(*now);
                        self.settings.list = Some(act);
                    }
                }
            }
            Act::Picture if index != 1 => {
                self.style.ground = (index == 2).then(|| self.style.ground.unwrap_or(GROUNDS[0]));
                self.set_picture("");
            }
            Act::Change => {
                self.style.change = CHANGES_OF_PICTURE[index].0;
                self.follow(Then::NextPicture);
            }
            Act::Icons => {
                self.settings.icons = index;
                system::set_icons(index);
            }
            Act::HostName => {
                // Its window would be behind this one.
                self.open = None;
                let words = "name=$(zenity --entry --title=\"$1\" --text=\"$1\" --entry-text=\"$2\") \
                             && exec hostnamectl set-hostname -- \"$name\"";
                run(&["sh", "-c", words, "sh", self.say(Word::ComputerName), &self.settings.host]);
            }
            Act::Picture => {
                // Its window would be behind this one.
                self.open = None;
                let title = format!("--title={}", self.say(Word::OwnPicture));
                let filter =
                    "--file-filter=PNG, JPEG, WebP, GIF | *.png *.jpg *.jpeg *.webp *.gif *.PNG *.JPG *.JPEG";
                let words =
                    "file=$(zenity --file-selection \"$@\") && exec undora-desktop wallpaper \"$file\"";
                run(&["sh", "-c", words, "sh", &title, filter]);
            }
            Act::Font => {
                if let Some(font) = self.settings.fonts.get(index).cloned() {
                    self.style.font = font;
                    self.later(act);
                }
            }
            Act::Language => self.choose_language(index),
            Act::FormPart(part) => self.set_form_part(part, index),
            Act::WeekStart => {
                self.style.week_start = WEEK_STARTS.get(index).copied();
                self.follow(Then::Calendar);
            }
            Act::YearCount => {
                self.style.since_christ = index == 1;
                self.follow(Then::Calendar);
            }
            Act::Lid | Act::PowerButton => {
                let (name, ways) = BUTTONS[usize::from(act == Act::PowerButton)];
                if let Some((way, _)) = ways.get(index) {
                    self.ask_right(&["pkexec", "undora", "as-admin", "button", name, way]);
                }
            }
            Act::AutoLogin => {
                let name = std::env::var("USER").unwrap_or_default();
                let on = ["pkexec", "undora", "as-admin", "auto-login", "on", &name];
                self.ask_right(if self.settings.auto_login {
                    &["pkexec", "undora", "as-admin", "auto-login", "off"]
                } else {
                    &on
                });
            }
            Act::Reset => {
                // Its window would be behind this one.
                self.open = None;
                let words = "zenity --question --width=330 --icon=undora-settings --title=\"$1\" --text=\"$2\" \
                             --ok-label=\"$1\" --cancel-label=\"$3\" && exec undora-desktop usual";
                let texts = [Word::Reset, Word::ResetNote, Word::Close].map(|word| self.say(word));
                run(&["sh", "-c", words, "sh", texts[0], texts[1], texts[2]]);
            }
            Act::UseScreen => self.change_screen(|screen| screen.on = !screen.on),
            Act::Mode => self.change_screen(|screen| screen.mode = screen.modes.get(index).copied()),
            Act::Turn => self.change_screen(|screen| screen.turn = index),
            Act::Order => {
                let last = self.settings.screens.iter().filter(|screen| screen.on).count().saturating_sub(1);
                let now = self.settings.screen;
                let next = if index == 0 { now.saturating_sub(1) } else { (now + 1).min(last) };
                if next != now && now <= last {
                    let before = self.settings.screens.clone();
                    self.settings.screens.swap(now, next);
                    self.settings.screen = next;
                    self.show_new_screens(before);
                }
            }
            Act::Mirror => self.mirror(),
            Act::Output | Act::Input => {
                let devices = &mut self.settings.sound[usize::from(act == Act::Input)];
                let Some(number) = devices.get(index).map(|device| device.number.clone()) else { return };
                devices.iter_mut().enumerate().for_each(|(place, device)| device.chosen = place == index);
                let choose = move || {
                    apps::call(&["wpctl", "set-default", &number]);
                    system::hearing()
                };
                self.worker.ask("device", choose, |shell, hearing| {
                    shell.settings.hearing = hearing;
                    shell.listen();
                });
            }
            Act::Key(key) => {
                let app = index.checked_sub(1).and_then(|index| self.apps.get(index));
                let id = app.map(|app| app.id.clone()).unwrap_or_default();
                self.change_hands(|hands| hands.keys[key] = id);
            }
            Act::Layout => {
                let Some((code, _)) = system::known_layouts().into_iter().nth(index) else { return };
                self.change_hands(|hands| toggle_layout(&mut hands.layouts, &code));
            }
            Act::Power => {
                let there = Power::ALL.iter().filter(|(power, ..)| self.settings.powers.contains(power));
                if let Some((power, ..)) = there.collect::<Vec<_>>().get(index) {
                    self.set_power(*power);
                }
            }
            Act::Opener(kind) => {
                let Some((now, all)) = self.settings.openers.get_mut(kind) else { return };
                if let Some(id) = all.get(index).cloned() {
                    system::set_opener(system::KINDS[kind], &id);
                    *now = Some(id);
                }
            }
            Act::Startup => {
                let Some(id) = self.apps.get(index).map(|app| app.id.clone()) else { return };
                let startup = &mut self.settings.startup;
                match startup.iter().position(|known| *known == id) {
                    Some(place) => _ = startup.remove(place),
                    None => startup.push(id),
                }
                keep("startup", &(startup.join("\n") + "\n"));
            }
            Act::Phones => self.connect_phones(self.settings.phones != Some(true)),
            Act::AutoTime => {
                let on = !self.settings.auto_time;
                self.ask_right(&["timedatectl", "set-ntp", if on { "true" } else { "false" }]);
            }
            Act::Zone => {
                if let Some(zone) = system::zones().into_iter().nth(index) {
                    self.ask_right(&["timedatectl", "set-timezone", &zone]);
                }
            }
            Act::Guest => {
                let way = if self.settings.guest { "off" } else { "on" };
                self.ask_right(&["pkexec", "undora", "as-admin", "guest", way]);
            }
            Act::Firewall => {
                let way = if self.settings.firewall { "off" } else { "on" };
                self.ask_right(&["pkexec", "undora", "as-admin", "firewall", way]);
            }
            Act::Recent => {
                self.settings.recent = !self.settings.recent;
                let value = if self.settings.recent { "true" } else { "false" };
                run(&["gsettings", "set", PRIVACY, "remember-recent-files", value]);
            }
            Act::Board => self.toggle_board(),
            // These are slid.
            _ => {}
        }
    }

    /// The least and the most that a slider gives.
    pub(super) fn span(&self, act: Act) -> (f32, f32) {
        match act {
            Act::Scale => {
                let screen = self.settings.screens.get(self.settings.screen);
                (75.0, screen.map_or(100, most_scale) as f32)
            }
            _ => slider_of(act).unwrap_or((0.0, 1.0)),
        }
    }

    pub(super) fn slide(&mut self, act: Act, place: f32) {
        let (least, most) = self.span(act);
        let value = (least + place * (most - least)).round() as u32;
        let own = &mut self.settings;
        match act {
            Act::Volume => self.set_volume(place),
            // A black screen would hide the way back.
            Act::Brightness => self.set_brightness(place.max(DARKEST)),
            Act::Hearing => {
                own.hearing = Some(place);
                self.worker.tell("hearing", move || {
                    apps::call(&["wpctl", "set-volume", "@DEFAULT_AUDIO_SOURCE@", &format!("{place:.2}")]);
                });
            }
            Act::Speed => {
                own.hands.speed = place * 2.0 - 1.0;
                self.later(act);
            }
            Act::Scale => {
                // In steps, in which most sizes stay whole.
                let value = (value + 2) / 5 * 5;
                if own.scale.replace(value) != Some(value) {
                    self.later(act);
                }
            }
            Act::Idle(index) => {
                let value = idle_minutes(place);
                if std::mem::replace(&mut own.idle[index], value) != value {
                    self.later(act);
                }
            }
            // In steps of a hundred. To the right it becomes warmer, which are fewer kelvin.
            Act::Warmth => self.slide_to(act, 5500 - (place * 30.0).round() as u32 * 100),
            _ => self.slide_to(act, value),
        }
    }

    pub(in crate::shell) fn change_hands(&mut self, change: impl FnOnce(&mut Hands)) {
        change(&mut self.settings.hands);
        self.later(Act::Left);
    }

    /// A slider says something new many times in a second. The others hear it when the hand rests.
    pub(in crate::shell) fn later(&mut self, act: Act) {
        if !self.settings.waiting.contains(&act) {
            self.settings.waiting.push(act);
        }
        // A screen that changes takes the slider away from below the pointer.
        self.settings_due = Some(Instant::now() + if act == Act::Scale { LONG_REST } else { REST });
    }

    /// Hands over what was changed, once the hand rests or the window is closed.
    pub(in crate::shell) fn settle(&mut self, now: bool) -> Option<Duration> {
        let due = self.settings_due?;
        if !now && due > Instant::now() {
            return Some(due - Instant::now());
        }
        self.settings_due = None;
        let (mut hands, mut windows) = (false, false);
        for act in std::mem::take(&mut self.settings.waiting) {
            match act {
                Act::TextSize => {
                    let factor = format!("{:.2}", self.settings.text_size as f32 / 100.0);
                    run(&["gsettings", "set", INTERFACE, "text-scaling-factor", &factor]);
                }
                Act::MessageTime => {
                    keep("message-time", &format!("{}\n", self.settings.message_time));
                    run(&["undora-notify"]);
                }
                Act::Idle(_) => system::set_idle(self.settings.idle),
                Act::Scale => {
                    if let Some(scale) = self.settings.scale.take() {
                        self.change_screen(|screen| screen.scale = scale);
                    }
                }
                Act::Animations => windows = true,
                act => match about_of(act).map(|about| about.then) {
                    Some(Then::Hands) => hands = true,
                    Some(Then::Windows) => windows = true,
                    Some(then) => {
                        self.follow(then);
                        windows |= then == Then::Accent;
                    }
                    None => {}
                },
            }
        }
        if hands {
            self.settings.hands.set();
        }
        if windows {
            self.style.keep();
            self.style.tell_windows(self.dark);
        }
        None
    }

    /// Keeps what was changed about the wallpaper, and draws it again.
    pub(super) fn show_paper(&mut self) {
        self.follow(Then::Paper);
    }

    /// Something for which the system asks who one is. The question would be behind this window.
    fn ask_right(&mut self, words: &[&str]) {
        self.open = None;
        run(words);
    }

    fn connect_phones(&mut self, on: bool) {
        if self.settings.phones.is_none() {
            return;
        }
        self.settings.phones = Some(on);
        keep("phones", if on { "on\n" } else { "off\n" });
        run(if on { &["kdeconnectd"] } else { &["pkill", "-x", "kdeconnectd"] });
    }
}

/// Adds a keyboard or takes it away. One always stays, and the compositor knows at most four.
fn toggle_layout(layouts: &mut Vec<String>, code: &str) {
    match layouts.iter().position(|layout| layout.split('(').next() == Some(code)) {
        Some(_) if layouts.len() == 1 => {}
        Some(place) => _ = layouts.remove(place),
        None if layouts.len() < 4 => layouts.push(code.to_string()),
        None => {}
    }
}

/// Few minutes need more room on the slider than many. At its end it never happens.
fn idle_minutes(place: f32) -> u32 {
    if place > NEVER { 0 } else { ((place / NEVER).powi(2) * LONGEST).round().max(1.0) as u32 }
}

pub(super) fn idle_place(minutes: u32) -> f32 {
    if minutes == 0 { 1.0 } else { (minutes as f32 / LONGEST).sqrt().min(1.0) * NEVER }
}

/// Programs speak the new language after the next login.
fn remember_language(locale: &str) {
    keep("language", &format!("{locale}\n"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_can_choose_what_the_slider_can() {
        let (least, most) = Shell::default().span(Act::TextSize);
        let setting =
            OTHERS.iter().map(|other| &other.setting).find(|it| it.about.act == Act::TextSize).unwrap();
        for size in [least, most] {
            assert!(setting.can_be(&size.to_string()), "{size}");
        }
    }

    #[test]
    fn a_slider_can_give_every_minute_again() {
        for minutes in (1..=240).chain([0]) {
            assert_eq!(idle_minutes(idle_place(minutes)), minutes);
        }
        assert_eq!(idle_minutes(0.0), 1);
    }

    #[test]
    fn one_keyboard_always_stays() {
        let mut layouts = vec!["us".to_string()];
        toggle_layout(&mut layouts, "us");
        assert_eq!(layouts, ["us"]);
        layouts.push("de(nodeadkeys)".to_string());
        toggle_layout(&mut layouts, "th");
        toggle_layout(&mut layouts, "de");
        assert_eq!(layouts, ["us", "th"]);
        for code in ["a", "b", "c"] {
            toggle_layout(&mut layouts, code);
        }
        assert_eq!(layouts, ["us", "th", "a", "b"]);
    }
}
