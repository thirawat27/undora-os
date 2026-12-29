//! The service with root rights that keeps the requests of an AI until a person decides.
//!
//! Two sockets separate the two roles, and the rights of the files decide who may use which:
//! members of the group `undora-ai` can ask, and only root can approve.

use crate::apt;
use crate::requests::{Action, Effect, plain};
use crate::run::{now, output, who_asks};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt, chown};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const ASK: &str = "/run/undora/ask.sock";
pub const DECIDE: &str = "/run/undora/decide.sock";
/// Those who may ask.
const GROUP: &str = "undora-ai";
/// The requests that wait, for the desktop of an administrator. It holds nothing that decides.
pub const WAITING: &str = "/run/undora/waiting.json";
/// What an AI may do by itself now, and until when. Everybody can read it.
const LEVEL: &str = "/run/undora/level.json";
/// A request that nobody decides on is void after this time.
const PATIENCE: Duration = Duration::from_secs(600);
/// How often it looks for those.
const EXPIRES: Duration = Duration::from_secs(30);
/// So long a request waits for another change of packages to end, before it is refused. Many AI
/// programs give up after a minute.
const PREVIEW_TIME: Duration = Duration::from_secs(30);
const MOST_WAITING: usize = 10;
/// How long an AI keeps more rights, unless the person says something else.
const HOURS: u64 = 8;
const MOST_HOURS: u64 = 24;
const MOST_KEPT: usize = 200;
const LONGEST_MESSAGE: usize = 64 << 10;
/// So long may a message take to come in, from its first letter to the end of its line.
const MESSAGE_TIME: Duration = Duration::from_secs(10);
/// Connections at once: so many of one person, and so many of all on one socket.
const MOST_OF_ONE: usize = 8;
const MOST_OF_ALL: usize = 64;
const CHANGED: &str = "something else would change now than what was shown; ask for it again";

#[derive(Clone, Debug, PartialEq)]
enum State {
    Waiting,
    Working,
    Done(String),
    Failed(String),
    Denied,
    Expired,
}

struct Request {
    action: Action,
    why: String,
    effect: Effect,
    state: State,
    since: Instant,
    /// In seconds since 1970. With the number it names a request, also after a new start.
    time: u64,
}

/// How much an AI may do before a person has to decide.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub enum Level {
    /// Every change waits for a yes.
    #[default]
    Ask,
    /// It may also use the desktop: programs, windows, sound, settings, network.
    Helper,
    /// It may also install programs and keep the system up to date.
    Automatic,
}

impl Level {
    const ALL: [(Self, &str); 3] =
        [(Self::Ask, "ask"), (Self::Helper, "helper"), (Self::Automatic, "automatic")];

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, known)| *known == name).map(|(level, _)| *level)
    }

    fn name(self) -> &'static str {
        Self::ALL.iter().find(|(level, _)| *level == self).map_or("ask", |(_, name)| name)
    }
}

/// More than `Ask` holds only for a time.
#[derive(Clone, Copy, Default)]
struct Trust {
    level: Level,
    since: Option<SystemTime>,
    /// The same moment for a clock that nobody can set. It stands still while the computer sleeps.
    begun: Option<Instant>,
    length: Duration,
}

impl Trust {
    /// The clock can be set back, which must not make it longer: the one that has gone further counts.
    fn left(&self, now: SystemTime) -> Option<Duration> {
        let passed = now.duration_since(self.since?).ok()?;
        let passed = passed.max(self.begun.map_or(Duration::ZERO, |begun| begun.elapsed()));
        self.length.checked_sub(passed).filter(|left| !left.is_zero())
    }

    fn now(&self) -> Level {
        if self.left(SystemTime::now()).is_some() { self.level } else { Level::Ask }
    }
}

#[derive(Default)]
struct Requests {
    last: u64,
    all: BTreeMap<u64, Request>,
    trust: Trust,
}

type Shared = Arc<Mutex<Requests>>;

pub fn serve() -> Result<String, String> {
    fs::create_dir_all("/run/undora").map_err(|error| format!("/run/undora: {error}"))?;
    // Everybody can knock, and `answer` looks who it is: a new member of the group needs no new login.
    let ask = listen(ASK, 0o666)?;
    let decide = listen(DECIDE, 0o600)?;
    let requests = Shared::default();
    requests.lock().unwrap().publish_level();
    let for_people = requests.clone();
    std::thread::spawn(move || accept(&decide, &for_people, decide_on));
    // The desktop reads the file and does not ask here, so what is void has to leave it by itself.
    let old = requests.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(EXPIRES);
            old.lock().unwrap().expire();
        }
    });
    accept(&ask, &requests, answer);
    Err("the socket is closed".to_string())
}

/// Who has opened the connection, as the kernel knows it.
fn user_of(stream: &UnixStream) -> Result<u32, String> {
    #[repr(C)]
    #[derive(Default)]
    struct Peer {
        process: i32,
        user: u32,
        group: u32,
    }
    unsafe extern "C" {
        fn getsockopt(socket: i32, level: i32, name: i32, value: *mut Peer, length: *mut u32) -> i32;
    }
    const SOCKET: i32 = 1;
    const PEER: i32 = 17;
    let mut peer = Peer::default();
    let mut length = size_of::<Peer>() as u32;
    // SAFETY: both pointers are valid for the call, and `length` is the size of what the first one has.
    let failed = unsafe { getsockopt(stream.as_raw_fd(), SOCKET, PEER, &mut peer, &mut length) } != 0;
    if failed || length as usize != size_of::<Peer>() {
        return Err(format!("who asks is unknown: {}", std::io::Error::last_os_error()));
    }
    Ok(peer.user)
}

/// Whether a user belongs to a group, by the texts of /etc/passwd and /etc/group.
fn is_member(users: &str, groups: &str, user: u32, group: &str) -> bool {
    let line = |text: &str, field: usize, wanted: &str| -> Option<Vec<String>> {
        let mut lines = text.lines().map(|line| line.split(':').map(str::to_string).collect::<Vec<_>>());
        lines.find(|fields| fields.get(field).is_some_and(|value| value == wanted))
    };
    let Some(user) = line(users, 2, &user.to_string()) else { return false };
    let Some(group) = line(groups, 0, group) else { return false };
    let listed = group.get(3).is_some_and(|names| names.split(',').any(|name| name == user[0]));
    listed || group.get(2).is_some_and(|number| Some(number) == user.get(3))
}

/// The number of a group in the text of /etc/group.
fn group_number(groups: &str, name: &str) -> Option<u32> {
    let mut lines = groups.lines().map(|line| line.split(':').collect::<Vec<_>>());
    lines.find(|fields| fields[0] == name)?.get(2)?.parse().ok()
}

fn listen(path: &str, mode: u32) -> Result<UnixListener, String> {
    let fail = |error: std::io::Error| format!("{path}: {error}");
    // It gets its rights in a folder of root, and only then the place where others find it.
    let private = Path::new("/run/undora/private");
    if !private.exists() {
        DirBuilder::new().mode(0o700).create(private).map_err(fail)?;
    }
    let unready = private.join("socket");
    let _ = fs::remove_file(&unready);
    let listener = UnixListener::bind(&unready).map_err(fail)?;
    fs::set_permissions(&unready, fs::Permissions::from_mode(mode)).map_err(fail)?;
    fs::rename(&unready, path).map_err(fail)?;
    Ok(listener)
}

type Handle = fn(&Shared, &Value, u32) -> Result<Value, String>;

fn accept(listener: &UnixListener, requests: &Shared, handle: Handle) {
    let guests = Arc::new(Guests::default());
    for stream in listener.incoming() {
        let Ok(stream) = stream else {
            // Without a place for one more file this fails again at once.
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        let Some(guest) = user_of(&stream).ok().and_then(|user| guests.let_in(user)) else {
            let _ = stream.set_nonblocking(true);
            let _ = writeln!(&stream, "{}", json!({ "error": "too many connections at once" }));
            continue;
        };
        let requests = requests.clone();
        std::thread::spawn(move || {
            // The whole of it, or its place would be free again at once.
            let guest = guest;
            let Some(line) = read_message(&stream) else { return };
            let answer = serde_json::from_str(&line)
                .map_err(|error| format!("not a message: {error}"))
                .and_then(|message: Value| handle(&requests, &message, guest.user));
            let answer = answer.unwrap_or_else(|error| json!({ "error": error }));
            let _ = stream.set_write_timeout(Some(MESSAGE_TIME));
            let _ = writeln!(&stream, "{answer}");
        });
    }
}

/// One line. Somebody who sends a letter now and then does not get more time by it.
fn read_message(stream: &UnixStream) -> Option<String> {
    let end = Instant::now() + MESSAGE_TIME;
    let mut message = Vec::new();
    let mut part = [0; 4096];
    while !message.contains(&b'\n') {
        let left = end.checked_duration_since(Instant::now()).filter(|left| !left.is_zero())?;
        stream.set_read_timeout(Some(left)).ok()?;
        let mut stream = stream;
        match stream.read(&mut part).ok()? {
            0 => break,
            length => message.extend_from_slice(&part[..length]),
        }
        if message.len() > LONGEST_MESSAGE {
            return None;
        }
    }
    let line = message.split(|byte| *byte == b'\n').next()?;
    String::from_utf8(line.to_vec()).ok()
}

/// Who is connected. Without a limit one program could take every thread and file of this service.
#[derive(Default)]
struct Guests(Mutex<Vec<u32>>);

struct Guest {
    user: u32,
    all: Arc<Guests>,
}

impl Guests {
    fn let_in(self: &Arc<Self>, user: u32) -> Option<Guest> {
        let mut users = self.0.lock().unwrap();
        let own = users.iter().filter(|other| **other == user).count();
        if own >= MOST_OF_ONE || users.len() >= MOST_OF_ALL {
            return None;
        }
        users.push(user);
        Some(Guest { user, all: self.clone() })
    }
}

impl Drop for Guest {
    fn drop(&mut self) {
        let mut users = self.all.0.lock().unwrap();
        if let Some(place) = users.iter().position(|user| *user == self.user) {
            users.swap_remove(place);
        }
    }
}

/// Starts the service, now and with the computer, and lets the person ask who has become root for this.
pub fn turn_on() -> Result<(), String> {
    output("systemctl", &["enable", "--now", "undorad.service"])?;
    if let Some(user) = who_asks().filter(|user| *user != 0) {
        let name = output("id", &["-nu", &user.to_string()])?;
        output("usermod", &["--append", "--groups", GROUP, &name])?;
    }
    // The service has its sockets a moment after it has started.
    let start = Instant::now();
    while !Path::new(DECIDE).exists() && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

/// Stops the service. systemd ends every program of it, and an apt that ends in the middle leaves half
/// installed packages, so what has begun comes to its end first.
pub fn turn_off() -> Result<(), String> {
    // Without the service there is nothing to wait for. If it is there and does not answer, something may run.
    if UnixStream::connect(DECIDE).is_ok() {
        send(DECIDE, &json!({ "finish": true }))?;
    }
    output("systemctl", &["disable", "--now", "undorad.service"]).map(|_| ())
}

/// Only root reaches the socket for it. More than asking also turns on the service.
pub fn set_level(name: &str, hours: Option<u32>) -> Result<String, String> {
    if Level::from_name(name).ok_or("the level can be: ask, helper, automatic")? > Level::Ask {
        turn_on()?;
    }
    let message = json!({ "level": name, "hours": hours.map_or(HOURS, u64::from) });
    send(DECIDE, &message).map(|answer| crate::ai::level(&answer))
}

/// Sends one message to the service and returns its answer.
pub fn send(socket: &str, message: &Value) -> Result<Value, String> {
    let fail = |error: std::io::Error| {
        format!(
            "the AI control service cannot be reached ({error}); an administrator turns it on with: undora ai on"
        )
    };
    let mut stream = UnixStream::connect(socket).map_err(fail)?;
    writeln!(stream, "{message}").map_err(fail)?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).map_err(fail)?;
    let answer: Value = serde_json::from_str(&line).map_err(|error| format!("a strange answer: {error}"))?;
    match answer["error"].as_str() {
        Some(error) => Err(error.to_string()),
        None => Ok(answer),
    }
}

/// The side of the AI: it can add a request, ask what became of it, and give its rights back.
fn answer(shared: &Shared, message: &Value, user: u32) -> Result<Value, String> {
    if user != 0 {
        let read = |path: &str| fs::read_to_string(path).map_err(|error| format!("{path}: {error}"));
        if !is_member(&read("/etc/passwd")?, &read("/etc/group")?, user, GROUP) {
            return Err(format!("an administrator allows it with: adduser <name> {GROUP}"));
        }
    }
    if message["stop"].as_bool() == Some(true) {
        shared.lock().unwrap().stop();
        eprintln!("the AI was stopped");
        return Ok(json!({}));
    }
    if message["level"].as_bool() == Some(true) {
        return Ok(shared.lock().unwrap().describe_level());
    }
    if let Some(number) = message["status"].as_u64() {
        let mut requests = shared.lock().unwrap();
        requests.expire();
        let request = requests.all.get(&number).ok_or_else(|| format!("there is no request {number}"))?;
        return Ok(describe(number, request));
    }
    let action = Action::from_json(message)?;
    let full = |requests: &mut Requests| {
        requests.expire();
        let open = |request: &&Request| matches!(request.state, State::Waiting | State::Working);
        requests.all.values().filter(open).count() >= MOST_WAITING
    };
    if full(&mut shared.lock().unwrap()) {
        return Err("too many requests are waiting for a decision".to_string());
    }
    let effect = action.preview(PREVIEW_TIME)?;
    let why = plain(message["why"].as_str().unwrap_or_default(), 200);
    let mut requests = shared.lock().unwrap();
    if full(&mut requests) {
        return Err("too many requests are waiting for a decision".to_string());
    }
    let alone = requests.trust.now() == Level::Automatic && action.may_go_alone(&effect);
    let state = if alone { State::Working } else { State::Waiting };
    let number = requests.add(Request {
        action: action.clone(),
        why,
        effect,
        state,
        since: Instant::now(),
        time: now(),
    });
    log(number, if alone { "done without a question" } else { "asked" }, &action);
    if alone {
        let shared = shared.clone();
        std::thread::spawn(move || work(&shared, number, &action, true));
    } else {
        requests.publish();
    }
    Ok(describe(number, &requests.all[&number]))
}

/// The side of the person: the list of requests, and the decisions.
fn decide_on(requests: &Shared, message: &Value, _: u32) -> Result<Value, String> {
    if message["list"].as_bool() == Some(true) {
        let mut requests = requests.lock().unwrap();
        requests.expire();
        return Ok(json!({ "requests": requests.waiting() }));
    }
    if message["finish"].as_bool() == Some(true) {
        requests.lock().unwrap().stop();
        let is_working = || requests.lock().unwrap().has(&State::Working);
        while is_working() {
            std::thread::sleep(Duration::from_millis(100));
        }
        return Ok(json!({}));
    }
    if let Some(name) = message["level"].as_str() {
        let level = Level::from_name(name).ok_or("the level can be: ask, helper, automatic")?;
        let hours = message["hours"].as_u64().unwrap_or(HOURS);
        if !(1..=MOST_HOURS).contains(&hours) {
            return Err(format!("name between 1 and {MOST_HOURS} hours"));
        }
        let mut requests = requests.lock().unwrap();
        let length = Duration::from_secs(hours * 3600);
        requests.trust = Trust { level, since: Some(SystemTime::now()), begun: Some(Instant::now()), length };
        requests.publish_level();
        eprintln!("the level of the AI is {name}, for {hours} hours");
        return Ok(requests.describe_level());
    }
    let number = message["number"].as_u64().ok_or("the number of a request is missing")?;
    let approve = message["approve"].as_bool().ok_or("a decision is missing")?;
    let action = {
        let mut requests = requests.lock().unwrap();
        let action = requests.decide(number, message["time"].as_u64(), approve)?;
        requests.publish();
        action
    };
    log(number, if approve { "approved" } else { "denied" }, &action);
    if approve {
        work(requests, number, &action, false);
    }
    let requests = requests.lock().unwrap();
    if requests.all.get(&number).is_some_and(|request| request.state == State::Failed(CHANGED.to_string())) {
        return Err(CHANGED.to_string());
    }
    Ok(requests.all.get(&number).map_or(json!({}), |request| describe(number, request)))
}

/// Whether an action still does what was allowed. Nobody says yes to what they have not read, and
/// without a person it has to be harmless now, not only when it was asked for.
fn still_allowed(action: &Action, shown: &Effect, now: &Effect, alone: bool) -> bool {
    if alone { action.may_go_alone(now) } else { !action.can_change() || shown == now }
}

/// Does what was asked for, one after the other.
fn work(requests: &Shared, number: u64, action: &Action, alone: bool) {
    static BUSY: Mutex<()> = Mutex::new(());
    let _busy = BUSY.lock().unwrap_or_else(|error| error.into_inner());
    // The person may have stopped the AI while this waited, and what ran before may have changed
    // what this one does. From here on nothing else of an AI runs.
    let state = if alone && requests.lock().unwrap().trust.now() != Level::Automatic {
        State::Denied
    } else {
        let shown = requests.lock().unwrap().all.get(&number).map(|request| request.effect.clone());
        let result = action.preview(apt::PATIENCE).and_then(|now| {
            if still_allowed(action, &shown.unwrap_or_default(), &now, alone) {
                action.perform(alone)
            } else {
                Err(CHANGED.to_string())
            }
        });
        match result {
            Ok(text) => State::Done(text),
            Err(error) => State::Failed(error),
        }
    };
    let event = match state {
        State::Done(_) => "done",
        State::Denied => "stopped",
        _ => "failed",
    };
    log(number, event, action);
    if let Some(request) = requests.lock().unwrap().all.get_mut(&number) {
        request.state = state;
    }
}

impl Requests {
    /// From now on every change needs a person again, and what waits is void. A change that has
    /// begun goes on to its end: half of an installation is worse than a whole one.
    fn stop(&mut self) {
        self.trust = Trust::default();
        for request in self.all.values_mut().filter(|request| request.state == State::Waiting) {
            request.state = State::Denied;
        }
        self.publish();
        self.publish_level();
    }

    fn describe_level(&self) -> Value {
        let left = self.trust.left(SystemTime::now()).filter(|_| self.trust.level != Level::Ask);
        let until = left.and_then(|left| (SystemTime::now() + left).duration_since(UNIX_EPOCH).ok());
        json!({ "level": self.trust.now().name(), "until": until.map(|time| time.as_secs()) })
    }

    fn publish_level(&self) {
        if let Err(error) = publish(LEVEL, &self.describe_level(), None, 0o644) {
            eprintln!("{LEVEL}: {error}");
        }
    }

    fn add(&mut self, request: Request) -> u64 {
        self.last += 1;
        self.all.insert(self.last, request);
        // One that still runs is not over, however many came after it: the end of the service waits for it.
        while self.all.len() > MOST_KEPT {
            let over = |request: &Request| !matches!(request.state, State::Waiting | State::Working);
            let oldest = self.all.iter().find(|(_, request)| over(request)).map(|(number, _)| *number);
            let Some(oldest) = oldest else { break };
            self.all.remove(&oldest);
        }
        self.last
    }

    /// Takes the decision once: a second one finds the request no longer waiting. A window that is still open
    /// from before the service started again shows another request with the same number, so it names the time.
    fn decide(&mut self, number: u64, time: Option<u64>, approve: bool) -> Result<Action, String> {
        self.expire();
        let request = self.all.get_mut(&number).ok_or_else(|| format!("there is no request {number}"))?;
        if time.is_some_and(|time| time != request.time) {
            return Err(CHANGED.to_string());
        }
        if request.state != State::Waiting {
            return Err(format!("request {number} is not waiting for a decision"));
        }
        request.state = if approve { State::Working } else { State::Denied };
        Ok(request.action.clone())
    }

    fn has(&self, state: &State) -> bool {
        self.all.values().any(|request| request.state == *state)
    }

    fn waiting(&self) -> Vec<Value> {
        let waiting = self.all.iter().filter(|(_, request)| request.state == State::Waiting);
        waiting.map(|(number, request)| describe(*number, request)).collect()
    }

    /// Writes down what waits. systemd sees the change and opens the window in the session.
    fn publish(&self) {
        let work = || {
            let groups = fs::read_to_string("/etc/group")?;
            publish(WAITING, &json!({ "requests": self.waiting() }), group_number(&groups, "sudo"), 0o640)
        };
        // Without the file people still see the requests with `undora ai requests`.
        if let Err(error) = work() {
            eprintln!("{WAITING}: {error}");
        }
    }

    fn expire(&mut self) {
        let mut some = false;
        for request in self.all.values_mut() {
            if request.state == State::Waiting && request.since.elapsed() >= PATIENCE {
                request.state = State::Expired;
                some = true;
            }
        }
        if some {
            self.publish();
        }
    }
}

/// Writes a file that is complete, and has its rights, from the moment others see it.
fn publish(path: &str, text: &Value, group: Option<u32>, mode: u32) -> std::io::Result<()> {
    let unready = Path::new("/run/undora/private/file");
    let _ = fs::remove_file(unready);
    let mut file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(unready)?;
    writeln!(file, "{text}")?;
    chown(unready, None, group)?;
    fs::set_permissions(unready, fs::Permissions::from_mode(mode))?;
    fs::rename(unready, path)
}

fn describe(number: u64, request: &Request) -> Value {
    let (state, result) = match &request.state {
        State::Waiting => ("waiting for a person to decide", ""),
        State::Working => ("approved, and being done", ""),
        State::Done(text) => ("done", text.as_str()),
        State::Failed(error) => ("failed", error.as_str()),
        State::Denied => ("denied by a person", ""),
        State::Expired => ("expired without a decision", ""),
    };
    json!({
        "number": number,
        "action": request.action.title(),
        // For the window, which shows it in the language of the person.
        "asked": request.action.to_json(),
        "new": request.effect.new,
        "gone": request.effect.gone,
        "why": request.why,
        "effect": request.effect.text,
        "state": state,
        "result": result,
        "time": request.time,
    })
}

/// The journal of systemd keeps what a service prints.
fn log(number: u64, event: &str, action: &Action) {
    eprintln!("request {number} {event}: {}", action.title());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn waiting() -> Request {
        Request {
            action: Action::Restore(1),
            why: String::new(),
            effect: Effect::default(),
            state: State::Waiting,
            since: Instant::now(),
            time: now(),
        }
    }

    #[test]
    fn a_request_is_decided_only_once() {
        let mut requests = Requests::default();
        let number = requests.add(waiting());
        assert!(requests.decide(number + 1, None, true).is_err());
        assert_eq!(requests.decide(number, None, false), Ok(Action::Restore(1)));
        assert!(requests.decide(number, None, true).is_err());
        assert_eq!(requests.all[&number].state, State::Denied);
    }

    #[test]
    fn a_window_from_before_decides_nothing_else() {
        let mut requests = Requests::default();
        let number = requests.add(waiting());
        let time = requests.all[&number].time;
        assert!(requests.decide(number, Some(time - 5), true).is_err());
        assert_eq!(requests.all[&number].state, State::Waiting);
        assert_eq!(requests.decide(number, Some(time), true), Ok(Action::Restore(1)));
    }

    #[test]
    fn what_was_not_shown_does_not_happen() {
        let effect = |text: &str| Effect { text: text.to_string(), ..Effect::default() };
        let same = |action: &Action, alone| still_allowed(action, &effect("a"), &effect("b"), alone);
        let restore = Action::Restore(1);
        assert!(still_allowed(&restore, &effect("a"), &effect("a"), false));
        assert!(!same(&restore, false) && !same(&Action::DeleteRestorePoint(1), false));
        assert!(!same(&Action::Update, false));
        // The state of a service goes on changing, and nobody has read the first one here.
        assert!(
            same(&Action::Service("a.service".to_string(), "stop"), false) && same(&Action::Update, true)
        );
        assert!(!still_allowed(&restore, &effect("a"), &effect("a"), true));
    }

    #[test]
    fn one_person_cannot_take_all_connections() {
        let path = std::env::temp_dir().join(format!("undora-socket-{}", std::process::id()));
        let listener = UnixListener::bind(&path).unwrap();
        std::thread::spawn(move || accept(&listener, &Shared::default(), |_, _, _| Ok(json!({}))));
        let ask = |stream: &UnixStream| {
            _ = writeln!(&*stream, "{{}}");
            let mut answer = String::new();
            BufReader::new(stream).read_line(&mut answer).unwrap();
            answer
        };
        let all: Vec<_> = (0..=MOST_OF_ONE).map(|_| UnixStream::connect(&path).unwrap()).collect();
        assert!(ask(&all[MOST_OF_ONE]).contains("too many"));
        // Whoever has got an answer makes room for the next one.
        assert_eq!(ask(&all[0]), "{}\n");
        let is_free = || ask(&UnixStream::connect(&path).unwrap()) == "{}\n";
        assert!((0..50).any(|_| {
            std::thread::sleep(Duration::from_millis(20));
            is_free()
        }));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_message_is_one_line_and_has_an_end() {
        let read = |text: &[u8]| {
            let (mut from, to) = UnixStream::pair().unwrap();
            from.write_all(text).unwrap();
            drop(from);
            read_message(&to)
        };
        assert_eq!(read(b"{}\nmore").as_deref(), Some("{}"));
        assert_eq!(read(b"{}").as_deref(), Some("{}"));
        assert_eq!(read(b"\xff\n"), None);
    }

    #[test]
    fn a_decision_that_comes_too_late_does_nothing() {
        let mut requests = Requests::default();
        let Some(since) = Instant::now().checked_sub(PATIENCE) else { return };
        let number = requests.add(Request { since, ..waiting() });
        assert!(requests.decide(number, None, true).is_err());
        assert_eq!(requests.all[&number].state, State::Expired);
    }

    #[test]
    fn more_rights_end_by_themselves() {
        let start = SystemTime::now();
        let length = Duration::from_secs(60);
        let trust = Trust { level: Level::Automatic, since: Some(start), begun: None, length };
        assert_eq!(trust.left(start + Duration::from_secs(59)), Some(Duration::from_secs(1)));
        assert_eq!(trust.left(start + Duration::from_secs(60)), None);
        assert_eq!(trust.left(start - Duration::from_secs(1)), None, "the clock was set back");
        let begun = Instant::now().checked_sub(Duration::from_secs(50));
        let left = Trust { begun, ..trust }.left(start + Duration::from_secs(1)).unwrap();
        assert!(begun.is_none() || left <= Duration::from_secs(10), "the clock was set back a little");
        assert_eq!((trust.now(), Trust::default().now()), (Level::Automatic, Level::Ask));
        assert_eq!(Trust { since: None, ..trust }.now(), Level::Ask);
    }

    #[test]
    fn a_stop_takes_all_rights_and_requests() {
        let mut requests = Requests::default();
        let number = requests.add(waiting());
        requests.trust = Trust {
            level: Level::Helper,
            since: Some(SystemTime::now()),
            begun: None,
            length: Duration::from_secs(60),
        };
        assert_eq!(requests.describe_level()["level"], "helper");
        requests.stop();
        assert_eq!(requests.describe_level(), json!({ "level": "ask", "until": null }));
        assert!(requests.decide(number, None, true).is_err());
    }

    #[test]
    fn the_end_waits_for_what_has_begun() {
        let requests = Shared::default();
        let working = requests.lock().unwrap().add(Request { state: State::Working, ..waiting() });
        let other = requests.lock().unwrap().add(waiting());
        let shared = requests.clone();
        let end = std::thread::spawn(move || decide_on(&shared, &json!({ "finish": true }), 0));
        std::thread::sleep(Duration::from_millis(300));
        assert!(!end.is_finished());
        assert_eq!(requests.lock().unwrap().all[&other].state, State::Denied);
        requests.lock().unwrap().all.get_mut(&working).unwrap().state = State::Done(String::new());
        assert_eq!(end.join().unwrap(), Ok(json!({})));
    }

    #[test]
    fn only_members_may_ask() {
        let users = "root:x:0:0::/root:/bin/sh\nmali:x:1000:1000:::\nmal:x:1001:1001:::\nai:x:1002:970:::\n";
        let groups = "undora-ai:x:970:somchai,mali\nundora-ai2:x:971:mal\n";
        let known = |user| is_member(users, groups, user, GROUP);
        assert_eq!([1000, 1001, 1002, 1003].map(known), [true, false, true, false]);
        assert!(!is_member(users, "undora-ai:x:970:\n", 1000, GROUP) && !is_member("", "", 1000, GROUP));
    }

    #[test]
    fn groups_have_numbers() {
        let groups = "sudo2:x:5:\nsudo:x:27:a,b\nbroken\n";
        assert_eq!([group_number(groups, "sudo"), group_number(groups, "a")], [Some(27), None]);
        assert_eq!(group_number(groups, "broken"), None);
    }

    #[test]
    fn old_requests_are_forgotten() {
        let mut requests = Requests::default();
        let working = requests.add(Request { state: State::Working, ..waiting() });
        for _ in 0..MOST_KEPT + 5 {
            requests.add(Request { state: State::Done(String::new()), ..waiting() });
        }
        assert_eq!(requests.all.len(), MOST_KEPT);
        assert!(requests.has(&State::Working) && requests.all.contains_key(&working));
        assert!(!requests.all.contains_key(&(working + 1)));
    }
}
