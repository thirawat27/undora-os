//! The screen of the experiment: a window in another session, drawn with OpenGL.

use crate::compositor::Compositor;
use smithay::backend::renderer::damage::OutputDamageTracker;
use smithay::backend::renderer::element::surface::WaylandSurfaceRenderElement;
use smithay::backend::renderer::gles::GlesRenderer;
use smithay::backend::winit::{self, WinitEvent, WinitGraphicsBackend};
use smithay::desktop::space::render_output;
use smithay::desktop::{self, Space};
use smithay::output::Output;
use smithay::reexports::calloop::{LoopHandle, LoopSignal};
use smithay::reexports::winit::dpi::LogicalSize;
use smithay::reexports::winit::window::Window;
use smithay::utils::{Clock, Monotonic, Rectangle};
use std::error::Error;
use std::time::Duration;

const SIZE: LogicalSize<f64> = LogicalSize::new(960.0, 600.0);
const BACKGROUND: [f32; 4] = [0.07, 0.08, 0.11, 1.0];

pub struct Screen {
    window: WinitGraphicsBackend<GlesRenderer>,
    tracker: OutputDamageTracker,
}

/// Opens the window. Closing it ends the session.
pub fn open(
    events: &LoopHandle<'static, Compositor>,
    compositor: &mut Compositor,
    signal: LoopSignal,
) -> Result<(), Box<dyn Error>> {
    let look = Window::default_attributes().with_inner_size(SIZE).with_title("Undora compositor");
    let (window, source) = winit::init_from_attributes(look)?;
    compositor.resize(window.window_size());
    let tracker = OutputDamageTracker::from_output(&compositor.output);
    compositor.screen = Some(Screen { window, tracker });
    events.insert_source(source, move |event, _, compositor| match event {
        WinitEvent::Resized { size, .. } => compositor.resize(size),
        WinitEvent::Input(event) => compositor.input(event),
        WinitEvent::Redraw => compositor.draw(),
        WinitEvent::CloseRequested => signal.stop(),
        WinitEvent::Focus(_) => {}
    })?;
    Ok(())
}

impl Compositor {
    /// Asks for a new picture if there is something new to see. It is drawn when the outer session has
    /// shown the last one, so a program that draws all the time is held to the speed of the real screen.
    pub fn show_changes(&mut self) {
        if let Some(screen) = &self.screen
            && std::mem::take(&mut self.changed)
        {
            screen.window.window().request_redraw();
        }
    }

    fn draw(&mut self) {
        self.space.refresh();
        self.popups.cleanup();
        let Some(screen) = &mut self.screen else { return };
        if let Err(error) = screen.show(&self.output, &self.space) {
            eprintln!("a picture is missing: {error}");
        }
        // The programs may draw their next picture.
        let now = Clock::<Monotonic>::new().now();
        for window in self.space.elements() {
            window.send_frame(&self.output, now, Some(Duration::ZERO), |_, _| Some(self.output.clone()));
        }
    }
}

impl Screen {
    fn show(&mut self, output: &Output, space: &Space<desktop::Window>) -> Result<(), Box<dyn Error>> {
        let all = Rectangle::from_size(self.window.window_size());
        {
            let (renderer, mut target) = self.window.bind()?;
            // 1.0: solid, 0: the buffer may hold any older picture, so everything is drawn.
            render_output::<_, WaylandSurfaceRenderElement<GlesRenderer>, _, _>(
                output,
                renderer,
                &mut target,
                1.0,
                0,
                [space],
                &[],
                &mut self.tracker,
                BACKGROUND,
            )?;
        }
        self.window.submit(Some(&[all]))?;
        Ok(())
    }
}
