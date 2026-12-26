//! What the pages show and nothing else tells: read when one of them opens.

use super::*;

impl Shell {
    /// What the page shows and nothing else tells: read when it opens.
    pub(in crate::shell) fn read_settings(&mut self) {
        let is_on = |name: &str| kept(name).is_none_or(|text| text.trim() != "off");
        let own = &mut self.settings;
        match own.page {
            Page::Look | Page::Bar | Page::Windows | Page::Language | Page::Connections | Page::Care => {}
            Page::Desk => own.icons = system::icons(),
            Page::Notifications => {
                own.sounds = system::setting(SOUND, "event-sounds") != "false";
                own.message_time =
                    kept("message-time").and_then(|text| text.trim().parse().ok()).unwrap_or(6);
                let corner = kept("message-corner").unwrap_or_default();
                own.message_corner = CORNERS.iter().position(|name| *name == corner.trim()).unwrap_or(1);
                self.quiet = is_quiet();
            }
            Page::Accessibility => {
                own.hands = Hands::read();
                let factor = system::setting(INTERFACE, "text-scaling-factor").parse::<f32>().unwrap_or(1.0);
                own.text_size = (factor * 100.0).round() as u32;
                own.contrast = self.contrast;
            }
            Page::Display => {
                if own.before.is_none() {
                    own.screens = system::screens();
                    own.screen = own.screen.min(own.screens.len().saturating_sub(1));
                }
                own.mirrors = is_running("wl-mirror");
            }
            Page::Sound => {
                own.sound = system::sound_devices();
                own.hearing = system::hearing().filter(|_| !own.sound[1].is_empty());
                own.sounds = system::setting(SOUND, "event-sounds") != "false";
            }
            Page::Mouse | Page::Keyboard | Page::Keys => own.hands = Hands::read(),
            Page::Phones => {
                let there = Path::new("/usr/bin/kdeconnectd").exists();
                own.phones = there.then(|| is_running("kdeconnectd"));
            }
            Page::Power => {
                (own.powers, own.idle) = (powers(), system::idle());
                (own.buttons, own.has_lid) = (system::buttons(), system::has_lid());
            }
            Page::Apps => {
                own.openers = system::KINDS.iter().map(|kinds| system::openers(kinds[0])).collect();
                own.startup = startup();
            }
            Page::Storage => (own.disk, own.old_trash) = (room(), system::is_old_trash_deleted()),
            Page::Resources => {
                (own.memory, own.largest) = (resources::memory(), resources::largest(&self.apps));
            }
            Page::Time => (own.auto_time, own.zone) = (system::is_clock_right(), system::zone()),
            Page::Account => {
                let people = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
                own.guest = people.lines().any(|line| line.starts_with("undora-guest:"));
                let name = format!("user = \"{}\"", std::env::var("USER").unwrap_or_default());
                own.auto_login = std::fs::read_to_string("/etc/undora/greetd.toml")
                    .is_ok_and(|text| text.lines().any(|line| line == name));
            }
            Page::Privacy => {
                own.recent = system::setting(PRIVACY, "remember-recent-files") != "false";
                own.clipboard = is_on("clipboard");
                own.firewall = Path::new("/run/undora-firewall").exists();
            }
            Page::Ai => {
                (own.ai, own.ai_level) = (ai::is_on(), ai::level());
                (own.ai_task, own.ai_done) = (ai::task(), ai::done());
                own.copied = false;
            }
            Page::About => {
                own.facts = facts();
                let host = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
                own.host = host.trim().to_string();
            }
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
