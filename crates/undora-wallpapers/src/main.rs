//! Writes the wallpapers that people can choose beside the usual one into a folder, and a small
//! picture of each. The way of drawing comes from the wallpapers of Ochre OS.

mod field;
mod papers;

use field::{HEIGHT, Picture, WIDTH};
use std::path::Path;
use std::process::ExitCode;

/// The small ones are this many times smaller.
const SMALLER: usize = 8;

fn main() -> ExitCode {
    let Some(folder) = std::env::args().nth(1) else {
        eprintln!("Usage: undora-wallpapers <folder>");
        return ExitCode::FAILURE;
    };
    match write(Path::new(&folder)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("cannot write the wallpapers to {folder}: {error}");
            ExitCode::FAILURE
        }
    }
}

fn write(folder: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(folder.join("small"))?;
    std::thread::scope(|scope| {
        let all = papers::ALL.map(|(name, draw)| {
            scope.spawn(move || {
                let (picture, file) = (draw(), format!("{name}.png"));
                write_png(&folder.join(&file), WIDTH, HEIGHT, &bytes(&picture))?;
                let small = bytes(&shrink(&picture));
                write_png(&folder.join("small").join(&file), WIDTH / SMALLER, HEIGHT / SMALLER, &small)
            })
        });
        all.into_iter().try_for_each(|one| one.join().expect("drawing does not fail"))
    })
}

fn bytes(picture: &Picture) -> Vec<u8> {
    picture.iter().flatten().map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8).collect()
}

/// Each new pixel is the middle of those in its place.
fn shrink(picture: &Picture) -> Picture {
    let mut small = Picture::new();
    for top in (0..HEIGHT).step_by(SMALLER) {
        for left in (0..WIDTH).step_by(SMALLER) {
            let mut sum = [0.0; 3];
            for row in top..top + SMALLER {
                for pixel in &picture[row * WIDTH + left..][..SMALLER] {
                    (0..3).for_each(|part| sum[part] += pixel[part]);
                }
            }
            small.push(sum.map(|part| part / (SMALLER * SMALLER) as f32));
        }
    }
    small
}

fn write_png(path: &Path, width: usize, height: usize, bytes: &[u8]) -> std::io::Result<()> {
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut encoder = png::Encoder::new(file, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_compression(png::Compression::High);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(bytes)?;
    Ok(writer.finish()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_pictures_have_the_colors_of_the_large_ones() {
        let mut picture = vec![[0.5, 0.25, 1.0]; WIDTH * HEIGHT];
        picture[0] = [0.5 + 64.0, 0.25, 1.0];
        let small = shrink(&picture);
        assert_eq!(small.len(), WIDTH * HEIGHT / SMALLER / SMALLER);
        assert_eq!((small[0], small[1]), ([1.5, 0.25, 1.0], [0.5, 0.25, 1.0]));
        assert_eq!(bytes(&vec![[2.0, -1.0, 0.5]]), [255, 0, 128]);
    }
}
