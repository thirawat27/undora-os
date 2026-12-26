//! What the computer plays on, and what it hears with.

use super::*;

/// A way for sound out of the computer, or into it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Device {
    pub number: String,
    pub name: String,
    pub chosen: bool,
}

/// What the computer can play on, and what it can hear with.
pub fn sound_devices() -> [Vec<Device>; 2] {
    ask(&["wpctl", "status"]).map(|text| read_devices(&text)).unwrap_or_default()
}

fn read_devices(text: &str) -> [Vec<Device>; 2] {
    let mut found = [Vec::new(), Vec::new()];
    let (mut is_audio, mut into) = (false, None);
    for line in text.lines() {
        // The lines hang on a tree, which `wpctl` draws in Unicode or in ASCII.
        let text = line.trim_start_matches(|letter: char| !letter.is_ascii_alphanumeric() && letter != '*');
        match text.trim_end() {
            "Audio" => is_audio = true,
            "Video" | "Settings" => is_audio = false,
            "Sinks:" => into = Some(0),
            "Sources:" => into = Some(1),
            other if other.ends_with(':') => into = None,
            other => {
                let (chosen, other) = (other.starts_with('*'), other.trim_start_matches(['*', ' ']));
                let Some((number, name)) = other.split_once(". ") else { continue };
                if let (true, Some(into)) = (is_audio && number.parse::<u32>().is_ok(), into) {
                    let name = name.split(" [vol").next().unwrap_or(name).trim().to_string();
                    found[into].push(Device { number: number.to_string(), name, chosen });
                }
            }
        }
    }
    found
}

/// How loud the microphone is.
pub fn hearing() -> Option<f32> {
    let answer = ask(&["wpctl", "get-volume", "@DEFAULT_AUDIO_SOURCE@"])?;
    answer.split_whitespace().nth(1)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_are_read() {
        let text = "PipeWire 'pipewire-0'\n └─ Clients:\n        33. WirePlumber [1.4.2]\n\nAudio\n ├─ Devices:\n \
            │      40. Card [alsa]\n │  \n ├─ Sinks:\n │  *   35. Built-in Audio Analog Stereo [vol: 0.40]\n │      \
            61. HDMI. Left [vol: 1.00 MUTED]\n │  \n ├─ Sources:\n │  *   36. Microphone [vol: 1.00]\n ├─ Filters:\n \
            │      70. Echo [vol: 1.00]\n └─ Streams:\n        80. Firefox\n\nVideo\n ├─ Sources:\n │  *   50. Camera\n";
        let [outputs, inputs] = read_devices(text);
        let short = |device: &Device| (device.number.clone(), device.name.clone(), device.chosen);
        assert_eq!(
            outputs.iter().map(short).collect::<Vec<_>>(),
            [
                ("35".to_string(), "Built-in Audio Analog Stereo".to_string(), true),
                ("61".to_string(), "HDMI. Left".to_string(), false)
            ]
        );
        assert_eq!(
            inputs.iter().map(short).collect::<Vec<_>>(),
            [("36".to_string(), "Microphone".to_string(), true)]
        );
        assert_eq!(read_devices(""), [vec![], vec![]]);
    }
}
