//! A program that talks to the compositor in the same process, without a screen.

use crate::compositor::{Client, Compositor};
use smithay::backend::input::KeyState;
use smithay::reexports::calloop::EventLoop;
use smithay::reexports::wayland_server::Display;
use smithay::utils::Transform;
use std::ffi::OsStr;
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::time::Duration;
use wayland_client::globals::{GlobalList, GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_compositor, wl_keyboard, wl_registry, wl_seat, wl_surface};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::xdg::shell::client::xdg_positioner::{
    Anchor, ConstraintAdjustment, Gravity, XdgPositioner,
};
use wayland_protocols::xdg::shell::client::{xdg_popup, xdg_surface, xdg_toplevel, xdg_wm_base};

/// The number of the key Q as programs get it. Keymaps count from 8.
const Q: u32 = 16;

/// What the program has heard.
#[derive(Default)]
struct Heard {
    /// The size and the states of each window.
    windows: Vec<(xdg_toplevel::XdgToplevel, (i32, i32), Vec<u8>)>,
    menu: Option<(i32, i32)>,
    focus: Option<wl_surface::WlSurface>,
    keys: Vec<u32>,
}

struct Program {
    display: Display<Compositor>,
    compositor: Compositor,
    connection: Connection,
    queue: EventQueue<Heard>,
    globals: GlobalList,
    heard: Heard,
}

type Window = (wl_surface::WlSurface, xdg_surface::XdgSurface, xdg_toplevel::XdgToplevel);

impl Program {
    /// A program that is connected to a screen of 800 by 600.
    fn new() -> Program {
        let mut display = Display::new().unwrap();
        let mut compositor = Compositor::new(&display.handle()).unwrap();
        compositor.resize((800, 600).into());
        let (here, there) = UnixStream::pair().unwrap();
        display.handle().insert_client(there, Arc::new(Client::default())).unwrap();
        let connection = Connection::from_socket(here).unwrap();
        // The first question waits for its answer, so it is asked from another thread.
        let asking = connection.clone();
        let asking = std::thread::spawn(move || registry_queue_init::<Heard>(&asking).unwrap());
        while !asking.is_finished() {
            display.dispatch_clients(&mut compositor).unwrap();
            display.flush_clients().unwrap();
        }
        let (globals, queue) = asking.join().unwrap();
        let mut program =
            Program { display, compositor, connection, queue, globals, heard: Heard::default() };
        let seat: wl_seat::WlSeat = program.globals.bind(&program.queue.handle(), 1..=5, ()).unwrap();
        seat.get_keyboard(&program.queue.handle(), ());
        program.talk();
        program
    }

    /// Both sides say and hear everything there is.
    fn talk(&mut self) {
        for _ in 0..3 {
            self.connection.flush().unwrap();
            self.display.dispatch_clients(&mut self.compositor).unwrap();
            self.display.flush_clients().unwrap();
            if let Some(guard) = self.queue.prepare_read() {
                // Nothing to read is no error here.
                let _ = guard.read();
            }
            self.queue.dispatch_pending(&mut self.heard).unwrap();
        }
    }

    fn surface(&self) -> (wl_surface::WlSurface, xdg_surface::XdgSurface) {
        let handle = self.queue.handle();
        let surfaces: wl_compositor::WlCompositor = self.globals.bind(&handle, 1..=5, ()).unwrap();
        let shell: xdg_wm_base::XdgWmBase = self.globals.bind(&handle, 1..=1, ()).unwrap();
        let surface = surfaces.create_surface(&handle, ());
        let role = shell.get_xdg_surface(&surface, &handle, ());
        (surface, role)
    }

    fn open(&mut self) -> Window {
        let (surface, role) = self.surface();
        let window = role.get_toplevel(&self.queue.handle(), ());
        surface.commit();
        self.talk();
        (surface, role, window)
    }

    /// The size of a window, and whether it has the keyboard, as it was told.
    fn told(&self, window: &Window) -> ((i32, i32), bool) {
        let (_, size, states) = self.heard.windows.iter().rfind(|(known, ..)| *known == window.2).unwrap();
        let states: Vec<u32> = states.as_chunks().0.iter().map(|state| u32::from_ne_bytes(*state)).collect();
        assert!(states.contains(&(xdg_toplevel::State::Maximized as u32)));
        (*size, states.contains(&(xdg_toplevel::State::Activated as u32)))
    }
}

#[test]
fn a_window_is_as_large_as_the_screen() {
    let mut program = Program::new();
    let window = program.open();
    assert_eq!(program.told(&window), ((800, 600), true));
    program.compositor.resize((1024, 768).into());
    program.talk();
    assert_eq!(program.told(&window), ((1024, 768), true));
    assert_eq!(program.compositor.output.current_transform(), Transform::Flipped180);
}

#[test]
fn keys_go_to_the_window_on_top() {
    let mut program = Program::new();
    let first = program.open();
    let second = program.open();
    assert_eq!(program.heard.focus.as_ref(), Some(&second.0));
    assert!(!program.told(&first).1 && program.told(&second).1);
    for state in [KeyState::Pressed, KeyState::Released] {
        program.compositor.key((Q + 8).into(), state, 0);
    }
    program.talk();
    assert_eq!(program.heard.keys, [Q]);

    // The one below has the keyboard when the one on top has gone.
    second.2.destroy();
    second.1.destroy();
    second.0.destroy();
    program.talk();
    assert_eq!(program.heard.focus.as_ref(), Some(&first.0));
    assert!(program.told(&first).1);
}

#[test]
fn a_menu_does_not_leave_the_screen() {
    let mut program = Program::new();
    let window = program.open();
    let handle = program.queue.handle();
    let shell: xdg_wm_base::XdgWmBase = program.globals.bind(&handle, 1..=1, ()).unwrap();
    let place = shell.create_positioner(&handle, ());
    place.set_size(200, 100);
    // It opens to the bottom right of a point near the corner of the screen.
    place.set_anchor_rect(790, 590, 1, 1);
    place.set_anchor(Anchor::TopLeft);
    place.set_gravity(Gravity::BottomRight);
    place.set_constraint_adjustment(ConstraintAdjustment::SlideX | ConstraintAdjustment::SlideY);
    let (surface, role) = program.surface();
    role.get_popup(Some(&window.1), &place, &handle, ());
    surface.commit();
    program.talk();
    assert_eq!(program.heard.menu, Some((600, 500)));
}

#[test]
fn a_program_that_ends_before_the_loop_starts_ends_the_session_too() {
    let display = Display::<Compositor>::new().unwrap();
    let mut compositor = Compositor::new(&display.handle()).unwrap();
    let mut events = EventLoop::try_new().unwrap();
    crate::start("true".into(), std::iter::empty(), OsStr::new("nowhere"), &events).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let mut rounds = 0;
    let round = |_: &mut Compositor| {
        rounds += 1;
        assert!(rounds < 20, "it goes on without its program");
    };
    events.run(Duration::from_millis(50), &mut compositor, round).unwrap();
}

impl Dispatch<xdg_toplevel::XdgToplevel, ()> for Heard {
    fn event(
        heard: &mut Self,
        window: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_toplevel::Event::Configure { width, height, states } = event {
            heard.windows.push((window.clone(), (width, height), states));
        }
    }
}

impl Dispatch<xdg_popup::XdgPopup, ()> for Heard {
    fn event(
        heard: &mut Self,
        _: &xdg_popup::XdgPopup,
        event: xdg_popup::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_popup::Event::Configure { x, y, .. } = event {
            heard.menu = Some((x, y));
        }
    }
}

impl Dispatch<xdg_surface::XdgSurface, ()> for Heard {
    fn event(
        _: &mut Self,
        surface: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            surface.ack_configure(serial);
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for Heard {
    fn event(
        heard: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Enter { surface, .. } => heard.focus = Some(surface),
            wl_keyboard::Event::Key { key, state: WEnum::Value(wl_keyboard::KeyState::Pressed), .. } => {
                heard.keys.push(key);
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Heard {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(Heard: ignore wl_compositor::WlCompositor);
delegate_noop!(Heard: ignore wl_seat::WlSeat);
delegate_noop!(Heard: ignore wl_surface::WlSurface);
delegate_noop!(Heard: ignore xdg_wm_base::XdgWmBase);
delegate_noop!(Heard: ignore XdgPositioner);
