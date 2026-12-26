//! The service with root rights that keeps the requests of an AI until a person decides.
//!
//! Two sockets separate the two roles, and the rights of the files decide who may use which:
//! members of the group `undora-ai` can ask, and only root can approve.

use crate::requests::{Action, plain};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt, chown};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const ASK: &str = "/run/undora/ask.sock";
pub const DECIDE: &str = "/run/undora/decide.sock";
/// The requests that wait, for the desktop of an administrator. It holds nothing that decides.
pub const WAITING: &str = "/run/undora/waiting.json";
/// A request that nobody decides on is void after this time.
const PATIENCE: Duration = Duration::from_secs(600);
const MOST_WAITING: usize = 10;
const MOST_KEPT: usize = 200;
const LONGEST_MESSAGE: u64 = 64 << 10;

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
    preview: String,
    state: State,
    since: Instant,
}

#[derive(Default)]
struct Requests {
    last: u64,
    all: BTreeMap<u64, Request>,
}

type Shared = Arc<Mutex<Requests>>;

pub fn serve() -> Result<String, String> {
    let group = fs::read_to_string("/etc/group").map_err(|error| format!("/etc/group: {error}"))?;
    let group = group_number(&group, "undora-ai").ok_or("there is no group undora-ai")?;
    fs::create_dir_all("/run/undora").map_err(|error| format!("/run/undora: {error}"))?;
    let ask = listen(ASK, 0o660, Some(group))?;
    let decide = listen(DECIDE, 0o600, None)?;
    let requests = Shared::default();
    let for_people = requests.clone();
    std::thread::spawn(move || accept(&decide, &for_people, decide_on));
    accept(&ask, &requests, answer);
    Err("the socket is closed".to_string())
}

/// The number of a group in the text of /etc/group.
fn group_number(groups: &str, name: &str) -> Option<u32> {
    let mut lines = groups.lines().map(|line| line.split(':').collect::<Vec<_>>());
    lines.find(|fields| fields[0] == name)?.get(2)?.parse().ok()
}

fn listen(path: &str, mode: u32, group: Option<u32>) -> Result<UnixListener, String> {
    let fail = |error: std::io::Error| format!("{path}: {error}");
    // It gets its rights in a folder of root, and only then the place where others find it.
    let private = Path::new("/run/undora/private");
    if !private.exists() {
        DirBuilder::new().mode(0o700).create(private).map_err(fail)?;
    }
    let unready = private.join("socket");
    let _ = fs::remove_file(&unready);
    let listener = UnixListener::bind(&unready).map_err(fail)?;
    chown(&unready, None, group).map_err(fail)?;
    fs::set_permissions(&unready, fs::Permissions::from_mode(mode)).map_err(fail)?;
    fs::rename(&unready, path).map_err(fail)?;
    Ok(listener)
}

fn accept(listener: &UnixListener, requests: &Shared, handle: fn(&Shared, &Value) -> Result<Value, String>) {
    for stream in listener.incoming().flatten() {
        let requests = requests.clone();
        std::thread::spawn(move || {
            let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
            let mut line = String::new();
            if BufReader::new((&stream).take(LONGEST_MESSAGE)).read_line(&mut line).is_err() {
                return;
            }
            let answer = serde_json::from_str(&line)
                .map_err(|error| format!("not a message: {error}"))
                .and_then(|message: Value| handle(&requests, &message));
            let answer = answer.unwrap_or_else(|error| json!({ "error": error }));
            let _ = writeln!(&stream, "{answer}");
        });
    }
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

/// The side of the AI: it can add a request and ask what became of it.
fn answer(requests: &Shared, message: &Value) -> Result<Value, String> {
    if let Some(number) = message["status"].as_u64() {
        let mut requests = requests.lock().unwrap();
        requests.expire();
        let request = requests.all.get(&number).ok_or_else(|| format!("there is no request {number}"))?;
        return Ok(describe(number, request));
    }
    let action = Action::from_json(message)?;
    let full = |requests: &mut Requests| {
        requests.expire();
        requests.all.values().filter(|request| request.state == State::Waiting).count() >= MOST_WAITING
    };
    if full(&mut requests.lock().unwrap()) {
        return Err("too many requests are waiting for a decision".to_string());
    }
    let preview = action.preview()?;
    let why = plain(message["why"].as_str().unwrap_or_default(), 200);
    let mut requests = requests.lock().unwrap();
    if full(&mut requests) {
        return Err("too many requests are waiting for a decision".to_string());
    }
    let number = requests.add(Request { action, why, preview, state: State::Waiting, since: Instant::now() });
    let request = &requests.all[&number];
    log(number, "asked", &request.action);
    let answer = describe(number, request);
    requests.publish();
    Ok(answer)
}

/// The side of the person: the list of requests, and the decisions.
fn decide_on(requests: &Shared, message: &Value) -> Result<Value, String> {
    if message["list"].as_bool() == Some(true) {
        let mut requests = requests.lock().unwrap();
        requests.expire();
        return Ok(json!({ "requests": requests.waiting() }));
    }
    let number = message["number"].as_u64().ok_or("the number of a request is missing")?;
    let approve = message["approve"].as_bool().ok_or("a decision is missing")?;
    let action = {
        let mut requests = requests.lock().unwrap();
        let action = requests.decide(number, approve)?;
        requests.publish();
        action
    };
    log(number, if approve { "approved" } else { "denied" }, &action);
    if approve {
        let state = match action.perform() {
            Ok(text) => State::Done(text),
            Err(error) => State::Failed(error),
        };
        log(number, if matches!(state, State::Done(_)) { "done" } else { "failed" }, &action);
        if let Some(request) = requests.lock().unwrap().all.get_mut(&number) {
            request.state = state;
        }
    }
    let requests = requests.lock().unwrap();
    Ok(requests.all.get(&number).map_or(json!({}), |request| describe(number, request)))
}

impl Requests {
    fn add(&mut self, request: Request) -> u64 {
        self.last += 1;
        self.all.insert(self.last, request);
        while self.all.len() > MOST_KEPT {
            self.all.pop_first();
        }
        self.last
    }

    /// Takes the decision once: a second one finds the request no longer waiting.
    fn decide(&mut self, number: u64, approve: bool) -> Result<Action, String> {
        self.expire();
        let request = self.all.get_mut(&number).ok_or_else(|| format!("there is no request {number}"))?;
        if request.state != State::Waiting {
            return Err(format!("request {number} is not waiting for a decision"));
        }
        request.state = if approve { State::Working } else { State::Denied };
        Ok(request.action.clone())
    }

    fn waiting(&self) -> Vec<Value> {
        let waiting = self.all.iter().filter(|(_, request)| request.state == State::Waiting);
        waiting.map(|(number, request)| describe(*number, request)).collect()
    }

    /// Writes down what waits. systemd sees the change and opens the window in the session.
    fn publish(&self) {
        let work = || -> std::io::Result<()> {
            let unready = Path::new("/run/undora/private/waiting");
            let _ = fs::remove_file(unready);
            let mut file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(unready)?;
            writeln!(file, "{}", json!({ "requests": self.waiting() }))?;
            let groups = fs::read_to_string("/etc/group")?;
            chown(unready, None, group_number(&groups, "sudo"))?;
            fs::set_permissions(unready, fs::Permissions::from_mode(0o640))?;
            fs::rename(unready, WAITING)
        };
        // Without the file people still see the requests with `undora ai requests`.
        if let Err(error) = work() {
            eprintln!("{WAITING}: {error}");
        }
    }

    fn expire(&mut self) {
        for request in self.all.values_mut() {
            if request.state == State::Waiting && request.since.elapsed() >= PATIENCE {
                request.state = State::Expired;
            }
        }
    }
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
        "why": request.why,
        "effect": request.preview,
        "state": state,
        "result": result,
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
            preview: String::new(),
            state: State::Waiting,
            since: Instant::now(),
        }
    }

    #[test]
    fn a_request_is_decided_only_once() {
        let mut requests = Requests::default();
        let number = requests.add(waiting());
        assert!(requests.decide(number + 1, true).is_err());
        assert_eq!(requests.decide(number, false), Ok(Action::Restore(1)));
        assert!(requests.decide(number, true).is_err());
        assert_eq!(requests.all[&number].state, State::Denied);
    }

    #[test]
    fn a_decision_that_comes_too_late_does_nothing() {
        let mut requests = Requests::default();
        let Some(since) = Instant::now().checked_sub(PATIENCE) else { return };
        let number = requests.add(Request { since, ..waiting() });
        assert!(requests.decide(number, true).is_err());
        assert_eq!(requests.all[&number].state, State::Expired);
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
        for _ in 0..MOST_KEPT + 5 {
            requests.add(waiting());
        }
        assert_eq!(requests.all.len(), MOST_KEPT);
        assert!(!requests.all.contains_key(&1));
    }
}
