//! What the programs talk to: their windows, menus, pictures, and who has the keyboard.
//!
//! The answers to the protocols follow the example `smallvil` of Smithay, see LICENSE-smithay.

use crate::screen::Screen;
use smithay::backend::renderer::utils::on_commit_buffer_handler;
use smithay::desktop::{
    PopupKind, PopupManager, Space, Window, WindowSurfaceType, find_popup_root_surface,
    get_popup_toplevel_coords,
};
use smithay::input::pointer::CursorImageStatus;
use smithay::input::{Seat, SeatHandler, SeatState};
use smithay::output::{Mode, Output, PhysicalProperties, Subpixel};
use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State;
use smithay::reexports::wayland_server::backend::ClientData;
use smithay::reexports::wayland_server::protocol::wl_buffer::WlBuffer;
use smithay::reexports::wayland_server::protocol::wl_seat::WlSeat;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::{self as server, DisplayHandle, Resource};
use smithay::utils::{Logical, Physical, Point, SERIAL_COUNTER, Serial, Size, Transform};
use smithay::wayland::buffer::BufferHandler;
use smithay::wayland::compositor::{
    CompositorClientState, CompositorHandler, CompositorState, get_parent, is_sync_subsurface,
};
use smithay::wayland::output::{OutputHandler, OutputManagerState};
use smithay::wayland::selection::SelectionHandler;
use smithay::wayland::selection::data_device::{
    ClientDndGrabHandler, DataDeviceHandler, DataDeviceState, ServerDndGrabHandler, set_data_device_focus,
};
use smithay::wayland::shell::xdg::{
    PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState,
};
use smithay::wayland::shm::{ShmHandler, ShmState};
use smithay::{
    delegate_compositor, delegate_data_device, delegate_output, delegate_seat, delegate_shm,
    delegate_xdg_shell,
};
use std::error::Error;

/// How long a key is held before it repeats, in milliseconds, and how often a second then.
const REPEAT: (i32, i32) = (400, 25);

pub struct Compositor {
    pub display: DisplayHandle,
    pub seat: Seat<Self>,
    /// The windows, the last one on top.
    pub space: Space<Window>,
    pub popups: PopupManager,
    pub output: Output,
    /// Where all of it is shown. The tests have none.
    pub screen: Option<Screen>,
    /// Whether something looks different than in the last picture.
    pub changed: bool,
    surfaces: CompositorState,
    shell: XdgShellState,
    memory: ShmState,
    seats: SeatState<Self>,
    clipboard: DataDeviceState,
}

impl Compositor {
    pub fn new(display: &DisplayHandle) -> Result<Compositor, Box<dyn Error>> {
        let mut seats = SeatState::new();
        let mut seat = seats.new_wl_seat(display, "seat0");
        seat.add_keyboard(Default::default(), REPEAT.0, REPEAT.1)?;
        seat.add_pointer();

        let about = PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "Undora".into(),
            model: "Experiment".into(),
        };
        let output = Output::new("nested".into(), about);
        output.create_global::<Self>(display);
        OutputManagerState::new_with_xdg_output::<Self>(display);
        let mut space = Space::default();
        space.map_output(&output, (0, 0));

        Ok(Compositor {
            display: display.clone(),
            seat,
            space,
            popups: PopupManager::default(),
            output,
            screen: None,
            changed: true,
            surfaces: CompositorState::new::<Self>(display),
            shell: XdgShellState::new::<Self>(display),
            memory: ShmState::new::<Self>(display, []),
            seats,
            clipboard: DataDeviceState::new::<Self>(display),
        })
    }

    pub fn tell_programs(&mut self) {
        if let Err(error) = self.display.flush_clients() {
            eprintln!("a program does not listen: {error}");
        }
    }

    /// The screen has another size, and so has every window.
    pub fn resize(&mut self, size: Size<i32, Physical>) {
        let mode = Mode { size, refresh: 60_000 };
        // The picture of a window with OpenGL starts at the bottom.
        self.output.change_current_state(Some(mode), Some(Transform::Flipped180), None, None);
        self.output.set_preferred(mode);
        for window in self.space.elements().filter_map(Window::toplevel) {
            self.fill(window);
            tell(window);
        }
        self.changed = true;
    }

    /// A window is as large as the screen.
    fn fill(&self, window: &ToplevelSurface) {
        let size = self.space.output_geometry(&self.output).map(|place| place.size);
        window.with_pending_state(|state| {
            state.size = size;
            state.states.set(State::Maximized);
        });
    }

    /// The window on top has the keyboard.
    fn focus(&mut self) {
        let top = self.space.elements().next_back().cloned();
        for window in self.space.elements() {
            window.set_activated(Some(window) == top.as_ref());
            if let Some(window) = window.toplevel() {
                tell(window);
            }
        }
        if let Some(keyboard) = self.seat.get_keyboard() {
            let surface = top.and_then(|window| Some(window.toplevel()?.wl_surface().clone()));
            keyboard.set_focus(self, surface, SERIAL_COUNTER.next_serial());
        }
    }

    fn window(&self, surface: &WlSurface) -> Option<&Window> {
        let is_it = |window: &&Window| window.toplevel().is_some_and(|known| known.wl_surface() == surface);
        self.space.elements().find(is_it)
    }

    /// The surface at a place of the screen, and where that surface is.
    pub fn surface_at(&self, place: Point<f64, Logical>) -> Option<(WlSurface, Point<f64, Logical>)> {
        let (window, corner) = self.space.element_under(place)?;
        let (surface, inside) = window.surface_under(place - corner.to_f64(), WindowSurfaceType::ALL)?;
        Some((surface, (inside + corner).to_f64()))
    }

    /// Moves a menu so that it does not leave the screen.
    fn keep_inside(&self, popup: &PopupSurface) {
        let kind = PopupKind::Xdg(popup.clone());
        let window = find_popup_root_surface(&kind).ok().and_then(|root| self.window(&root).cloned());
        let window = window.and_then(|window| self.space.element_geometry(&window));
        let (Some(window), Some(mut room)) = (window, self.space.output_geometry(&self.output)) else {
            return;
        };
        // The room as the menu counts it: from the corner of the menu or window that has opened it.
        room.loc -= window.loc + get_popup_toplevel_coords(&kind);
        popup.with_pending_state(|state| state.geometry = state.positioner.get_unconstrained_geometry(room));
    }
}

/// Tells a window what has changed for it. A new one hears everything after its first commit.
fn tell(window: &ToplevelSurface) {
    if window.is_initial_configure_sent() {
        window.send_pending_configure();
    }
}

/// What is kept for each program.
#[derive(Default)]
pub struct Client {
    surfaces: CompositorClientState,
}

impl ClientData for Client {}

impl CompositorHandler for Compositor {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.surfaces
    }

    fn client_compositor_state<'a>(&self, client: &'a server::Client) -> &'a CompositorClientState {
        // `listen` gives this to every program.
        &client.get_data::<Client>().expect("a program without its data").surfaces
    }

    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);
        self.changed = true;
        if !is_sync_subsurface(surface) {
            let mut root = surface.clone();
            while let Some(parent) = get_parent(&root) {
                root = parent;
            }
            if let Some(window) = self.window(&root) {
                window.on_commit();
            }
        }
        // The first commit asks how large the window or menu is to be.
        if let Some(window) = self.window(surface).and_then(Window::toplevel)
            && !window.is_initial_configure_sent()
        {
            window.send_configure();
        }
        self.popups.commit(surface);
        if let Some(PopupKind::Xdg(popup)) = self.popups.find_popup(surface)
            && !popup.is_initial_configure_sent()
            && let Err(error) = popup.send_configure()
        {
            eprintln!("a menu does not open: {error}");
        }
    }
}

impl XdgShellHandler for Compositor {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.shell
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        self.fill(&surface);
        self.space.map_element(Window::new_wayland_window(surface), (0, 0), false);
        self.focus();
    }

    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        if let Some(window) = self.window(surface.wl_surface()).cloned() {
            self.space.unmap_elem(&window);
        }
        self.focus();
        self.changed = true;
    }

    fn new_popup(&mut self, surface: PopupSurface, _: PositionerState) {
        self.keep_inside(&surface);
        if let Err(error) = self.popups.track_popup(PopupKind::Xdg(surface)) {
            eprintln!("a menu has gone already: {error}");
        }
    }

    fn reposition_request(&mut self, surface: PopupSurface, positioner: PositionerState, token: u32) {
        surface.with_pending_state(|state| state.positioner = positioner);
        self.keep_inside(&surface);
        surface.send_repositioned(token);
    }

    fn popup_destroyed(&mut self, _: PopupSurface) {
        self.changed = true;
    }

    // A menu does not yet close with a click beside it.
    fn grab(&mut self, _: PopupSurface, _: WlSeat, _: Serial) {}
}

impl SeatHandler for Compositor {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seats
    }

    fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&WlSurface>) {
        let program = focused.and_then(|surface| self.display.get_client(surface.id()).ok());
        set_data_device_focus(&self.display, seat, program);
    }

    // The outer session draws the pointer.
    fn cursor_image(&mut self, _: &Seat<Self>, _: CursorImageStatus) {}
}

impl BufferHandler for Compositor {
    fn buffer_destroyed(&mut self, _: &WlBuffer) {}
}

impl ShmHandler for Compositor {
    fn shm_state(&self) -> &ShmState {
        &self.memory
    }
}

impl SelectionHandler for Compositor {
    type SelectionUserData = ();
}

impl DataDeviceHandler for Compositor {
    fn data_device_state(&self) -> &DataDeviceState {
        &self.clipboard
    }
}

impl ClientDndGrabHandler for Compositor {}
impl ServerDndGrabHandler for Compositor {}
impl OutputHandler for Compositor {}

delegate_compositor!(Compositor);
delegate_data_device!(Compositor);
delegate_output!(Compositor);
delegate_seat!(Compositor);
delegate_shm!(Compositor);
delegate_xdg_shell!(Compositor);
