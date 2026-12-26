//! The wallpapers. The lower left is calm in each, because the clock of the desktop is there.

use crate::field::{
    Dice, Field, HEIGHT, Hills, Picture, Sheets, WIDE, WIDTH, blur, color, field, mix, slope, spread,
};

type Draw = fn() -> Picture;

pub const ALL: [(&str, Draw); 6] = [
    ("plume", plume),
    ("geode", geode),
    ("tide", tide),
    ("ember", ember),
    ("pebbles", pebbles),
    ("mist", mist),
];

/// Levels with beds between them that are not all as thick.
fn beds(seed: u64, count: usize, least: f32, from: f32, to: f32) -> Vec<f32> {
    let mut dice = Dice(seed);
    let beds: Vec<f32> = (0..=count).map(|_| dice.roll(least, 1.7)).collect();
    let (all, mut sum) = (beds.iter().sum::<f32>(), 0.0);
    let level = |bed: &f32| {
        sum += bed;
        from + (to - from) * sum / all
    };
    beds[..count].iter().map(level).collect()
}

/// The feathers of the phoenix, from the violet of the night to its gold.
fn plume() -> Picture {
    let (large, small) = (Hills::new(41, 1.3), Hills::new(9, 3.2));
    let ground = field(|x, y| {
        let (along, across) = (0.80 * x - 0.60 * y, 0.60 * x + 0.80 * (1.0 - y));
        across + 0.24 * large.at(x, y) + 0.07 * small.at(x, y) + 0.09 * (2.6 * along + 0.4).sin()
    });
    let colors = [
        0x241548, 0x35206B, 0x4A2C8C, 0x3E2478, 0x6A3A9E, 0x8E479F, 0x7A3C97, 0xB8528F, 0xD9627C, 0xC45583,
        0xEE7B64, 0xF79A57, 0xE98A55, 0xFDBB6B, 0xFFD794,
    ];
    Sheets { shadow: 0.40, reach: 18, bend: 0.12 }.draw(
        &spread(ground),
        &beds(5, 14, 0.6, 0.06, 0.98),
        &colors,
    )
}

/// A stone that was cut open, with crystals in the middle.
fn geode() -> Picture {
    let (large, small) = (Hills::new(77, 2.0), Hills::new(23, 5.0));
    let ground = field(|x, y| {
        let (x0, y0) = (x - 1.26, y - 0.44);
        let ripple = 0.026 * (3.0 * y0.atan2(x0) + 0.9).sin();
        let far = (x0 * 0.84).hypot(y0 * 1.06) + 0.15 * large.at(x, y) + 0.03 * small.at(x, y) + ripple;
        1.0 - (far / 1.5).clamp(0.0, 1.0)
    });
    let colors = [
        0x0F1B3D, 0x15264F, 0x1D3568, 0x182C59, 0x264A8A, 0x3566B0, 0x2B569B, 0x4C86CE, 0x74ABE4, 0xFFB65C,
        0x5C95D8, 0x97C6F0, 0xBADCF7, 0xF08A4B, 0xD6ECFB, 0xEAF6FE, 0xF7FCFF,
    ];
    Sheets { shadow: 0.36, reach: 12, bend: 0.13 }.draw(&ground, &beds(31, 16, 0.4, 0.12, 0.96), &colors)
}

/// The sea at the beach, from the deep to the sand.
fn tide() -> Picture {
    let (large, small) = (Hills::new(58, 1.8), Hills::new(13, 4.2));
    let ground =
        field(|x, y| 0.55 * x / WIDE + 0.45 * (1.0 - y) + 0.20 * large.at(x, y) + 0.055 * small.at(x, y));
    let colors = [
        0x062B3A, 0x0A3A4B, 0x0D4C5C, 0x115F6C, 0x17747C, 0x218B8C, 0x37A39B, 0x5ABCAD, 0x8BD3C0, 0xC3E8D3,
        0xF3EBCB, 0xF8D49A,
    ];
    let levels: Vec<f32> = (0..11).map(|step| 0.18 + 0.073 * step as f32).collect();
    Sheets { shadow: 0.34, reach: 22, bend: 0.10 }.draw(&spread(ground), &levels, &colors)
}

/// Almost nothing, for those who want to look at their work.
fn mist() -> Picture {
    let (large, small) = (Hills::new(16, 1.3), Hills::new(3, 3.0));
    let ground = field(|x, y| 0.7 * y + 0.25 * x / WIDE + 0.26 * large.at(x, y) + 0.03 * small.at(x, y));
    let colors = [0xF7F5FC, 0xF1EEFA, 0xEAE6F6, 0xE3DDF2, 0xDAD3EE, 0xCFC6E8];
    Sheets { shadow: 0.13, reach: 28, bend: 0.03 }.draw(
        &spread(ground),
        &[0.24, 0.40, 0.56, 0.72, 0.87],
        &colors,
    )
}

/// The ash of the nest, with the fire still in it.
fn ember() -> Picture {
    const SIZE: f32 = 0.125;
    let mut dice = Dice(12);
    let (columns, rows) = ((WIDE / SIZE) as usize + 4, (1.0 / SIZE / 0.866) as usize + 4);
    let mut stones = Vec::new();
    for row in 0..rows {
        for column in 0..columns {
            let mut away = || dice.roll(-0.25, 0.25) * SIZE;
            let x = (column as f32 - 1.5 + 0.5 * (row % 2) as f32) * SIZE + away();
            let y = (row as f32 - 1.5) * SIZE * 0.866 + away();
            stones.push((x, y));
        }
    }
    let faces: Vec<[f32; 3]> =
        stones.iter().map(|_| [dice.roll(0.0, 1.0), dice.roll(-1.0, 1.0), dice.roll(-1.0, 1.0)]).collect();
    let (rough, flicker) = (Hills::new(4, 6.0), Hills::new(27, 3.0));
    let place = |index: usize| {
        let place = |index: usize| (index as f32 + 0.5) / HEIGHT as f32;
        (place(index % WIDTH), place(index / WIDTH))
    };
    // Which stone is the nearest, and how far its edge is.
    let nearest: Vec<(usize, f32)> = (0..WIDTH * HEIGHT)
        .map(|index| {
            let (x, y) = place(index);
            let row = (y / SIZE / 0.866 + 1.5) as usize;
            let (mut first, mut second, mut which) = (9.0_f32, 9.0_f32, 0);
            for row in row.saturating_sub(2)..(row + 4).min(rows) {
                let column = (x / SIZE + 1.5) as usize;
                for column in column.saturating_sub(2)..(column + 4).min(columns) {
                    let number = row * columns + column;
                    let far = (x - stones[number].0).hypot(y - stones[number].1);
                    if far < first {
                        (second, first, which) = (first, far, number);
                    } else {
                        second = second.min(far);
                    }
                }
            }
            (which, 0.5 * (second - first))
        })
        .collect();
    let heat = field(|x, y| {
        let far = ((x - 1.36) / 0.40).powi(2) + ((y - 0.42) / 0.32).powi(2);
        (-far).exp() * (0.80 + 0.30 * flicker.at(x, y))
    });
    let edge: Field = nearest.iter().map(|near| ((near.1 - 0.0024) * 960.0).clamp(0.0, 1.0)).collect();
    // The light of the cracks on the stones.
    let light = blur(edge.iter().zip(&heat).map(|(edge, heat)| (1.0 - edge) * heat).collect(), 14);
    (0..WIDTH * HEIGHT)
        .map(|index| {
            let ((x, y), (which, gap)) = (place(index), nearest[index]);
            let [high, right, down] = faces[which];
            let lean = (right * (x - stones[which].0) + down * (y - stones[which].1)) / SIZE;
            let shade = 0.15 + 0.5 * high + 0.35 * lean + 0.08 * rough.at(x, y);
            let stone = ramp(shade, &[0x15122A, 0x201B3D, 0x2E2754, 0x40376D]);
            let rim = 0.10 * (-(gap - 0.0024).max(0.0) / 0.006).exp();
            let glow = ramp(heat[index], &[0x0B0918, 0x5B1D3A, 0xD2542B, 0xFFA63F, 0xFFE3A6]);
            let pixel = mix(glow, mix(stone, [1.0; 3], rim), edge[index]);
            let warm = color(0xF08A3C).map(|part| part * light[index] * 0.85 * edge[index]);
            [0, 1, 2].map(|part| pixel[part] + warm[part])
        })
        .collect()
}

/// Round stones from the river, each with its own bands.
fn pebbles() -> Picture {
    const STONES: [(f32, f32, f32, f32, f32, [u32; 3]); 10] = [
        (1.44, 0.29, 0.250, 0.86, 0.3, [0xF29A3F, 0xF7B765, 0xE07F2E]),
        (0.98, 0.20, 0.165, 0.80, -0.5, [0x6A57D5, 0x8778E6, 0x5443B8]),
        (1.06, 0.60, 0.205, 0.88, 0.7, [0x2B9C96, 0x55B9AE, 0x1C7F7D]),
        (1.52, 0.78, 0.190, 0.82, -0.3, [0xD9546B, 0xEB7F87, 0xBC3E58]),
        (0.62, 0.27, 0.120, 0.84, 0.9, [0xF6D28A, 0xFBE3B2, 0xE9B964]),
        (0.78, 0.52, 0.085, 0.90, 0.1, [0xE97B52, 0xF49C76, 0xD0623C]),
        (1.27, 0.94, 0.120, 0.86, 0.4, [0x4B86D0, 0x78A8E4, 0x346CB4]),
        (0.86, 0.90, 0.100, 0.84, -0.8, [0x9A5BB5, 0xB780CD, 0x7D4399]),
        (1.75, 0.53, 0.125, 0.88, 0.2, [0x35406E, 0x525F94, 0x262F56]),
        (0.42, 0.10, 0.070, 0.86, 0.0, [0xB9AEE8, 0xD3CBF4, 0x9C8FDA]),
    ];
    let wave = Hills::new(63, 2.0);
    let mut picture: Picture = (0..WIDTH * HEIGHT)
        .map(|index| {
            let place = |index: usize| (index as f32 + 0.5) / HEIGHT as f32;
            let (x, y) = (place(index % WIDTH), place(index / WIDTH));
            ramp(0.6 * y + 0.4 * x / WIDE + 0.10 * wave.at(x, y), &[0xF8F5FB, 0xE6E0EF])
        })
        .collect();
    for (number, (left, top, radius, flat, turn, colors)) in STONES.into_iter().enumerate() {
        let (shape, bands) = (Hills::new(80 + number as u64, 4.0), Hills::new(120 + number as u64, 3.0));
        // How far a place is from the middle, where 1 is the edge.
        let far = field(|x, y| {
            let (right, down) = (x - left, y - top);
            let (along, across) =
                (right * turn.cos() + down * turn.sin(), down * turn.cos() - right * turn.sin());
            along.hypot(across / flat) / radius * (1.0 + 0.05 * shape.at(x, y))
        });
        let cover: Field =
            far.iter().map(|far| ((1.0 - far) * radius * HEIGHT as f32 + 0.5).clamp(0.0, 1.0)).collect();
        let shadow = blur(cover.clone(), 22);
        let high: Field = far.iter().map(|far| radius * (1.0 - far.min(1.0).powi(3)).sqrt()).collect();
        let bent = blur(high, 6);
        for (index, pixel) in picture.iter_mut().enumerate() {
            let (x, y) = (index % WIDTH, index / WIDTH);
            let dark = shadow[y.saturating_sub(20) * WIDTH + (x + 12).min(WIDTH - 1)];
            let ground = pixel.map(|part| part * (1.0 - 0.36 * dark * (1.0 - cover[index])));
            if cover[index] == 0.0 {
                *pixel = ground;
                continue;
            }
            let (x, y) = (x as f32 / HEIGHT as f32, y as f32 / HEIGHT as f32);
            let along = (x - left) * turn.sin() + (y - top) * turn.cos() + 0.05 * bands.at(x, y);
            let band = (along / radius * 9.0).sin();
            let stone = color(colors[0]);
            let stone = mix(stone, color(colors[1]), ((band - 0.45) * 7.0).clamp(0.0, 1.0));
            let stone = mix(stone, color(colors[2]), ((-band - 0.80) * 9.0).clamp(0.0, 1.0));
            let (right, down) = slope(&bent, index);
            let (right, down) = (right * HEIGHT as f32, down * HEIGHT as f32);
            // The light comes from above and a little from the right.
            let long = (1.0 + right * right + down * down).sqrt();
            let light = (1.0 + 0.8 * down - 0.5 * right) / long / 1.37;
            let shine = light.max(0.0).powi(40) * 0.28;
            let stone = stone.map(|part| part * (0.62 + 0.46 * light.max(-0.4)) + shine);
            *pixel = mix(ground, stone, cover[index]);
        }
    }
    picture
}

/// The color at a place between the first one, at 0, and the last one, at 1.
fn ramp(place: f32, colors: &[u32]) -> [f32; 3] {
    let place = place.clamp(0.0, 1.0) * (colors.len() - 1) as f32;
    let first = (place as usize).min(colors.len() - 2);
    let far = place - first as f32;
    mix(color(colors[first]), color(colors[first + 1]), far * far * (3.0 - 2.0 * far))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_rise_between_their_ends() {
        let levels = beds(5, 14, 0.6, 0.06, 0.98);
        assert_eq!(levels.len(), 14);
        assert!(levels.windows(2).all(|two| two[0] < two[1]));
        assert!(levels[0] > 0.06 && levels[13] < 0.98);
    }

    #[test]
    fn a_ramp_starts_and_ends_with_its_colors() {
        let colors = [0x000000, 0x804020, 0xFFFFFF];
        assert_eq!(ramp(-1.0, &colors), [0.0; 3]);
        assert_eq!(ramp(0.5, &colors), color(0x804020));
        assert_eq!(ramp(2.0, &colors), [1.0; 3]);
    }
}
