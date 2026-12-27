//! What the computer is like now, and what the person changes in it.

use super::*;
use std::io::Write;

/// How the computer uses its energy, in the words of power-profiles-daemon.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Power {
    Saver,
    Balanced,
    Performance,
}

impl Power {
    pub(super) const ALL: [(Self, &str, Word); 3] = [
        (Self::Saver, "power-saver", Word::PowerSaver),
        (Self::Balanced, "balanced", Word::Balanced),
        (Self::Performance, "performance", Word::Performance),
    ];
}

/// How full the battery is, in percent, when the rest of it is used slowly.
const LOW: u32 = 20;
/// How full it is when the person is told.
const EMPTY: u32 = 10;
/// The least light that a slider gives.
pub(super) const DARKEST: f32 = 0.05;

impl Shell {
    /// Asks the sound system, which is not ready yet when the desktop starts, and what else
    /// other programs may have changed.
    pub fn listen(&mut self) {
        // What the person is changing now is known here first.
        if !self.worker.is_busy("sound") {
            self.worker.ask("sound", sound, |shell, sound| {
                (shell.volume, shell.muted) = sound.unwrap_or((shell.volume, shell.muted));
            });
        }
        if !self.worker.is_busy("brightness") {
            self.brightness = brightness();
        }
        if !self.worker.is_busy("power") {
            self.worker.ask("power", power, |shell, power| shell.power = power);
        }
        self.worker.ask("bluetooth", bluetooth, |shell, bluetooth| shell.bluetooth = bluetooth);
        self.worker.ask("night", || is_running("gammastep"), |shell, warm| shell.warm = warm);
        self.recording = is_recording();
        self.flying = is_flying(Path::new("/sys/class/rfkill"));
    }

    /// Turns all radios off, or on again.
    pub(super) fn set_flying(&mut self, on: bool) {
        match block_radios(on) {
            Ok(()) => self.flying = Some(on),
            Err(error) => eprintln!("the radios stay as they are: {error}"),
        }
    }

    /// The next picture of the folder, and what the evening brings. The bar asks every minute.
    pub(super) fn follow_time(&mut self, minutes: u32) {
        let since = *self.changed.get_or_insert_with(SystemTime::now);
        if is_picture_due(since, SystemTime::now(), self.style.change) {
            self.changed = None;
            if let Some(next) = self.style.picture.as_deref().and_then(style::after) {
                self.set_picture(&next.to_string_lossy());
            }
        }
        let evening = is_evening(minutes);
        if self.evening.replace(evening) != Some(evening) {
            crate::system::delete_old_trash();
            if self.style.warm_evening {
                self.set_warm(evening);
            }
            if self.style.dark_evening && self.dark != evening {
                self.set_dark(!self.dark);
            }
        }
    }

    /// The light of the night. It keeps its color for as long as its program runs.
    pub(super) fn set_warm(&mut self, on: bool) {
        self.warm = on;
        self.worker.forget("night");
        let words = if on { "pkill -x gammastep; exec gammastep -P -O \"$0\"" } else { "pkill -x gammastep" };
        run(&["sh", "-c", words, &self.style.warmth.to_string()]);
    }

    /// An empty battery ends every work: the last part of it is used slowly.
    pub(super) fn save_energy(&mut self) {
        let Some((level, charging)) = self.battery.filter(|_| self.smart) else { return };
        if charging {
            if let Some(before) = self.saved_power.take() {
                self.saves = false;
                self.set_power(before);
            }
        } else if level <= LOW && !self.saves {
            self.saves = true;
            let save = || {
                let now = power().unwrap_or(Power::Balanced);
                (now, now != Power::Saver && tell_power(Power::Saver))
            };
            // In a lane of its own: a click on the power must not make it forget what was before.
            self.worker.ask("energy", save, |shell, (before, is_saved)| {
                shell.saved_power = Some(before);
                if is_saved {
                    shell.power = Some(Power::Saver);
                }
            });
        }
    }

    pub(super) fn set_power(&mut self, power: Power) {
        self.worker.ask(
            "power",
            move || tell_power(power),
            move |shell, is_done| {
                if is_done {
                    shell.power = Some(power);
                }
            },
        );
    }

    pub(super) fn set_volume(&mut self, level: f32) {
        self.volume = level;
        self.worker.tell("sound", move || {
            apps::call(&["wpctl", "set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{level:.2}")]);
        });
    }

    pub(super) fn set_brightness(&mut self, level: f32) {
        self.brightness = Some(level);
        self.worker.tell("brightness", move || {
            apps::call(&["brightnessctl", "--quiet", "set", &format!("{:.0}%", level * 100.0)]);
        });
    }
}

/// What connects the computer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Network {
    Cable,
    /// Wi-Fi or a modem.
    Radio,
}

/// The cable before the radio, as the system itself chooses between them.
pub(super) fn network() -> Option<Network> {
    network_in(Path::new("/sys/class/net"))
}

fn network_in(folder: &Path) -> Option<Network> {
    /// The kernel's number for a modem that is dialed, which has no device of its own.
    const DIALED: &str = "512";
    let cards = folder.read_dir().into_iter().flatten().flatten().map(|card| card.path());
    let connected = cards.filter_map(|card| {
        let read = |name: &str| std::fs::read_to_string(card.join(name)).unwrap_or_default();
        let is_dialed = read("type").trim() == DIALED;
        let is_real = card.join("device").exists() || is_dialed;
        let is_connected = match read("operstate").trim() {
            "up" => true,
            // Some drivers, such as those of phones and modems, never say more than this.
            "unknown" => read("carrier").trim() == "1",
            _ => false,
        };
        let is_radio = is_dialed || card.join("wireless").exists() || card.join("phy80211").exists();
        (is_real && is_connected).then_some(if is_radio { Network::Radio } else { Network::Cable })
    });
    connected.min_by_key(|network| *network == Network::Radio)
}

/// How full the battery is, in percent, and whether it is being charged.
pub fn battery() -> Option<(u32, bool)> {
    battery_in(Path::new("/sys/class/power_supply"))
}

/// Some notebooks have two batteries, which count as one here.
fn battery_in(folder: &Path) -> Option<(u32, bool)> {
    let supplies = folder.read_dir().ok()?.flatten().map(|supply| supply.path());
    let batteries: Vec<(u32, bool)> = supplies
        .filter_map(|supply| {
            let read = |name: &str| std::fs::read_to_string(supply.join(name)).ok();
            // A mouse has a battery too; only that of the computer has no scope.
            let of_computer = read("type")?.trim() == "Battery" && read("scope").is_none();
            let level: u32 = read("capacity").filter(|_| of_computer)?.trim().parse().ok()?;
            Some((level.min(100), read("status")?.trim() == "Charging"))
        })
        .collect();
    let level = batteries.iter().map(|(level, _)| level).sum::<u32>().checked_div(batteries.len() as u32)?;
    Some((level, batteries.iter().any(|(_, charging)| *charging)))
}

/// Once when the battery falls to a tenth, and not again while it falls further.
pub(super) fn is_warning_due(before: Option<(u32, bool)>, now: Option<(u32, bool)>) -> bool {
    let is_low =
        |state: Option<(u32, bool)>| state.is_some_and(|(level, charging)| level <= EMPTY && !charging);
    is_low(now) && !is_low(before)
}

pub(super) const POWER: [&str; 3] =
    ["net.hadess.PowerProfiles", "/net/hadess/PowerProfiles", "net.hadess.PowerProfiles"];

/// Asks a service of the system: its name, its object and its interface.
fn ask_system(verb: &[&str], service: [&str; 3], words: &[&str]) -> Option<String> {
    let mut command = std::process::Command::new("busctl");
    command.args(["--system", "--timeout=1"]).args(verb).args(service).args(words);
    let output = command.output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
}

pub(super) fn power() -> Option<Power> {
    let answer = ask_system(&["get-property"], POWER, &["ActiveProfile"])?;
    Power::ALL.iter().find(|(_, name, _)| answer.contains(&format!("\"{name}\""))).map(|(power, ..)| *power)
}

/// Whether it is so now.
pub(super) fn tell_power(power: Power) -> bool {
    let name = Power::ALL.iter().find(|(known, ..)| *known == power).map_or("", |(_, name, _)| name);
    ask_system(&["set-property"], POWER, &["ActiveProfile", "s", name]).is_some()
}

/// The profiles that this computer has.
pub(super) fn powers() -> Vec<Power> {
    let answer = ask_system(&["get-property"], POWER, &["Profiles"]).unwrap_or_default();
    Power::ALL
        .iter()
        .filter(|(_, name, _)| answer.contains(&format!("\"{name}\"")))
        .map(|(power, ..)| *power)
        .collect()
}

/// Whether every radio is turned off. `None` is a computer without one.
fn is_flying(folder: &Path) -> Option<bool> {
    let radios = folder.read_dir().ok()?.flatten();
    let is_off = |radio: std::fs::DirEntry| {
        std::fs::read_to_string(radio.path().join("soft")).is_ok_and(|text| text.trim() == "1")
    };
    radios.map(is_off).reduce(|all, one| all && one)
}

/// The kernel lets whoever sits at the computer do this. NetworkManager and BlueZ see it by themselves.
fn block_radios(on: bool) -> std::io::Result<()> {
    const ALL_KINDS: u8 = 0;
    const CHANGE_ALL: u8 = 3;
    // The number of one radio, which counts for nothing here, the kind, what to do, and two states.
    let event = [0, 0, 0, 0, ALL_KINDS, CHANGE_ALL, u8::from(on), 0];
    std::fs::OpenOptions::new().write(true).open("/dev/rfkill")?.write_all(&event)
}

/// The first adapter. One that is plugged in again can be `hci1`, and `hci0:42` is a connection.
fn adapter_in(folder: &Path) -> Option<String> {
    let names =
        folder.read_dir().ok()?.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned());
    names.filter(|name| name.starts_with("hci") && !name.contains(':')).min()
}

pub(super) fn bluetooth() -> Option<bool> {
    // Without an adapter nobody starts the service.
    let adapter = adapter_in(Path::new("/sys/class/bluetooth"))?;
    let service = ["org.bluez", &format!("/org/bluez/{adapter}"), "org.bluez.Adapter1"];
    ask_system(&["get-property"], service, &["Powered"]).map(|answer| answer == "b true")
}

pub(super) fn brightness() -> Option<f32> {
    let light = Path::new("/sys/class/backlight").read_dir().ok()?.next()?.ok()?.path();
    let read = |name: &str| std::fs::read_to_string(light.join(name)).ok()?.trim().parse::<f32>().ok();
    Some(read("brightness")? / read("max_brightness")?.max(1.0))
}

pub(super) fn is_running(name: &str) -> bool {
    std::process::Command::new("pgrep")
        .args(["-x", name])
        .output()
        .is_ok_and(|output| output.status.success())
}

/// `undora record` leaves this file for as long as it records.
fn is_recording() -> bool {
    std::env::var_os("XDG_RUNTIME_DIR")
        .is_some_and(|folder| Path::new(&folder).join("undora-recording").exists())
}

/// How loud it is, and whether it is silent.
pub(super) fn sound() -> Option<(f32, bool)> {
    let output = std::process::Command::new("wpctl").args(["get-volume", "@DEFAULT_AUDIO_SINK@"]).output();
    read_sound(&String::from_utf8_lossy(&output.ok()?.stdout))
}

/// From `Volume: 0.40 [MUTED]`.
fn read_sound(text: &str) -> Option<(f32, bool)> {
    Some((text.split_whitespace().nth(1)?.parse().ok()?, text.contains("[MUTED]")))
}

/// Whether a picture has been there for so many minutes. Nobody knows that of one from the future: the
/// clock was wrong when it came.
fn is_picture_due(since: SystemTime, now: SystemTime, minutes: u32) -> bool {
    let most = Duration::from_secs(u64::from(minutes) * 60);
    !most.is_zero() && now.duration_since(since).map_or(true, |time| time >= most)
}

fn is_evening(minutes: u32) -> bool {
    !(6 * 60..18 * 60).contains(&minutes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_connection_is_found_with_every_driver() {
        let folder = std::env::temp_dir().join(format!("undora-net-{}", std::process::id()));
        let found = |cards: &[(&str, bool, &str, &str, &str)]| {
            _ = std::fs::remove_dir_all(&folder);
            for (name, has_device, state, carrier, kind) in cards {
                let card = folder.join(name);
                std::fs::create_dir_all(if *has_device { card.join("device") } else { card.clone() })
                    .unwrap();
                if name.starts_with("wlan") {
                    std::fs::create_dir(card.join("wireless")).unwrap();
                }
                for (file, text) in [("operstate", state), ("carrier", carrier), ("type", kind)] {
                    std::fs::write(card.join(file), format!("{text}\n")).unwrap();
                }
            }
            network_in(&folder)
        };
        let nobody = [("lo", false, "unknown", "1", "772"), ("docker0", false, "up", "1", "1")];
        let (radio, cable) = (("wlan0", true, "up", "1", "1"), ("eth0", true, "up", "1", "1"));
        assert_eq!(found(&nobody), None);
        assert_eq!(found(&[radio]), Some(Network::Radio));
        assert_eq!(found(&[cable]), Some(Network::Cable));
        assert_eq!(found(&[radio, cable]), Some(Network::Cable));
        assert_eq!(found(&[radio, ("eth0", true, "down", "0", "1")]), Some(Network::Radio));
        assert_eq!(found(&[("usb0", true, "unknown", "1", "1")]), Some(Network::Cable));
        assert_eq!(found(&[("ppp0", false, "unknown", "1", "512")]), Some(Network::Radio));
        assert_eq!(found(&[("usb0", true, "unknown", "0", "1"), ("eth0", true, "down", "0", "1")]), None);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn all_radios_are_off_in_a_flight() {
        let folder = std::env::temp_dir().join(format!("undora-radios-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        assert_eq!(is_flying(&folder), None);
        for (name, state) in [("rfkill0", "1\n"), ("rfkill1", "0\n")] {
            std::fs::create_dir_all(folder.join(name)).unwrap();
            std::fs::write(folder.join(name).join("soft"), state).unwrap();
        }
        assert_eq!(is_flying(&folder), Some(false));
        std::fs::write(folder.join("rfkill1/soft"), "1\n").unwrap();
        assert_eq!(is_flying(&folder), Some(true));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_adapter_for_bluetooth_has_any_number() {
        let folder = std::env::temp_dir().join(format!("undora-hci-{}", std::process::id()));
        for name in ["hci2", "hci1", "hci1:42"] {
            std::fs::create_dir_all(folder.join(name)).unwrap();
        }
        assert_eq!(adapter_in(&folder).as_deref(), Some("hci1"));
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(adapter_in(&folder), None);
    }

    #[test]
    fn the_evening_ends_in_the_morning() {
        let at = |hour: u32| is_evening(hour * 60);
        assert_eq!([at(0), at(5), at(6), at(17), at(18), at(23)], [true, true, false, false, true, true]);
    }

    #[test]
    fn a_picture_changes_also_after_sleep() {
        // The clock of the programs stands still meanwhile; that of the day does not.
        let shell = Shell { changed: Some(SystemTime::now()), ..Default::default() };
        let since = shell.changed.unwrap();
        let after = |minutes: u64| since + Duration::from_secs(minutes * 60);
        assert!(!is_picture_due(since, after(59), 60));
        assert!(is_picture_due(since, after(60), 60));
        assert!(!is_picture_due(since, after(6000), 0));
        assert!(is_picture_due(after(6000), since, 60));
    }

    #[test]
    fn a_low_battery_is_told_once() {
        assert!(is_warning_due(Some((11, false)), Some((10, false))));
        assert!(is_warning_due(Some((8, true)), Some((8, false))));
        assert!(!is_warning_due(Some((10, false)), Some((9, false))));
        assert!(!is_warning_due(Some((11, true)), Some((10, true))));
        assert!(!is_warning_due(None, None));
    }

    #[test]
    fn batteries_of_the_computer_count() {
        let folder = std::env::temp_dir().join(format!("undora-battery-{}", std::process::id()));
        let add = |name: &str, files: &[(&str, &str)]| {
            std::fs::create_dir_all(folder.join(name)).unwrap();
            for (file, text) in files {
                std::fs::write(folder.join(name).join(file), format!("{text}\n")).unwrap();
            }
        };
        assert_eq!(battery_in(&folder), None);
        add("AC", &[("type", "Mains"), ("online", "1")]);
        add(
            "mouse",
            &[("type", "Battery"), ("scope", "Device"), ("capacity", "5"), ("status", "Discharging")],
        );
        assert_eq!(battery_in(&folder), None);
        add("BAT0", &[("type", "Battery"), ("capacity", "104"), ("status", "Full")]);
        assert_eq!(battery_in(&folder), Some((100, false)));
        add("BAT1", &[("type", "Battery"), ("capacity", "50"), ("status", "Charging")]);
        assert_eq!(battery_in(&folder), Some((75, true)));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn silence_is_seen() {
        assert_eq!(read_sound("Volume: 0.40 [MUTED]\n"), Some((0.4, true)));
        assert_eq!(read_sound("Volume: 1.00\n"), Some((1.0, false)));
        assert_eq!(read_sound(""), None);
    }
}
