//! Puts the views of the shell on the screen, as surfaces of the layer shell.

use crate::desk::Watch;
use crate::keys::Keys;
use crate::pictures::Pictures;
use crate::shell::{self, BAR_ZONE, Face, Now, Painted, Paper, Shell, Space, State, View, Window, Wish};
use alovira::context::{Repaint, Viewport};
use alovira::input::Event;
use alovira::prelude::*;
use alovira::wgpu::{Gpu, Renderer, wgpu};
use alovira::{Embedded, Power};
use raw_window_handle as raw;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::{MemfdFlags, memfd_create};
use std::collections::HashMap;
use std::error::Error;
use std::os::fd::AsFd;
use std::os::unix::fs::FileExt;
use std::os::unix::net::UnixDatagram;
use std::ptr::NonNull;
use std::time::{Duration, Instant};
use wayland_client::globals::{GlobalList, GlobalListContents, registry_queue_init};
use wayland_client::protocol::{
    wl_buffer, wl_callback, wl_compositor, wl_keyboard, wl_output, wl_pointer, wl_region, wl_registry,
    wl_seat, wl_shm, wl_shm_pool, wl_surface, wl_touch,
};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum, delegate_noop, event_created_child};
use wayland_protocols::ext::workspace::v1::client::{
    ext_workspace_group_handle_v1 as space_group, ext_workspace_handle_v1 as space,
    ext_workspace_manager_v1 as spaces,
};
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::{
    Shape as Pointer, WpCursorShapeDeviceV1,
};
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_manager_v1::WpCursorShapeManagerV1;
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1;
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1 as toplevel, zwlr_foreign_toplevel_manager_v1 as toplevels,
};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{self as layer_shell, Layer},
    zwlr_layer_surface_v1::{self as layer_surface, Anchor, KeyboardInteractivity},
};

mod icons;
mod input;
mod panes;
mod repeat;
mod typist;
mod wake;
mod windows;
mod words;

use icons::Icons;
use panes::{Pane, Spot};
use repeat::{Held, Rhythm};
use typist::Typist;
use wake::Wake;
use windows::SpaceGroup;
use words::wishes;

/// How long after a view has gone its memory goes back: another one often follows at once.
const TIDY: Duration = Duration::from_secs(3);

/// What every screen has.
const ALWAYS: [View; 3] = [View::Wallpaper, View::Clock, View::Bar];

pub struct Desktop {
    pub shell: Shell,
    connection: Connection,
    compositor: wl_compositor::WlCompositor,
    layers: layer_shell::ZwlrLayerShellV1,
    pub memory: wl_shm::WlShm,
    /// The screens, with the numbers and the names that the compositor gives them.
    screens: Vec<(u32, wl_output::WlOutput, String)>,
    /// The screen on which one of the views was touched or pointed at. A window hides that.
    used: Option<u32>,
    /// How the surfaces are set up, and what they are like: their format, and whether what is behind
    /// them shines through.
    usual: Option<(wgpu::SurfaceConfiguration, Kind)>,
    /// The interface of the view that opens next.
    spare: Option<(Kind, Embedded)>,
    /// What the large clock shows.
    face: Option<Face>,
    icons: Icons,
    /// What all views have shown last.
    state: Option<State>,
    /// When memory that is free goes back to the system.
    tidy: Option<Instant>,
    /// Whether the bars are above and whether they hide, as they were set up, and the screens on
    /// which they are away.
    barred: Option<(bool, bool)>,
    tucked: Vec<u32>,
    /// The stage for which the views are set up.
    staged: Option<u32>,
    seat: Option<wl_seat::WlSeat>,
    pointer: Option<wl_pointer::WlPointer>,
    pointers: Option<WpCursorShapeManagerV1>,
    /// Sets the picture of the pointer.
    pointer_look: Option<WpCursorShapeDeviceV1>,
    /// The number of the event with which the pointer came, and the picture it has since then.
    pointer_now: (u32, Option<Pointer>),
    keyboard: Option<wl_keyboard::WlKeyboard>,
    touch: Option<wl_touch::WlTouch>,
    keys: Option<Keys>,
    held: Option<Held>,
    rhythm: Rhythm,
    /// Makes keyboards such as the one on the screen, and types for that one while it is there.
    typing: Option<ZwpVirtualKeyboardManagerV1>,
    typist: Option<Typist>,
    /// The number of the layout that is on for the real keyboard, and what it was when the one on the
    /// screen has typed last, with the layout of that.
    real_layout: u32,
    last_layout: Option<(u32, u32)>,
    instance: wgpu::Instance,
    gpu: Option<Gpu>,
    panes: Vec<Pane>,
    /// The view below the pointer, and below the finger.
    pointed: Option<Spot>,
    pointer_at: Vec2,
    touched: Option<(Spot, i32, Vec2)>,
    windows: HashMap<u32, (toplevel::ZwlrForeignToplevelHandleV1, Window)>,
    space_manager: Option<spaces::ExtWorkspaceManagerV1>,
    spaces: Vec<(space::ExtWorkspaceHandleV1, Space)>,
    /// The groups of workspaces, with their screens and what is in them.
    space_groups: Vec<SpaceGroup>,
    pub pictures: Option<Pictures>,
    /// The window whose picture was above the bar last.
    peeked: Option<u32>,
    failure: Option<String>,
}

pub fn run(shell: Shell) -> Result<(), Box<dyn Error>> {
    let connection = Connection::connect_to_env().map_err(|error| format!("no Wayland desktop: {error}"))?;
    let (globals, mut queue) = registry_queue_init::<Desktop>(&connection)?;
    let handle = queue.handle();
    let mut desktop = Desktop::new(shell, &connection, &globals, &handle)?;
    // Without it the bar only starts programs.
    let _windows: Option<toplevels::ZwlrForeignToplevelManagerV1> = globals.bind(&handle, 1..=3, ()).ok();
    // Without it the overview shows only the windows.
    desktop.space_manager = globals.bind(&handle, 1..=1, ()).ok();
    let is_login = desktop.shell.login.is_some();
    if !is_login {
        desktop.pictures = Pictures::new(&globals, &handle);
        desktop.shell.has_pictures = desktop.pictures.is_some();
        desktop.typing = globals.bind(&handle, 1..=1, ()).ok();
        desktop.shell.can_type = desktop.typing.is_some();
    }
    for global in globals.contents().clone_list() {
        if global.interface == wl_output::WlOutput::interface().name {
            desktop.add_screen(globals.registry(), global.name, &handle);
        }
    }
    if is_login {
        desktop.open(View::Login.into(), &handle);
    } else {
        desktop.shell.listen();
        desktop.shell.start_programs();
    }
    let wishes = if is_login { Err(std::io::Error::other("nobody has logged in")) } else { wishes() };
    if !is_login && let Err(error) = &wishes {
        eprintln!("the Windows key does not open the menu: {error}");
    }

    let wake = Wake::new().inspect_err(|error| eprintln!("the clock can be late after sleep: {error}")).ok();

    let watch = (!is_login).then(Watch::new).and_then(|watch| {
        watch.inspect_err(|error| eprintln!("the icons do not follow their folder: {error}")).ok()
    });
    let mut is_mounted = false;

    let mut word = [0; 4096];
    loop {
        // First of all: while something moves, there is always more to do below, and a key had to wait
        // until it stood still.
        while let Some(length) = wishes.as_ref().ok().and_then(|socket| socket.recv(&mut word).ok()) {
            desktop.wish(&word[..length]);
        }
        if wake.as_ref().is_some_and(Wake::has_jumped) | desktop.shell.hear() {
            desktop.refresh();
        }
        // Also while nobody shows them: what was heard is gone then.
        if (watch.as_ref().is_some_and(Watch::has_changed) | is_mounted) && desktop.shell.has_icons() {
            desktop.shell.read_icons();
        }
        queue.dispatch_pending(&mut desktop)?;
        desktop.repeat();
        desktop.follow(&handle)?;
        desktop.draw(&handle)?;
        if let Some(failure) = desktop.failure.take() {
            return Err(failure.into());
        }
        if desktop.shell.login.as_ref().is_some_and(|login| login.done) {
            return Ok(());
        }
        desktop.rest_icons();
        desktop.tidy_up();
        desktop.shell.keep_programs();
        connection.flush()?;
        let Some(guard) = queue.prepare_read() else { continue };
        let wait = desktop.time_to_rest();
        let ready = {
            let mut files = vec![PollFd::from_borrowed_fd(guard.connection_fd(), PollFlags::IN)];
            files.extend(wishes.as_ref().ok().map(|socket| PollFd::new(socket, PollFlags::IN)));
            files.extend(desktop.shell.worker.bell().map(|bell| PollFd::new(bell, PollFlags::IN)));
            files.extend(wake.as_ref().map(|wake| PollFd::new(wake.file(), PollFlags::IN)));
            files.extend(watch.iter().flat_map(Watch::files));
            let ready = match poll(&mut files, wait.as_ref()) {
                Ok(_) => !files[0].revents().is_empty(),
                Err(rustix::io::Errno::INTR) => false,
                Err(error) => return Err(error.into()),
            };
            // The kernel tells it once, and only here.
            is_mounted = watch.is_some() && files.last().is_some_and(|file| !file.revents().is_empty());
            ready
        };
        if ready {
            guard.read()?;
        } else {
            drop(guard);
        }
    }
}

type Kind = (wgpu::TextureFormat, bool);

/// What draws a view. This takes a tenth of a second: it opens the fonts and prepares the card.
fn interface(gpu: &Gpu, (format, see_through): Kind) -> Embedded {
    let mut ui = Embedded::new(&gpu.device, &gpu.queue, format);
    if see_through {
        ui.renderer = Renderer::see_through(&gpu.device, &gpu.queue, format);
        ui.ctx.clear = Color::TRANSPARENT;
    }
    ui
}

/// Takes everything out of a picture with an empty frame that nobody sees. Alovira 0.10 remembers
/// what was in the last one when the size changes, and ends if the first one of the new size is
/// still empty, as in the overview.
fn forget(ui: &mut Embedded, size: (u32, u32), scale: f32) {
    let viewport = Viewport::new(vec2(size.0 as f32, size.1 as f32) / scale, scale);
    let empty = ui.ctx.run(viewport, 0.0, [], |_| {});
    ui.renderer.prepare(viewport, &empty, &mut ui.ctx.text);
}

/// The C library keeps what was freed between things that are still used.
fn give_back() {
    unsafe extern "C" {
        fn malloc_trim(rest: usize) -> std::ffi::c_int;
    }
    // SAFETY: it takes a number and only touches memory that nobody uses.
    unsafe { malloc_trim(0) };
}

impl Desktop {
    fn new(
        shell: Shell,
        connection: &Connection,
        globals: &GlobalList,
        handle: &QueueHandle<Desktop>,
    ) -> Result<Desktop, Box<dyn Error>> {
        Ok(Desktop {
            shell,
            connection: connection.clone(),
            compositor: globals.bind(handle, 4..=6, ())?,
            layers: globals
                .bind(handle, 1..=4, ())
                .map_err(|_| "the compositor has no layer shell; Undora uses labwc")?,
            memory: globals.bind(handle, 1..=1, ())?,
            screens: Vec::new(),
            used: None,
            usual: None,
            spare: None,
            face: None,
            icons: Icons::default(),
            state: None,
            // The start needs much for a moment, such as the drawing of the wallpaper.
            tidy: Some(Instant::now() + TIDY),
            barred: None,
            tucked: Vec::new(),
            staged: None,
            seat: globals.bind(handle, 1..=5, ()).ok(),
            pointer: None,
            pointers: globals.bind(handle, 1..=1, ()).ok(),
            pointer_look: None,
            pointer_now: (0, None),
            keyboard: None,
            touch: None,
            keys: None,
            held: None,
            rhythm: Rhythm::default(),
            typing: None,
            typist: None,
            real_layout: 0,
            last_layout: None,
            instance: Gpu::quick_instance(),
            gpu: None,
            panes: Vec::new(),
            pointed: None,
            pointer_at: Vec2::ZERO,
            touched: None,
            windows: HashMap::new(),
            space_manager: None,
            spaces: Vec::new(),
            space_groups: Vec::new(),
            pictures: None,
            peeked: None,
            failure: None,
        })
    }

    /// Gives back what was needed only for a moment, and makes ready what the next view needs.
    fn tidy_up(&mut self) {
        if self.tidy.is_none_or(|due| due > Instant::now()) {
            return;
        }
        self.tidy = None;
        let is_shown = |pane: &Pane| matches!(pane.spot.view, View::Overview | View::Peek);
        if !self.panes.iter().any(is_shown) {
            self.shell.pictures.clear();
        }
        // It is most of the time that a view needs to open.
        if let (None, Some(gpu), Some((_, kind))) = (&self.spare, &self.gpu, &self.usual) {
            self.spare = Some((*kind, interface(gpu, *kind)));
        }
        give_back();
    }

    /// How long nothing has to be done, if nothing happens. Without an answer that is for ever.
    fn time_to_rest(&self) -> Option<Timespec> {
        let panes = self.panes.iter().filter(|pane| pane.canvas.is_some()).filter_map(Pane::next);
        let pictures = self.pictures.as_ref().and_then(Pictures::due);
        let others = [pictures, self.tidy, self.icons.rest, self.shell.programs_due()];
        let wait = panes.chain(others.into_iter().flatten()).chain(self.held.map(|held| held.due)).min();
        let wait = wait.map(|due| due.saturating_duration_since(Instant::now()));
        wait.map(|wait| Timespec { tv_sec: wait.as_secs() as _, tv_nsec: wait.subsec_nanos() as _ })
    }

    /// A screen was there from the start, or has just come.
    fn add_screen(&mut self, registry: &wl_registry::WlRegistry, screen: u32, handle: &QueueHandle<Self>) {
        self.screens.push((screen, registry.bind(screen, 4, handle, ()), String::new()));
        let views = if self.shell.login.is_some() { &ALWAYS[..1] } else { &ALWAYS };
        for view in views {
            self.open(Spot { view: *view, screen }, handle);
        }
    }

    fn remove_screen(&mut self, screen: u32) {
        self.screens.retain(|(known, ..)| *known != screen);
        ALWAYS.iter().for_each(|view| self.close(Spot { view: *view, screen }));
        self.close(Spot { view: View::Icons, screen });
        self.shell.forget_screen(screen);
        self.used = self.used.filter(|used| *used != screen);
        self.shell.stage = self.shell.stage.filter(|stage| *stage != screen);
        self.measure();
    }

    /// Tells the shell how much room there is for what opens next.
    fn measure(&mut self) {
        let papers =
            self.panes.iter().filter(|pane| pane.spot.view == View::Wallpaper && pane.wallpaper.is_some());
        let used = |pane: &&Pane| Some(pane.spot.screen) == self.used;
        // The compositor chooses the screen if nobody here knows which one is used.
        let smallest = || papers.clone().min_by_key(|pane| pane.size.0 * pane.size.1);
        if let Some(pane) = papers.clone().find(used).or_else(smallest) {
            self.shell.screen = pane.size;
        }
    }

    /// The person is at this view now.
    fn come(&mut self, spot: Option<Spot>) {
        if let Some(spot) = spot.filter(|spot| spot.screen != 0 && Some(spot.screen) != self.shell.stage) {
            self.shell.here = spot.screen;
            if self.used != Some(spot.screen) {
                self.used = Some(spot.screen);
                self.measure();
            }
        }
    }

    /// Where something opens: on the screen that is used, but never on the stage.
    fn popup_screen(&self) -> Option<u32> {
        let stage = self.shell.stage;
        let other = || self.screens.iter().map(|(number, ..)| *number).find(|number| Some(*number) != stage);
        let used = self.used.filter(|used| Some(*used) != stage);
        if stage.is_some() { used.or_else(other) } else { used }
    }

    /// The stage keeps only its wallpaper, which then covers the icons too.
    fn set_stage(&mut self, handle: &QueueHandle<Self>) {
        let old = std::mem::replace(&mut self.staged, self.shell.stage);
        for screen in [old, self.shell.stage].into_iter().flatten() {
            if !self.screens.iter().any(|(known, ..)| *known == screen) {
                continue;
            }
            for view in ALWAYS {
                self.close(Spot { view, screen });
                if view == View::Wallpaper || self.shell.stage != Some(screen) {
                    self.open(Spot { view, screen }, handle);
                }
            }
            // They come again above the new wallpaper.
            self.close(Spot { view: View::Icons, screen });
        }
        self.used = self.popup_screen();
        self.measure();
    }

    /// Makes the screen the way the shell wants it.
    fn follow(&mut self, handle: &QueueHandle<Self>) -> Result<(), Box<dyn Error>> {
        if self.staged != self.shell.stage {
            self.set_stage(handle);
        }
        self.show_papers(handle)?;
        self.follow_papers(handle)?;
        self.follow_icons(handle);
        if self.shell.open != Some(View::Settings) {
            self.shell.end_settings();
        }
        self.shell.forget_card();
        self.shell.forget_level();
        if std::mem::take(&mut self.shell.moved) {
            self.close(View::Choices.into());
        }
        self.follow_board(handle);
        self.follow_views(handle);
        self.fit_panel();
        self.follow_pointer();
        self.follow_clock();
        self.place_bars(handle);
        self.take_pictures(handle);
        for wish in std::mem::take(&mut self.shell.wishes) {
            self.fulfil(wish);
        }
        Ok(())
    }

    /// Draws the wallpapers again that are no longer what the shell wants.
    fn follow_papers(&mut self, handle: &QueueHandle<Self>) -> Result<(), Box<dyn Error>> {
        let wanted = self.shell.paper();
        let old = self.panes.iter().filter_map(|pane| Some((pane.spot, pane.wallpaper.as_ref()?)));
        let old = old.filter(|(_, (_, paper))| *paper != wanted).map(|(spot, (size, _))| (spot, *size));
        for (spot, size) in old.collect::<Vec<_>>() {
            self.paint(spot, size, handle)?;
        }
        Ok(())
    }

    /// Opens what the shell has opened, and lets go what it has closed.
    fn follow_views(&mut self, handle: &QueueHandle<Self>) {
        for view in [
            View::Start,
            View::Quick,
            View::Card,
            View::Choices,
            View::Overview,
            View::Settings,
            View::Emoji,
            View::Sheet,
            View::Board,
            View::Level,
            View::Peek,
        ] {
            let leaving = self.panes.iter().find(|pane| pane.spot.view == view).map(|pane| pane.leaving);
            let wanted = match view {
                View::Level => self.shell.level.is_some(),
                View::Board => self.shell.board.is_some(),
                View::Peek => self.shell.peek.as_ref().is_some_and(|peek| peek.shown),
                _ => self.shell.open == Some(view),
            };
            match (wanted, leaving) {
                (true, None) => self.open(view.into(), handle),
                (true, Some(true)) => self.leave(view, false, handle),
                (false, Some(false)) => self.leave(view, true, handle),
                _ => {}
            }
        }
    }

    /// The open panel becomes higher when something plays, and lower when that has ended.
    fn fit_panel(&mut self) {
        if !std::mem::take(&mut self.shell.media.resized) {
            return;
        }
        if let Some(pane) = self.panes.iter().find(|pane| pane.spot.view == View::Quick) {
            let size = self.shell.size(View::Quick);
            // The compositor answers with it, and then the panel is drawn again.
            pane.layer.set_size(size.0, size.1);
            pane.surface.commit();
        }
    }

    /// Asks the compositor for something that the shell wants from it.
    fn fulfil(&self, wish: Wish) {
        let window = |number: u32| self.windows.get(&number).map(|(window, _)| window);
        match wish {
            Wish::Activate(number) => {
                if let (Some(window), Some(seat)) = (window(number), &self.seat) {
                    window.unset_minimized();
                    window.activate(seat);
                }
            }
            Wish::Minimize(number) => {
                if let Some(window) = window(number) {
                    window.set_minimized();
                }
            }
            Wish::Size(number, size) => {
                if let Some(window) = window(number) {
                    if size == shell::Size::Full {
                        window.set_fullscreen(None);
                    } else {
                        window.unset_fullscreen();
                    }
                    match size {
                        shell::Size::Maximized => window.set_maximized(),
                        shell::Size::Own => window.unset_maximized(),
                        shell::Size::Full => {}
                    }
                }
            }
            Wish::Close(number) => {
                if let Some(window) = window(number) {
                    window.close();
                }
            }
            Wish::Go(screen, number) => {
                let wanted = |space: &Space| space.number == number && space.screen == screen;
                let space = self.spaces.iter().find(|(_, space)| wanted(space));
                if let (Some((space, _)), Some(manager)) = (space, &self.space_manager) {
                    space.activate();
                    manager.commit();
                }
            }
        }
    }

    /// The picture of a window stands above the place on the bar where the pointer is.
    fn follow_pointer(&mut self) {
        let Some(window) = self.shell.peek.as_ref().filter(|peek| peek.shown).map(|peek| peek.window) else {
            return;
        };
        if self.peeked != Some(window) {
            self.peeked = Some(window);
            if let Some(pane) = self.panes.iter_mut().find(|pane| pane.spot.view == View::Peek) {
                let beside = if self.shell.style.bar_hides { BAR_ZONE as i32 } else { 0 };
                pane.layer.set_margin(beside, 0, beside, self.shell.peek_left());
                pane.surface.commit();
                pane.due = Some(Instant::now());
            }
        }
    }

    /// Watches the windows whose pictures are on the screen.
    fn take_pictures(&mut self, handle: &QueueHandle<Self>) {
        let Some(pictures) = &mut self.pictures else { return };
        let wanted: Vec<u32> = match &self.shell.peek {
            _ if self.shell.open == Some(View::Overview) => {
                self.shell.windows.iter().map(|window| window.number).collect()
            }
            Some(peek) => vec![peek.window],
            None => Vec::new(),
        };
        pictures.watch(&wanted, &self.shell.windows, handle);
    }

    fn draw(&mut self, handle: &QueueHandle<Self>) -> Result<(), Box<dyn Error>> {
        let now = Instant::now();
        let mut gone = Vec::new();
        let mut look = None;
        let popups = self.popup_screen().or(self.screens.first().map(|(number, ..)| *number)).unwrap_or(0);
        for pane in &mut self.panes {
            if pane.next().is_none_or(|due| due > Instant::now()) {
                continue;
            }
            let Some(canvas) = &mut pane.canvas else { continue };
            let gpu = self.gpu.as_ref().ok_or("no graphics card")?;
            let frame = match canvas.target.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(frame)
                | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
                _ => {
                    canvas.target.configure(&gpu.device, &canvas.config);
                    pane.due = Some(now + Duration::from_millis(16));
                    continue;
                }
            };
            let texture = frame.texture.create_view(&Default::default());
            let size = (canvas.config.width, canvas.config.height);
            self.shell.here = match pane.spot.screen {
                0 => popups,
                screen => screen,
            };
            let theme = shell::theme(&self.shell);
            let mut program =
                Show { shell: &mut self.shell, view: pane.spot.view, leaving: pane.leaving, is_there: true };
            if let (View::Icons, None, Some((_, kind))) = (pane.spot.view, &canvas.ui, &self.usual) {
                let spare = self.spare.take_if(|(ready, _)| ready == kind).map(|(_, ui)| ui);
                canvas.ui = Some(spare.unwrap_or_else(|| interface(gpu, *kind)));
                // The next view needs a spare one.
                self.tidy.get_or_insert(now + TIDY);
            }
            let mut borrowed = None;
            let ui = match (&mut canvas.ui, self.usual.as_ref().map(|(_, kind)| *kind)) {
                (Some(ui), _) => ui,
                (None, Some(kind)) => {
                    let spare = self.spare.take_if(|(ready, _)| *ready == kind);
                    &mut borrowed.insert(spare.unwrap_or_else(|| (kind, interface(gpu, kind)))).1
                }
                (None, None) => continue,
            };
            for event in pane.events.drain(..) {
                ui.event(event);
            }
            ui.ctx.theme = theme;
            let painted = ui.draw(&texture, size, pane.scale as f32, &mut program);
            if let Some((_, ui)) = &mut borrowed {
                forget(ui, size, pane.scale as f32);
                self.spare = borrowed;
            }
            if pane.spot.view == View::Icons {
                self.icons.rest_later(now);
            }
            if self.pointed == Some(pane.spot) {
                look = Some(match painted.cursor {
                    Cursor::Hand => Pointer::Pointer,
                    Cursor::Text => Pointer::Text,
                    Cursor::Grab => Pointer::Grab,
                    _ => Pointer::Default,
                });
            }
            if !program.is_there {
                gone.push(pane.spot);
            }
            // It says when this picture is on the screen, which is the time for the next one.
            pane.surface.frame(handle, pane.spot);
            gpu.queue.present(frame);
            pane.drawn = Some((now, false));
            pane.due = match painted.repaint {
                // What still moves in the borrowed interface belongs to another view.
                _ if pane.spot.view == View::Clock => Some(now + Now::read().rest()),
                Repaint::Now => Some(now),
                Repaint::After(wait) => Some(now + wait),
                Repaint::Wait => None,
            };
        }
        if let Some(look) = look {
            self.look(look);
        }
        for spot in gone {
            self.close(spot);
        }
        // Also after a change that was made while nothing was drawn.
        let state = Some(self.shell.state());
        if self.state != state {
            self.state = state;
            self.refresh();
        }
        Ok(())
    }

    /// Draws some of the views again.
    pub fn redraw(&mut self, wanted: impl Fn(View) -> bool) {
        for pane in self.panes.iter_mut().filter(|pane| wanted(pane.spot.view)) {
            pane.due = Some(Instant::now());
        }
    }

    /// Draws everything again, because something that all views show has changed. The large clock
    /// has a look of its own, see `follow_clock`, and so have the icons.
    fn refresh(&mut self) {
        self.redraw(|view| !matches!(view, View::Clock | View::Icons));
    }

    /// Draws the large clock again only when it would look different. While a view is open there is no
    /// spare interface, and to make one takes longer than everything else that a view needs to open.
    fn follow_clock(&mut self) {
        let face = Some(self.shell.face());
        if self.face != face {
            self.face = face;
            self.redraw(|view| view == View::Clock);
        }
    }
}

struct Show<'a> {
    shell: &'a mut Shell,
    view: View,
    leaving: bool,
    is_there: bool,
}

impl Program for Show<'_> {
    fn ui(&mut self, ui: &mut Ui) {
        self.is_there = self.shell.show(self.view, ui, self.leaving);
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Desktop {
    fn event(
        desktop: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global { name, interface, .. }
                if interface == wl_output::WlOutput::interface().name =>
            {
                desktop.add_screen(registry, name, handle);
                desktop.shell.screen_came();
            }
            wl_registry::Event::GlobalRemove { name } => desktop.remove_screen(name),
            _ => {}
        }
    }
}

impl Dispatch<wl_buffer::WlBuffer, ()> for Desktop {
    fn event(
        _: &mut Self,
        buffer: &wl_buffer::WlBuffer,
        event: wl_buffer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // The compositor has another wallpaper now, or a copy of its own.
        if let wl_buffer::Event::Release = event {
            buffer.destroy();
        }
    }
}

delegate_noop!(Desktop: ignore wl_compositor::WlCompositor);
delegate_noop!(Desktop: ignore wl_region::WlRegion);
delegate_noop!(Desktop: ignore WpCursorShapeManagerV1);
delegate_noop!(Desktop: ignore WpCursorShapeDeviceV1);
delegate_noop!(Desktop: ignore wl_shm::WlShm);
delegate_noop!(Desktop: ignore wl_shm_pool::WlShmPool);
delegate_noop!(Desktop: ignore layer_shell::ZwlrLayerShellV1);

impl Dispatch<wl_output::WlOutput, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        output: &wl_output::WlOutput,
        event: wl_output::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Name { name } = event
            && let Some((.., known)) = desktop.screens.iter_mut().find(|(_, known, _)| known == output)
        {
            *known = name;
        }
    }
}
