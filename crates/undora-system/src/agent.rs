//! A task of an AI: the person allows a goal with its steps once, sees on the bar what happens, and
//! can stop it there. In the folder of the task the AI can also work with files.
//!
//! What is going on stands in a file of the session. The bar reads it, and without it the task is over.

use crate::requests::plain;
use crate::restore::exchange;
use crate::run::{go_on, now, output, output_for_person, start_alone};
use crate::words::Word;
use serde_json::{Value, json};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};
use undora_shared::page::Page;

const FILE: &str = "undora-task.json";
const MOST_STEPS: usize = 12;
const MOST_MINUTES: u64 = 120;
/// The most of a file that an AI gets or writes at once.
const MOST_BYTES: usize = 256 * 1024;
/// Many AI programs give up after a minute.
pub const LONGEST_WAIT: u64 = 50;
/// So long an AI waits for a copy, which then goes on by itself.
const COPY_TIME: Duration = Duration::from_secs(45);
/// How often it looks whether something has happened: often at first, for what comes at once.
const LOOK: [Duration; 2] = [Duration::from_millis(250), Duration::from_secs(2)];

#[derive(Clone, Debug, PartialEq)]
struct Task {
    goal: String,
    steps: Vec<String>,
    /// Counted from 1.
    step: usize,
    note: String,
    folder: Option<PathBuf>,
    /// In seconds since 1970.
    until: u64,
    /// Whether the person has said yes to it. One that began because the level was high has no more
    /// rights than the level.
    allowed: bool,
}

/// The one of this connection.
static TASK: Mutex<Option<Task>> = Mutex::new(None);

fn place() -> Result<PathBuf, String> {
    let folder = std::env::var_os("XDG_RUNTIME_DIR").ok_or("there is no session")?;
    Ok(Path::new(&folder).join(FILE))
}

/// Whose task the file is, if that one still runs.
fn owner(text: &str, now: u64) -> Option<u64> {
    let all: Value = serde_json::from_str(text).ok()?;
    let process = all["process"].as_u64()?;
    let is_there = Path::new(&format!("/proc/{process}")).exists();
    (is_there && all["until"].as_u64()? > now).then_some(process)
}

impl Task {
    fn read(arguments: &Value) -> Result<Self, String> {
        let goal = plain(arguments["goal"].as_str().unwrap_or_default(), 200);
        let steps = arguments["steps"].as_array().map_or(&[][..], Vec::as_slice);
        let steps: Vec<String> =
            steps.iter().map(|step| plain(step.as_str().unwrap_or_default(), 80)).collect();
        if goal.is_empty() || !(1..=MOST_STEPS).contains(&steps.len()) || steps.iter().any(String::is_empty) {
            return Err(format!("a task has a goal and 1 to {MOST_STEPS} steps"));
        }
        let minutes = if arguments["minutes"].is_null() { Some(30) } else { arguments["minutes"].as_u64() };
        let minutes = minutes.filter(|minutes| (1..=MOST_MINUTES).contains(minutes));
        let minutes = minutes.ok_or_else(|| format!("minutes is a number from 1 to {MOST_MINUTES}"))?;
        let folder = match arguments["folder"].as_str() {
            Some(folder) => {
                let folder = crate::hands::own(folder, true)?;
                if !fs::symlink_metadata(&folder).is_ok_and(|kind| kind.is_dir()) {
                    return Err(format!("{} is not a folder", folder.display()));
                }
                Some(folder)
            }
            None => None,
        };
        Ok(Self {
            goal,
            steps,
            step: 1,
            note: String::new(),
            folder,
            until: now() + minutes * 60,
            allowed: false,
        })
    }

    fn minutes(&self) -> String {
        self.until.saturating_sub(now()).div_ceil(60).to_string()
    }

    fn page(&self) -> Page {
        let folder = self.folder.as_deref().map(crate::hands::shown);
        crate::asked::task(&self.goal, folder.as_deref(), &self.steps, &self.minutes())
    }

    /// The same as `page` where only a text can be shown.
    fn question(&self) -> String {
        let steps = self.steps.iter().enumerate().map(|(index, step)| format!("{}. {step}", index + 1));
        let mut parts = vec![Word::TaskAsks.with(&self.goal)];
        // What matters most is not below a long list.
        if let Some(folder) = &self.folder {
            parts.push(Word::TaskFolder.with(&crate::hands::shown(folder)));
        }
        parts.push(steps.collect::<Vec<_>>().join("\n"));
        parts.push(Word::TaskEnds.with(&self.minutes()));
        parts.join("\n\n")
    }

    fn publish(&self, is_new: bool) -> Result<(), String> {
        let place = place()?;
        let fail = |error: std::io::Error| format!("{}: {error}", place.display());
        let text = json!({
            "goal": self.goal, "steps": self.steps, "step": self.step, "note": self.note,
            "until": self.until, "process": std::process::id(),
        });
        let new = place.with_extension("new");
        fs::write(&new, text.to_string()).map_err(fail)?;
        if is_new {
            fs::rename(&new, &place).map_err(fail)?;
        } else {
            // The two change places, which fails if the person has just taken the file away to stop the task.
            let done = exchange(&new.to_string_lossy(), &place.to_string_lossy());
            let _ = fs::remove_file(&new);
            done.map_err(|_| OVER)?;
        }
        tell_bar();
        Ok(())
    }
}

/// Whether another AI is at work, by the text of the file.
fn is_of_another(text: &str, now: u64) -> bool {
    owner(text, now).is_some_and(|process| process != u64::from(std::process::id()))
}

/// The bar looks again. Nobody waits for it, and without a desktop nothing is lost.
fn tell_bar() {
    _ = start_alone("plumora", &["ai", "changed"]);
}

/// The task of this connection, unless its time is over or somebody has stopped it.
fn current() -> Option<Task> {
    let mut task = TASK.lock().unwrap_or_else(|error| error.into_inner());
    let text = place().ok().and_then(|place| fs::read_to_string(place).ok());
    if text.and_then(|text| owner(&text, now())) != Some(u64::from(std::process::id())) {
        *task = None;
    }
    task.clone()
}

/// Whether the person has allowed this with the task: anything on the desktop, but files that
/// change only in its folder.
pub fn allows(files: &[PathBuf]) -> bool {
    current().is_some_and(|task| task.allowed && files.iter().all(|file| task.has(file)))
}

impl Task {
    fn has(&self, file: &Path) -> bool {
        self.folder
            .as_ref()
            .is_some_and(|folder| file.strip_prefix(folder).is_ok_and(|rest| !rest.as_os_str().is_empty()))
    }
}

/// A place in the folder of the task, whether or not something is there.
pub fn in_folder(path: &str) -> Result<PathBuf, String> {
    let task = current().and_then(|task| Some((task.folder.clone()?, task)));
    let (folder, task) = task.ok_or("begin a task with this folder first: begin_task")?;
    let file = crate::hands::place_of(path)?;
    if file == folder || task.has(&file) {
        Ok(file)
    } else {
        Err(format!("only what is in {} can be used", folder.display()))
    }
}

/// `free` says that a person has raised the level, which covers everything but a folder.
pub fn begin(arguments: &Value, free: bool) -> Result<String, String> {
    if current().is_some() {
        return Err("a task is going on already: end_task ends it".to_string());
    }
    let place = place()?;
    let is_free = || match fs::read_to_string(&place) {
        Ok(text) if is_of_another(&text, now()) => Err("another AI is working on a task now".to_string()),
        _ => Ok(()),
    };
    is_free()?;
    let mut task = Task::read(arguments)?;
    if !free || task.folder.is_some() {
        crate::hands::allow_page(task.page(), &task.question())?;
        task.allowed = true;
        // Another one may have begun while the person was reading.
        is_free()?;
    }
    // The time that the person took to read does not count.
    let minutes = arguments["minutes"].as_u64().unwrap_or(30);
    task.until = now() + minutes * 60;
    task.publish(true)?;
    crate::hands::write_down(&Word::DoTask.with(&task.goal), true);
    *TASK.lock().unwrap_or_else(|error| error.into_inner()) = Some(task);
    Ok("the task has begun. Say with task_step where you are, and end it with end_task".to_string())
}

pub fn step(arguments: &Value) -> Result<String, String> {
    let mut task = current().ok_or(OVER)?;
    let step = arguments["number"].as_u64().and_then(|step| usize::try_from(step).ok());
    let step = step.filter(|step| (1..=task.steps.len()).contains(step));
    task.step = step.ok_or_else(|| format!("number is one from 1 to {}", task.steps.len()))?;
    task.note = plain(arguments["note"].as_str().unwrap_or_default(), 120);
    task.publish(false)?;
    let answer = format!("step {} of {}: {}", task.step, task.steps.len(), task.steps[task.step - 1]);
    *TASK.lock().unwrap_or_else(|error| error.into_inner()) = Some(task);
    Ok(answer)
}

const OVER: &str = "no task is going on: it has ended, or the person has stopped it";

pub fn status() -> String {
    let Some(task) = current() else { return OVER.to_string() };
    let folder = task.folder.map(|folder| format!("\nfolder: {}", folder.display())).unwrap_or_default();
    let left = task.until.saturating_sub(now()) / 60;
    format!("{}\nstep {} of {}\nminutes left: {left}{folder}", task.goal, task.step, task.steps.len())
}

pub fn end(arguments: &Value) -> Result<String, String> {
    let task = current().ok_or(OVER)?;
    forget();
    let result = plain(arguments["result"].as_str().unwrap_or_default(), 600);
    let text = if result.is_empty() { &task.goal } else { &result };
    let words =
        ["--app-name=AI", "--icon=undora-ai", "--", Word::TaskDone.say(), &crate::dialog::no_markup(text)];
    output_for_person("notify-send", &words).map(|_| "the person was told".to_string())
}

/// The connection is gone, or the task is over.
pub fn forget() {
    if TASK.lock().unwrap_or_else(|error| error.into_inner()).take().is_some() {
        // After its time the file can be that of the next one.
        if let Ok(place) = place()
            && fs::read_to_string(&place).is_ok_and(|text| !is_of_another(&text, now()))
        {
            _ = fs::remove_file(place);
        }
        tell_bar();
    }
}

/// Ends every task, for the person. Root ends those of all.
pub fn stop() {
    let of_all =
        fs::read_dir("/run/user").into_iter().flatten().flatten().map(|folder| folder.path().join(FILE));
    for place in of_all.chain(place()) {
        _ = fs::remove_file(place);
    }
    tell_bar();
}

/// What is more than one command.
#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    List(PathBuf),
    Read(PathBuf),
    Write(PathBuf, String),
    /// Puts a text in the place of another one, which is there once.
    Edit(PathBuf, String, String),
    Copy(PathBuf, PathBuf),
    Move(PathBuf, PathBuf),
    Media(&'static str),
    Wait(Wait, u64),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Wait {
    Window(String),
    File(PathBuf),
    End(u64),
    Network,
}

impl Job {
    pub fn perform(&self) -> Result<String, String> {
        match self {
            Self::List(folder) => list(folder),
            Self::Read(file) => read(file),
            Self::Write(file, text) => write(file, text),
            Self::Edit(file, old, new) => {
                let text = read(file)?;
                match text.matches(old.as_str()).count() {
                    1 => write(file, &text.replacen(old.as_str(), new, 1)),
                    count => Err(format!("the old text is there {count} times, not once")),
                }
            }
            // The name is only there when all of it is. What a link leads to can be outside of the
            // folder.
            Self::Copy(from, to) => bring(
                "cp --recursive --no-dereference --no-target-directory -- \"$1\" \"$3\" && \
                 mv --no-clobber --no-target-directory -- \"$3\" \"$2\" && test ! -e \"$3\" || \
                 { rm -rf -- \"$3\"; exit 1; }",
                from,
                to,
                COPY_TIME,
            ),
            // If the new name was taken meanwhile, `mv` leaves all as it is and says nothing.
            Self::Move(from, to) => bring(
                "mv --no-clobber --no-target-directory -- \"$1\" \"$2\" && test ! -e \"$1\" -a ! -L \"$1\"",
                from,
                to,
                COPY_TIME,
            ),
            Self::Media(what) => media(what),
            Self::Wait(what, seconds) => wait(what, Duration::from_secs(*seconds)),
        }
    }
}

/// Copies or moves with these words of a shell: `$1` to `$2`, by way of `$3`. Half of a large folder
/// would be worse than an answer that comes before the end.
fn bring(words: &str, from: &Path, to: &Path, longest: Duration) -> Result<String, String> {
    // One that still goes on has its own.
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let unready = to.with_file_name(format!(".undora-{}-{count}.part", std::process::id()));
    let [from, to, unready] = [from, to, &unready].map(|path| path.to_string_lossy());
    let process = go_on("sh", &["-c", words, "sh", &from, &to, &unready], longest)
        .map_err(|error| error.trim_start_matches("sh: ").to_string())?;
    Ok(process.map_or(String::new(), |process| {
        format!(
            "it still goes on, as process {process}: wait_for tells when that one has ended. Look then whether \
             everything is there"
        )
    }))
}

fn list(folder: &Path) -> Result<String, String> {
    if !fs::symlink_metadata(folder).is_ok_and(|kind| kind.is_dir()) {
        return Err(format!("{} is not a folder", folder.display()));
    }
    let all = fs::read_dir(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let line = |entry: fs::DirEntry| {
        let name = entry.file_name().to_string_lossy().into_owned();
        let about = entry.metadata().ok().filter(|_| !name.starts_with('.'))?;
        let changed =
            about.modified().ok().and_then(|time| time.elapsed().ok()).map_or(0, |time| time.as_secs());
        let kind = match () {
            () if about.is_dir() => "folder".to_string(),
            () if about.is_symlink() => "link".to_string(),
            () => format!("{} bytes", about.len()),
        };
        Some(format!("{}\t{kind}\tchanged {} minutes ago", plain(&name, 255), changed / 60))
    };
    let mut lines: Vec<String> = all.flatten().filter_map(line).collect();
    lines.sort();
    let more = lines.len().saturating_sub(500);
    lines.truncate(500);
    if more > 0 {
        lines.push(format!("and {more} more"));
    }
    Ok(if lines.is_empty() { "the folder is empty".to_string() } else { lines.join("\n") })
}

fn read(file: &Path) -> Result<String, String> {
    let fail = |error: std::io::Error| format!("{}: {error}", file.display());
    // Never what a link leads to, nor something without an end.
    if !fs::symlink_metadata(file).map_err(fail)?.is_file() {
        return Err(format!("{} is not a file", file.display()));
    }
    let mut bytes = Vec::new();
    fs::File::open(file).map_err(fail)?.take(MOST_BYTES as u64 + 1).read_to_end(&mut bytes).map_err(fail)?;
    if bytes.len() > MOST_BYTES {
        return Err(format!("{} has more than {} KB", file.display(), MOST_BYTES / 1024));
    }
    String::from_utf8(bytes).map_err(|_| format!("{} is not a text", file.display()))
}

/// The file that was there goes to the trash first, so that the person can take it back.
fn write(file: &Path, text: &str) -> Result<String, String> {
    if text.len() > MOST_BYTES {
        return Err(format!("a text can have {} KB", MOST_BYTES / 1024));
    }
    let fail = |error: std::io::Error| format!("{}: {error}", file.display());
    let new = file.with_file_name(format!(".undora-{}.new", std::process::id()));
    _ = fs::remove_file(&new);
    let write = OpenOptions::new().write(true).create_new(true).open(&new);
    let written = write.and_then(|mut file| file.write_all(text.as_bytes()));
    let old = fs::symlink_metadata(file).ok();
    let done = written.map_err(fail).and_then(|()| match &old {
        Some(old) if old.is_dir() => Err(format!("{} is a folder", file.display())),
        Some(old) => {
            // A script stays one. A link has rights that say nothing.
            if old.is_file() {
                fs::set_permissions(&new, old.permissions()).map_err(fail)?;
            }
            output("gio", &["trash", "--", &file.to_string_lossy()])
        }
        None => Ok(String::new()),
    });
    match done.and_then(|_| fs::rename(&new, file).map_err(fail)) {
        Ok(()) if old.is_some() => Ok("written; the one before is in the trash".to_string()),
        Ok(()) => Ok("written".to_string()),
        Err(error) => {
            _ = fs::remove_file(&new);
            Err(error)
        }
    }
}

/// Speaks to the programs that play something, over MPRIS.
fn media(what: &str) -> Result<String, String> {
    const START: &str = "org.mpris.MediaPlayer2.";
    let all = output("busctl", &["--user", "--acquired", "--no-legend", "list"])?;
    let players: Vec<&str> = all
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .filter(|name| name.starts_with(START))
        .collect();
    let (path, player) = ("/org/mpris/MediaPlayer2", "org.mpris.MediaPlayer2.Player");
    let get = |name: &str, what: &str| {
        output("busctl", &["--user", "--json=short", "get-property", name, path, player, what])
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .map(|value| value["data"].clone())
            .unwrap_or_default()
    };
    let state = |name: &str| get(name, "PlaybackStatus").as_str().unwrap_or("unknown").to_string();
    if what == "status" {
        let line = |name: &&str| {
            let about = get(name, "Metadata");
            let title = about["xesam:title"]["data"].as_str().unwrap_or_default();
            format!("{}\t{}\t{}", &name[START.len()..], state(name), plain(title, 120))
        };
        let lines: Vec<String> = players.iter().map(line).collect();
        return Ok(if lines.is_empty() { "nothing plays".to_string() } else { lines.join("\n") });
    }
    // The one that is heard goes before one that waits.
    let playing = players.iter().find(|name| state(name) == "Playing").or(players.first());
    let playing = playing.ok_or("no program plays anything")?;
    output("busctl", &["--user", "call", playing, path, player, what])
}

/// Looks now and then, which saves an AI from asking again and again.
fn wait(what: &Wait, longest: Duration) -> Result<String, String> {
    let start = Instant::now();
    let mut pause = LOOK[0];
    loop {
        let found = match what {
            Wait::Window(name) => {
                let all = output_for_person("plumora", &["windows"])?.to_lowercase();
                all.lines().find(|line| line.contains(&name.to_lowercase())).map(str::to_string)
            }
            Wait::File(file) => file.exists().then(|| "it is there".to_string()),
            Wait::End(process) => {
                (!Path::new(&format!("/proc/{process}")).exists()).then(|| "it has ended".to_string())
            }
            Wait::Network => crate::doctor::has_network().then(|| "there is a network".to_string()),
        };
        if let Some(found) = found {
            return Ok(found);
        }
        let left = longest.saturating_sub(start.elapsed());
        if left.is_zero() {
            return Ok("not yet; you can wait again".to_string());
        }
        std::thread::sleep(pause.min(left));
        // Each look for a window starts a program.
        pause = (pause * 2).min(LOOK[1]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_needs_a_goal_and_steps() {
        let task = Task::read(&json!({"goal": "tidy\nup", "steps": ["look", "move"]})).unwrap();
        assert_eq!((task.goal.as_str(), task.step, task.steps.len()), ("tidy up", 1, 2));
        let question = task.question();
        assert!(
            question.contains("tidy up") && question.contains("1. look\n2. move") && question.contains("30")
        );
        for wrong in [
            json!({"steps": ["a"]}),
            json!({"goal": "a"}),
            json!({"goal": "a", "steps": []}),
            json!({"goal": "a", "steps": [""]}),
            json!({"goal": "a", "steps": vec!["b"; 13]}),
            json!({"goal": "a", "steps": ["b"], "minutes": 0}),
            json!({"goal": "a", "steps": ["b"], "minutes": 121}),
            json!({"goal": "a", "steps": ["b"], "folder": "/etc"}),
        ] {
            assert!(Task::read(&wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_task_covers_only_its_folder() {
        let folder = Some(PathBuf::from("/home/mali/Work"));
        let task = Task {
            goal: String::new(),
            steps: vec![],
            step: 1,
            note: String::new(),
            folder,
            until: 0,
            allowed: true,
        };
        assert!(task.has(Path::new("/home/mali/Work/a/b")));
        for other in ["/home/mali/Work", "/home/mali/Work2/a", "/home/mali/a"] {
            assert!(!task.has(Path::new(other)), "{other}");
        }
        assert!(!Task { folder: None, ..task }.has(Path::new("/home/mali/a")));
    }

    #[test]
    fn a_task_ends_with_its_program_and_its_time() {
        let own = std::process::id();
        let text = |process: u32| json!({"process": process, "until": 100}).to_string();
        assert_eq!(owner(&text(own), 99), Some(u64::from(own)));
        assert_eq!(owner(&text(own), 100), None);
        assert_eq!(owner(&text(u32::MAX), 0), None);
        assert_eq!(owner("nonsense", 0), None);
        // The first process of the computer is always there, and never this one.
        assert!(is_of_another(&text(1), 99) && !is_of_another(&text(own), 99));
        assert!(!is_of_another(&text(1), 100) && !is_of_another("", 0));
    }

    #[test]
    fn the_end_of_one_task_leaves_that_of_another() {
        let folder = std::env::temp_dir().join(format!("undora-task-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        // SAFETY: no other test reads or changes this variable.
        unsafe { std::env::set_var("XDG_RUNTIME_DIR", &folder) };
        let task = Task::read(&json!({"goal": "a", "steps": ["b"]})).unwrap();
        let file = place().unwrap();
        for (process, stays) in [(1, true), (std::process::id(), false)] {
            fs::write(&file, json!({"process": process, "until": now() + 60}).to_string()).unwrap();
            *TASK.lock().unwrap() = Some(task.clone());
            forget();
            assert_eq!(file.exists(), stays, "the task of process {process}");
        }
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_copy_is_whole_or_not_there() {
        let folder = std::env::temp_dir().join(format!("undora-copy-{}", std::process::id()));
        fs::create_dir_all(folder.join("a/b")).unwrap();
        fs::write(folder.join("a/b/c"), "x").unwrap();
        let copy = |from: &str, to: &str| Job::Copy(folder.join(from), folder.join(to)).perform();
        assert_eq!(copy("a", "new"), Ok(String::new()));
        assert_eq!(fs::read_to_string(folder.join("new/b/c")).unwrap(), "x");
        assert!(copy("a", "new").is_err() && copy("none", "other").is_err());
        assert_eq!(Job::Move(folder.join("a"), folder.join("moved")).perform(), Ok(String::new()));
        let mut names: Vec<_> = fs::read_dir(&folder).unwrap().map(|it| it.unwrap().file_name()).collect();
        names.sort();
        assert_eq!(names, ["moved", "new"], "nothing half is left");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn only_texts_are_read_and_written() {
        let folder = std::env::temp_dir().join(format!("undora-agent-{}", std::process::id()));
        fs::create_dir_all(folder.join("inside")).unwrap();
        let file = folder.join("a.txt");
        assert_eq!(write(&file, "one two"), Ok("written".to_string()));
        assert_eq!(read(&file), Ok("one two".to_string()));
        fs::write(folder.join("b"), [0xff, 0xfe]).unwrap();
        fs::write(folder.join("c"), vec![b'a'; MOST_BYTES + 1]).unwrap();
        std::os::unix::fs::symlink("/etc/passwd", folder.join("d")).unwrap();
        for wrong in ["b", "c", "d", "inside", "none"] {
            assert!(read(&folder.join(wrong)).is_err(), "{wrong}");
        }
        assert!(
            write(&folder.join("inside"), "").is_err() && write(&file, &"a".repeat(MOST_BYTES + 1)).is_err()
        );
        assert!(list(&folder.join("a.txt")).is_err());
        std::os::unix::fs::symlink("/etc", folder.join("e")).unwrap();
        assert!(list(&folder.join("e")).is_err());
        let twice = Job::Edit(file.clone(), "o".to_string(), String::new());
        assert!(twice.perform().is_err());
        let all = list(&folder).unwrap();
        assert!(all.contains("inside\tfolder") && all.contains("a.txt\t7 bytes") && !all.contains(".undora"));
        fs::remove_dir_all(folder).unwrap();
        assert_eq!(wait(&Wait::End(u64::MAX), Duration::ZERO), Ok("it has ended".to_string()));
        assert!(wait(&Wait::File(file), Duration::ZERO).unwrap().starts_with("not yet"));
    }
}
