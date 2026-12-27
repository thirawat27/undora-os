//! The pointer, the finger and the keyboard.

use super::*;
use crate::keys::Keys;
use crate::shell::POINTER;
use alovira::input::{Key, Touch};
use wayland_client::protocol::wl_keyboard::KeymapFormat;

/// Codes of the kernel for the buttons of a mouse and the Escape key.
const LEFT: u32 = 0x110;
const RIGHT: u32 = 0x111;
const MIDDLE: u32 = 0x112;
const ESCAPE: u32 = 1;
/// To give an icon another name, and to see what can be done with it.
const F2: u32 = 60;
const MENU: u32 = 127;

impl Desktop {
    /// Gives the pointer a picture, while it is over one of the views.
    pub(super) fn look(&mut self, pointer: Pointer) {
        let (serial, now) = self.pointer_now;
        if let Some(device) = self.pointer_look.as_ref().filter(|_| now != Some(pointer)) {
            device.set_shape(serial, pointer);
            self.pointer_now.1 = Some(pointer);
        }
    }

    pub(super) fn tell(&mut self, spot: Option<Spot>, event: Event) {
        // The wallpaper is never drawn by an interface, which would take its events away again.
        let spot = spot.filter(|spot| spot.view != View::Wallpaper);
        if let Some(pane) = self.panes.iter_mut().find(|pane| Some(pane.spot) == spot) {
            pane.events.push(event);
        }
    }

    /// The pointer is no longer on any view.
    fn pointer_left(&mut self) {
        self.tell(self.pointed, Event::PointerLeft);
        self.use_board(|board| board.let_go(|finger| finger == POINTER));
        self.pointed = None;
        self.used = None;
        self.measure();
    }

    fn lose_pointer(&mut self) {
        let Some(pointer) = self.pointer.take() else { return };
        if let Some(look) = self.pointer_look.take() {
            look.destroy();
        }
        if can_release(&pointer) {
            pointer.release();
        }
        self.pointer_left();
    }

    fn lose_touch(&mut self) {
        self.use_board(|board| board.let_go(|finger| finger != POINTER));
        if let Some((view, _, at)) = self.touched.take() {
            self.tell(Some(view), Event::Touch(Touch::Canceled, at));
        }
    }

    /// A key goes down, or comes again while it is held.
    pub(super) fn press(&mut self, code: u32, again: bool) {
        if code == ESCAPE && self.shell.login.is_none() {
            self.shell.open = None;
            self.shell.leave_icon();
            self.refresh();
        } else if matches!(code, F2 | MENU) && !again && self.are_icons_used() {
            if code == F2 { self.shell.rename_icon() } else { self.shell.offer_icon() }
        } else if let Some(known) = known_key(code) {
            // Space also presses a button, which nobody wants again and again.
            if !(again && known == Key::Space) {
                self.tell_open(Event::Key(known));
            }
            if known == Key::Space {
                self.tell_open(Event::Text(" ".to_string()));
            }
        } else if let Some(text) = self.keys.as_ref().and_then(|keys| keys.text(code)) {
            self.tell_open(Event::Text(text));
        }
    }

    /// Whether a key comes again while it is held. Enter answers a question only once.
    fn is_repeated(&self, code: u32) -> bool {
        code != ESCAPE
            && known_key(code) != Some(Key::Enter)
            && self.keys.as_ref().is_some_and(|keys| keys.repeats(code))
    }

    /// Keys are for what is open, or else for the icons if they were clicked last.
    pub(super) fn tell_open(&mut self, event: Event) {
        let icons = || self.are_icons_used().then(|| self.icons_spot()).flatten();
        self.tell(self.shell.open.map(Spot::from).or_else(icons), event);
    }

    fn are_icons_used(&self) -> bool {
        self.shell.open.is_none() && self.shell.desk.has_keyboard
    }
}

/// Older compositors do not know the request.
fn can_release(device: &impl Proxy) -> bool {
    device.version() >= 3
}

impl Dispatch<wl_seat::WlSeat, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities { capabilities: WEnum::Value(has) } = event {
            use wl_seat::Capability;
            // The last mouse, keyboard or touchscreen can go and come back. The compositor says
            // nothing more through what it gave for the old one, so that is let go.
            if !has.contains(Capability::Pointer) {
                desktop.lose_pointer();
            } else if desktop.pointer.is_none() {
                let pointer = seat.get_pointer(handle, ());
                let pointers = desktop.pointers.as_ref();
                desktop.pointer_look = pointers.map(|pointers| pointers.get_pointer(&pointer, handle, ()));
                desktop.pointer = Some(pointer);
            }
            if !has.contains(Capability::Keyboard) {
                desktop.held = None;
                if let Some(keyboard) = desktop.keyboard.take().filter(can_release) {
                    keyboard.release();
                }
            } else if desktop.keyboard.is_none() {
                desktop.keyboard = Some(seat.get_keyboard(handle, ()));
            }
            if !has.contains(Capability::Touch) {
                desktop.lose_touch();
                if let Some(touch) = desktop.touch.take().filter(can_release) {
                    touch.release();
                }
            } else if desktop.touch.is_none() {
                desktop.touch = Some(seat.get_touch(handle, ()));
            }
            if desktop.shell.has_touch != has.contains(Capability::Touch) {
                desktop.shell.has_touch = has.contains(Capability::Touch);
                desktop.redraw(|view| view == View::Bar);
            }
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let spot = desktop.pointed;
        let view = spot.map(|spot| spot.view);
        match event {
            wl_pointer::Event::Enter { serial, surface, surface_x, surface_y } => {
                desktop.pointer_now = (serial, None);
                desktop.look(Pointer::Default);
                desktop.pointed = surface.data::<Spot>().copied();
                desktop.come(desktop.pointed);
                desktop.pointer_at = point(surface_x, surface_y);
                desktop.tell(desktop.pointed, Event::PointerMoved(point(surface_x, surface_y)));
            }
            wl_pointer::Event::Leave { .. } => {
                desktop.pointer_left();
            }
            wl_pointer::Event::Motion { surface_x, surface_y, .. } => {
                desktop.pointer_at = point(surface_x, surface_y);
                desktop.tell(spot, Event::PointerMoved(point(surface_x, surface_y)));
                if view == Some(View::Board) {
                    let at = desktop.pointer_at;
                    desktop.use_board(|board| board.moved(POINTER, at));
                }
            }
            wl_pointer::Event::Button { button, state: WEnum::Value(state), .. } => {
                let down = state == wl_pointer::ButtonState::Pressed;
                desktop.come(spot);
                if down && matches!(view, Some(View::Wallpaper | View::Icons)) {
                    desktop.shell.open = None;
                    desktop.shell.leave_icon();
                    desktop.refresh();
                }
                match (button, down) {
                    // A key goes down at once, and stays as long as the button.
                    (LEFT, _) if view == Some(View::Board) => {
                        let at = desktop.pointer_at;
                        desktop.use_board(
                            |board| if down { board.down(POINTER, at) } else { board.up(POINTER) },
                        );
                    }
                    (LEFT, true) => desktop.tell(spot, Event::PointerDown),
                    (LEFT, false) => desktop.tell(spot, Event::PointerUp),
                    (RIGHT, true) => desktop.tell(spot, Event::SecondaryClick),
                    (MIDDLE, true) if view == Some(View::Bar) => {
                        desktop.shell.press_wheel(desktop.pointer_at)
                    }
                    _ => {}
                }
            }
            wl_pointer::Event::Axis { axis: WEnum::Value(axis), value, .. } => {
                let distance = -value as f32;
                let way = if axis == wl_pointer::Axis::HorizontalScroll {
                    vec2(distance, 0.0)
                } else {
                    vec2(0.0, distance)
                };
                if view == Some(View::Bar) {
                    desktop.come(spot);
                    desktop.shell.roll(desktop.pointer_at, distance);
                } else {
                    desktop.tell(spot, Event::Scroll(way));
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_touch::WlTouch, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        _: &wl_touch::WlTouch,
        event: wl_touch::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            // Every finger has a key of its own there. Elsewhere only the first one counts.
            wl_touch::Event::Down { surface, id, x, y, .. }
                if surface.data::<Spot>().is_some_and(|spot| spot.view == View::Board) =>
            {
                desktop.use_board(|board| board.down(id, point(x, y)));
            }
            wl_touch::Event::Down { surface, id, x, y, .. } if desktop.touched.is_none() => {
                if let Some(spot) = surface.data::<Spot>().copied() {
                    desktop.come(Some(spot));
                    desktop.touched = Some((spot, id, point(x, y)));
                    desktop.tell(Some(spot), Event::Touch(Touch::Down, point(x, y)));
                }
            }
            wl_touch::Event::Motion { id, x, y, .. } => {
                desktop.use_board(|board| board.moved(id, point(x, y)));
                if let Some((view, finger, at)) = &mut desktop.touched
                    && *finger == id
                {
                    *at = point(x, y);
                    let view = *view;
                    desktop.tell(Some(view), Event::Touch(Touch::Moved, point(x, y)));
                }
            }
            wl_touch::Event::Up { id, .. } => {
                desktop.use_board(|board| board.up(id));
                if let Some((view, _, at)) = desktop.touched.take_if(|(_, finger, _)| *finger == id) {
                    desktop.tell(Some(view), Event::Touch(Touch::Up, at));
                }
            }
            wl_touch::Event::Cancel => {
                desktop.lose_touch();
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Keymap { format: WEnum::Value(KeymapFormat::XkbV1), fd, size } => {
                desktop.keys = Keys::read(fd, size);
                desktop.follow_keymap();
            }
            wl_keyboard::Event::RepeatInfo { rate, delay } => {
                (desktop.rhythm, desktop.held) = (Rhythm::new(rate, delay), None);
            }
            wl_keyboard::Event::Key { key, state: WEnum::Value(wl_keyboard::KeyState::Pressed), .. } => {
                desktop.press(key, false);
                // Another key such as Shift does not end the one that is held.
                if desktop.is_repeated(key) {
                    desktop.held = Held::new(key, desktop.shell.open, desktop.rhythm, Instant::now());
                }
            }
            wl_keyboard::Event::Key { key, state: WEnum::Value(wl_keyboard::KeyState::Released), .. } => {
                desktop.held = desktop.held.filter(|held| !held.is(key));
            }
            wl_keyboard::Event::Modifiers { mods_depressed, mods_latched, mods_locked, group, .. } => {
                desktop.hear_layout(group);
                if let Some(keys) = &mut desktop.keys {
                    keys.hold(mods_depressed, mods_latched, mods_locked, group);
                    if let Some(login) = &mut desktop.shell.login {
                        login.layout = keys.layout();
                        // The second modifier is Caps Lock in every layout.
                        login.capitals = mods_locked & 2 != 0;
                        desktop.refresh();
                    }
                }
            }
            wl_keyboard::Event::Enter { surface, .. } => {
                let view = surface.data::<Spot>().map(|spot| spot.view);
                desktop.shell.desk.has_keyboard = view == Some(View::Icons);
            }
            // Something else has the keyboard now, such as a program that was clicked.
            wl_keyboard::Event::Leave { surface, .. } => {
                desktop.held = None;
                desktop.shell.desk.has_keyboard = false;
                let view = surface.data::<Spot>().map(|spot| spot.view);
                if view == desktop.shell.open && desktop.shell.login.is_none() {
                    desktop.shell.open = None;
                    desktop.refresh();
                }
            }
            _ => {}
        }
    }
}

fn point(x: f64, y: f64) -> Vec2 {
    vec2(x as f32, y as f32)
}

/// Keys that mean the same on every keyboard.
fn known_key(code: u32) -> Option<Key> {
    Some(match code {
        14 => Key::Backspace,
        15 => Key::Tab,
        28 | 96 => Key::Enter,
        57 => Key::Space,
        102 => Key::Home,
        103 => Key::Up,
        105 => Key::Left,
        106 => Key::Right,
        107 => Key::End,
        108 => Key::Down,
        111 => Key::Delete,
        _ => return None,
    })
}
