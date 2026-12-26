//! Small pictures of the windows, for the overview and the bar. A compositor without the protocol
//! for them gives none, and the program's icon stands there instead.

use crate::shell::{Picture, View, Window};
use crate::wayland::Desktop;
use rustix::fs::{MemfdFlags, memfd_create};
use std::fs::File;
use std::os::fd::AsFd;
use std::os::unix::fs::FileExt;
use std::rc::Rc;
use std::time::{Duration, Instant};
use wayland_client::globals::GlobalList;
use wayland_client::protocol::{wl_buffer, wl_shm};
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum, delegate_noop, event_created_child};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::{
    ext_foreign_toplevel_handle_v1 as listed, ext_foreign_toplevel_list_v1 as list,
};
use wayland_protocols::ext::image_capture_source::v1::client::{
    ext_foreign_toplevel_image_capture_source_manager_v1 as sources, ext_image_capture_source_v1 as source,
};
use wayland_protocols::ext::image_copy_capture::v1::client::{
    ext_image_copy_capture_frame_v1 as frame, ext_image_copy_capture_manager_v1 as copier,
    ext_image_copy_capture_session_v1 as session,
};

/// The time between two pictures of a window that changes.
const PAUSE: Duration = Duration::from_millis(200);
/// No picture is larger than this.
const MOST: (u32, u32) = (720, 480);

pub struct Pictures {
    copier: copier::ExtImageCopyCaptureManagerV1,
    sources: sources::ExtForeignToplevelImageCaptureSourceManagerV1,
    _list: list::ExtForeignToplevelListV1,
    /// The windows in the order in which the compositor told them, with their title and program.
    windows: Vec<(listed::ExtForeignToplevelHandleV1, String, String)>,
    shots: Vec<Shot>,
}

/// A window that is being watched.
struct Shot {
    window: u32,
    session: session::ExtImageCopyCaptureSessionV1,
    size: (u32, u32),
    format: Option<wl_shm::Format>,
    memory: Option<Memory>,
    frame: Option<frame::ExtImageCopyCaptureFrameV1>,
    /// Whether there was a picture.
    seen: bool,
    /// When the next picture is taken.
    due: Option<Instant>,
}

/// Where the compositor puts the picture.
struct Memory {
    file: File,
    buffer: wl_buffer::WlBuffer,
    size: (u32, u32),
    format: wl_shm::Format,
}

/// Marks memory that is used again and again.
pub struct Kept;

impl Drop for Memory {
    fn drop(&mut self) {
        self.buffer.destroy();
    }
}

impl Drop for Shot {
    fn drop(&mut self) {
        if let Some(frame) = self.frame.take() {
            frame.destroy();
        }
        self.session.destroy();
    }
}

impl Pictures {
    pub fn new(globals: &GlobalList, handle: &QueueHandle<Desktop>) -> Option<Self> {
        Some(Self {
            copier: globals.bind(handle, 1..=1, ()).ok()?,
            sources: globals.bind(handle, 1..=1, ()).ok()?,
            _list: globals.bind(handle, 1..=1, ()).ok()?,
            windows: Vec::new(),
            shots: Vec::new(),
        })
    }

    /// Watches these windows and no others.
    pub fn watch(&mut self, wanted: &[u32], all: &[Window], handle: &QueueHandle<Desktop>) {
        self.shots.retain(|shot| wanted.contains(&shot.window));
        for number in wanted {
            if self.shots.iter().any(|shot| shot.window == *number) {
                continue;
            }
            let names = self.windows.iter().map(|(_, title, app)| (title.as_str(), app.as_str()));
            let Some(index) = place_of(*number, all, names) else { continue };
            let source = self.sources.create_source(&self.windows[index].0, handle, ());
            let session = self.copier.create_session(&source, copier::Options::empty(), handle, *number);
            source.destroy();
            self.shots.push(Shot {
                window: *number,
                session,
                size: (0, 0),
                format: None,
                memory: None,
                frame: None,
                seen: false,
                due: None,
            });
        }
        let now = Instant::now();
        // The first pictures come one after the other, so that what moves meanwhile moves evenly.
        let mut is_busy = self.shots.iter().any(|shot| shot.frame.is_some() && !shot.seen);
        for shot in &mut self.shots {
            if shot.frame.is_none()
                && (shot.seen || !is_busy)
                && shot.due.is_some_and(|due| due <= now)
                && let Some(memory) = &shot.memory
            {
                let frame = shot.session.create_frame(handle, shot.window);
                frame.attach_buffer(&memory.buffer);
                frame.damage_buffer(0, 0, memory.size.0 as i32, memory.size.1 as i32);
                frame.capture();
                (shot.frame, shot.due) = (Some(frame), None);
                is_busy |= !shot.seen;
            }
        }
    }

    /// When the next picture is due.
    pub fn due(&self) -> Option<Instant> {
        // Those that wait for another one start when that has come.
        let is_busy = self.shots.iter().any(|shot| shot.frame.is_some() && !shot.seen);
        self.shots.iter().filter(|shot| shot.seen || !is_busy).filter_map(|shot| shot.due).min()
    }

    fn shot(&mut self, window: u32) -> Option<&mut Shot> {
        self.shots.iter_mut().find(|shot| shot.window == window)
    }
}

/// Where a window is in the other list of the compositor. Both have the same order, and windows
/// that look the same are counted.
fn place_of<'a>(
    number: u32,
    all: &[Window],
    listed: impl Iterator<Item = (&'a str, &'a str)>,
) -> Option<usize> {
    let window = all.iter().find(|window| window.number == number)?;
    let same = |title: &str, app: &str| (title, app) == (&window.title, &window.app);
    let before = all.iter().take_while(|other| other.number != number);
    let before = before.filter(|other| same(&other.title, &other.app)).count();
    listed.enumerate().filter(|(_, (title, app))| same(title, app)).nth(before).map(|(index, _)| index)
}

impl Memory {
    fn new(
        shared: &wl_shm::WlShm,
        size: (u32, u32),
        format: wl_shm::Format,
        handle: &QueueHandle<Desktop>,
    ) -> std::io::Result<Self> {
        let length = i32::try_from(u64::from(size.0) * u64::from(size.1) * 4)
            .map_err(|_| std::io::Error::other("the window is too large"))?;
        let file = File::from(memfd_create("undora-window", MemfdFlags::CLOEXEC)?);
        file.set_len(length as u64)?;
        let pool = shared.create_pool(file.as_fd(), length, handle, ());
        let (width, height) = (size.0 as i32, size.1 as i32);
        let buffer = pool.create_buffer(0, width, height, width * 4, format, handle, Kept);
        pool.destroy();
        Ok(Self { file, buffer, size, format })
    }

    fn read(&self) -> std::io::Result<Option<(u32, u32, Vec<u8>)>> {
        let mut pixels = vec![0; self.size.0 as usize * self.size.1 as usize * 4];
        self.file.read_exact_at(&mut pixels, 0)?;
        if self.format == wl_shm::Format::Xrgb8888 {
            pixels.as_chunks_mut::<4>().0.iter_mut().for_each(|pixel| pixel[3] = 255);
        }
        Ok(shrink(&pixels, self.size))
    }
}

/// Makes a picture small, without the shadow that some programs draw around their window. It gets
/// blue, green, red and opacity, with the colors multiplied, and gives the usual order, without.
fn shrink(pixels: &[u8], (width, height): (u32, u32)) -> Option<(u32, u32, Vec<u8>)> {
    let (pixels, _) = pixels.as_chunks::<4>();
    let (width, height) = (width as usize, height as usize);
    if width == 0 || height == 0 || pixels.len() < width * height {
        return None;
    }
    // The shadow is as wide everywhere on its side, so one line through the middle finds it.
    let solid = |x: usize, y: usize| pixels[y * width + x][3] >= 200;
    let (left, right) = ends(width, |x| solid(x, height / 2))?;
    let (top, bottom) = ends(height, |y| solid(width / 2, y))?;
    let (wide, high) = (right - left, bottom - top);
    let part = (MOST.0 as f32 / wide as f32).min(MOST.1 as f32 / high as f32).min(1.0);
    let new = |side: usize| ((side as f32 * part).round() as usize).max(1);
    let (new_wide, new_high) = (new(wide), new(high));
    let mut small = Vec::with_capacity(new_wide * new_high * 4);
    for y in 0..new_high {
        let rows = top + y * high / new_high..top + ((y + 1) * high).div_ceil(new_high);
        for x in 0..new_wide {
            let columns = left + x * wide / new_wide..left + ((x + 1) * wide).div_ceil(new_wide);
            let (mut sum, mut count) = ([0_u32; 4], 0);
            for row in rows.clone() {
                for pixel in &pixels[row * width + columns.start..row * width + columns.end] {
                    sum.iter_mut().zip(pixel).for_each(|(sum, part)| *sum += u32::from(*part));
                    count += 1;
                }
            }
            let [blue, green, red, opacity] = sum;
            let color = |part: u32| (part * 255).checked_div(opacity).unwrap_or(0).min(255) as u8;
            small.extend([color(red), color(green), color(blue), (opacity / count) as u8]);
        }
    }
    Some((new_wide as u32, new_high as u32, small))
}

/// The first place that is solid, and the one after the last.
fn ends(length: usize, solid: impl Fn(usize) -> bool) -> Option<(usize, usize)> {
    let first = (0..length).find(|index| solid(*index))?;
    let last = (0..length).rev().find(|index| solid(*index))?;
    Some((first, last + 1))
}

impl Dispatch<session::ExtImageCopyCaptureSessionV1, u32> for Desktop {
    fn event(
        desktop: &mut Self,
        session: &session::ExtImageCopyCaptureSessionV1,
        event: session::Event,
        window: &u32,
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        let Some(shot) = desktop.pictures.as_mut().and_then(|pictures| pictures.shot(*window)) else {
            return;
        };
        if shot.session != *session {
            return;
        }
        match event {
            session::Event::BufferSize { width, height } => shot.size = (width, height),
            session::Event::ShmFormat { format: WEnum::Value(format) }
                if matches!(format, wl_shm::Format::Argb8888 | wl_shm::Format::Xrgb8888)
                    && shot.format != Some(wl_shm::Format::Argb8888) =>
            {
                shot.format = Some(format);
            }
            session::Event::Done => {
                let (Some(format), true) = (shot.format, shot.size.0 > 0 && shot.size.1 > 0) else { return };
                if shot.memory.as_ref().is_none_or(|there| (there.size, there.format) != (shot.size, format))
                {
                    let memory = Memory::new(&desktop.memory, shot.size, format, handle);
                    shot.memory =
                        memory.inspect_err(|error| eprintln!("no picture of a window: {error}")).ok();
                }
                if shot.frame.is_none() {
                    shot.due = Some(Instant::now());
                }
            }
            // It stays in the list, so that nobody asks for it again and again.
            session::Event::Stopped => (shot.memory, shot.due) = (None, None),
            _ => {}
        }
    }
}

impl Dispatch<frame::ExtImageCopyCaptureFrameV1, u32> for Desktop {
    fn event(
        desktop: &mut Self,
        frame: &frame::ExtImageCopyCaptureFrameV1,
        event: frame::Event,
        window: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(shot) = desktop.pictures.as_mut().and_then(|pictures| pictures.shot(*window)) else {
            return;
        };
        if shot.frame.as_ref() != Some(frame) {
            return;
        }
        let picture = match event {
            frame::Event::Ready => shot.memory.as_ref().map(Memory::read),
            frame::Event::Failed { .. } => None,
            _ => return,
        };
        (shot.frame, shot.seen) = (None, true);
        frame.destroy();
        shot.due = shot.memory.is_some().then(|| Instant::now() + PAUSE);
        match picture {
            Some(Ok(Some((width, height, pixels)))) => {
                let pictures = &mut desktop.shell.pictures;
                let turn = pictures.get(window).map_or(1, |before| before.turn + 1);
                pictures.insert(*window, Picture { size: (width, height), pixels: Rc::new(pixels), turn });
                desktop.redraw(|view| matches!(view, View::Overview | View::Peek));
            }
            Some(Err(error)) => eprintln!("no picture of a window: {error}"),
            _ => {}
        }
    }
}

impl Dispatch<list::ExtForeignToplevelListV1, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        _: &list::ExtForeignToplevelListV1,
        event: list::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let (list::Event::Toplevel { toplevel }, Some(pictures)) = (event, &mut desktop.pictures) {
            pictures.windows.push((toplevel, String::new(), String::new()));
        }
    }

    event_created_child!(Desktop, list::ExtForeignToplevelListV1, [
        list::EVT_TOPLEVEL_OPCODE => (listed::ExtForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<listed::ExtForeignToplevelHandleV1, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        handle: &listed::ExtForeignToplevelHandleV1,
        event: listed::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(pictures) = &mut desktop.pictures else { return };
        let Some(window) = pictures.windows.iter_mut().find(|(known, ..)| known == handle) else { return };
        match event {
            listed::Event::Title { title } => window.1 = title,
            listed::Event::AppId { app_id } => window.2 = app_id,
            listed::Event::Closed => {
                pictures.windows.retain(|(known, ..)| known != handle);
                handle.destroy();
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_buffer::WlBuffer, Kept> for Desktop {
    fn event(
        _: &mut Self,
        _: &wl_buffer::WlBuffer,
        _: wl_buffer::Event,
        _: &Kept,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(Desktop: copier::ExtImageCopyCaptureManagerV1);
delegate_noop!(Desktop: sources::ExtForeignToplevelImageCaptureSourceManagerV1);
delegate_noop!(Desktop: source::ExtImageCaptureSourceV1);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_becomes_small_and_loses_its_shadow() {
        // 1444 x 484 with a shadow of 2 on each side, half of it blue and half of it red.
        let (width, height) = (1444, 484);
        let pixel = |index: usize| {
            let (x, y) = (index % width, index / width);
            match x {
                _ if !(2..1442).contains(&x) || !(2..482).contains(&y) => [0, 0, 0, 60],
                2..722 => [255, 0, 0, 255],
                _ => [0, 0, 255, 255],
            }
        };
        let pixels: Vec<u8> = (0..width * height).flat_map(pixel).collect();
        let (wide, high, small) = shrink(&pixels, (width as u32, height as u32)).unwrap();
        assert_eq!((wide, high, small.len()), (720, 240, 720 * 240 * 4));
        assert_eq!((&small[..4], &small[719 * 4..720 * 4]), (&[0, 0, 255, 255][..], &[255, 0, 0, 255][..]));
        // What is small stays as it is, and colors are no longer multiplied.
        assert_eq!(shrink(&[0, 100, 200, 200], (1, 1)), Some((1, 1, vec![255, 127, 0, 200])));
        assert_eq!(shrink(&[0; 16], (2, 2)), None);
        assert_eq!(shrink(&[], (0, 5)), None);
        assert_eq!(shrink(&[255; 4], (2, 2)), None);
    }

    #[test]
    fn windows_that_look_the_same_are_counted() {
        let window = |number, title: &str| Window { number, title: title.to_string(), ..Default::default() };
        let all = [window(3, "a"), window(5, "b"), window(8, "a")];
        let listed = [("a", ""), ("b", ""), ("a", "")];
        assert_eq!(
            [3, 5, 8, 9].map(|n| place_of(n, &all, listed.into_iter())),
            [Some(0), Some(1), Some(2), None]
        );
        // One list may know a new title before the other.
        assert_eq!(place_of(5, &all, [("a", ""), ("new", "")].into_iter()), None);
    }
}
