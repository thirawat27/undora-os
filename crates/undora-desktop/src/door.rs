//! A door to the windows for programs in a closed room, see `undora contain`. The compositor gives who
//! comes through it windows only: no pictures of the screen, no typing for the person, no bar.

use rustix::event::{PollFd, PollFlags, poll};
use std::error::Error;
use std::io::{ErrorKind, Write};
use std::os::fd::AsFd;
use std::os::unix::net::UnixListener;
use std::path::Path;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry;
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};
use wayland_protocols::wp::security_context::v1::client::wp_security_context_manager_v1::WpSecurityContextManagerV1 as Manager;
use wayland_protocols::wp::security_context::v1::client::wp_security_context_v1::WpSecurityContextV1 as Context;

struct Nobody;

/// Opens the door at `path`, says `open`, and closes it when nothing holds its input any more.
pub fn keep(path: &Path) -> Result<(), Box<dyn Error>> {
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<Nobody>(&connection)?;
    let handle = queue.handle();
    let manager: Manager = globals.bind(&handle, 1..=1, ())?;

    let listener = UnixListener::bind(path)?;
    // The compositor listens there as long as this program holds the other end.
    let (its, _ours) = std::io::pipe()?;
    let context = manager.create_listener(listener.as_fd(), its.as_fd(), &handle, ());
    context.set_sandbox_engine("io.github.thirawat27.undora".to_string());
    context.set_app_id("contain".to_string());
    context.commit();
    let opened = queue.roundtrip(&mut Nobody).map_err(Into::into).and_then(|_| {
        println!("open");
        std::io::stdout().flush()?;
        wait()
    });
    std::fs::remove_file(path)?;
    opened
}

/// Until the program that has asked for the door has ended, in whatever way.
fn wait() -> Result<(), Box<dyn Error>> {
    let input = std::io::stdin();
    loop {
        match poll(&mut [PollFd::new(&input, PollFlags::empty())], None) {
            Ok(_) => return Ok(()),
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => return Err(error.into()),
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Nobody {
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

delegate_noop!(Nobody: Manager);
delegate_noop!(Nobody: Context);
