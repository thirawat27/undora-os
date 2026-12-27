//! The wallpaper behind the bar and the panels, as if through frosted glass.
//!
//! It is computed once for each wallpaper, from a copy so small that the screen itself makes it soft.
//! So it costs almost nothing, and works without a graphics card too.

use super::*;

/// How many colors stand side by side.
const WIDE: usize = 96;
/// How far each of them runs into its neighbors, and how often.
const REACH: usize = 4;
const PASSES: usize = 3;

pub struct Frost {
    size: (usize, usize),
    /// 8 bit RGBA.
    pixels: Vec<u8>,
    /// The color that stands out in the picture, if one does.
    pub color: Option<u32>,
    /// From black, 0, to white, 1.
    bright: f32,
    /// Another one for every wallpaper.
    turn: u64,
}

impl Frost {
    /// From a wallpaper, whose bytes are blue, green, red and one that means nothing.
    pub fn of(pixels: &[u8], (width, height): (u32, u32), turn: u64) -> Option<Self> {
        let (width, height) = (width as usize, height as usize);
        if width == 0 || height == 0 || pixels.len() < width * height * 4 {
            return None;
        }
        let wide = WIDE.min(width);
        let size = (wide, (height * wide / width).clamp(1, height));
        // A few places of each field are enough: it is made soft anyway.
        const LOOKS: usize = 6;
        let mut fields = Vec::with_capacity(size.0 * size.1);
        for y in 0..size.1 {
            for x in 0..size.0 {
                let mut sum = [0.0; 3];
                for look in 0..LOOKS * LOOKS {
                    let across = (x * LOOKS + look % LOOKS) * width / (size.0 * LOOKS);
                    let down = (y * LOOKS + look / LOOKS) * height / (size.1 * LOOKS);
                    let at = (down * width + across) * 4;
                    for (sum, part) in sum.iter_mut().zip([pixels[at + 2], pixels[at + 1], pixels[at]]) {
                        *sum += f32::from(part);
                    }
                }
                fields.push(sum.map(|sum| sum / (LOOKS * LOOKS) as f32));
            }
        }
        let color = main_color(&fields);
        let bright = |[r, g, b]: &[f32; 3]| (r * 0.3 + g * 0.59 + b * 0.11) / 255.0;
        let bright = fields.iter().map(bright).sum::<f32>() / fields.len() as f32;
        for _ in 0..PASSES {
            fields = soften(&fields, size, true);
            fields = soften(&fields, size, false);
        }
        let pixels =
            fields.iter().flat_map(|[r, g, b]| [r.round() as u8, g.round() as u8, b.round() as u8, 255]);
        Some(Self { size, pixels: pixels.collect(), color, bright, turn })
    }

    /// How much of what the person wants to see of it goes well with light panels.
    fn much_in_light(&self) -> f32 {
        (self.bright + 0.3).clamp(0.4, 1.0)
    }

    /// The picture for this interface. Each has its own memory.
    fn image(&self, ui: &mut Ui) -> Option<ImageId> {
        let id = Id::new("frost");
        let known = ui.ctx.get::<Option<(ImageId, u64)>>(id);
        if let Some((image, turn)) = known
            && turn == self.turn
        {
            return Some(image);
        }
        let (width, height) = (self.size.0 as u32, self.size.1 as u32);
        let image = match known {
            Some((image, _)) if ui.ctx.update_image(image, width, height, self.pixels.clone()) => image,
            _ => ui.ctx.add_image(width, height, self.pixels.clone())?,
        };
        ui.ctx.set(id, Some((image, self.turn)));
        Some(image)
    }
}

/// What a panel shows of it: which part, and how strongly.
pub(super) struct Glass {
    frost: Rc<Frost>,
    part: Rect,
    strength: f32,
    /// How much of its light it keeps: white letters need a dark ground, whatever the wallpaper is.
    light: f32,
}

impl Glass {
    pub(super) fn paint(&self, ui: &mut Ui, place: Rect, corners: f32) {
        if let Some(image) = self.frost.image(ui) {
            let light = self.light;
            let tint = Color { r: light, g: light, b: light, a: self.strength };
            ui.painter().image_part(place, corners, image, self.part, tint);
        }
    }
}

impl Shell {
    /// Another wallpaper is on this screen.
    pub fn follow_wallpaper(&mut self, screen: u32, pixels: &[u8], size: (u32, u32)) {
        self.turn_of_frost += 1;
        if let Some(frost) = Frost::of(pixels, size, self.turn_of_frost) {
            self.frosts.insert(screen, Rc::new(frost));
        }
        self.follow_picture();
    }

    /// Takes the accent from the picture of the wallpaper, if the person wants that. Ours has its own,
    /// which stays the same while its sky changes with the hours.
    pub(super) fn follow_picture(&mut self) {
        let style = &self.style;
        if !style.accent_of_picture {
            return;
        }
        let is_ours = style.picture.is_none() && style.ground.is_none();
        // Of more than one screen always the same one.
        let first = self.frosts.iter().min_by_key(|(screen, _)| **screen).map(|(_, frost)| frost.color);
        let color = match first {
            _ if is_ours => style::ACCENTS[0],
            Some(color) => color.unwrap_or(style::ACCENTS[6]),
            None => return,
        };
        if color != self.style.accent {
            self.style.accent = color;
            self.later(settings::Act::Accent);
        }
    }

    /// What is behind a view that is so large.
    pub(super) fn glass(&self, view: View, size: Vec2) -> Option<Glass> {
        let frost = self.frosts.get(&self.here).or_else(|| self.frosts.values().next())?.clone();
        let screen = vec2(self.screen.0 as f32, self.screen.1 as f32);
        if !self.style.frosted || screen.x <= 0.0 || screen.y <= 0.0 {
            return None;
        }
        // The keyboard on the screen stands at the bottom, and all others make room for it.
        let floor = if view == View::Board { screen.y } else { screen.y - self.board_height() };
        let is_first = (view == View::Start) != self.language.starts_right();
        let above = self.style.bar_above;
        let floor = if above { floor } else { floor - BAR_ZONE };
        let top = if above { BAR_ZONE } else { 0.0 };
        let middle = vec2(screen.x - size.x, top + floor - size.y) / 2.0;
        let beside = if above { BAR_ZONE } else { floor - size.y };
        let corner = match view {
            View::Bar => vec2(0.0, if above { 0.0 } else { screen.y - size.y }),
            View::Start | View::Quick => vec2(if is_first { 0.0 } else { screen.x - size.x }, beside),
            View::Choices => vec2(self.choices_left() as f32, beside),
            View::Peek => vec2(self.peek_left() as f32, beside),
            View::Level | View::Board => vec2(middle.x, floor - size.y),
            View::Overview => Vec2::ZERO,
            _ => middle,
        };
        let part = rect(corner.x / screen.x, corner.y / screen.y, size.x / screen.x, size.y / screen.y);
        // The overview has cards of its own in front.
        let solid = if view == View::Overview { 45 } else { self.style.solid };
        let light = if self.dark { 0.6 } else { 1.0 };
        // Light panels would be gray and dull with much of a dark picture in them.
        let much = if self.dark { 1.0 } else { frost.much_in_light() };
        Some(Glass { frost, part, strength: (1.0 - solid as f32 / 100.0) * much, light })
    }
}

/// Each field becomes the middle of those beside it, in one direction.
fn soften(fields: &[[f32; 3]], (wide, high): (usize, usize), across: bool) -> Vec<[f32; 3]> {
    let mut soft = Vec::with_capacity(fields.len());
    for y in 0..high {
        for x in 0..wide {
            let (at, most) = if across { (x, wide) } else { (y, high) };
            let near = at.saturating_sub(REACH)..(at + REACH + 1).min(most);
            let count = near.len() as f32;
            let mut sum = [0.0; 3];
            for other in near {
                let field = if across { fields[y * wide + other] } else { fields[other * wide + x] };
                sum = std::array::from_fn(|part| sum[part] + field[part]);
            }
            soft.push(sum.map(|sum| sum / count));
        }
    }
    soft
}

/// The strongest color of a picture, dark enough for white letters on it. A gray picture has none.
fn main_color(fields: &[[f32; 3]]) -> Option<u32> {
    const HUES: usize = 24;
    let mut found = [(0.0_f32, 0.0_f32, 0.0_f32); HUES];
    for [r, g, b] in fields {
        let [hue, strength, light] = Color { r: r / 255.0, g: g / 255.0, b: b / 255.0, a: 1.0 }.to_hsv();
        let weight = strength * light;
        // Almost gray says nothing, however much there is of it.
        if weight < 0.12 {
            continue;
        }
        let place = &mut found[((hue * HUES as f32) as usize).min(HUES - 1)];
        *place = (place.0 + weight, place.1 + hue * weight, place.2 + strength * weight);
    }
    let (all, hue, strength) = found.into_iter().max_by(|one, other| one.0.total_cmp(&other.0))?;
    if all < fields.len() as f32 * 0.01 {
        return None;
    }
    let (hue, strength) = (hue / all, (strength / all).clamp(0.45, 0.85));
    let mut light = 0.9;
    while Color::from_hsv(hue, strength, light).contrast(Color::WHITE) < 4.5 && light > 0.2 {
        light -= 0.02;
    }
    Some(style::to_hex(Color::from_hsv(hue, strength, light)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A wallpaper whose left half has one color and whose right half has another.
    fn halves(left: u32, right: u32, (width, height): (u32, u32)) -> Vec<u8> {
        let pixel = |at: u32| {
            let [_, r, g, b] = (if at % width < width / 2 { left } else { right }).to_be_bytes();
            [b, g, r, 255]
        };
        (0..width * height).flat_map(pixel).collect()
    }

    #[test]
    fn frost_is_small_and_soft() {
        let size = (1366, 768);
        let frost = Frost::of(&halves(0xFF0000, 0x0000FF, size), size, 1).unwrap();
        assert_eq!(frost.size, (96, 53));
        assert_eq!(frost.pixels.len(), 96 * 53 * 4);
        let red = |x: usize| frost.pixels[(20 * 96 + x) * 4];
        assert_eq!([red(0), red(95)], [255, 0]);
        // In the middle one runs into the other.
        assert!((60..200).contains(&red(48)));
        // Screens and pictures that nobody has.
        assert!(Frost::of(&[], (0, 0), 1).is_none() && Frost::of(&[0; 8], (100, 100), 1).is_none());
        assert_eq!(Frost::of(&[9, 9, 9, 9], (1, 1), 1).unwrap().size, (1, 1));
    }

    #[test]
    fn a_dark_picture_does_not_make_light_panels_gray() {
        let size = (200, 100);
        let much = |color| Frost::of(&halves(color, color, size), size, 1).unwrap().much_in_light();
        assert_eq!([much(0xD8D0F0), much(0x000000)], [1.0, 0.4]);
        assert!((0.7..0.9).contains(&much(0x808080)));
    }

    #[test]
    fn the_accent_can_be_read_on() {
        let size = (200, 100);
        let color = |left, right| Frost::of(&halves(left, right, size), size, 1).unwrap().color;
        for (left, right) in [(0xFFE000, 0x101010), (0x30E0FF, 0xFFFFFF), (0x208030, 0x777777)] {
            let accent = color(left, right).unwrap();
            assert!(Color::hex(accent).contrast(Color::WHITE) >= 4.4, "{accent:06x}");
            let hue = |color: u32| Color::hex(color).to_hsv()[0];
            assert!((hue(accent) - hue(left)).abs() < 0.03, "{accent:06x} is not like {left:06x}");
        }
        assert_eq!(color(0x808080, 0x202020), None);
    }

    #[test]
    fn the_accent_follows_only_when_it_shall() {
        let size = (40, 20);
        let green = halves(0x208030, 0x208030, size);
        let mut shell = Shell::default();
        shell.style.ground = Some(0x208030);
        let usual = shell.style.accent;
        shell.follow_wallpaper(1, &green, size);
        assert_eq!(shell.style.accent, usual);
        shell.style.accent_of_picture = true;
        shell.follow_picture();
        assert_ne!(shell.style.accent, usual);
        // Ours goes with the usual one.
        shell.style.ground = None;
        shell.follow_picture();
        assert_eq!(shell.style.accent, usual);
    }
}
