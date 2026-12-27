//! The look "Float + Solid Minimal": solid surfaces that float, neutral colors, one accent.

use crate::style::{Style, to_hex, write_color};
use alovira::prelude::*;

pub const CODE_FONT: &str = "Noto Sans Mono";

/// What the bar and all panels are made of.
pub fn ground(dark: bool) -> Color {
    Color::hex(if dark { 0x42434E } else { 0xFBFBFC })
}

/// Gives the programs of GTK the accent at once.
pub fn tell_accent(style: &Style, dark: bool) {
    let theme = write_accent(style, dark).unwrap_or_else(|error| {
        eprintln!("the programs keep their accent: {error}");
        base_theme(dark).to_string()
    });
    crate::apps::start(&["gsettings", "set", SETTINGS, "gtk-theme", &theme].map(str::to_string));
}

const OURS: [&str; 2] = ["/* The accent of Undora */", "/* End of the accent of Undora */"];

fn base_theme(dark: bool) -> &'static str {
    if dark { "Undora-Dark" } else { "Undora" }
}

/// The programs of GTK 3 get a theme of their own, which is ours in another color. Its name has the
/// color, because they only read a theme again when its name changes. Those of GTK 4 have a file for
/// what the person wants to look different, and read it when they start. The name of the theme.
fn write_accent(style: &Style, dark: bool) -> std::io::Result<String> {
    let base = base_theme(dark);
    let Some(home) = std::env::var_os("HOME") else { return Ok(base.to_string()) };
    let home = std::path::Path::new(&home);
    let is_usual = style.accent == Style::default().accent;
    let hex = |color: Color| write_color(to_hex(color));
    let accent = style.accent(dark);

    let file = home.join(".config/gtk-4.0/gtk.css");
    let there = std::fs::read_to_string(&file).unwrap_or_default();
    let new = with_ours(&there, &lines_of_gtk4(style, dark, crate::system::is_whole()));
    if new != there {
        std::fs::create_dir_all(home.join(".config/gtk-4.0"))?;
        std::fs::write(&file, new)?;
    }

    let themes = home.join(".local/share/themes");
    let code = &write_color(style.accent)[1..];
    let theme = match (is_usual, dark) {
        (true, _) => base.to_string(),
        (false, true) => format!("Undora-{code}-Dark"),
        (false, false) => format!("Undora-{code}"),
    };
    if !is_usual {
        let old = format!(
            "@import url(\"/usr/share/themes/{base}/gtk-3.0/gtk.css\");\n@define-color accent {color};\n\
             @define-color tint {};\n@define-color theme_selected_bg_color {color};\n\
             @define-color on_accent {};\n",
            hex(style.tint(dark)),
            hex(accent.contrasting()),
            color = hex(accent),
        );
        std::fs::create_dir_all(themes.join(&theme).join("gtk-3.0"))?;
        std::fs::write(themes.join(&theme).join("gtk-3.0/gtk.css"), old)?;
    }
    crate::style::forget_others(&themes, "Undora", &theme)?;
    Ok(theme)
}

/// The accent for the programs of GTK 4. Every desktop reads their file, so on another Debian, where
/// there can be more than ours, they keep the usual one.
fn lines_of_gtk4(style: &Style, dark: bool, whole: bool) -> String {
    if !whole || style.accent == Style::default().accent {
        return String::new();
    }
    let hex = |color: Color| write_color(to_hex(color));
    // White text lies on this one, also where the light is dark.
    let ground = style.accent(false);
    format!(
        ":root {{ --accent-bg-color: {}; --accent-fg-color: {}; --accent-color: {}; }}",
        hex(ground),
        hex(ground.contrasting()),
        hex(style.accent(dark))
    )
}

/// The names of the icons on the desktop fit our wallpaper by themselves. On anything else they are
/// written in white or in dark, whatever can be read there. The program that draws them has to
/// start again for it, and does so by itself.
pub fn tell_icons(ink: Option<bool>) {
    // On another Debian these icons belong to Xfce.
    if !crate::system::is_whole() {
        return;
    }
    let Some(home) = std::env::var_os("HOME") else { return };
    let folder = std::path::Path::new(&home).join(".config/gtk-3.0");
    let file = folder.join("gtk.css");
    let there = std::fs::read_to_string(&file).unwrap_or_default();
    let ours = ink.map(|white| {
        let (ink, edge) = if white { ("#ffffff", "#000000") } else { ("#26272c", "#ffffff") };
        format!(
            "XfdesktopIconView.view .label:not(:selected):not(:active) {{ color: {ink}; \
             text-shadow: 0 0 3px alpha({edge}, 0.8); }}"
        )
    });
    let new = with_ours(&there, &ours.unwrap_or_default());
    if new == there {
        return;
    }
    if let Err(error) = std::fs::create_dir_all(folder).and_then(|()| std::fs::write(file, new)) {
        return eprintln!("the names of the icons keep their color: {error}");
    }
    crate::shell::run(&["pkill", "-x", "xfdesktop"]);
}

/// A file with our lines at its end, in the place of those of the last time. If somebody has deleted
/// the line that ends them, nobody knows which lines are ours: all stay.
fn with_ours(text: &str, ours: &str) -> String {
    let own = text.split_once(OURS[0]).map_or(text.to_string(), |(before, rest)| {
        let after = rest.split_once(OURS[1]).map_or(rest, |(_, after)| after);
        format!("{before}{}", after.trim_start_matches('\n'))
    });
    if ours.is_empty() {
        return own;
    }
    let gap = if own.is_empty() || own.ends_with('\n') { "" } else { "\n" };
    format!("{own}{gap}{}\n{ours}\n{}\n", OURS[0], OURS[1])
}

pub fn theme(dark: bool, style: &Style) -> Theme {
    let mut theme = if dark { Theme::dark() } else { Theme::default() };
    let mut surface = {
        // Frosted glass is drawn on a solid ground.
        let solid = if style.frosted { 1.0 } else { style.solid as f32 / 100.0 };
        Finish::plain(ground(false).fade(solid), ground(true).fade(solid))
    };
    surface.bevel = 0.0;
    theme = theme.made_of(surface);
    // The whole shadow falls within the margin of the view; the screen would cut off more.
    (theme.thick.shadow, theme.thick.shadow_radius) = (0.22, 4.0);
    (theme.thick.shadow_offset, theme.thick.shadow_tint) = (1.5, 0.0);
    theme.accent = style.accent(dark);
    theme.font = Some(style.font.clone());
    theme.mono_font = Some(CODE_FONT.to_string());
    theme.motion_bounce = 0.4;
    theme
}

/// Behind the overview, and its cards.
pub fn overview(dark: bool) -> (Color, Color) {
    let [ground, card] = if dark { [0x2B2C35, 0x42434E] } else { [0xE9E6F6, 0xFBFBFC] };
    (Color::hex(ground), Color::hex(card))
}

const SETTINGS: &str = "org.gnome.desktop.interface";

/// Whether the person wants dark programs. The programs of Debian ask the same setting.
pub fn is_dark() -> bool {
    let output = std::process::Command::new("gsettings").args(["get", SETTINGS, "color-scheme"]).output();
    output.is_ok_and(|output| String::from_utf8_lossy(&output.stdout).contains("dark"))
}

/// Makes the programs of GTK, and those that ask the portal, light or dark at once.
pub fn tell_programs(dark: bool, style: &Style) {
    let base = base_theme(dark);
    let scheme = if dark { "prefer-dark" } else { "prefer-light" };
    for (key, value) in [("color-scheme", scheme), ("icon-theme", base)] {
        crate::apps::start(&["gsettings", "set", SETTINGS, key, value].map(str::to_string));
    }
    tell_accent(style, dark);
    // Messages have no look that changes by itself.
    crate::apps::start(&["sh", "-c", "sleep 1; exec undora-notify"].map(str::to_string));
    if let Err(error) = write_frames(style, dark) {
        eprintln!("the frames of the windows keep their look: {error}");
    }
    crate::apps::start(&["labwc", "--reconfigure"].map(str::to_string));
}

/// A program can change the light alone, without the theme. Then dark names of icons lie on a dark
/// wallpaper. A theme that is not ours is a choice of the person.
pub fn keep_together(dark: bool, style: &Style) {
    let output = std::process::Command::new("gsettings").args(["get", SETTINGS, "gtk-theme"]).output();
    let Ok(output) = output else { return };
    if is_apart(&String::from_utf8_lossy(&output.stdout), dark) {
        tell_programs(dark, style);
    }
}

fn is_apart(theme: &str, dark: bool) -> bool {
    let theme = theme.trim().trim_matches('\'');
    theme.starts_with("Undora") && theme.ends_with("-Dark") != dark
}

const MADE: &str = "# Made by the settings of Undora OS";

/// The frames of the windows follow through two places in which labwc looks before the theme of
/// the system: one for the colors, one for the drawings of the buttons. What the person put there
/// stays.
pub fn write_frames(style: &Style, dark: bool) -> std::io::Result<()> {
    let Some(home) = std::env::var_os("HOME") else { return Ok(()) };
    let home = std::path::Path::new(&home);
    let theme = std::path::Path::new("/usr/share/themes/Undora-Dark/openbox-3");
    let mut text = String::new();
    if dark {
        text = std::fs::read_to_string(theme.join("themerc"))?;
    }
    let accent = write_color(to_hex(style.accent(dark)));
    if style.accent != Style::default().accent {
        let back = write_color(to_hex(style.tint(dark)));
        for part in ["item.active.border", "preview.border"] {
            let osd = if part.starts_with("item") { "style-thumbnail." } else { "" };
            text += &format!("osd.window-switcher.{osd}{part}.color: {accent}\n");
        }
        text += &format!("osd.window-switcher.style-thumbnail.item.active.bg.color: {back}\n");
    }
    if style.frame > 0 {
        text += &format!("border.width: {}\nwindow.active.border.color: {accent}\n", style.frame);
    }
    let place = home.join(".config/labwc/themerc-override");
    let is_ours = std::fs::read_to_string(&place).is_ok_and(|there| there.starts_with(MADE));
    if !text.is_empty() && (is_ours || !place.exists()) {
        std::fs::create_dir_all(home.join(".config/labwc"))?;
        std::fs::write(&place, format!("{MADE}\n{text}"))?;
    } else if is_ours {
        std::fs::remove_file(&place)?;
    }
    link(dark, theme, &home.join(".local/share/themes/Undora/openbox-3"))
}

/// Puts the link there or takes it away; anything else in its place is not ours.
fn link(wanted: bool, target: &std::path::Path, place: &std::path::Path) -> std::io::Result<()> {
    if std::fs::read_link(place).is_ok_and(|there| there == target) {
        std::fs::remove_file(place)?;
    }
    if wanted {
        std::fs::create_dir_all(place.parent().unwrap())?;
        std::os::unix::fs::symlink(target, place)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_of_the_person_is_not_lost() {
        let own = "window { color: red; }";
        let first = with_ours(own, "a");
        assert!(first.starts_with("window { color: red; }\n/* The accent"));
        assert_eq!(with_ours(&first, "b"), first.replace("\na\n", "\nb\n"));
        assert_eq!(with_ours(&first, "").trim_end(), own);
        assert_eq!(with_ours("", ""), "");
        assert_eq!(with_ours(&format!("{}\na\nmine\n", OURS[0]), ""), "a\nmine\n");
    }

    #[test]
    fn other_desktops_keep_their_accent() {
        let style = Style { accent: 0x0f8a8a, ..Style::default() };
        assert!(lines_of_gtk4(&style, true, true).contains("--accent-bg-color"));
        assert_eq!(lines_of_gtk4(&style, true, false), "");
        assert_eq!(lines_of_gtk4(&Style::default(), false, true), "");
    }

    #[test]
    fn only_our_theme_follows_the_light() {
        assert!(is_apart("'Undora'\n", true) && is_apart("'Undora-0f8a8a-Dark'\n", false));
        assert!(!is_apart("'Undora'\n", false) && !is_apart("'Undora-Dark'\n", true));
        assert!(!is_apart("'Adwaita'\n", true));
    }
}
