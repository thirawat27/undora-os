//! The views as surfaces: where they stand, how large they are and with what they are drawn.

use super::*;

/// How long a view waits for the compositor to show its last picture. One that is behind a window is
/// not shown at all, such as the large clock.
const PATIENCE: Duration = Duration::from_millis(100);

/// The shortest time between two pictures. A virtual machine says at once that it has shown one.
const FRAME: Duration = Duration::from_millis(7);

/// A view, and the number of its screen. What opens and closes is there only once, with the number 0.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Spot {
    pub(super) view: View,
    pub(super) screen: u32,
}

impl From<View> for Spot {
    fn from(view: View) -> Self {
        Self { view, screen: 0 }
    }
}

/// A view on a screen.
pub(super) struct Pane {
    pub(super) spot: Spot,
    pub(super) surface: wl_surface::WlSurface,
    pub(super) layer: layer_surface::ZwlrLayerSurfaceV1,
    pub(super) size: (u32, u32),
    pub(super) scale: i32,
    pub(super) canvas: Option<Canvas>,
    pub(super) events: Vec<Event>,
    /// When it is drawn next.
    pub(super) due: Option<Instant>,
    /// When it was drawn last, and whether the compositor has shown that.
    pub(super) drawn: Option<(Instant, bool)>,
    /// Whether it is no longer wanted, and only still on its way out.
    pub(super) leaving: bool,
    /// The wallpaper that it shows, or that is being drawn for it.
    pub(super) wallpaper: Option<Wallpaper>,
}

impl Pane {
    /// When it can be drawn next, if something has to be.
    pub(super) fn next(&self) -> Option<Instant> {
        let due = if self.events.is_empty() { self.due? } else { Instant::now() };
        let rest = |shown: bool| if shown { FRAME } else { PATIENCE };
        Some(self.drawn.map_or(due, |(drawn, shown)| due.max(drawn + rest(shown))))
    }
}

/// The size, and what it is drawn from.
pub(super) type Wallpaper = ((u32, u32), Paper);

/// What a view is drawn with, once its size is known.
pub(super) struct Canvas {
    pub(super) target: wgpu::Surface<'static>,
    pub(super) config: wgpu::SurfaceConfiguration,
    /// The large clock has none: it changes once in a minute, and borrows the spare one. The icons have
    /// one only while somebody uses them.
    pub(super) ui: Option<Embedded>,
}

impl Desktop {
    pub(super) fn open(&mut self, spot: Spot, handle: &QueueHandle<Self>) {
        let view = spot.view;
        let edge = if self.shell.style.bar_above { Anchor::Top } else { Anchor::Bottom };
        let surface = self.compositor.create_surface(handle, spot);
        let (layer, anchor) = match view {
            View::Wallpaper if self.shell.stage == Some(spot.screen) => (Layer::Bottom, Anchor::all()),
            View::Wallpaper => (Layer::Background, Anchor::all()),
            // Above the wallpaper, which came first.
            View::Icons => (Layer::Background, Anchor::Top | Anchor::Bottom | Anchor::Left),
            // Above the icons, below every window.
            View::Clock => (Layer::Bottom, Anchor::Bottom | Anchor::Right),
            View::Bar => (Layer::Top, edge | Anchor::Left | Anchor::Right),
            // In the middle.
            View::Card | View::Settings | View::Emoji | View::Sheet => (Layer::Overlay, Anchor::empty()),
            View::Overview => (Layer::Top, Anchor::all()),
            View::Level => (Layer::Overlay, Anchor::Bottom),
            // In the layer of the bar, which came first and keeps its place.
            View::Board => (Layer::Top, Anchor::Bottom),
            View::Choices if self.shell.choices_top().is_some() => {
                (Layer::Overlay, Anchor::Top | Anchor::Left)
            }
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
            // The icons take the keyboard only when they are clicked, see `follow_icons`.
            View::Bar | View::Icons => {}
            // The windows make room, so that what is typed can be seen. The keyboard stays theirs.
            View::Board => layer.set_exclusive_zone(size.1 as i32),
            View::Start
            | View::Quick
            | View::Card
            | View::Login
            | View::Choices
            | View::Overview
            | View::Emoji
            | View::Sheet
            | View::Settings => {
                match view {
                    View::Choices => {
                        let top = self.shell.choices_top().unwrap_or(beside);
                        layer.set_margin(top, 0, beside, self.shell.choices_left());
                    }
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

    pub(super) fn close(&mut self, spot: Spot) {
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
    pub(super) fn leave(&mut self, view: View, leaving: bool, handle: &QueueHandle<Self>) {
        // The keyboard on the screen has nothing on its keys any more, and the windows get its room.
        let is_gone = self.shell.still || matches!(view, View::Card | View::Level | View::Board);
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

    /// Puts the bars where the person wants them, and those that hide away while nobody uses them.
    /// A few points of them stay at the edge, which the pointer finds.
    pub(super) fn place_bars(&mut self, handle: &QueueHandle<Self>) {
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

    /// Puts the wallpaper on the screen, in memory that the compositor reads. It never moves, so
    /// it needs neither the graphics card nor a second copy.
    pub(super) fn paint(
        &mut self,
        spot: Spot,
        size: (u32, u32),
        handle: &QueueHandle<Self>,
    ) -> Result<(), Box<dyn Error>> {
        let Some(pane) = self.panes.iter_mut().find(|pane| pane.spot == spot) else { return Ok(()) };
        let paper = self.shell.paper();
        let before = pane.wallpaper.replace((size, paper.clone()));
        if before.is_none_or(|(before, _)| before != size) {
            // There is nothing yet that fits this screen.
            return self.show_paper(spot, size, paper.draw(size), handle);
        }
        self.shell.draw_paper(spot.screen, size);
        Ok(())
    }

    /// Puts the wallpapers on their screens that were drawn meanwhile.
    pub(super) fn show_papers(&mut self, handle: &QueueHandle<Self>) -> Result<(), Box<dyn Error>> {
        for Painted { screen, size, paper, pixels } in std::mem::take(&mut self.shell.papers) {
            let spot = Spot { view: View::Wallpaper, screen };
            let wanted = Some((size, paper));
            if self.panes.iter().any(|pane| pane.spot == spot && pane.wallpaper == wanted) {
                self.show_paper(spot, size, pixels, handle)?;
            }
        }
        Ok(())
    }

    fn show_paper(
        &mut self,
        spot: Spot,
        size: (u32, u32),
        pixels: Option<Vec<u8>>,
        handle: &QueueHandle<Self>,
    ) -> Result<(), Box<dyn Error>> {
        let has_icons = self.icons_screen() == Some(spot.screen);
        let Some(pane) = self.panes.iter_mut().find(|pane| pane.spot == spot) else { return Ok(()) };
        let Some(pixels) = pixels else { return Ok(()) };
        let scale = pane.scale as u32;
        // The compositor takes only a picture that fits its scale.
        pane.surface.set_buffer_scale(pane.scale);
        self.shell.bright = shell::is_bright(&pixels, size, scale);
        self.shell.follow_wallpaper(spot.screen, &pixels, size);
        if has_icons {
            let style = &self.shell.style;
            let is_ours = style.picture.is_none() && style.ground.is_none() && style.dim == 0;
            let bright = shell::is_bright_below_icons(&pixels, size, scale);
            // The theme of the programs has the right ink for ours, except when the hour or a
            // program that has changed the setting alone makes the two differ.
            let fits = is_ours && bright != self.shell.dark;
            self.shell.know_ground(bright, (!fits).then_some(!bright));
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

    pub(super) fn configure(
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
            if pane.wallpaper == Some((pixels, self.shell.paper())) {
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
        if self.usual.is_none() {
            self.usual = Some(usual_config(gpu, &target)?);
        }
        let (mut config, kind) = self.usual.clone().ok_or("no graphics card")?;
        (config.width, config.height) = pixels;
        target.configure(&gpu.device, &config);
        let mut ready = || self.spare.take_if(|(ready, _)| *ready == kind).map(|(_, ui)| ui);
        let ui = (!matches!(spot.view, View::Clock | View::Icons))
            .then(|| ready().unwrap_or_else(|| interface(gpu, kind)));
        pane.canvas = Some(Canvas { target, config, ui });
        Ok(())
    }
}

/// How the views are drawn. It is the same for all of
/// them, so one asks for all: at each question Mesa takes the list of everything that the compositor
/// offers, and cannot give it back. The compositor kept all of these lists until the logout.
fn usual_config(
    gpu: &Gpu,
    target: &wgpu::Surface,
) -> Result<(wgpu::SurfaceConfiguration, Kind), Box<dyn Error>> {
    let mut config = target
        .get_default_config(&gpu.adapter, 1, 1)
        .ok_or("the graphics card cannot draw on this screen")?;
    let can = target.get_capabilities(&gpu.adapter);
    let plain = config.format.remove_srgb_suffix();
    if can.formats.contains(&plain) {
        config.format = plain;
    }
    let mode = gpu.see_through_mode(target);
    config.alpha_mode = mode.unwrap_or(config.alpha_mode);
    // The usual mode waits until the compositor has shown the last picture. It never shows one
    // that is behind a window, such as the large clock, and then the whole desktop stood still.
    config.present_mode = if can.present_modes.contains(&wgpu::PresentMode::Mailbox) {
        wgpu::PresentMode::Mailbox
    } else {
        wgpu::PresentMode::AutoNoVsync
    };
    let kind = (config.format, mode.is_some());
    Ok((config, kind))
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
                if spot.view == View::Board {
                    desktop.shell.board = None;
                } else if spot.view == View::Login {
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
