//! Puts the views of the shell on the screen, as surfaces of the layer shell.

use crate::keys::Keys;
use crate::shell::{self, BAR_ZONE, Shell, View, Window, Wish};
use alovira::context::Repaint;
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
    wl_buffer, wl_callback, wl_compositor, wl_keyboard, wl_keyboard::KeymapFormat, wl_pointer, wl_registry,
    wl_seat, wl_shm, wl_shm_pool, wl_surface, wl_touch,
};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum, delegate_noop, event_created_child};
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
const ESCAPE: u32 = 1;

/// A view on the screen.
struct Pane {
    view: View,
    surface: wl_surface::WlSurface,
    layer: layer_surface::ZwlrLayerSurfaceV1,
    size: (u32, u32),
    scale: i32,
    canvas: Option<Canvas>,
    events: Vec<Event>,
    /// When it is drawn next.
    due: Option<Instant>,
}

/// What a view is drawn with, once its size is known.
struct Canvas {
    target: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    ui: Embedded,
}

struct Desktop {
    shell: Shell,
    connection: Connection,
    compositor: wl_compositor::WlCompositor,
    layers: layer_shell::ZwlrLayerShellV1,
    memory: wl_shm::WlShm,
    /// The size and the look of the wallpaper that is on the screen.
    wallpaper: Option<((u32, u32), bool)>,
    seat: Option<wl_seat::WlSeat>,
    pointer: Option<wl_pointer::WlPointer>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    touch: Option<wl_touch::WlTouch>,
    keys: Option<Keys>,
    instance: wgpu::Instance,
    gpu: Option<Gpu>,
    panes: Vec<Pane>,
    /// The view below the pointer, and below the finger.
    pointed: Option<View>,
    touched: Option<(View, i32, Vec2)>,
    windows: HashMap<u32, (toplevel::ZwlrForeignToplevelHandleV1, Window)>,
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
        wallpaper: None,
        seat: globals.bind(&handle, 1..=5, ()).ok(),
        pointer: None,
        keyboard: None,
        touch: None,
        keys: None,
        instance: Gpu::quick_instance(),
        gpu: None,
        panes: Vec::new(),
        pointed: None,
        touched: None,
        windows: HashMap::new(),
        failure: None,
    };
    // Without it the bar only starts programs.
    let _windows: Option<toplevels::ZwlrForeignToplevelManagerV1> = globals.bind(&handle, 1..=3, ()).ok();
    desktop.open(View::Wallpaper, &handle);
    let is_login = desktop.shell.login.is_some();
    if is_login {
        desktop.open(View::Login, &handle);
    } else {
        desktop.open(View::Bar, &handle);
        desktop.shell.listen();
    }
    let wishes = if is_login { Err(std::io::Error::other("nobody has logged in")) } else { wishes() };
    if !is_login && let Err(error) = &wishes {
        eprintln!("the Windows key does not open the menu: {error}");
    }

    loop {
        queue.dispatch_pending(&mut desktop)?;
        desktop.follow(&handle)?;
        desktop.draw()?;
        if let Some(failure) = desktop.failure.take() {
            return Err(failure.into());
        }
        if desktop.shell.login.as_ref().is_some_and(|login| login.done) {
            return Ok(());
        }
        connection.flush()?;
        let Some(guard) = queue.prepare_read() else { continue };
        let wait =
            desktop.panes.iter().filter(|pane| pane.canvas.is_some()).filter_map(|pane| pane.due).min();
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
        let mut word = [0; 4096];
        while let Some(length) = wishes.as_ref().ok().and_then(|socket| socket.recv(&mut word).ok()) {
            desktop.wish(&word[..length]);
        }
    }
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
        match word.split('\0').collect::<Vec<_>>()[..] {
            ["menu"] => self.shell.toggle(View::Start),
            ["panel"] => self.shell.toggle(View::Quick),
            ["fix-typing"] => {
                let layouts = self.keys.as_ref().map(Keys::layouts).unwrap_or_default();
                let words = ["undora", "fix-typing"].map(str::to_string);
                crate::apps::start(&words.into_iter().chain(layouts).collect::<Vec<_>>());
            }
            ["card", picture, text] => self.shell.show_card(picture, text),
            _ => return,
        }
        self.refresh();
    }

    fn open(&mut self, view: View, handle: &QueueHandle<Self>) {
        let surface = self.compositor.create_surface(handle, view);
        let (layer, anchor) = match view {
            View::Wallpaper => (Layer::Background, Anchor::all()),
            View::Bar => (Layer::Top, Anchor::Bottom | Anchor::Left | Anchor::Right),
            // In the middle.
            View::Card => (Layer::Overlay, Anchor::empty()),
            View::Login => (Layer::Top, Anchor::all()),
            // The menu stands where the language starts.
            View::Start | View::Quick => {
                let left = (view == View::Start) != self.shell.language.starts_right();
                (Layer::Overlay, Anchor::Bottom | if left { Anchor::Left } else { Anchor::Right })
            }
        };
        let name = format!("undora-{view:?}").to_lowercase();
        let layer = self.layers.get_layer_surface(&surface, None, layer, name, handle, view);
        let size = self.shell.size(view);
        layer.set_anchor(anchor);
        layer.set_size(size.0, size.1);
        match view {
            View::Wallpaper => layer.set_exclusive_zone(-1),
            // Windows end above the bar.
            View::Bar => layer.set_exclusive_zone(BAR_ZONE as i32),
            View::Start | View::Quick | View::Card | View::Login => {
                layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive)
            }
        }
        surface.commit();
        let due = Some(Instant::now());
        self.panes.push(Pane { view, surface, layer, size, scale: 1, canvas: None, events: Vec::new(), due });
    }

    fn close(&mut self, view: View) {
        self.panes.retain_mut(|pane| {
            if pane.view != view {
                return true;
            }
            // The picture goes before the surface that shows it.
            pane.canvas = None;
            pane.layer.destroy();
            pane.surface.destroy();
            false
        });
        self.pointed = self.pointed.filter(|pointed| *pointed != view);
        self.touched = self.touched.filter(|(touched, ..)| *touched != view);
    }

    /// Makes the screen the way the shell wants it.
    fn follow(&mut self, handle: &QueueHandle<Self>) -> Result<(), Box<dyn Error>> {
        if let Some((size, dark)) = self.wallpaper
            && dark != self.shell.dark
        {
            self.paint(size, handle)?;
        }
        self.shell.forget_card();
        for view in [View::Start, View::Quick, View::Card] {
            let is_open = self.panes.iter().any(|pane| pane.view == view);
            match (self.shell.open == Some(view), is_open) {
                (true, false) => self.open(view, handle),
                (false, true) => self.close(view),
                _ => {}
            }
        }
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
            }
        }
        Ok(())
    }

    /// Puts the wallpaper on the screen, in memory that the compositor reads. It never moves, so
    /// it needs neither the graphics card nor a second copy.
    fn paint(&mut self, size: (u32, u32), handle: &QueueHandle<Self>) -> Result<(), Box<dyn Error>> {
        self.wallpaper = Some((size, self.shell.dark));
        let Some(pane) = self.panes.iter().find(|pane| pane.view == View::Wallpaper) else { return Ok(()) };
        let Some(pixels) = shell::wallpaper(self.shell.dark, size) else { return Ok(()) };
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

    fn draw(&mut self) -> Result<(), Box<dyn Error>> {
        let now = Instant::now();
        let before = self.shell.state();
        for pane in &mut self.panes {
            let Some(canvas) = &mut pane.canvas else { continue };
            if pane.events.is_empty() && pane.due.is_none_or(|due| due > now) {
                continue;
            }
            for event in pane.events.drain(..) {
                canvas.ui.event(event);
            }
            canvas.ui.ctx.theme = shell::theme(&self.shell);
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
            let mut program = Show { shell: &mut self.shell, view: pane.view };
            let painted = canvas.ui.draw(&texture, size, pane.scale as f32, &mut program);
            gpu.queue.present(frame);
            pane.due = match painted.repaint {
                Repaint::Now => Some(now),
                Repaint::After(wait) => Some(now + wait),
                Repaint::Wait => None,
            };
        }
        if before != self.shell.state() {
            self.refresh();
        }
        Ok(())
    }

    /// Draws everything again, because something that all views show has changed.
    fn refresh(&mut self) {
        for pane in &mut self.panes {
            pane.due = Some(Instant::now());
        }
    }

    fn configure(
        &mut self,
        view: View,
        width: u32,
        height: u32,
        handle: &QueueHandle<Self>,
    ) -> Result<(), Box<dyn Error>> {
        let Some(pane) = self.panes.iter_mut().find(|pane| pane.view == view) else { return Ok(()) };
        let own = pane.size;
        pane.size =
            (if width == 0 { own.0 } else { width }.max(1), if height == 0 { own.1 } else { height }.max(1));
        pane.due = Some(Instant::now());
        if view == View::Wallpaper {
            self.shell.screen = pane.size;
        }
        let pixels = (pane.size.0 * pane.scale as u32, pane.size.1 * pane.scale as u32);
        pane.surface.set_buffer_scale(pane.scale);
        if view == View::Wallpaper {
            return self.paint(pixels, handle);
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
        config.present_mode = wgpu::PresentMode::AutoVsync;
        target.configure(&gpu.device, &config);
        let mut ui = Embedded::new(&gpu.device, &gpu.queue, config.format);
        if mode.is_some() {
            ui.renderer = Renderer::see_through(&gpu.device, &gpu.queue, config.format);
            ui.ctx.clear = Color::TRANSPARENT;
        }
        pane.canvas = Some(Canvas { target, config, ui });
        Ok(())
    }

    fn tell(&mut self, view: Option<View>, event: Event) {
        if let Some(pane) = self.panes.iter_mut().find(|pane| Some(pane.view) == view) {
            pane.events.push(event);
        }
    }

    /// Takes over the list of windows, in the order in which they were opened.
    fn list_windows(&mut self) {
        let mut windows: Vec<Window> = self.windows.values().map(|(_, window)| window.clone()).collect();
        windows.sort_by_key(|window| window.number);
        self.shell.windows = windows;
        if let Some(bar) = self.panes.iter_mut().find(|pane| pane.view == View::Bar) {
            bar.due = Some(Instant::now());
        }
    }
}

struct Show<'a> {
    shell: &'a mut Shell,
    view: View,
}

impl Program for Show<'_> {
    fn ui(&mut self, ui: &mut Ui) {
        self.shell.show(self.view, ui);
    }
}

impl Dispatch<layer_surface::ZwlrLayerSurfaceV1, View> for Desktop {
    fn event(
        desktop: &mut Self,
        layer: &layer_surface::ZwlrLayerSurfaceV1,
        event: layer_surface::Event,
        view: &View,
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        match event {
            layer_surface::Event::Configure { serial, width, height } => {
                layer.ack_configure(serial);
                if let Err(error) = desktop.configure(*view, width, height, handle) {
                    desktop.failure = Some(error.to_string());
                }
            }
            layer_surface::Event::Closed => {
                desktop.close(*view);
                if desktop.shell.open == Some(*view) {
                    desktop.shell.open = None;
                } else if matches!(view, View::Bar | View::Wallpaper) {
                    // The screen is gone. The session starts the desktop again on the next one.
                    desktop.failure = Some("the screen was removed".to_string());
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_surface::WlSurface, View> for Desktop {
    fn event(
        desktop: &mut Self,
        _: &wl_surface::WlSurface,
        event: wl_surface::Event,
        view: &View,
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        if let wl_surface::Event::PreferredBufferScale { factor } = event
            && let Some(pane) = desktop.panes.iter_mut().find(|pane| pane.view == *view)
            && pane.scale != factor
        {
            pane.scale = factor.max(1);
            let size = pane.size;
            if (pane.canvas.is_some() || *view == View::Wallpaper && desktop.wallpaper.is_some())
                && let Err(error) = desktop.configure(*view, size.0, size.1, handle)
            {
                desktop.failure = Some(error.to_string());
            }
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
                desktop.pointer = Some(seat.get_pointer(handle, ()));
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
        let view = desktop.pointed;
        match event {
            wl_pointer::Event::Enter { surface, surface_x, surface_y, .. } => {
                desktop.pointed = surface.data::<View>().copied();
                desktop.tell(desktop.pointed, Event::PointerMoved(point(surface_x, surface_y)));
            }
            wl_pointer::Event::Leave { .. } => {
                desktop.tell(view, Event::PointerLeft);
                desktop.pointed = None;
            }
            wl_pointer::Event::Motion { surface_x, surface_y, .. } => {
                desktop.tell(view, Event::PointerMoved(point(surface_x, surface_y)));
            }
            wl_pointer::Event::Button { button, state: WEnum::Value(state), .. } => {
                let down = state == wl_pointer::ButtonState::Pressed;
                if down && view == Some(View::Wallpaper) {
                    desktop.shell.open = None;
                    desktop.refresh();
                }
                match (button, down) {
                    (LEFT, true) => desktop.tell(view, Event::PointerDown),
                    (LEFT, false) => desktop.tell(view, Event::PointerUp),
                    (RIGHT, true) => desktop.tell(view, Event::SecondaryClick),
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
                desktop.tell(view, Event::Scroll(way));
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
                if let Some(view) = surface.data::<View>().copied() {
                    desktop.touched = Some((view, id, point(x, y)));
                    desktop.tell(Some(view), Event::Touch(Touch::Down, point(x, y)));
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
                    desktop.tell(desktop.shell.open, Event::Key(known));
                    if known == Key::Space {
                        desktop.tell(desktop.shell.open, Event::Text(" ".to_string()));
                    }
                } else if let Some(text) = desktop.keys.as_ref().and_then(|keys| keys.text(key)) {
                    desktop.tell(desktop.shell.open, Event::Text(text));
                }
            }
            wl_keyboard::Event::Modifiers { mods_depressed, mods_latched, mods_locked, group, .. } => {
                if let Some(keys) = &mut desktop.keys {
                    keys.hold(mods_depressed, mods_latched, mods_locked, group);
                    if let Some(login) = &mut desktop.shell.login {
                        login.layout = keys.layout();
                        desktop.refresh();
                    }
                }
            }
            // Something else has the keyboard now, such as a program that was clicked.
            wl_keyboard::Event::Leave { surface, .. }
                if surface.data::<View>().copied() == desktop.shell.open && desktop.shell.login.is_none() =>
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
        let Some((_, window)) = desktop.windows.values_mut().find(|(known, _)| known == handle) else {
            return;
        };
        match event {
            toplevel::Event::Title { title } => window.title = title,
            toplevel::Event::AppId { app_id } => window.app = app_id,
            toplevel::Event::State { state } => {
                let active = toplevel::State::Activated as u32;
                window.active = state.as_chunks().0.iter().any(|part| u32::from_ne_bytes(*part) == active);
            }
            toplevel::Event::Done => desktop.list_windows(),
            toplevel::Event::Closed => {
                desktop.windows.retain(|_, (known, _)| known != handle);
                handle.destroy();
                desktop.list_windows();
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Desktop {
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
delegate_noop!(Desktop: ignore wl_shm::WlShm);
delegate_noop!(Desktop: ignore wl_shm_pool::WlShmPool);
delegate_noop!(Desktop: ignore layer_shell::ZwlrLayerShellV1);
delegate_noop!(Desktop: ignore wl_callback::WlCallback);
