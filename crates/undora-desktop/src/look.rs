//! The look "Float + Solid Minimal": solid surfaces that float, neutral colors, one accent.

use alovira::prelude::*;

pub const FONT: &str = "Noto Sans";
pub const CODE_FONT: &str = "Noto Sans Mono";

pub fn theme(dark: bool) -> Theme {
    let mut theme = if dark { Theme::dark() } else { Theme::default() };
    let mut surface = Finish::plain(Color::hex(0xFBFBFC), Color::hex(0x42434E));
    surface.bevel = 0.0;
    theme = theme.made_of(surface);
    // The whole shadow falls within the margin of the view; the screen would cut off more.
    (theme.thick.shadow, theme.thick.shadow_radius) = (0.22, 4.0);
    (theme.thick.shadow_offset, theme.thick.shadow_tint) = (1.5, 0.0);
    theme.accent = Color::hex(if dark { 0x8576EA } else { 0x6A57D5 });
    theme.font = Some(FONT.to_string());
    theme.mono_font = Some(CODE_FONT.to_string());
    theme.motion_bounce = 0.4;
    theme
}

/// Behind what is chosen.
pub fn tint(dark: bool) -> Color {
    Color::hex(if dark { 0x5A5491 } else { 0xE8E4FB })
}

const SETTINGS: &str = "org.gnome.desktop.interface";

/// Whether the person wants dark programs. The programs of Debian ask the same setting.
pub fn is_dark() -> bool {
    let output = std::process::Command::new("gsettings").args(["get", SETTINGS, "color-scheme"]).output();
    output.is_ok_and(|output| String::from_utf8_lossy(&output.stdout).contains("dark"))
}

/// Makes the programs of GTK, and those that ask the portal, light or dark at once.
pub fn tell_programs(dark: bool) {
    let values = if dark {
        ["prefer-dark", "Undora-Dark", "Undora-Dark"]
    } else {
        ["prefer-light", "Undora", "Undora"]
    };
    for (key, value) in ["color-scheme", "gtk-theme", "icon-theme"].into_iter().zip(values) {
        crate::apps::start(&["gsettings", "set", SETTINGS, key, value].map(str::to_string));
    }
    // Messages have no look that changes by itself.
    crate::apps::start(&["sh", "-c", "sleep 1; exec undora-notify"].map(str::to_string));
    if let Err(error) = tell_windows(dark) {
        eprintln!("the frames of the windows keep their look: {error}");
    }
}

/// The frames of the windows follow through the file in which labwc looks for changes to its
/// theme. A file that the person wrote there stays.
fn tell_windows(dark: bool) -> std::io::Result<()> {
    const DARK: &str = "/usr/share/themes/Undora-Dark/openbox-3/themerc";
    let Some(home) = std::env::var_os("HOME") else { return Ok(()) };
    let folder = std::path::Path::new(&home).join(".config/labwc");
    let file = folder.join("themerc-override");
    if std::fs::read_link(&file).is_ok_and(|target| target == std::path::Path::new(DARK)) {
        std::fs::remove_file(&file)?;
    }
    if dark {
        std::fs::create_dir_all(&folder)?;
        std::os::unix::fs::symlink(DARK, &file)?;
    }
    crate::apps::start(&["labwc", "--reconfigure"].map(str::to_string));
    Ok(())
}
