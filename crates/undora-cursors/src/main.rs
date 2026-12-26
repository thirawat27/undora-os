//! Writes the Undora theme of mouse pointers into a folder.

mod pointers;
mod shape;

use pointers::{Paint, Pointer};
use shape::Point;
use std::path::Path;
use std::process::ExitCode;

const THEME: &str = "[Icon Theme]
Name=Undora
Comment=The mouse pointers of Undora OS
";
/// The usual ones, and those for screens on which everything is larger.
const SIZES: [u32; 6] = [24, 30, 36, 48, 64, 96];
/// How long each picture of a moving pointer stays, in thousandths of a second.
const DELAY: u32 = 40;
/// A dark line, for light grounds, and around it a white one, for dark grounds.
const LINE: f32 = 1.0;
const OUTLINE: f32 = 2.0;

fn main() -> ExitCode {
    let Some(folder) = std::env::args().nth(1) else {
        eprintln!("Usage: undora-cursors <folder>");
        return ExitCode::FAILURE;
    };
    match write(Path::new(&folder)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("cannot write the pointers to {folder}: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Windows has no links for everybody, so `links` names them, as `ln` reads them.
fn write(folder: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(folder.join("cursors"))?;
    std::fs::write(folder.join("index.theme"), THEME)?;
    let mut links = String::new();
    for pointer in pointers::all() {
        std::fs::write(folder.join("cursors").join(pointer.name), file(&pointer))?;
        links.extend(pointer.others.iter().map(|other| format!("{} {other}\n", pointer.name)));
    }
    std::fs::write(folder.join("links"), links)
}

/// The format of libXcursor: a table of contents, and then every picture.
fn file(pointer: &Pointer) -> Vec<u8> {
    const PICTURE: u32 = 0xFFFD_0002;
    let count = SIZES.len() * pointer.frames.len();
    let mut start = 16 + 12 * count as u32;
    let (mut contents, mut pictures) = (Vec::new(), Vec::new());
    let mut words = vec![u32::from_le_bytes(*b"Xcur"), 16, 0x1_0000, count as u32];
    for size in SIZES {
        let hot = |value: f32| ((value * size as f32 / 32.0) as u32).min(size - 1);
        let still = pointer.frames.len() == 1;
        for index in 0..pointer.frames.len() {
            contents.extend([PICTURE, size, start]);
            let delay = if still { 0 } else { DELAY };
            pictures.extend([
                36,
                PICTURE,
                size,
                1,
                size,
                size,
                hot(pointer.hot.0),
                hot(pointer.hot.1),
                delay,
            ]);
            pictures.extend(draw(pointer, index, size));
            start += 36 + size * size * 4;
        }
    }
    words.extend(contents);
    words.extend(pictures);
    words.into_iter().flat_map(u32::to_le_bytes).collect()
}

/// The pixels from the top left, as alpha, red, green and blue, already multiplied by alpha.
fn draw(pointer: &Pointer, frame: usize, size: u32) -> Vec<u32> {
    let layers = &pointer.frames[frame];
    let scale = 32.0 / size as f32;
    // How much of a pixel is inside, for a distance to its middle.
    let covered = |distance: f32| (0.5 - distance / scale).clamp(0.0, 1.0);
    let whole = |at: Point| {
        let solid = layers.iter().filter(|layer| layer.solid);
        solid.map(|layer| layer.shape.distance(at)).fold(f32::MAX, f32::min)
    };
    let mut pixels = Vec::with_capacity((size * size) as usize);
    for y in 0..size {
        for x in 0..size {
            let seen = ((x as f32 + 0.5) * scale, (y as f32 + 0.5) * scale);
            let at = shape::turned(seen, -pointer.turn);
            let mut pixel = [0.0; 4];
            // The light comes from above, however the picture is turned.
            let below = whole(shape::turned((seen.0, seen.1 - 0.9), -pointer.turn)) - OUTLINE;
            let shadow = 1.0 - ((below + 0.6) / 2.4).clamp(0.0, 1.0);
            over(&mut pixel, 0x1B_1433, 0.34 * shadow * shadow);
            over(&mut pixel, 0xFF_FFFF, covered(whole(at) - OUTLINE));
            over(&mut pixel, 0x24_1640, covered(whole(at) - LINE));
            for layer in layers {
                over(&mut pixel, mixed(layer.paint, seen.1 / 32.0), covered(layer.shape.distance(at)));
            }
            pixels.push(pixel.iter().fold(0, |all, part| all << 8 | (part * 255.0).round() as u32));
        }
    }
    pixels
}

fn mixed([top, bottom]: Paint, part: f32) -> u32 {
    [16, 8, 0].iter().fold(0, |all, place| {
        let [top, bottom] = [top, bottom].map(|color| (color >> place & 0xFF) as f32);
        all << 8 | (top + (bottom - top) * part.clamp(0.0, 1.0)).round() as u32
    })
}

/// Lays a color over a pixel, which has alpha first.
fn over(pixel: &mut [f32; 4], color: u32, alpha: f32) {
    let color = [
        1.0,
        (color >> 16 & 0xFF) as f32 / 255.0,
        (color >> 8 & 0xFF) as f32 / 255.0,
        (color & 0xFF) as f32 / 255.0,
    ];
    for (part, color) in pixel.iter_mut().zip(color) {
        *part = color * alpha + *part * (1.0 - alpha);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn files_have_the_right_form() {
        for pointer in pointers::all() {
            let bytes = file(&pointer);
            let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
            assert_eq!(&bytes[..4], b"Xcur");
            let count = word(12) as usize;
            assert_eq!(count, SIZES.len() * pointer.frames.len());
            let mut end = 16 + 12 * count;
            for index in 0..count {
                let at = word(16 + 12 * index + 8) as usize;
                assert_eq!(at, end, "{}", pointer.name);
                let (width, height) = (word(at + 16), word(at + 20));
                assert!(word(at + 24) < width && word(at + 28) < height, "{}", pointer.name);
                end = at + 36 + (width * height * 4) as usize;
            }
            assert_eq!(end, bytes.len(), "{}", pointer.name);
        }
    }

    #[test]
    fn pictures_are_whole_and_not_cut() {
        for pointer in pointers::all() {
            for frame in 0..pointer.frames.len() {
                let pixels = draw(&pointer, frame, 48);
                let alpha = |x: usize, y: usize| pixels[y * 48 + x] >> 24;
                assert!(pixels.iter().any(|pixel| pixel >> 24 == 255), "{} is empty", pointer.name);
                let edge = (0..48).flat_map(|at| [alpha(at, 0), alpha(0, at), alpha(47, at), alpha(at, 47)]);
                assert!(edge.max().unwrap() < 60, "{} is cut", pointer.name);
                // No color is brighter than its alpha allows.
                let fine =
                    |pixel: &u32| [16, 8, 0].iter().all(|place| pixel >> place & 0xFF <= (pixel >> 24) + 1);
                assert!(pixels.iter().all(fine), "{}", pointer.name);
            }
        }
    }

    #[test]
    fn each_name_is_there_once() {
        let all = pointers::all();
        let names: Vec<&str> =
            all.iter().flat_map(|pointer| pointer.others.iter().copied().chain([pointer.name])).collect();
        assert_eq!(names.iter().collect::<HashSet<_>>().len(), names.len());
        for needed in
            ["default", "left_ptr", "pointer", "text", "wait", "progress", "grab", "nw-resize", "move"]
        {
            assert!(names.contains(&needed), "{needed}");
        }
    }
}
