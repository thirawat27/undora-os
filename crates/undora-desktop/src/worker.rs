//! Work that waits for something else, such as another program, away from the thread that draws.

use crate::shell::Shell;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};

/// What the shell does with an answer, when it draws nothing.
type News = Box<dyn FnOnce(&mut Shell) + Send>;
type Job = Box<dyn FnOnce() + Send>;

/// The work that is about the same thing, one after the other. What waits there while another one is
/// done gives way to what comes later: of a slider only the newest value counts.
#[derive(Default)]
struct Lane {
    /// How often somebody has asked for something here.
    turn: u64,
    is_busy: bool,
    waiting: Option<Job>,
}

type Lanes = Arc<Mutex<HashMap<String, Lane>>>;

pub struct Worker {
    lanes: Lanes,
    sender: Sender<(String, u64, News)>,
    news: Receiver<(String, u64, News)>,
    /// One byte goes through it with every answer, because the desktop waits for files.
    bell: Option<(Arc<UnixStream>, UnixStream)>,
}

impl Default for Worker {
    fn default() -> Self {
        let bell = UnixStream::pair().and_then(|(button, bell)| {
            button.set_nonblocking(true)?;
            bell.set_nonblocking(true)?;
            Ok((Arc::new(button), bell))
        });
        let bell = bell.inspect_err(|error| eprintln!("answers of programs are seen late: {error}")).ok();
        let (sender, news) = channel();
        Self { lanes: Lanes::default(), sender, news, bell }
    }
}

fn open(lanes: &Lanes) -> MutexGuard<'_, HashMap<String, Lane>> {
    lanes.lock().unwrap_or_else(|error| error.into_inner())
}

impl Worker {
    /// Does something in its lane, and then tells the shell. An answer that is older than the last
    /// question in the lane is not told.
    pub fn ask<T: Send + 'static>(
        &self,
        lane: &str,
        work: impl FnOnce() -> T + Send + 'static,
        tell: impl FnOnce(&mut Shell, T) + Send + 'static,
    ) {
        let mut lanes = open(&self.lanes);
        let known = lanes.entry(lane.to_string()).or_default();
        known.turn += 1;
        let (name, turn, sender) = (lane.to_string(), known.turn, self.sender.clone());
        let button = self.bell.as_ref().map(|(button, _)| button.clone());
        let job: Job = Box::new(move || {
            let answer = work();
            // The desktop has ended if nobody listens. A bell that is full rings already.
            _ = sender.send((name, turn, Box::new(move |shell| tell(shell, answer))));
            _ = button.map(|button| (&*button).write(&[1]));
        });
        if known.is_busy {
            known.waiting = Some(job);
            return;
        }
        known.is_busy = true;
        let (lanes, lane) = (self.lanes.clone(), lane.to_string());
        std::thread::spawn(move || {
            let mut next = Some(job);
            while let Some(job) = next {
                job();
                let mut lanes = open(&lanes);
                let known = lanes.entry(lane.clone()).or_default();
                next = known.waiting.take();
                known.is_busy = next.is_some();
            }
        });
    }

    /// Does something of which nobody needs to hear.
    pub fn tell(&self, lane: &str, work: impl FnOnce() + Send + 'static) {
        self.ask(lane, work, |_, ()| {});
    }

    /// Whether something is still done in a lane.
    pub fn is_busy(&self, lane: &str) -> bool {
        open(&self.lanes).get(lane).is_some_and(|lane| lane.is_busy)
    }

    /// What was asked in this lane is known better now.
    pub fn forget(&self, lane: &str) {
        if let Some(lane) = open(&self.lanes).get_mut(lane) {
            lane.turn += 1;
        }
    }

    /// The file that can be read when there is something new.
    pub fn bell(&self) -> Option<&UnixStream> {
        self.bell.as_ref().map(|(_, bell)| bell)
    }

    fn news(&self) -> Vec<News> {
        if let Some(mut bell) = self.bell() {
            let mut rung = [0; 64];
            while bell.read(&mut rung).is_ok_and(|count| count == rung.len()) {}
        }
        let lanes = open(&self.lanes);
        let is_new = |lane: &str, turn: u64| lanes.get(lane).is_some_and(|lane| lane.turn == turn);
        self.news.try_iter().filter(|(lane, turn, _)| is_new(lane, *turn)).map(|(.., news)| news).collect()
    }
}

impl Shell {
    /// Takes over what the worker has found out. Whether there was something.
    pub fn hear(&mut self) -> bool {
        let news = self.worker.news();
        let is_new = !news.is_empty();
        news.into_iter().for_each(|news| news(self));
        is_new
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Waits until nothing is done in a lane.
    fn wait(worker: &Worker, lane: &str) {
        for _ in 0..500 {
            if !worker.is_busy(lane) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("{lane} never ends");
    }

    #[test]
    fn only_the_newest_value_of_a_slider_is_sent() {
        let worker = Worker::default();
        let done = Arc::new(Mutex::new(Vec::new()));
        let (open_gate, gate) = channel::<()>();
        let (begun, has_begun) = channel::<()>();
        let list = done.clone();
        worker.tell("volume", move || {
            begun.send(()).unwrap();
            gate.recv().unwrap();
            list.lock().unwrap().push(0);
        });
        has_begun.recv().unwrap();
        for value in 1..100 {
            let list = done.clone();
            worker.tell("volume", move || list.lock().unwrap().push(value));
        }
        // Another lane does not wait for this one.
        worker.tell("light", || {});
        wait(&worker, "light");
        open_gate.send(()).unwrap();
        wait(&worker, "volume");
        assert_eq!(*done.lock().unwrap(), [0, 99]);
    }

    #[test]
    fn an_old_answer_is_not_told() {
        let mut shell = Shell::default();
        let answer = |shell: &Shell, dark: bool| {
            shell.worker.ask("look", move || dark, |shell, dark| shell.dark = dark);
            wait(&shell.worker, "look");
        };
        answer(&shell, true);
        assert!(shell.hear() && shell.dark);
        assert!(!shell.hear());
        answer(&shell, false);
        shell.worker.forget("look");
        assert!(!shell.hear() && shell.dark);
    }

    #[test]
    fn the_bell_rings_for_an_answer() {
        let mut shell = Shell::default();
        shell.worker.tell("look", || {});
        wait(&shell.worker, "look");
        let mut bell = shell.worker.bell().unwrap().try_clone().unwrap();
        let mut rung = [0; 1];
        assert!(bell.read(&mut rung).is_ok());
        shell.worker.tell("look", || {});
        wait(&shell.worker, "look");
        shell.hear();
        assert!(bell.read(&mut rung).is_err());
    }
}
