//! The small parts from which the views are drawn.

use super::*;
use std::borrow::Cow;

/// A place that can be clicked, and shows when the pointer is over it.
pub fn spot(ui: &mut Ui, name: impl std::hash::Hash, place: Rect, on: bool) -> Response {
    let id = ui.name(name);
    let r = ui.interact(id, place, Sense::Click);
    if r.hovered {
        ui.ctx.set_cursor(Cursor::Hand);
    }
    let strength = if on || r.held {
        1.0
    } else if r.hovered {
        0.7
    } else {
        0.0
    };
    let strength = ui.ctx.animate(id.with("light"), strength, Motion::SMOOTH);
    let color = ui.surface.fill().fade(strength);
    ui.painter().fill(place, 12.0, color);
    ui.focusable(&r);
    ui.focus_ring(id, place, 12.0);
    r
}

/// A button of the panel, and the color of what stands on it. It has the accent when it is on.
pub(super) fn tile(ui: &mut Ui, name: impl std::hash::Hash, place: Rect, on: bool) -> (Response, Color) {
    let r = spot(ui, name, place, true);
    if !on {
        return (r, ui.surface.text());
    }
    let accent = ui.ctx.theme.accent;
    ui.painter().fill(place, 12.0, accent);
    (r, accent.contrasting())
}

pub(super) fn show_icon(ui: &mut Ui, place: Rect, app: &App) {
    if let Some(icon) = app.icon.as_deref().and_then(|path| picture(ui, path)) {
        ui.painter().image(place, 0.0, icon);
    }
}

/// A picture of the system, which the package has drawn.
pub(super) fn show_drawing(ui: &mut Ui, place: Rect, name: &str) {
    if let Some(drawing) = picture(ui, &Path::new("/usr/share/undora/pictures").join(format!("{name}.png"))) {
        ui.painter().image(place, 0.0, drawing);
    }
}

/// A few letters in a circle, for what has no picture.
pub(super) fn show_letters(ui: &mut Ui, place: Rect, letters: &str, ground: Color) {
    ui.painter().fill(place, Corners::Capsule, ground);
    let size = if letters.chars().count() > 2 { 9.5 } else { 11.5 };
    let color = ui.surface.text();
    write(ui, place, letters, TextStyle::new(size).weight(Weight::Bold).max_lines(1), color, 0.5);
}

/// A picture from a file. It is read once for each view, because each has its own memory.
pub fn picture(ui: &mut Ui, path: &Path) -> Option<ImageId> {
    let id = Id::new("picture").with(path);
    if let Some(known) = ui.ctx.get::<Option<Option<ImageId>>>(id) {
        return known;
    }
    let picture = match read_png(path) {
        Ok((width, height, pixels)) => ui.ctx.add_image(width, height, pixels),
        Err(error) => {
            eprintln!("{}: {error}", path.display());
            None
        }
    };
    ui.ctx.set(id, Some(picture));
    picture
}

/// Text in the middle of a place: `side` is 0 at the left, 0.5 in the middle and 1 at the right.
pub fn write(ui: &mut Ui, place: Rect, text: &str, style: TextStyle, color: Color, side: f32) {
    // Without a width first: a line that is read from the right would stand at its end.
    let text = &with_its_number(text);
    let mut layout = ui.ctx.text.layout(text, &style, None);
    if layout.size.x > place.width() {
        layout = ui.ctx.text.layout(text, &style, Some(place.width()));
    }
    let free = place.size() - layout.size;
    ui.painter().text(place.min + vec2(free.x * side, free.y * 0.5), &layout, color);
}

/// How wide a line is, up to the most it may have. With a width, a line that is read from the right
/// would always be as wide as that.
pub fn width_of(ui: &mut Ui, text: &str, style: &TextStyle, most: f32) -> f32 {
    ui.ctx.text.layout(&with_its_number(text), style, None).size.x.min(most).ceil()
}

/// Alovira leaves out a number at the start of a line that is read from the right, unless a mark for
/// the direction stands before it.
fn with_its_number(text: &str) -> Cow<'_, str> {
    let is_right = |letter: char| ('\u{590}'..='\u{8FF}').contains(&letter) && !letter.is_numeric();
    if text.starts_with(|first: char| first.is_ascii_digit()) && text.contains(is_right) {
        Cow::Owned(format!("\u{200F}{text}"))
    } else {
        Cow::Borrowed(text)
    }
}

pub fn read_png(path: &Path) -> Result<(u32, u32, Vec<u8>), Box<dyn std::error::Error>> {
    decode_png(std::io::BufReader::new(std::fs::File::open(path)?), MOST)
}

/// How many bytes a picture from a file may need. Such a file can say that it is as large as it likes,
/// also that of a person at the login.
const MOST: usize = 64 << 20;

pub(super) fn decode_png(
    source: impl std::io::BufRead + std::io::Seek,
    most: usize,
) -> Result<(u32, u32, Vec<u8>), Box<dyn std::error::Error>> {
    let mut decoder = png::Decoder::new(source);
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info()?;
    let mut pixels =
        vec![0; reader.output_buffer_size().filter(|size| *size <= most).ok_or("the picture is too large")?];
    let info = reader.next_frame(&mut pixels)?;
    pixels.truncate(info.buffer_size());
    match info.color_type {
        png::ColorType::Rgba => {}
        png::ColorType::GrayscaleAlpha => {
            pixels =
                pixels.as_chunks().0.iter().flat_map(|&[gray, alpha]| [gray, gray, gray, alpha]).collect();
        }
        other => return Err(format!("the picture has the colors {other:?}").into()),
    }
    Ok((info.width, info.height, pixels))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_cannot_take_all_memory() {
        let picture = |side: u32| {
            let mut file = Vec::new();
            let mut writer = png::Encoder::new(&mut file, side, side).write_header().unwrap();
            writer.write_chunk(png::chunk::IDAT, &[]).unwrap();
            drop(writer);
            decode_png(std::io::Cursor::new(file), MOST).unwrap_err().to_string()
        };
        assert_eq!(picture(100_000), "the picture is too large");
        assert_ne!(picture(100), "the picture is too large");
    }

    #[test]
    fn a_number_stays_at_the_start_of_a_line_read_from_the_right() {
        assert_eq!(with_its_number("26 ديسمبر 2026"), "\u{200F}26 ديسمبر 2026");
        for text in ["26 December 2026", "26 ธันวาคม 2569", "السبت، 26 ديسمبر", "19:49", "٢٦ ديسمبر", ""]
        {
            assert_eq!(with_its_number(text), text);
        }
    }
}
