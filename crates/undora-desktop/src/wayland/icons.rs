//! The view with the icons on the desktop.

use super::*;
use crate::shell::IconsFace;

/// So long after their last picture nobody uses the icons any more: longer than between two clicks.
const REST: Duration = Duration::from_secs(1);

/// What was asked for, and shown last.
#[derive(Default)]
pub(super) struct Icons {
    width: u32,
    takes_keys: bool,
    face: Option<IconsFace>,
    /// When what draws them can be given back.
    pub(super) rest: Option<Instant>,
}

impl Icons {
    pub(super) fn rest_later(&mut self, now: Instant) {
        self.rest = Some(now + REST);
    }
}

impl Desktop {
    /// The first screen has them, but never the stage.
    pub(super) fn icons_screen(&self) -> Option<u32> {
        self.screens.iter().map(|(screen, ..)| *screen).find(|screen| Some(*screen) != self.shell.stage)
    }

    pub(super) fn icons_spot(&self) -> Option<Spot> {
        self.panes.iter().map(|pane| pane.spot).find(|spot| spot.view == View::Icons)
    }

    pub(super) fn follow_icons(&mut self, handle: &QueueHandle<Self>) {
        let screen = self.icons_screen().filter(|_| self.shell.has_icons());
        let (wanted, there) = (screen.map(|screen| Spot { view: View::Icons, screen }), self.icons_spot());
        if wanted != there {
            if let Some(there) = there {
                self.close(there);
            }
            self.shell.desk.has_keyboard = false;
            match wanted {
                Some(wanted) => {
                    self.open(wanted, handle);
                    self.icons = Icons { width: self.shell.size(View::Icons).0, ..Icons::default() };
                }
                None => self.shell.forget_icons(),
            }
        }
        if wanted.is_none() {
            return;
        }
        self.shell.follow_desk();
        self.shell.follow_selection();
        self.shell.keep_icons();
        let paper = |pane: &&Pane| pane.spot.view == View::Wallpaper && Some(pane.spot.screen) == screen;
        let paper =
            self.panes.iter().find(paper).filter(|pane| pane.wallpaper.is_some()).map(|pane| pane.size);
        let Some(pane) = self.panes.iter_mut().find(|pane| pane.spot.view == View::Icons) else { return };
        let Some((width, _)) = paper.filter(|_| pane.canvas.is_some()) else { return };
        self.shell.give_icons_room(width, pane.size.1);
        let (width, _) = self.shell.size(View::Icons);
        if self.icons.width != width {
            self.icons.width = width;
            pane.layer.set_size(width, 0);
            pane.surface.commit();
        }
        // Asked for from the start, some compositors would take the keyboard from a program for it.
        if pane.drawn.is_some() && !self.icons.takes_keys && pane.layer.version() >= 4 {
            self.icons.takes_keys = true;
            pane.layer.set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
            pane.surface.commit();
        }
        let face = Some(self.shell.icons_face());
        if self.icons.face != face {
            self.icons.face = face;
            pane.due = Some(Instant::now());
        }
    }

    /// Gives back what draws the icons, which is most of the memory that they need. The compositor keeps
    /// their last picture.
    pub(super) fn rest_icons(&mut self) {
        if self.icons.rest.is_none_or(|due| due > Instant::now()) {
            return;
        }
        // Whatever happens to them next is drawn, and then the time begins again.
        self.icons.rest = None;
        let touched = self.touched.as_ref().map(|(spot, ..)| *spot);
        let is_used = |spot: Spot| self.pointed == Some(spot) || touched == Some(spot);
        let Some(pane) = self.panes.iter_mut().find(|pane| pane.spot.view == View::Icons) else { return };
        if is_used(pane.spot) || pane.next().is_some() {
            return;
        }
        let Some(canvas) = &mut pane.canvas else { return };
        let Some(mut ui) = canvas.ui.take() else { return };
        self.tidy.get_or_insert(Instant::now() + TIDY);
        if let (None, Some((_, kind))) = (&self.spare, &self.usual) {
            shell::forget_pictures(&mut ui.ctx);
            forget(&mut ui, (canvas.config.width, canvas.config.height), pane.scale as f32);
            self.spare = Some((*kind, ui));
        }
    }
}
