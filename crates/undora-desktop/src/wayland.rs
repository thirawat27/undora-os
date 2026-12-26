//! Puts the views of the shell on the screen, as surfaces of the layer shell.

use crate::keys::Keys;
use crate::pictures::Pictures;
use crate::shell::{self, BAR_ZONE, Face, Now, Shell, Space, View, Window, Wish};
use alovira::context::{Repaint, Viewport};
use alovira::input::{Event, Key, Touch};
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
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{
    wl_buffer, wl_callback, wl_compositor, wl_keyboard, wl_keyboard::KeymapFormat, wl_output, wl_pointer,
    wl_region, wl_registry, wl_seat, wl_shm, wl_shm_pool, wl_surface, wl_touch,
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
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1 as toplevel, zwlr_foreign_toplevel_manager_v1 as toplevels,
};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{self as layer_shell, Layer},
    zwlr_layer_surface_v1::{self as layer_surface, Anchor, KeyboardInteractivity},
};

/// Codes of the kernel for the buttons of a mouse and the Escape key.
const LEFT: u32 = 0x110;
const RIGHT: u32 = 0x111;
const MIDDLE: u32 = 0x112;
const ESCAPE: u32 = 1;
/// How long a view waits for the compositor to show its last picture. One that is behind a window is
/// not shown at all, such as the large clock.
const PATIENCE: Duration = Duration::from_millis(100);
/// How long after a view has gone its memory goes back: another one often follows at once.
const TIDY: Duration = Duration::from_secs(3);
/// The shortest time between two pictures. A virtual machine says at once that it has shown one.
const FRAME: Duration = Duration::from_millis(7);

/// What every screen has.
const ALWAYS: [View; 3] = [View::Wallpaper, View::Clock, View::Bar];

/// A view, and the number of its screen. What opens and closes is there only once, with the number 0.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Spot {
    view: View,
    screen: u32,
}

impl From<View> for Spot {
    fn from(view: View) -> Self {
        Self { view, screen: 0 }
    }
}

/// A view on a screen.
struct Pane {
    spot: Spot,
    surface: wl_surface::WlSurface,
    layer: layer_surface::ZwlrLayerSurfaceV1,
    size: (u32, u32),
    scale: i32,
    canvas: Option<Canvas>,
    events: Vec<Event>,
    /// When it is drawn next.
    due: Option<Instant>,
    /// When it was drawn last, and whether the compositor has shown that.
    drawn: Option<(Instant, bool)>,
    /// Whether it is no longer wanted, and only still on its way out.
    leaving: bool,
    /// The wallpaper that it shows.
    wallpaper: Option<Wallpaper>,
}

impl Pane {
    /// When it can be drawn next, if something has to be.
    fn next(&self) -> Option<Instant> {
        let due = if self.events.is_empty() { self.due? } else { Instant::now() };
        let rest = |shown: bool| if shown { FRAME } else { PATIENCE };
        Some(self.drawn.map_or(due, |(drawn, shown)| due.max(drawn + rest(shown))))
    }
}

/// The size, whether it is dark, the minute of its sky, and how many pictures there were before.
type Wallpaper = ((u32, u32), bool, Option<u32>, u32);

/// Workspaces that belong together: those of one screen, or of all.
struct SpaceGroup {
    handle: space_group::ExtWorkspaceGroupHandleV1,
    screens: Vec<u32>,
    spaces: Vec<space::ExtWorkspaceHandleV1>,
}

/// What a view is drawn with, once its size is known.
struct Canvas {
    target: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    /// The large clock has none: it changes once in a minute, and borrows the spare one.
    ui: Option<Embedded>,
}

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
    /// What the surfaces are like: their format, and whether what is behind them shines through.
    kind: Option<Kind>,
    /// The interface of the view that opens next.
    spare: Option<(Kind, Embedded)>,
    /// What the large clock shows.
    face: Option<Face>,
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
    let mut desktop = Desktop {
        shell,
        connection: connection.clone(),
        compositor: globals.bind(&handle, 4..=6, ())?,
        layers: globals
            .bind(&handle, 1..=4, ())
            .map_err(|_| "the compositor has no layer shell; Undora uses labwc")?,
        memory: globals.bind(&handle, 1..=1, ())?,
        screens: Vec::new(),
        used: None,
        kind: None,
        spare: None,
        face: None,
        // The start needs much for a moment, such as the drawing of the wallpaper.
        tidy: Some(Instant::now() + TIDY),
        barred: None,
        tucked: Vec::new(),
        staged: None,
        seat: globals.bind(&handle, 1..=5, ()).ok(),
        pointer: None,
        pointers: globals.bind(&handle, 1..=1, ()).ok(),
        pointer_look: None,
        pointer_now: (0, None),
        keyboard: None,
        touch: None,
        keys: None,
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
    };
    // Without it the bar only starts programs.
    let _windows: Option<toplevels::ZwlrForeignToplevelManagerV1> = globals.bind(&handle, 1..=3, ()).ok();
    // Without it the overview shows only the windows.
    desktop.space_manager = globals.bind(&handle, 1..=1, ()).ok();
    let is_login = desktop.shell.login.is_some();
    if !is_login {
        desktop.pictures = Pictures::new(&globals, &handle);
        desktop.shell.has_pictures = desktop.pictures.is_some();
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

    let mut word = [0; 4096];
    loop {
        // First of all: while something moves, there is always more to do below, and a key had to wait
        // until it stood still.
        while let Some(length) = wishes.as_ref().ok().and_then(|socket| socket.recv(&mut word).ok()) {
            desktop.wish(&word[..length]);
        }
        queue.dispatch_pending(&mut desktop)?;
        desktop.follow(&handle)?;
        desktop.draw(&handle)?;
        if let Some(failure) = desktop.failure.take() {
            return Err(failure.into());
        }
        if desktop.shell.login.as_ref().is_some_and(|login| login.done) {
            return Ok(());
        }
        if desktop.tidy.is_some_and(|due| due <= Instant::now()) {
            desktop.tidy = None;
            // It is most of the time that a view needs to open.
            if let (None, Some(gpu), Some(kind)) = (&desktop.spare, &desktop.gpu, desktop.kind) {
                desktop.spare = Some((kind, interface(gpu, kind)));
            }
            give_back();
        }
        connection.flush()?;
        let Some(guard) = queue.prepare_read() else { continue };
        let panes = desktop.panes.iter().filter(|pane| pane.canvas.is_some()).filter_map(Pane::next);
        let wait = panes.chain(desktop.pictures.as_ref().and_then(Pictures::due)).chain(desktop.tidy).min();
        let wait = wait.map(|due| due.saturating_duration_since(Instant::now()));
        let wait =
            wait.map(|wait| Timespec { tv_sec: wait.as_secs() as _, tv_nsec: wait.subsec_nanos() as _ });
        let ready = {
            let mut files = vec![PollFd::from_borrowed_fd(guard.connection_fd(), PollFlags::IN)];
            files.extend(wishes.as_ref().ok().map(|socket| PollFd::new(socket, PollFlags::IN)));
            match poll(&mut files, wait.as_ref()) {
                Ok(_) => !files[0].revents().is_empty(),
                Err(rustix::io::Errno::INTR) => false,
                Err(error) => return Err(error.into()),
            }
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

/// Hears words such as `menu`, which another copy of this program sends.
fn wishes() -> std::io::Result<UnixDatagram> {
    let path = crate::socket().ok_or_else(|| std::io::Error::other("there is no session"))?;
    // One that a desktop before this one has left.
    _ = std::fs::remove_file(&path);
    let socket = UnixDatagram::bind(path)?;
    socket.set_nonblocking(true)?;
    Ok(socket)
}

impl Desktop {
    /// What the person wants by a key.
    fn wish(&mut self, word: &[u8]) {
        let word = String::from_utf8_lossy(word);
        let mut parts: Vec<&str> = word.split('\0').collect();
        if let Some(name) = parts.last().and_then(|part| part.strip_prefix(crate::ON_SCREEN)) {
            let screen = self.screens.iter().find(|(.., known)| known == name).map(|(number, ..)| *number);
            if screen.is_some() && screen != self.used && screen != self.shell.stage {
                self.used = screen;
                self.measure();
            }
            parts.pop();
        }
        match parts[..] {
            ["menu"] => self.shell.toggle(View::Start),
            ["panel"] => self.shell.toggle(View::Quick),
            ["tiling"] => self.shell.next_tiling(),
            ["overview"] => self.shell.toggle(View::Overview),
            ["settings"] => self.shell.toggle(View::Settings),
            ["rebirth"] => self.shell.rebirth(),
            ["usual"] => self.shell.usual_look(),
            ["languages"] => self.shell.choose_language(),
            ["level", kind, value, muted] => self.shell.show_level(kind, value, muted),
            ["fix-typing"] => {
                let layouts = self.keys.as_ref().map(Keys::layouts).unwrap_or_default();
                let words = ["undora", "fix-typing"].map(str::to_string);
                crate::apps::start(&words.into_iter().chain(layouts).collect::<Vec<_>>());
            }
            ["start", id, action] => {
                let actions = crate::apps::actions(id, &self.shell.language);
                if let Some((.., command)) = actions.into_iter().find(|(known, ..)| known == action) {
                    crate::apps::start(&command);
                }
            }
            ["open", id, file] => {
                if let Some(command) = crate::apps::opening(id, file) {
                    crate::apps::start(&command);
                }
            }
            ["start", id] => self.shell.start_by_name(id),
            ["arrange", way] => self.shell.arrange(way),
            ["dark", on] => self.shell.set_dark(on == "on"),
            ["timer", seconds] => match seconds.parse() {
                Ok(seconds @ 1..=86_400) => self.shell.start_timer(seconds, false),
                _ => return,
            },
            ["window", what, number] => {
                let Ok(number) = number.parse() else { return };
                if self.shell.windows.iter().any(|window| window.number == number) {
                    self.shell.wishes.push(match what {
                        "hide" => shell::Wish::Minimize(number),
                        "close" => shell::Wish::Close(number),
                        "maximize" => shell::Wish::Size(number, shell::Size::Maximized),
                        "fullscreen" => shell::Wish::Size(number, shell::Size::Full),
                        "restore" => shell::Wish::Size(number, shell::Size::Own),
                        _ => shell::Wish::Activate(number),
                    });
                }
            }
            ["windows", place] => return self.tell_windows(place),
            ["workspace", number] => {
                let first = self.shell.spaces.first().map_or(0, |space| space.screen);
                // Each screen can have workspaces of its own.
                let screen = if first == 0 { 0 } else { self.used.unwrap_or(first) };
                let Ok(number) = number.parse() else { return };
                self.shell.wishes.push(shell::Wish::Go(screen, number));
            }
            ["setting", name, value] => self.shell.change_setting(name, value),
            ["ai"] => self.shell.show_ai_settings(),
            ["ai", "changed"] => self.shell.ai_changed(),
            ["wallpaper", picture] => self.shell.set_picture(picture),
            // Our labwc says which screen the others look at, if there is one.
            ["stage", name, picture] => {
                let screen =
                    self.screens.iter().find(|(.., known)| known == name).map(|(number, ..)| *number);
                self.shell.stage = screen;
                self.shell.frozen = screen.is_some() && picture == "frozen";
                let others = self.screens.iter().find(|(number, ..)| screen.is_some_and(|it| it != *number));
                shell::send_messages_to(others.map(|(.., name)| name.as_str()), self.shell.frozen);
            }
            ["card", picture, text] => self.shell.show_card(picture, text),
            _ => return,
        }
        self.refresh();
    }

    /// Answers a program of the same person: only that one can listen in this folder.
    fn tell_windows(&self, place: &str) {
        let Some(own) = crate::socket() else { return };
        let place = std::path::Path::new(place);
        let name = place.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        if place.parent() != own.parent() || !name.starts_with(crate::ANSWER) {
            return;
        }
        let clean = |text: &str| text.replace(|c: char| c.is_control(), " ");
        let lines = self.shell.windows.iter().map(|window| {
            let title: String = clean(&window.title).chars().take(200).collect();
            format!("{}\t{}\t{title}\n", window.number, clean(&window.app))
        });
        let text: String = lines.take(100).collect();
        if let Err(error) = UnixDatagram::unbound().and_then(|socket| socket.send_to(text.as_bytes(), place))
        {
            eprintln!("{}: {error}", place.display());
        }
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
        }
        self.used = self.popup_screen();
        self.measure();
    }

    fn open(&mut self, spot: Spot, handle: &QueueHandle<Self>) {
        let view = spot.view;
        let edge = if self.shell.style.bar_above { Anchor::Top } else { Anchor::Bottom };
        let surface = self.compositor.create_surface(handle, spot);
        let (layer, anchor) = match view {
            View::Wallpaper if self.shell.stage == Some(spot.screen) => (Layer::Bottom, Anchor::all()),
            View::Wallpaper => (Layer::Background, Anchor::all()),
            // Above the icons, below every window.
            View::Clock => (Layer::Bottom, Anchor::Bottom | Anchor::Right),
            View::Bar => (Layer::Top, edge | Anchor::Left | Anchor::Right),
            // In the middle.
            View::Card | View::Settings => (Layer::Overlay, Anchor::empty()),
            View::Overview => (Layer::Top, Anchor::all()),
            View::Level => (Layer::Overlay, Anchor::Bottom),
            View::Choices | View::Peek => (Layer::Overlay, edge | Anchor::Left),
            View::Login => (Layer::Top, Anchor::all()),
            // The menu stands where the language starts.
            View::Start | View::Quick => {
                let left = (view == View::Start) != self.shell.language.starts_right();
                (Layer::Overlay, edge | if left { Anchor::Left } else { Anchor::Right })
            }
        };
        let screen = if spot.screen == 0 { self.popup_screen() } else { Some(spot.screen) };
        let output =
            self.screens.iter().find(|(known, ..)| Some(*known) == screen).map(|(_, output, _)| output);
        let name = format!("undora-{view:?}").to_lowercase();
        let layer = self.layers.get_layer_surface(&surface, output, layer, name, handle, spot);
        let size = self.shell.size(view);
        layer.set_anchor(anchor);
        layer.set_size(size.0, size.1);
        // A bar that goes away leaves its room to the windows, but not to what opens beside it.
        let beside = if self.shell.style.bar_hides { BAR_ZONE as i32 } else { 0 };
        match view {
            View::Wallpaper => layer.set_exclusive_zone(-1),
            // The pointer reaches what is below it.
            View::Clock | View::Level | View::Peek => {
                let nothing = self.compositor.create_region(handle, ());
                surface.set_input_region(Some(&nothing));
                nothing.destroy();
                match view {
                    View::Peek => layer.set_margin(beside, 0, beside, self.shell.peek_left()),
                    View::Level => layer.set_margin(12, 12, 40, 12),
                    _ => layer.set_margin(12, 12, 12, 12),
                }
            }
            // Windows end above the bar.
            View::Bar if beside == 0 => layer.set_exclusive_zone(BAR_ZONE as i32),
            View::Bar => {}
            View::Start
            | View::Quick
            | View::Card
            | View::Login
            | View::Choices
            | View::Overview
            | View::Settings => {
                match view {
                    View::Choices => layer.set_margin(beside, 0, beside, self.shell.choices_left()),
                    View::Start | View::Quick => layer.set_margin(beside, 0, beside, 0),
                    _ => {}
                }
                layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive)
            }
        }
        surface.commit();
        let due = Some(Instant::now());
        self.panes.push(Pane {
            spot,
            surface,
            layer,
            size,
            scale: 1,
            canvas: None,
            events: Vec::new(),
            due,
            drawn: None,
            leaving: false,
            wallpaper: None,
        });
    }

    fn close(&mut self, spot: Spot) {
        self.panes.retain_mut(|pane| {
            if pane.spot != spot {
                return true;
            }
            self.tidy = Some(Instant::now() + TIDY);
            // The picture goes before the surface that shows it.
            pane.canvas = None;
            pane.layer.destroy();
            pane.surface.destroy();
            false
        });
        self.pointed = self.pointed.filter(|pointed| *pointed != spot);
        if spot.view == View::Bar {
            self.tucked.retain(|screen| *screen != spot.screen);
        }
        self.touched = self.touched.filter(|(touched, ..)| *touched != spot);
    }

    /// Lets a view go, or takes back one that is on its way out. Meanwhile the keyboard and the
    /// pointer reach what is below it.
    fn leave(&mut self, view: View, leaving: bool, handle: &QueueHandle<Self>) {
        let is_gone = self.shell.still || matches!(view, View::Card | View::Level);
        let Some(pane) = self.panes.iter_mut().find(|pane| pane.spot.view == view) else { return };
        if leaving && (is_gone || pane.canvas.is_none()) {
            return self.close(view.into());
        }
        (pane.leaving, pane.due) = (leaving, Some(Instant::now()));
        if view == View::Peek {
            return;
        }
        if leaving {
            let nothing = self.compositor.create_region(handle, ());
            pane.surface.set_input_region(Some(&nothing));
            nothing.destroy();
            pane.layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        } else {
            pane.surface.set_input_region(None);
            pane.layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        }
        pane.surface.commit();
    }

    /// Makes the screen the way the shell wants it.
    fn follow(&mut self, handle: &QueueHandle<Self>) -> Result<(), Box<dyn Error>> {
        if self.staged != self.shell.stage {
            self.set_stage(handle);
        }
        let look = (self.shell.dark, self.shell.sky, self.shell.paper);
        let old = self.panes.iter().filter_map(|pane| Some((pane.spot, pane.wallpaper?)));
        let old: Vec<_> = old.filter(|(_, (_, dark, sky, paper))| (*dark, *sky, *paper) != look).collect();
        for (spot, (size, ..)) in old {
            self.paint(spot, size, handle)?;
        }
        if self.shell.open != Some(View::Settings) {
            self.shell.end_settings();
        }
        self.shell.forget_card();
        self.shell.forget_level();
        if std::mem::take(&mut self.shell.moved) {
            self.close(View::Choices.into());
        }
        for view in [
            View::Start,
            View::Quick,
            View::Card,
            View::Choices,
            View::Overview,
            View::Settings,
            View::Level,
            View::Peek,
        ] {
            let leaving = self.panes.iter().find(|pane| pane.spot.view == view).map(|pane| pane.leaving);
            let wanted = match view {
                View::Level => self.shell.level.is_some(),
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
        self.follow_pointer();
        self.follow_clock();
        self.place_bars(handle);
        self.take_pictures(handle);
        for wish in std::mem::take(&mut self.shell.wishes) {
            match wish {
                Wish::Activate(number) => {
                    if let (Some((window, _)), Some(seat)) = (self.windows.get(&number), &self.seat) {
                        window.unset_minimized();
                        window.activate(seat);
                    }
                }
                Wish::Minimize(number) => {
                    if let Some((window, _)) = self.windows.get(&number) {
                        window.set_minimized();
                    }
                }
                Wish::Size(number, size) => {
                    if let Some((window, _)) = self.windows.get(&number) {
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
                    if let Some((window, _)) = self.windows.get(&number) {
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
        Ok(())
    }

    /// Puts the bars where the person wants them, and those that hide away while nobody uses them.
    /// A few points of them stay at the edge, which the pointer finds.
    fn place_bars(&mut self, handle: &QueueHandle<Self>) {
        const LEFT: i32 = 4;
        let wanted = (self.shell.style.bar_above, self.shell.style.bar_hides);
        if self.barred.replace(wanted).is_some_and(|before| before != wanted) {
            let bars: Vec<Spot> =
                self.panes.iter().map(|pane| pane.spot).filter(|spot| spot.view == View::Bar).collect();
            for spot in bars {
                self.close(spot);
                self.open(spot, handle);
            }
        }
        if !wanted.1 {
            return;
        }
        let in_use = matches!(self.shell.open, Some(View::Start | View::Quick | View::Choices));
        let here = self.used;
        for pane in self.panes.iter_mut().filter(|pane| pane.spot.view == View::Bar) {
            let screen = pane.spot.screen;
            let touched = self.touched.as_ref().map(|(spot, ..)| *spot);
            let is_at = self.pointed == Some(pane.spot) || touched == Some(pane.spot);
            let tuck = !is_at && !(in_use && here.is_none_or(|used| used == screen));
            if tuck == self.tucked.contains(&screen) {
                continue;
            }
            self.tucked.retain(|known| *known != screen);
            if tuck {
                self.tucked.push(screen);
            }
            let away = if tuck { LEFT - pane.size.1 as i32 } else { 0 };
            pane.layer.set_margin(away, 0, away, 0);
            pane.surface.commit();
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

    /// Puts the wallpaper on the screen, in memory that the compositor reads. It never moves, so
    /// it needs neither the graphics card nor a second copy.
    fn paint(
        &mut self,
        spot: Spot,
        size: (u32, u32),
        handle: &QueueHandle<Self>,
    ) -> Result<(), Box<dyn Error>> {
        let Some(pane) = self.panes.iter_mut().find(|pane| pane.spot == spot) else { return Ok(()) };
        pane.wallpaper = Some((size, self.shell.dark, self.shell.sky, self.shell.paper));
        let scale = pane.scale as u32;
        let Some(pixels) = self.shell.wallpaper(size) else { return Ok(()) };
        self.shell.bright = shell::is_bright(&pixels, size, scale);
        // The icons are on the first screen.
        if self.screens.first().is_some_and(|(first, ..)| *first == spot.screen) {
            let style = &self.shell.style;
            let is_ours = style.picture.is_none() && style.ground.is_none() && style.dim == 0;
            let bright = shell::is_bright_below_icons(&pixels, size, scale);
            crate::look::tell_icons((!is_ours).then_some(!bright));
        }
        let file = std::fs::File::from(memfd_create("undora-wallpaper", MemfdFlags::CLOEXEC)?);
        file.write_all_at(&pixels, 0)?;
        let (width, height) = (size.0 as i32, size.1 as i32);
        let pool = self.memory.create_pool(file.as_fd(), width * height * 4, handle, ());
        let buffer = pool.create_buffer(0, width, height, width * 4, wl_shm::Format::Xrgb8888, handle, ());
        pool.destroy();
        pane.surface.attach(Some(&buffer), 0, 0);
        pane.surface.damage_buffer(0, 0, width, height);
        pane.surface.commit();
        Ok(())
    }

    fn draw(&mut self, handle: &QueueHandle<Self>) -> Result<(), Box<dyn Error>> {
        let now = Instant::now();
        let before = self.shell.state();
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
            let mut borrowed = None;
            let ui = match (&mut canvas.ui, self.kind) {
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
        if before != self.shell.state() {
            self.refresh();
        }
        Ok(())
    }

    /// Gives the pointer a picture, while it is over one of the views.
    fn look(&mut self, pointer: Pointer) {
        let (serial, now) = self.pointer_now;
        if let Some(device) = self.pointer_look.as_ref().filter(|_| now != Some(pointer)) {
            device.set_shape(serial, pointer);
            self.pointer_now.1 = Some(pointer);
        }
    }

    /// Draws some of the views again.
    pub fn redraw(&mut self, wanted: impl Fn(View) -> bool) {
        for pane in self.panes.iter_mut().filter(|pane| wanted(pane.spot.view)) {
            pane.due = Some(Instant::now());
        }
    }

    /// Draws everything again, because something that all views show has changed. The large clock
    /// has a look of its own, see `follow_clock`.
    fn refresh(&mut self) {
        self.redraw(|view| view != View::Clock);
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

    fn configure(
        &mut self,
        spot: Spot,
        width: u32,
        height: u32,
        handle: &QueueHandle<Self>,
    ) -> Result<(), Box<dyn Error>> {
        let Some(pane) = self.panes.iter_mut().find(|pane| pane.spot == spot) else { return Ok(()) };
        let own = pane.size;
        pane.size =
            (if width == 0 { own.0 } else { width }.max(1), if height == 0 { own.1 } else { height }.max(1));
        pane.due = Some(Instant::now());
        let pixels = (pane.size.0 * pane.scale as u32, pane.size.1 * pane.scale as u32);
        pane.surface.set_buffer_scale(pane.scale);
        if spot.view == View::Wallpaper {
            // At the start the same size is told several times, and the drawing takes a moment.
            if pane.wallpaper == Some((pixels, self.shell.dark, self.shell.sky, self.shell.paper)) {
                pane.surface.commit();
            } else {
                self.paint(spot, pixels, handle)?;
            }
            self.measure();
            return Ok(());
        }
        if let (Some(canvas), Some(gpu)) = (&mut pane.canvas, &self.gpu) {
            if (canvas.config.width, canvas.config.height) != pixels {
                (canvas.config.width, canvas.config.height) = pixels;
                canvas.target.configure(&gpu.device, &canvas.config);
            }
            return Ok(());
        }

        let display = NonNull::new(self.connection.backend().display_ptr().cast()).ok_or("no display")?;
        let surface = NonNull::new(pane.surface.id().as_ptr().cast()).ok_or("no surface")?;
        // SAFETY: both pointers come from live objects of the Wayland library. The connection
        // lives as long as the program, and `close` drops the canvas before the surface.
        let target = unsafe {
            self.instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                raw_display_handle: Some(raw::RawDisplayHandle::Wayland(raw::WaylandDisplayHandle::new(
                    display,
                ))),
                raw_window_handle: raw::RawWindowHandle::Wayland(raw::WaylandWindowHandle::new(surface)),
            })?
        };
        if self.gpu.is_none() {
            self.gpu = Some(pollster::block_on(Gpu::for_surface(&self.instance, &target, Power::Low, None))?);
        }
        let gpu = self.gpu.as_ref().ok_or("no graphics card")?;
        let mut config = target
            .get_default_config(&gpu.adapter, pixels.0, pixels.1)
            .ok_or("the graphics card cannot draw on this screen")?;
        let plain = config.format.remove_srgb_suffix();
        if target.get_capabilities(&gpu.adapter).formats.contains(&plain) {
            config.format = plain;
        }
        let mode = gpu.see_through_mode(&target);
        config.alpha_mode = mode.unwrap_or(config.alpha_mode);
        // The usual mode waits until the compositor has shown the last picture. It never shows one
        // that is behind a window, such as the large clock, and then the whole desktop stood still.
        let modes = target.get_capabilities(&gpu.adapter).present_modes;
        config.present_mode = if modes.contains(&wgpu::PresentMode::Mailbox) {
            wgpu::PresentMode::Mailbox
        } else {
            wgpu::PresentMode::AutoNoVsync
        };
        target.configure(&gpu.device, &config);
        let kind = (config.format, mode.is_some());
        self.kind = Some(kind);
        let mut ready = || self.spare.take_if(|(ready, _)| *ready == kind).map(|(_, ui)| ui);
        let ui = (spot.view != View::Clock).then(|| ready().unwrap_or_else(|| interface(gpu, kind)));
        pane.canvas = Some(Canvas { target, config, ui });
        Ok(())
    }

    fn tell(&mut self, spot: Option<Spot>, event: Event) {
        if let Some(pane) = self.panes.iter_mut().find(|pane| Some(pane.spot) == spot) {
            pane.events.push(event);
        }
    }

    /// Keys are for what is open.
    fn tell_open(&mut self, event: Event) {
        self.tell(self.shell.open.map(Spot::from), event);
    }

    /// Takes over the workspaces. Each screen counts its own from one.
    fn list_spaces(&mut self) {
        let mut counts = HashMap::new();
        for (handle, space) in self.spaces.iter_mut().filter(|(_, space)| !space.hidden) {
            let group = self.space_groups.iter().find(|group| group.spaces.contains(handle));
            space.screen = match group.map(|group| &group.screens[..]) {
                Some([screen]) => *screen,
                _ => 0,
            };
            let count = counts.entry(space.screen).or_insert(0);
            *count += 1;
            space.number = *count;
        }
        let seen = self.spaces.iter().filter(|(_, space)| !space.hidden);
        self.shell.spaces = seen.map(|(_, space)| space.clone()).collect();
    }

    /// Takes over the list of windows, in the order in which they were opened.
    fn list_windows(&mut self) {
        let mut windows: Vec<Window> = self.windows.values().map(|(_, window)| window.clone()).collect();
        windows.sort_by_key(|window| window.number);
        self.shell.pictures.retain(|number, _| self.windows.contains_key(number));
        self.shell.windows = windows;
        self.shell.share();
        self.redraw(|view| matches!(view, View::Bar | View::Overview | View::Peek));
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

impl Dispatch<layer_surface::ZwlrLayerSurfaceV1, Spot> for Desktop {
    fn event(
        desktop: &mut Self,
        layer: &layer_surface::ZwlrLayerSurfaceV1,
        event: layer_surface::Event,
        spot: &Spot,
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        match event {
            layer_surface::Event::Configure { serial, width, height } => {
                layer.ack_configure(serial);
                if let Err(error) = desktop.configure(*spot, width, height, handle) {
                    desktop.failure = Some(error.to_string());
                }
            }
            layer_surface::Event::Closed => {
                desktop.close(*spot);
                if spot.view == View::Login {
                    // Its screen is gone. The login starts again on the next one.
                    desktop.failure = Some("the screen was removed".to_string());
                } else if desktop.shell.open == Some(spot.view) {
                    desktop.shell.open = None;
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_surface::WlSurface, Spot> for Desktop {
    fn event(
        desktop: &mut Self,
        _: &wl_surface::WlSurface,
        event: wl_surface::Event,
        spot: &Spot,
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        if let wl_surface::Event::PreferredBufferScale { factor } = event
            && let Some(pane) = desktop.panes.iter_mut().find(|pane| pane.spot == *spot)
            && pane.scale != factor
        {
            pane.scale = factor.max(1);
            let size = pane.size;
            if (pane.canvas.is_some() || pane.wallpaper.is_some())
                && let Err(error) = desktop.configure(*spot, size.0, size.1, handle)
            {
                desktop.failure = Some(error.to_string());
            }
        }
    }
}

impl Dispatch<wl_callback::WlCallback, Spot> for Desktop {
    fn event(
        desktop: &mut Self,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        spot: &Spot,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let Some(pane) = desktop.panes.iter_mut().find(|pane| pane.spot == *spot) {
            pane.drawn = pane.drawn.map(|(drawn, _)| (drawn, true));
        }
    }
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
            let wants = |on: bool, known: bool| on && !known;
            if wants(has.contains(Capability::Pointer), desktop.pointer.is_some()) {
                let pointer = seat.get_pointer(handle, ());
                let pointers = desktop.pointers.as_ref();
                desktop.pointer_look = pointers.map(|pointers| pointers.get_pointer(&pointer, handle, ()));
                desktop.pointer = Some(pointer);
            }
            if wants(has.contains(Capability::Keyboard), desktop.keyboard.is_some()) {
                desktop.keyboard = Some(seat.get_keyboard(handle, ()));
            }
            if wants(has.contains(Capability::Touch), desktop.touch.is_some()) {
                desktop.touch = Some(seat.get_touch(handle, ()));
            }
        }
    }
}

fn point(x: f64, y: f64) -> Vec2 {
    vec2(x as f32, y as f32)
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
                desktop.tell(spot, Event::PointerLeft);
                desktop.pointed = None;
                desktop.used = None;
                desktop.measure();
            }
            wl_pointer::Event::Motion { surface_x, surface_y, .. } => {
                desktop.pointer_at = point(surface_x, surface_y);
                desktop.tell(spot, Event::PointerMoved(point(surface_x, surface_y)));
            }
            wl_pointer::Event::Button { button, state: WEnum::Value(state), .. } => {
                let down = state == wl_pointer::ButtonState::Pressed;
                desktop.come(spot);
                if down && view == Some(View::Wallpaper) {
                    desktop.shell.open = None;
                    desktop.refresh();
                }
                match (button, down) {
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
            wl_touch::Event::Down { surface, id, x, y, .. } if desktop.touched.is_none() => {
                if let Some(spot) = surface.data::<Spot>().copied() {
                    desktop.come(Some(spot));
                    desktop.touched = Some((spot, id, point(x, y)));
                    desktop.tell(Some(spot), Event::Touch(Touch::Down, point(x, y)));
                }
            }
            wl_touch::Event::Motion { id, x, y, .. } => {
                if let Some((view, finger, at)) = &mut desktop.touched
                    && *finger == id
                {
                    *at = point(x, y);
                    let view = *view;
                    desktop.tell(Some(view), Event::Touch(Touch::Moved, point(x, y)));
                }
            }
            wl_touch::Event::Up { id, .. } => {
                if let Some((view, _, at)) = desktop.touched.take_if(|(_, finger, _)| *finger == id) {
                    desktop.tell(Some(view), Event::Touch(Touch::Up, at));
                }
            }
            wl_touch::Event::Cancel => {
                if let Some((view, _, at)) = desktop.touched.take() {
                    desktop.tell(Some(view), Event::Touch(Touch::Canceled, at));
                }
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
            }
            wl_keyboard::Event::Key { key, state: WEnum::Value(wl_keyboard::KeyState::Pressed), .. } => {
                if key == ESCAPE && desktop.shell.login.is_none() {
                    desktop.shell.open = None;
                    desktop.refresh();
                } else if let Some(known) = known_key(key) {
                    desktop.tell_open(Event::Key(known));
                    if known == Key::Space {
                        desktop.tell_open(Event::Text(" ".to_string()));
                    }
                } else if let Some(text) = desktop.keys.as_ref().and_then(|keys| keys.text(key)) {
                    desktop.tell_open(Event::Text(text));
                }
            }
            wl_keyboard::Event::Modifiers { mods_depressed, mods_latched, mods_locked, group, .. } => {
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
            // Something else has the keyboard now, such as a program that was clicked.
            wl_keyboard::Event::Leave { surface, .. }
                if surface.data::<Spot>().map(|spot| spot.view) == desktop.shell.open
                    && desktop.shell.login.is_none() =>
            {
                desktop.shell.open = None;
                desktop.refresh();
            }
            _ => {}
        }
    }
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

impl Dispatch<toplevels::ZwlrForeignToplevelManagerV1, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        _: &toplevels::ZwlrForeignToplevelManagerV1,
        event: toplevels::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let toplevels::Event::Toplevel { toplevel } = event {
            static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
            let number = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            desktop.windows.insert(number, (toplevel, Window { number, ..Default::default() }));
        }
    }

    event_created_child!(Desktop, toplevels::ZwlrForeignToplevelManagerV1, [
        toplevels::EVT_TOPLEVEL_OPCODE => (toplevel::ZwlrForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<toplevel::ZwlrForeignToplevelHandleV1, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        handle: &toplevel::ZwlrForeignToplevelHandleV1,
        event: toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let screen = |output| {
            desktop.screens.iter().find(|(_, known, _)| *known == output).map(|(number, ..)| *number)
        };
        let (came, left) = match &event {
            toplevel::Event::OutputEnter { output } => (screen(output.clone()), None),
            toplevel::Event::OutputLeave { output } => (None, screen(output.clone())),
            _ => (None, None),
        };
        let Some((_, window)) = desktop.windows.values_mut().find(|(known, _)| known == handle) else {
            return;
        };
        match event {
            toplevel::Event::Title { title } => window.title = title,
            toplevel::Event::AppId { app_id } => window.app = app_id,
            toplevel::Event::OutputEnter { .. } | toplevel::Event::OutputLeave { .. } => {
                window.screens.retain(|known| Some(*known) != came && Some(*known) != left);
                window.screens.extend(came);
            }
            toplevel::Event::State { state } => {
                let active = toplevel::State::Activated as u32;
                let is =
                    |wanted: u32| state.as_chunks().0.iter().any(|part| u32::from_ne_bytes(*part) == wanted);
                window.active = is(active);
                window.hidden = is(toplevel::State::Minimized as u32);
            }
            toplevel::Event::Done => desktop.list_windows(),
            toplevel::Event::Closed => {
                let gone = window.clone();
                desktop.windows.retain(|_, (known, _)| known != handle);
                handle.destroy();
                desktop.list_windows();
                desktop.shell.ended(&gone);
            }
            _ => {}
        }
    }
}

impl Dispatch<spaces::ExtWorkspaceManagerV1, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        _: &spaces::ExtWorkspaceManagerV1,
        event: spaces::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            spaces::Event::Workspace { workspace } => {
                desktop.spaces.push((workspace, Space::default()));
            }
            spaces::Event::WorkspaceGroup { workspace_group: handle } => {
                desktop.space_groups.push(SpaceGroup { handle, screens: Vec::new(), spaces: Vec::new() });
            }
            spaces::Event::Done => {
                desktop.list_spaces();
                desktop.refresh();
            }
            spaces::Event::Finished => {
                desktop.space_manager = None;
                desktop.spaces.clear();
                desktop.space_groups.clear();
                desktop.shell.spaces.clear();
            }
            _ => {}
        }
    }

    event_created_child!(Desktop, spaces::ExtWorkspaceManagerV1, [
        spaces::EVT_WORKSPACE_GROUP_OPCODE => (space_group::ExtWorkspaceGroupHandleV1, ()),
        spaces::EVT_WORKSPACE_OPCODE => (space::ExtWorkspaceHandleV1, ()),
    ]);
}

impl Dispatch<space::ExtWorkspaceHandleV1, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        handle: &space::ExtWorkspaceHandleV1,
        event: space::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some((_, space)) = desktop.spaces.iter_mut().find(|(known, _)| known == handle) else { return };
        match event {
            space::Event::Name { name } => space.name = name,
            space::Event::State { state: WEnum::Value(state) } => {
                space.active = state.contains(space::State::Active);
                space.hidden = state.contains(space::State::Hidden);
            }
            space::Event::Removed => {
                desktop.spaces.retain(|(known, _)| known != handle);
                handle.destroy();
            }
            _ => {}
        }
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

impl Dispatch<space_group::ExtWorkspaceGroupHandleV1, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        handle: &space_group::ExtWorkspaceGroupHandleV1,
        event: space_group::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let screens = &desktop.screens;
        let screen =
            |output| screens.iter().find(|(_, known, _)| *known == output).map(|(number, ..)| *number);
        let Some(group) = desktop.space_groups.iter_mut().find(|group| group.handle == *handle) else {
            return;
        };
        match event {
            space_group::Event::OutputEnter { output } => group.screens.extend(screen(output)),
            space_group::Event::OutputLeave { output } => {
                group.screens.retain(|known| Some(*known) != screen(output.clone()));
            }
            space_group::Event::WorkspaceEnter { workspace } => group.spaces.push(workspace),
            space_group::Event::WorkspaceLeave { workspace } => {
                group.spaces.retain(|known| *known != workspace);
            }
            space_group::Event::Removed => {
                desktop.space_groups.retain(|group| group.handle != *handle);
                handle.destroy();
            }
            _ => {}
        }
    }
}
