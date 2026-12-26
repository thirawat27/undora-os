//! Numbers for every pixel, and what can be made from them.

pub const WIDTH: usize = 2560;
pub const HEIGHT: usize = 1440;
/// The width in heights of the picture. All places are in heights.
pub const WIDE: f32 = WIDTH as f32 / HEIGHT as f32;

pub type Color = [f32; 3];
pub type Picture = Vec<Color>;
pub type Field = Vec<f32>;

/// The same numbers every time, so that the pictures do not change.
pub struct Dice(pub u64);

impl Dice {
    pub fn roll(&mut self, least: f32, most: f32) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        least + (most - least) * ((mixed ^ (mixed >> 31)) >> 40) as f32 / (1 << 24) as f32
    }
}

pub fn color(value: u32) -> Color {
    [16, 8, 0].map(|shift| ((value >> shift) & 255) as f32 / 255.0)
}

pub fn mix(from: Color, to: Color, how_far: f32) -> Color {
    [0, 1, 2].map(|part| from[part] + (to[part] - from[part]) * how_far)
}

pub fn field(value: impl Fn(f32, f32) -> f32) -> Field {
    let place = |index: usize| (index as f32 + 0.5) / HEIGHT as f32;
    (0..WIDTH * HEIGHT).map(|index| value(place(index % WIDTH), place(index / WIDTH))).collect()
}

/// Smooth hills between about -1 and 1, some of them in the height of the picture.
pub struct Hills {
    across: f32,
    columns: usize,
    heights: Vec<f32>,
}

impl Hills {
    pub fn new(seed: u64, across: f32) -> Self {
        let (columns, rows) = ((across * WIDE) as usize + 5, across as usize + 5);
        let mut dice = Dice(seed);
        let heights = (0..columns * rows).map(|_| dice.roll(-1.7, 1.7)).collect();
        Self { across, columns, heights }
    }

    pub fn at(&self, x: f32, y: f32) -> f32 {
        // How much the four hills around a place count, which add up to 1.
        let parts = |t: f32| {
            let back = 1.0 - t;
            let near = |t: f32| (3.0 * t * t * t - 6.0 * t * t + 4.0) / 6.0;
            [back * back * back / 6.0, near(t), near(back), t * t * t / 6.0]
        };
        let (x, y) = (x.max(0.0) * self.across, y.max(0.0) * self.across);
        let (left, top) = (x as usize, y as usize);
        let (across, down) = (parts(x.fract()), parts(y.fract()));
        let mut height = 0.0;
        for (row, down) in down.into_iter().enumerate() {
            let hills = &self.heights[(top + row) * self.columns + left..];
            height += down * across.iter().zip(hills).map(|(part, hill)| part * hill).sum::<f32>();
        }
        height
    }
}

/// From 0 at the lowest place to 1 at the highest one.
pub fn spread(field: Field) -> Field {
    let least = field.iter().copied().fold(f32::MAX, f32::min);
    let most = field.iter().copied().fold(f32::MIN, f32::max);
    field.into_iter().map(|value| (value - least) / (most - least)).collect()
}

/// How much the field changes from this pixel to the next one, to the right and down.
pub fn slope(field: &Field, index: usize) -> (f32, f32) {
    let (x, y) = (index % WIDTH, index / WIDTH);
    let between = |before: usize, after: usize, count: usize| (field[after] - field[before]) / count as f32;
    let (left, right) = (x.saturating_sub(1), (x + 1).min(WIDTH - 1));
    let (above, below) = (y.saturating_sub(1), (y + 1).min(HEIGHT - 1));
    (
        between(y * WIDTH + left, y * WIDTH + right, right - left),
        between(above * WIDTH + x, below * WIDTH + x, below - above),
    )
}

/// Three times the middle of the neighbors, which is close to a bell.
pub fn blur(mut field: Field, radius: usize) -> Field {
    let mut line = Vec::new();
    let mut smooth = |field: &mut Field, start: usize, step: usize, count: usize| {
        line.clear();
        line.extend((0..count).map(|index| field[start + index * step]));
        let at = |index: isize| line[index.clamp(0, count as isize - 1) as usize];
        let reach = radius as isize;
        let mut sum: f32 = (-reach..=reach).map(at).sum();
        for index in 0..count {
            field[start + index * step] = sum / (2 * radius + 1) as f32;
            sum += at(index as isize + reach + 1) - at(index as isize - reach);
        }
    };
    for _ in 0..3 {
        (0..HEIGHT).for_each(|row| smooth(&mut field, row * WIDTH, 1, WIDTH));
        (0..WIDTH).for_each(|column| smooth(&mut field, column, WIDTH, HEIGHT));
    }
    field
}

/// How sheets that lie on each other look.
pub struct Sheets {
    /// How dark the shadows are, and how far they reach.
    pub shadow: f32,
    pub reach: usize,
    /// How much brighter a sheet is at its edge, where it bends up.
    pub bend: f32,
}

impl Sheets {
    /// Each sheet covers where the field is above its level, and throws a soft shadow on what is
    /// under it. The first color is under all of them.
    pub fn draw(&self, field: &Field, levels: &[f32], colors: &[u32]) -> Picture {
        let mut picture = vec![color(colors[0]); WIDTH * HEIGHT];
        let steep: Field = (0..field.len())
            .map(|index| {
                let (right, down) = slope(field, index);
                right.hypot(down) + 1e-6
            })
            .collect();
        for (number, &level) in levels.iter().enumerate() {
            let cover: Field = field
                .iter()
                .zip(&steep)
                .map(|(value, steep)| ((value - level) / steep + 0.5).clamp(0.0, 1.0))
                .collect();
            let dark = blur(cover.clone(), self.reach);
            let next = levels.get(number + 1).copied().unwrap_or(level + 0.1);
            let sheet = color(colors[number + 1]);
            for (index, pixel) in picture.iter_mut().enumerate() {
                // The light comes from above and a little from the right.
                let (x, y) = (index % WIDTH, index / WIDTH);
                let (x, y) = ((x + self.reach / 4).min(WIDTH - 1), y.saturating_sub(self.reach / 2));
                let shade = 1.0 - self.shadow * dark[y * WIDTH + x] * (1.0 - cover[index]);
                let inside = ((field[index] - level) / (next - level)).clamp(0.0, 1.0);
                let light = 1.0 + self.bend * (0.5 - inside);
                *pixel = mix(pixel.map(|part| part * shade), sheet.map(|part| part * light), cover[index]);
            }
        }
        picture
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hills_are_smooth_and_always_the_same() {
        let (hills, again) = (Hills::new(7, 3.0), Hills::new(7, 3.0));
        for step in 0..200 {
            let (x, y) = (step as f32 * WIDE / 200.0, step as f32 / 200.0);
            assert_eq!(hills.at(x, y), again.at(x, y));
            assert!((hills.at(x, y) - hills.at(x + 0.001, y)).abs() < 0.02);
            assert!(hills.at(x, y).abs() < 1.7);
        }
    }

    #[test]
    fn a_blur_keeps_what_is_even() {
        let even = blur(vec![0.5; WIDTH * HEIGHT], 9);
        assert!(even.iter().all(|value| (value - 0.5).abs() < 0.001));
    }

    #[test]
    fn a_field_is_spread_from_zero_to_one() {
        assert_eq!(spread(vec![2.0, 4.0, 3.0]), [0.0, 1.0, 0.5]);
    }
}
