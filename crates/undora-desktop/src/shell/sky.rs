//! The sky of the wallpaper goes with the time of the day.

/// The three colors of the sky from this minute of the day on, in the light and the dark look. The
/// colors between two of them are mixed.
const SKIES: [(u32, [u32; 3], [u32; 3]); 8] = [
    (0, NIGHT.0, NIGHT.1),
    (5 * 60, NIGHT.0, NIGHT.1),
    (6 * 60 + 30, [0xC9D6FA, 0xF3DCEC, 0xFFD9C7], [0x6F86C4, 0xA58AC2, 0xD39A9E]),
    (9 * 60, DAY.0, DAY.1),
    (16 * 60, DAY.0, DAY.1),
    (18 * 60 + 15, [0xC4C6F5, 0xF4CFE0, 0xFFC9A8], [0x5F6FB5, 0xA07CB8, 0xD68C86]),
    (20 * 60 + 30, NIGHT.0, NIGHT.1),
    (24 * 60, NIGHT.0, NIGHT.1),
];
const NIGHT: ([u32; 3], [u32; 3]) = ([0xB9C3EE, 0xCFC8F3, 0xDCCDEE], [0x4A5A96, 0x655FA3, 0x82709F]);
/// As in the files.
const DAY: ([u32; 3], [u32; 3]) = ([0xCFDCFB, 0xE9E2FA, 0xF7E4EC], [0x6F86C4, 0x8F86C9, 0xB18FC0]);

/// The three colors of the sky, from above to below.
pub type Sky = [u32; 3];

/// The sky of this minute of the day.
pub fn at(dark: bool, minute: u32) -> Sky {
    let colors = |sky: &(u32, Sky, Sky)| if dark { sky.2 } else { sky.1 };
    let next = SKIES.iter().position(|sky| sky.0 > minute).unwrap_or(SKIES.len() - 1);
    let (from, to) = (&SKIES[next - 1], &SKIES[next]);
    let part = f64::from(minute.min(to.0) - from.0) / f64::from(to.0 - from.0);
    let (from, to) = (colors(from), colors(to));
    std::array::from_fn(|index| {
        [16, 8, 0].into_iter().fold(0, |all, place| {
            let [from, to] = [from, to].map(|sky| f64::from(sky[index] >> place & 0xFF));
            (all << 8) | (from + (to - from) * part).round() as u32
        })
    })
}

/// Gives the drawing, which has the sky of the day, another one.
pub fn paint(drawing: &str, dark: bool, sky: Sky) -> String {
    let files = if dark { DAY.1 } else { DAY.0 };
    files.into_iter().zip(sky).fold(drawing.to_string(), |drawing, (old, new)| {
        drawing.replace(&format!("stop-color=\"#{old:06x}\""), &format!("stop-color=\"#{new:06x}\""))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sky_goes_with_the_day() {
        let files = [
            (false, include_str!("../../../../assets/wallpaper/undora-light.svg")),
            (true, include_str!("../../../../assets/wallpaper/undora-dark.svg")),
        ];
        for (dark, drawing) in files {
            let paint = |drawing: &str, dark: bool, minute: u32| paint(drawing, dark, at(dark, minute));
            assert_eq!(paint(drawing, dark, 12 * 60), drawing);
            let night = paint(drawing, dark, 0);
            assert_ne!(night, drawing);
            assert_eq!(paint(drawing, dark, 23 * 60 + 59), night);
            assert_eq!(paint(drawing, dark, 9999), night);
            assert_eq!(night.len(), drawing.len());
            // All three colors of the file are found.
            let day = if dark { DAY.1 } else { DAY.0 };
            assert!(day.iter().all(|color| !night.contains(&format!("stop-color=\"#{color:06x}\""))));
        }
    }
}
