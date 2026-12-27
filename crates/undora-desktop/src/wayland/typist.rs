//! Types what is pressed on the keyboard on the screen, as if it came from a real one.
//!
//! For the compositor it is a keyboard of its own beside the real one. Each has its own layout, and the
//! one that is used last counts, so they cannot get in each other's way.

use super::*;
use crate::shell::{Board, Layout, Typed};
use wayland_client::protocol::wl_keyboard::{KeyState, KeymapFormat};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};

pub(super) struct Typist {
    keyboard: ZwpVirtualKeyboardV1,
    /// Its events count the time from here.
    start: Instant,
    held: Pressed,
}

/// What the compositor believes to be held.
#[derive(Debug, Default)]
struct Pressed {
    codes: Vec<u32>,
    /// The modifiers and the layout, once something was typed.
    state: Option<(u32, u32)>,
}

impl Pressed {
    fn follow(&mut self, typed: Typed) {
        match typed {
            Typed::State(held, layout) => self.state = Some((held, layout)),
            Typed::Key(code, true) => self.codes.push(code),
            Typed::Key(code, false) => self.codes.retain(|known| *known != code),
        }
    }

    /// What has to be told so that nothing stays held.
    fn rest(&self) -> Vec<Typed> {
        let codes = self.codes.iter().map(|code| Typed::Key(*code, false));
        let state = self.state.filter(|(held, _)| *held != 0);
        codes.chain(state.map(|(_, layout)| Typed::State(0, layout))).collect()
    }
}

impl Typist {
    fn send(&mut self, typed: Typed) {
        self.held.follow(typed);
        match typed {
            Typed::State(held, layout) => self.keyboard.modifiers(held, 0, 0, layout),
            Typed::Key(code, is_down) => {
                let state = if is_down { KeyState::Pressed } else { KeyState::Released };
                self.keyboard.key(self.start.elapsed().as_millis() as u32, code, state.into());
            }
        }
    }

    fn let_go(&mut self) {
        self.held.rest().into_iter().for_each(|typed| self.send(typed));
    }

    /// Gives it the keymap of the session: without one the compositor ends the connection at the first
    /// key.
    fn learn(&mut self, keys: &Keys) -> std::io::Result<()> {
        let text = keys.keymap().ok_or_else(|| std::io::Error::other("the keymap has no text"))?;
        let file = std::fs::File::from(memfd_create("undora-keymap", MemfdFlags::CLOEXEC)?);
        file.write_all_at(&text, 0)?;
        self.keyboard.keymap(KeymapFormat::XkbV1.into(), file.as_fd(), text.len() as u32);
        Ok(())
    }
}

impl Drop for Typist {
    fn drop(&mut self) {
        self.let_go();
        self.keyboard.destroy();
    }
}

impl Desktop {
    /// Makes the compositor hear what the keyboard on the screen types, from when it comes until it goes.
    pub(super) fn follow_board(&mut self, handle: &QueueHandle<Self>) {
        self.shell.board.take_if(|board| board.is_over);
        if self.shell.board.is_some() != self.typist.is_some() {
            if self.shell.board.is_some() {
                if let Err(error) = self.begin_typing(handle) {
                    eprintln!("no keyboard on the screen: {error}");
                    self.shell.board = None;
                }
            } else if let Some(typist) = self.typist.take() {
                self.last_layout = typist.held.state.map(|(_, layout)| (self.real_layout, layout));
            }
            self.fit_popups();
        }
        let (Some(board), Some(typist)) = (&mut self.shell.board, &mut self.typist) else { return };
        if !board.typed.is_empty() {
            board.typed.drain(..).for_each(|typed| typist.send(typed));
            // To draw the key can take longer than to type it. The next flush tells of an error.
            _ = self.connection.flush();
        }
    }

    fn begin_typing(&mut self, handle: &QueueHandle<Self>) -> Result<(), Box<dyn Error>> {
        let manager = self.typing.as_ref().ok_or("the compositor cannot do it")?;
        let seat = self.seat.as_ref().ok_or("there is no seat")?;
        let own = self.keys.as_ref().filter(|keys| keys.is_whole());
        // A tablet may have no keyboard that would have told, and a tool that types has a keymap with
        // nothing but its text.
        let usual = if own.is_none() { Keys::of_session() } else { None };
        let keys = own.or(usual.as_ref()).ok_or("the layouts are not known")?;
        let keyboard = manager.create_virtual_keyboard(seat, handle, ());
        let mut typist = Typist { keyboard, start: Instant::now(), held: Pressed::default() };
        typist.learn(keys)?;
        self.typist = Some(typist);
        if let Some(board) = &mut self.shell.board {
            // The last language of this keyboard, unless the real one has changed since then.
            let last = self.last_layout.filter(|(real, _)| *real == self.real_layout);
            board.begin(Layout::all_of(keys), last.map_or(self.real_layout, |(_, own)| own));
        }
        Ok(())
    }

    /// What is open makes room for the keyboard on the screen, or has it back.
    fn fit_popups(&self) {
        for pane in self.panes.iter().filter(|pane| self.shell.open == Some(pane.spot.view)) {
            let size = self.shell.size(pane.spot.view);
            // Some are as large as the compositor lets them be.
            if size != (0, 0) {
                pane.layer.set_size(size.0, size.1);
                pane.surface.commit();
            }
        }
    }

    /// A keymap has come. It comes again whenever another keyboard is used, also ours, and is seldom new.
    pub(super) fn follow_keymap(&mut self) {
        let (Some(keys), Some(board), Some(typist)) =
            (self.keys.as_ref().filter(|keys| keys.is_whole()), &mut self.shell.board, &mut self.typist)
        else {
            return;
        };
        let layouts = Layout::all_of(keys);
        if board.has(&layouts) {
            return;
        }
        typist.let_go();
        if let Err(error) = typist.learn(keys) {
            return eprintln!("the keyboard on the screen keeps its layouts: {error}");
        }
        board.begin(layouts, board.layout());
        self.redraw(|view| view == View::Board);
    }

    /// The compositor tells which layout is on. When the person changes that of the real keyboard, the one
    /// on the screen goes along.
    pub(super) fn hear_layout(&mut self, layout: u32) {
        let own = self.typist.as_ref().and_then(|typist| typist.held.state);
        // What was typed into one of our views comes back, with the layout that it was typed in.
        if self.shell.open.is_some() && own.is_some_and(|(_, own)| own == layout) {
            return;
        }
        if std::mem::replace(&mut self.real_layout, layout) != layout {
            self.use_board(|board| {
                board.turn_to(layout);
                true
            });
        }
    }

    /// Lets a finger or the pointer do something on the keyboard on the screen.
    pub(super) fn use_board(&mut self, act: impl FnOnce(&mut Board) -> bool) {
        if self.shell.board.as_mut().is_some_and(act) {
            self.redraw(|view| view == View::Board);
        }
    }
}

delegate_noop!(Desktop: ignore ZwpVirtualKeyboardManagerV1);
delegate_noop!(Desktop: ignore ZwpVirtualKeyboardV1);

#[cfg(test)]
mod tests {
    use super::*;
    use Typed::{Key, State};

    #[test]
    fn nothing_stays_held_when_the_keyboard_goes() {
        let mut held = Pressed::default();
        assert!(held.rest().is_empty());
        for typed in [State(1, 1), Key(16, true), Key(35, true), Key(16, false)] {
            held.follow(typed);
        }
        let rest = held.rest();
        assert_eq!(rest, [Key(35, false), State(0, 1)]);
        rest.into_iter().for_each(|typed| held.follow(typed));
        assert!(held.rest().is_empty());
        assert_eq!(held.state, Some((0, 1)));
    }
}
