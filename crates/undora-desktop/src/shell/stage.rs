//! The sign for the stage: a screen that others look at, such as a projector.

use super::*;

pub(super) const WIDTH: f32 = 124.0;

impl Shell {
    /// Shows that there is a stage, and whether its picture stands still. A click ends both.
    pub(super) fn show_stage(&mut self, ui: &mut Ui, place: Rect) {
        let r = spot(ui, "stage", place, false);
        // Others see something else than the person, which is easy to forget.
        let ground = if self.frozen { Color::hex(0xc93a3a) } else { ui.ctx.theme.accent };
        let ink = ground.contrasting();
        let pill = Rect::from_center_size(place.center(), vec2(place.width() - 4.0, 30.0));
        ui.painter().fill(pill, Corners::Capsule, ground);
        let sign = self.turn(pill, rect(pill.min.x + 6.0, pill.min.y, 24.0, pill.height()));
        if r.hovered {
            ui.painter().icon(sign.center(), 16.0, icons::CLOSE, ink);
        } else {
            let picture = Rect::from_center_size(sign.center(), vec2(20.0, 20.0));
            show_drawing(ui, picture, "display");
        }
        let text = self.turn(pill, rect(pill.min.x + 34.0, pill.min.y, pill.width() - 42.0, pill.height()));
        let word = self.say(if self.frozen { Word::Frozen } else { Word::Stage });
        let style = TextStyle::new(12.5).weight(Weight::Bold).max_lines(1);
        self.write(ui, text, word, style, ink);
        if r.clicked {
            // Only our labwc tells of a stage, so this is not the one of Debian, which would end.
            run(&["sh", "-c", "kill -USR2 \"$LABWC_PID\""]);
        }
    }
}

/// Messages appear on this screen only, or wherever the person is. Whether the other one is frozen
/// stands beside it, for those that take pictures.
pub fn send_messages_to(screen: Option<&str>, frozen: bool) {
    let Some(folder) = std::env::var_os("XDG_RUNTIME_DIR") else { return };
    let place = Path::new(&folder).join("undora-messages");
    let written = match screen {
        Some(name) => std::fs::write(&place, format!("{name}\t{}\n", if frozen { "frozen" } else { "live" })),
        None => std::fs::remove_file(&place),
    };
    if let Err(error) = written
        && error.kind() != std::io::ErrorKind::NotFound
    {
        eprintln!("messages can appear on the stage: {error}");
    }
    run(&["undora-notify"]);
}
