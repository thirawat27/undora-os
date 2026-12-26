//! What the pages show and nothing else tells: read when one of them opens.

use super::*;

/// Asks other programs for what a page shows. The page is there once they have answered.
fn asked<T: Send + 'static>(
    shell: &Shell,
    page: Page,
    ask: impl FnOnce() -> T + Send + 'static,
    tell: impl FnOnce(&mut Shell, T) + Send + 'static,
) {
    shell.worker.ask("settings", ask, move |shell, answer| {
        // Meanwhile the person can have gone on. What changes on a page that is there already waits for
        // the hand to rest, and is newer than the answer.
        let is_newer = shell.settings.read == Some(page) && shell.settings_due.is_some();
        if shell.settings.page == page && !is_newer {
            tell(shell, answer);
            shell.settings.read = Some(page);
            shell.settings.listed = None;
        }
    });
}

impl Shell {
    /// What the page shows and nothing else tells: read when it opens. Files are read at once.
    pub(in crate::shell) fn read_settings(&mut self) {
        let is_on = |name: &str| kept(name).is_none_or(|text| text.trim() != "off");
        self.worker.forget("settings");
        let page = self.settings.page;
        let own = &mut self.settings;
        match page {
            Page::Look | Page::Windows => {
                self.worker.ask("fonts", fonts, |shell, fonts| {
                    if shell.settings.fonts != fonts {
                        (shell.settings.fonts, shell.settings.listed) = (fonts, None);
                    }
                });
            }
            Page::Language if !self.whole => {
                self.worker.ask("languages", system::languages, |shell, built| {
                    if shell.settings.built != built {
                        (shell.settings.built, shell.settings.listed) = (built, None);
                    }
                });
            }
            Page::Language => self.worker.ask("languages", more_languages, |shell, languages| {
                if shell.settings.languages != languages {
                    (shell.settings.languages, shell.settings.listed) = (languages, None);
                }
            }),
            Page::Bar | Page::Connections | Page::Care => {}
            Page::Desk => {
                return asked(self, page, system::icons, |shell, icons| shell.settings.icons = icons);
            }
            Page::Notifications => {
                own.message_time =
                    kept("message-time").and_then(|text| text.trim().parse().ok()).unwrap_or(6);
                let corner = kept("message-corner").unwrap_or_default();
                own.message_corner = CORNERS.iter().position(|name| *name == corner.trim()).unwrap_or(1);
                self.ask_quiet();
                return asked(self, page, has_sounds, |shell, sounds| shell.settings.sounds = sounds);
            }
            Page::Accessibility => {
                own.hands = Hands::read();
                own.contrast = self.contrast;
                let size = || system::setting(INTERFACE, "text-scaling-factor").parse::<f32>().unwrap_or(1.0);
                return asked(self, page, size, |shell, factor| {
                    shell.settings.text_size = (factor * 100.0).round() as u32;
                });
            }
            Page::Display => {
                let ask = || (system::screens(), is_running("wl-mirror"));
                return asked(self, page, ask, |shell, (screens, mirrors)| {
                    let own = &mut shell.settings;
                    // While somebody tries something, only that counts.
                    if own.before.is_none() {
                        own.screens = screens;
                        own.screen = own.screen.min(own.screens.len().saturating_sub(1));
                    }
                    own.mirrors = mirrors;
                });
            }
            Page::Sound => {
                let ask = || (system::sound_devices(), system::hearing(), has_sounds());
                return asked(self, page, ask, |shell, (devices, hearing, sounds)| {
                    let own = &mut shell.settings;
                    own.hearing = hearing.filter(|_| !devices[1].is_empty());
                    (own.sound, own.sounds) = (devices, sounds);
                });
            }
            Page::Mouse | Page::Keyboard | Page::Keys => own.hands = Hands::read(),
            Page::Phones => {
                let there = Path::new("/usr/bin/kdeconnectd").exists();
                let ask = move || there.then(|| is_running("kdeconnectd"));
                return asked(self, page, ask, |shell, phones| shell.settings.phones = phones);
            }
            Page::Power => {
                own.idle = system::idle();
                (own.buttons, own.has_lid) = (system::buttons(), system::has_lid());
                return asked(self, page, powers, |shell, powers| shell.settings.powers = powers);
            }
            Page::Apps => {
                own.startup = startup();
                let ask = || system::KINDS.iter().map(|kinds| system::openers(kinds[0])).collect();
                return asked(self, page, ask, |shell, openers| shell.settings.openers = openers);
            }
            Page::Storage => {
                own.old_trash = system::is_old_trash_deleted();
                return asked(self, page, room, |shell, disk| shell.settings.disk = disk);
            }
            Page::Resources => {
                (own.memory, own.largest) = (resources::memory(), resources::largest(&self.apps));
            }
            Page::Time => {
                own.zone = system::zone();
                return asked(self, page, system::is_clock_right, |shell, on| shell.settings.auto_time = on);
            }
            Page::Account => {
                let people = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
                own.guest = people.lines().any(|line| line.starts_with("undora-guest:"));
                let name = format!("user = \"{}\"", std::env::var("USER").unwrap_or_default());
                own.auto_login = std::fs::read_to_string("/etc/undora/greetd.toml")
                    .is_ok_and(|text| text.lines().any(|line| line == name));
            }
            Page::Privacy => {
                own.clipboard = is_on("clipboard");
                own.firewall = Path::new("/run/undora-firewall").exists();
                let ask = || system::setting(PRIVACY, "remember-recent-files") != "false";
                return asked(self, page, ask, |shell, recent| shell.settings.recent = recent);
            }
            Page::Ai => {
                (own.ai, own.ai_level) = (ai::is_on(), ai::level());
                (own.ai_task, own.ai_done) = (ai::task(), ai::done());
                own.copied = false;
            }
            Page::About => {
                let host = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
                own.host = host.trim().to_string();
                return asked(self, page, facts, |shell, facts| shell.settings.facts = facts);
            }
        }
        self.settings.read = Some(page);
    }
}

fn has_sounds() -> bool {
    system::setting(SOUND, "event-sounds") != "false"
}

pub(super) fn startup() -> Vec<String> {
    let text = kept("startup").unwrap_or_default();
    text.lines().filter(|line| !line.is_empty()).map(str::to_string).collect()
}

/// What is in use on the disk, and its size, in bytes.
pub(super) fn room() -> Option<(u64, u64)> {
    let text = system::ask(&["df", "-B1", "--output=avail,size", "/"])?;
    let mut numbers = text.lines().last()?.split_whitespace().map(|number| number.parse::<u64>().ok());
    let (free, all) = (numbers.next()??, numbers.next()??);
    Some((all.saturating_sub(free), all))
}

/// The name of the processor, from the kernel or from `lscpu`.
pub(super) fn processor(text: &str) -> Option<String> {
    let name = text.lines().find_map(|line| {
        let line = line.trim_start();
        line.strip_prefix("model name").or_else(|| line.strip_prefix("Model name"))?.split_once(':')
    })?;
    Some(name.1.trim().to_string()).filter(|name| name != "-")
}

/// The parts of the computer.
pub(super) fn facts() -> Vec<(Option<Word>, String)> {
    let read = |file: &str| std::fs::read_to_string(file).unwrap_or_default();
    // On ARM the kernel gives only numbers, for which `lscpu` knows the names.
    let processor = processor(&read("/proc/cpuinfo")).or_else(|| processor(&system::ask(&["lscpu"])?));
    let name = ["sys_vendor", "product_name"].map(|name| read(&format!("/sys/class/dmi/id/{name}")));
    [
        (Some(Word::Computer), Some(name.map(|name| name.trim().to_string()).join(" "))),
        (Some(Word::Processor), processor),
        (Some(Word::Memory), resources::memory().map(|(_, all)| gigabytes(all))),
        (Some(Word::Storage), room().map(|(_, all)| gigabytes(all))),
        (None, Some(read("/proc/sys/kernel/osrelease").trim().to_string())),
    ]
    .into_iter()
    .filter_map(|(word, fact)| Some((word, fact.filter(|fact| !fact.trim().is_empty())?)))
    .collect()
}

/// What Debian has beside the languages of the desktop: the locale, the name, and that in English.
fn more_languages() -> Vec<(String, String, String)> {
    let all = std::process::Command::new("undora").arg("language").output();
    all.map_or(Vec::new(), |all| other_languages(&String::from_utf8_lossy(&all.stdout)))
}

fn other_languages(text: &str) -> Vec<(String, String, String)> {
    let lines = text.lines().filter_map(|line| {
        let (locale, names) = line.split_once('\t')?;
        let (name, english) = names.split_once('\t')?;
        Some((locale.to_string(), name.to_string(), english.to_string()))
    });
    lines.filter(|(locale, ..)| LANGUAGES.iter().all(|(ours, _)| ours != locale)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_waits_for_the_programs_that_know_what_it_shows() {
        let mut shell = Shell { open: Some(View::Settings), ..Default::default() };
        let answer = |shell: &mut Shell| {
            while shell.worker.is_busy("settings") {
                std::thread::sleep(Duration::from_millis(5));
            }
            shell.hear();
        };
        shell.turn_to(Page::Bar);
        assert_eq!(shell.settings.read, Some(Page::Bar));
        shell.turn_to(Page::Storage);
        assert_ne!(shell.settings.read, Some(Page::Storage));
        // Somebody who goes on does not see what belongs to another page.
        shell.turn_to(Page::Bar);
        answer(&mut shell);
        assert!(shell.settings.disk.is_none());
        shell.turn_to(Page::Storage);
        answer(&mut shell);
        assert_eq!(shell.settings.read, Some(Page::Storage));
        assert!(shell.settings.disk.is_some());
        // What the hand is changing is newer than an answer.
        (shell.settings.disk, shell.settings_due) = (None, Some(Instant::now()));
        shell.read_settings();
        answer(&mut shell);
        assert!(shell.settings.disk.is_none());
    }

    #[test]
    fn the_processor_has_a_name() {
        let name = |text| processor(text).unwrap_or_default();
        assert_eq!(
            name("processor\t: 0\nmodel\t\t: 97\nmodel name\t: AMD Ryzen 7: 8 cores\n"),
            "AMD Ryzen 7: 8 cores"
        );
        assert_eq!(name("processor\t: 0\nCPU part\t: 0xd0b\n"), "");
        assert_eq!(name("Vendor ID:     ARM\n  Model name:  Cortex-A76\n    Model:     1\n"), "Cortex-A76");
        assert_eq!(name("  Model name:  -\n"), "");
    }

    #[test]
    fn a_language_of_the_desktop_is_not_offered_twice() {
        let text = "fa_IR\tفارسی (Iran)\tPersian\nth_TH.UTF-8\tไทย (Thailand)\tThai\nbroken\n";
        let persian = ("fa_IR".to_string(), "فارسی (Iran)".to_string(), "Persian".to_string());
        assert_eq!(other_languages(text), [persian]);
    }
}
