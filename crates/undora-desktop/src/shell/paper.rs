//! The wallpaper: ours, a picture of the person, or one color.

use super::*;

/// What a wallpaper is drawn from. It is drawn again only when something of this changes.
#[derive(Clone, Debug, PartialEq)]
pub struct Paper {
    dark: bool,
    sky: Option<sky::Sky>,
    /// What the person has chosen for it.
    style: (Option<PathBuf>, Option<u32>, u32, bool),
    /// How often the picture has changed: another one can be in the same file.
    turn: u32,
}

/// A wallpaper that is ready, for the screen with this number.
pub struct Painted {
    pub screen: u32,
    pub size: (u32, u32),
    pub paper: Paper,
    pub pixels: Option<Vec<u8>>,
}

impl Paper {
    /// Ours if there is something wrong with the picture of the person.
    pub fn draw(&self, size: (u32, u32)) -> Option<Vec<u8>> {
        let (picture, ground, dim, whole) = self.style.clone();
        let style = &Style { picture, ground, dim, whole, ..Style::default() };
        let own = style.picture.as_deref();
        let dark = self.dark;
        let mut pixels = match (own, style.ground) {
            (None, Some(color)) => plain(color, size),
            _ => own
                .and_then(|picture| draw_wallpaper(dark, None, Some((picture, style)), size))
                .or_else(|| draw_wallpaper(dark, self.sky, None, size))?,
        };
        if style.dim > 0 {
            pixels.iter_mut().for_each(|part| *part = (u32::from(*part) * (100 - style.dim) / 100) as u8);
        }
        Some(pixels)
    }
}

impl Shell {
    pub fn paper(&self) -> Paper {
        let style = &self.style;
        // Only ours has a sky. Without a time it is that of the day, as in the file.
        let is_ours = style.picture.is_none() && style.ground.is_none();
        let sky = self.sky.filter(|_| is_ours).map(|minute| sky::at(self.dark, minute));
        let style = (style.picture.clone(), style.ground, style.dim, style.whole);
        Paper { dark: self.dark, sky, style, turn: self.turn_of_paper }
    }

    /// Draws a wallpaper while everything else goes on.
    pub fn draw_paper(&self, screen: u32, size: (u32, u32)) {
        let paper = self.paper();
        let draw = move || {
            let pixels = paper.draw(size);
            Painted { screen, size, paper, pixels }
        };
        let tell = |shell: &mut Self, painted| shell.papers.push(painted);
        self.worker.ask(&format!("paper-{screen}"), draw, tell);
    }

    pub fn set_picture(&mut self, path: &str) {
        // The rest of such a name would be other lines of the file with the style.
        if path.contains(char::is_control) {
            return eprintln!("the wallpaper cannot be {path:?}");
        }
        self.style.picture = Some(PathBuf::from(path)).filter(|path| path.is_absolute());
        self.style.keep();
        self.turn_of_paper += 1;
    }
}

/// Whether a wallpaper is bright behind the large clock, which stands above the bar at the end.
pub fn is_bright(pixels: &[u8], (width, height): (u32, u32), scale: u32) -> bool {
    let bottom = height.saturating_sub(BAR_ZONE as u32 * scale);
    let (wide, high) = ((300 * scale).min(width), (112 * scale).min(bottom));
    is_bright_at(pixels, width, (width - wide, bottom - high), (width, bottom))
}

/// The same for the icons, which begin at the left.
pub fn is_bright_below_icons(pixels: &[u8], (width, height): (u32, u32), scale: u32) -> bool {
    is_bright_at(pixels, width, (0, 0), ((200 * scale).min(width), height))
}

fn is_bright_at(pixels: &[u8], width: u32, (left, top): (u32, u32), (right, bottom): (u32, u32)) -> bool {
    let (mut sum, mut count) = (0, 0);
    for y in (top..bottom).step_by(4) {
        for x in (left..right).step_by(4) {
            let at = (y as usize * width as usize + x as usize) * 4;
            let Some([blue, green, red]) = pixels.get(at..at + 3) else {
                continue;
            };
            sum += (u64::from(*red) * 299 + u64::from(*green) * 587 + u64::from(*blue) * 114) / 1000;
            count += 1;
        }
    }
    sum > count * 150
}

/// A wallpaper of one color.
pub(super) fn plain(color: u32, (width, height): (u32, u32)) -> Vec<u8> {
    let [_, red, green, blue] = color.to_be_bytes();
    [blue, green, red, 255].repeat(width as usize * height as usize)
}

/// The drawing of the wallpaper as large as the screen and a little more on one side, of which
/// the middle is taken. The bytes of a pixel are blue, green, red and one that means nothing.
fn draw_wallpaper(
    dark: bool,
    sky: Option<sky::Sky>,
    picture: Option<(&Path, &Style)>,
    (width, height): (u32, u32),
) -> Option<Vec<u8>> {
    let sides = |scale: f64| [2560.0, 1440.0].map(|side: f64| (side * scale).ceil().to_string());
    let file = format!("/usr/share/backgrounds/undora/undora-{}.svg", if dark { "dark" } else { "light" });
    let scale = (f64::from(width) / 2560.0).max(f64::from(height) / 1440.0);
    let sides = if picture.is_some() { [width, height].map(|side| side.to_string()) } else { sides(scale) };
    let words = ["--width", &sides[0], "--height", &sides[1]];
    let draw = || -> Result<_, Box<dyn std::error::Error>> {
        let drawing = match picture {
            Some((picture, style)) => style::frame(picture, (width, height), style)?,
            None => {
                let drawing = std::fs::read_to_string(&file)?;
                sky.map_or(drawing.clone(), |sky| sky::paint(&drawing, dark, sky))
            }
        };
        let mut program = std::process::Command::new("rsvg-convert");
        let picture = convert(program.arg("--unlimited").args(words), drawing.as_bytes())?;
        // Ours is a little larger than the screen, whatever its size is.
        decode_png(std::io::Cursor::new(picture), usize::MAX)
    };
    let drawn = draw();
    let (wide, high, pixels) = drawn.map_err(|error| eprintln!("the wallpaper: {error}")).ok()?;
    let (left, top) = (wide.checked_sub(width)? as usize / 2, high.checked_sub(height)? as usize / 2);
    let mut cut = Vec::with_capacity(width as usize * height as usize * 4);
    for row in pixels.chunks_exact(wide as usize * 4).skip(top).take(height as usize) {
        for &[red, green, blue, _] in &row.as_chunks::<4>().0[left..left + width as usize] {
            cut.extend([blue, green, red, 255]);
        }
    }
    Some(cut)
}

/// What a program makes of its input. It has to read all of it before it writes anything.
fn convert(program: &mut std::process::Command, input: &[u8]) -> std::io::Result<Vec<u8>> {
    let pipe = std::process::Stdio::piped;
    let mut program = program.stdin(pipe()).stdout(pipe()).spawn()?;
    let written = program.stdin.take().map_or(Ok(()), |mut to| std::io::Write::write_all(&mut to, input));
    // Until somebody has asked how it ended, the kernel keeps it in its list.
    let output = program.wait_with_output()?;
    written.map(|()| output.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_does_not_read_is_waited_for() {
        let file = std::env::temp_dir().join(format!("undora-convert-{}", std::process::id()));
        let mut program = std::process::Command::new("sh");
        program.args(["-c", "echo $$ > \"$1\"", "sh"]).arg(&file);
        assert!(convert(&mut program, &vec![b'a'; 1 << 20]).is_err());
        let number = std::fs::read_to_string(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        // The kernel has forgotten it.
        assert!(!Path::new("/proc").join(number.trim()).exists());
        assert_eq!(convert(&mut std::process::Command::new("cat"), b"a").unwrap(), b"a");
    }

    #[test]
    fn the_clock_knows_what_is_behind_it() {
        // The left half is white and the right half black.
        let size = (1000, 400);
        let pixels: Vec<u8> =
            (0..size.0 * size.1).flat_map(|at| [if at % size.0 < 500 { 255 } else { 0 }; 4]).collect();
        assert!(!is_bright(&pixels, size, 1));
        let turned: Vec<u8> = pixels.iter().map(|part| 255 - part).collect();
        assert!(is_bright(&turned, size, 1));
        // The icons stand at the other end.
        assert!(is_bright_below_icons(&pixels, size, 1) != is_bright_below_icons(&turned, size, 1));
        // A screen that is smaller than the clock, or none.
        assert!(!is_bright(&[255; 40 * 30 * 4], (40, 30), 2));
        assert!(!is_bright(&[], (0, 0), 1));
    }

    #[test]
    fn a_plain_wallpaper_has_one_color() {
        assert_eq!(plain(0x112233, (2, 1)), [0x33, 0x22, 0x11, 255, 0x33, 0x22, 0x11, 255]);
        let style = Style { ground: Some(0xFFFFFF), dim: 50, ..Style::default() };
        let shell = Shell { style, ..Default::default() };
        assert_eq!(shell.paper().draw((1, 1)).unwrap()[..3], [127; 3]);
    }

    #[test]
    fn the_name_of_a_picture_is_only_a_name() {
        let mut shell = Shell::default();
        shell.set_picture("/a.png\naccent=#000000");
        assert_eq!(shell.style, Style::default());
    }

    #[test]
    fn a_wallpaper_is_drawn_again_only_when_it_looks_different() {
        let mut shell = Shell::default();
        let mut paintings = |style: Style| {
            shell.style = style;
            let papers = (0..96).map(|quarter| {
                shell.sky = Some(quarter * 15);
                shell.paper()
            });
            let mut papers: Vec<Paper> = papers.collect();
            papers.dedup();
            papers.len()
        };
        assert!((20..40).contains(&paintings(Style::default())));
        assert_eq!(paintings(Style { picture: Some("/a.png".into()), ..Style::default() }), 1);
        assert_eq!(paintings(Style { ground: Some(0), ..Style::default() }), 1);
        // Another picture can have the name of the last one.
        let before = shell.paper();
        shell.turn_of_paper += 1;
        assert_ne!(shell.paper(), before);
    }
}
