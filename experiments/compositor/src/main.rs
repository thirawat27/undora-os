//! An experiment: a compositor of our own on Smithay, in a window of another desktop. It shows one
//! program, and gives it the keyboard and the pointer. It is not a part of Undora OS, see README.md.

use compositor::{Client, Compositor};
use smithay::reexports::calloop::generic::Generic;
use smithay::reexports::calloop::{EventLoop, Interest, LoopHandle, Mode, PostAction, channel};
use smithay::reexports::wayland_server::Display;
use smithay::wayland::socket::ListeningSocketSource;
use std::error::Error;
use std::ffi::{OsStr, OsString};
use std::process::Command;
use std::sync::Arc;
use std::{env, thread};

mod compositor;
mod input;
mod screen;
#[cfg(test)]
mod tests;

fn main() -> Result<(), Box<dyn Error>> {
    let mut words = env::args_os().skip(1);
    let program = words.next().ok_or("which program? For example: undora-compositor foot")?;

    let mut events = EventLoop::try_new()?;
    let display = Display::new()?;
    let mut compositor = Compositor::new(&display.handle())?;
    screen::open(&events.handle(), &mut compositor, events.get_signal())?;
    let socket = listen(&events.handle(), display)?;
    start(program, words, &socket, &events)?;

    events.run(None, &mut compositor, |compositor| {
        compositor.show_changes();
        compositor.tell_programs();
    })?;
    Ok(())
}

/// Lets programs in. The answer is the name of the socket to which they connect.
fn listen(
    events: &LoopHandle<'static, Compositor>,
    display: Display<Compositor>,
) -> Result<OsString, Box<dyn Error>> {
    let socket = ListeningSocketSource::new_auto()?;
    let name = socket.socket_name().to_os_string();
    events.insert_source(socket, |stream, _, compositor| {
        if let Err(error) = compositor.display.insert_client(stream, Arc::new(Client::default())) {
            eprintln!("a program could not connect: {error}");
        }
    })?;
    events.insert_source(Generic::new(display, Interest::READ, Mode::Level), |_, display, compositor| {
        // SAFETY: the display stays where it is; it is only borrowed.
        unsafe { display.get_mut() }.dispatch_clients(compositor)?;
        Ok(PostAction::Continue)
    })?;
    Ok(name)
}

/// Starts the program in the new session, which ends with it.
fn start(
    program: OsString,
    words: impl Iterator<Item = OsString>,
    socket: &OsStr,
    events: &EventLoop<'static, Compositor>,
) -> Result<(), Box<dyn Error>> {
    // Not the signal itself in the thread: the loop forgets one that comes before it runs.
    let (running, ended) = channel::channel::<()>();
    let signal = events.get_signal();
    events.handle().insert_source(ended, move |_, _, _| signal.stop())?;
    let mut command = Command::new(&program);
    // Without DISPLAY it cannot open its window in the outer session by mistake.
    command.args(words).env("WAYLAND_DISPLAY", socket).env_remove("DISPLAY");
    let mut child = command.spawn().map_err(|error| format!("{}: {error}", program.display()))?;
    thread::spawn(move || {
        match child.wait() {
            Ok(status) if !status.success() => eprintln!("{} has ended: {status}", program.display()),
            Err(error) => eprintln!("{}: {error}", program.display()),
            Ok(_) => {}
        }
        drop(running);
    });
    Ok(())
}
