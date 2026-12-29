//! What a tool does with the words of an AI: they are checked, and become one fixed command.

use super::*;

/// How windows can stand, in the words of the desktop.
pub(super) const ARRANGEMENTS: [&str; 5] = ["none", "halves", "main", "row", "one"];
/// How big a window can be, in the words of the desktop.
pub(super) const SIZES: [&str; 3] = ["maximize", "fullscreen", "restore"];
/// What a player can do, and how MPRIS calls it.
pub(super) const MEDIA: [(&str, &str); 6] = [
    ("status", "status"),
    ("play", "Play"),
    ("pause", "Pause"),
    ("stop", "Stop"),
    ("next", "Next"),
    ("previous", "Previous"),
];
pub(super) const POWERS: [&str; 3] = ["power-saver", "balanced", "performance"];

/// How something is done.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum How {
    /// A program and its words, without a shell. What it prints is the answer.
    Run(Vec<String>),
    /// The same for a program that stays: nobody waits for its end.
    Start(Vec<String>),
    Copy(String),
    Job(Job),
}

/// What the name in a title stands for, if it is not the name itself.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Named {
    Itself,
    App,
    /// Something that a program can do.
    Action(String),
    Window,
    Process,
}

/// Something to do, with everything that it needs.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Deed {
    word: Word,
    about: String,
    named: Named,
    how: How,
    /// What it changes in the home folder. In the folder of a task it needs no question.
    pub(super) files: Vec<PathBuf>,
}

fn run(words: &[&str]) -> How {
    How::Run(words.iter().map(|word| word.to_string()).collect())
}

impl Deed {
    fn new(word: Word, about: impl Into<String>, how: How) -> Self {
        Self { word, about: about.into(), named: Named::Itself, how, files: Vec::new() }
    }

    pub(super) fn read(name: &str, arguments: &Value) -> Result<Deed, String> {
        let given = Given(arguments);
        for group in [programs, settings, connections, files, others] {
            if let Some(deed) = group(name, &given)? {
                return Ok(deed);
            }
        }
        Err(format!("there is no tool {name}"))
    }

    /// What the person reads. It names what really happens, not what the AI calls it.
    pub(super) fn title(&self) -> Result<String, String> {
        let known = |command: &str, place: usize| {
            let all = desktop(&[command])?;
            let found = lines(&all).find(|line| line[0] == self.about).map(|line| plain(line[place], 80));
            found.ok_or_else(|| format!("{} is not in the list", self.about))
        };
        let name = match &self.named {
            Named::Itself => self.about.clone(),
            Named::App => known("apps", 1)?,
            Named::Action(action) => format!("{} ({action})", known("apps", 1)?),
            // A page chooses its title, but not the name of its program.
            Named::Window => format!("{} ({})", known("windows", 2)?, known("windows", 1)?),
            Named::Process => {
                let name = std::fs::read_to_string(format!("/proc/{}/comm", self.about));
                let name = name.map_err(|_| format!("there is no process {}", self.about))?;
                format!("{} ({})", plain(&name, 40), self.about)
            }
        };
        Ok(self.word.with(&name))
    }

    pub(super) fn perform(&self) -> Result<String, String> {
        fn rest(words: &[String]) -> Vec<&str> {
            words[1..].iter().map(String::as_str).collect()
        }
        match &self.how {
            How::Run(words) => {
                // Some programs wait for ever for a device or a service that is not there.
                let command: Vec<&str> = words.iter().map(String::as_str).collect();
                output_for_person("timeout", &[&[PATIENCE][..], &command].concat())
                    .map_err(|error| without_timeout(&words[0], &error))
            }
            How::Start(words) => start_alone(&words[0], &rest(words)).map(|()| String::new()),
            How::Job(job) => job.perform(),
            How::Copy(text) => copy("text/plain;charset=utf-8", text.as_bytes()).map(|()| String::new()),
        }
    }
}

/// The error of a program that `timeout` has watched, in words about the program itself.
fn without_timeout(program: &str, error: &str) -> String {
    match error.trim_start_matches("timeout: ").trim_start_matches("timeout ") {
        "failed (exit status: 124)" => format!("{program} has not answered"),
        rest => format!("{program}: {rest}"),
    }
}

/// What an AI has written beside the name of a tool.
struct Given<'a>(&'a Value);

impl<'a> Given<'a> {
    fn number(&self, name: &str, least: u64, most: u64) -> Result<u64, String> {
        let number = self.0[name].as_u64().filter(|number| (least..=most).contains(number));
        number.ok_or_else(|| format!("{name} is a number from {least} to {most}"))
    }

    /// For one line that a person can read.
    fn text(&self, name: &str) -> Result<String, String> {
        let text = plain(self.0[name].as_str().unwrap_or_default(), 200);
        if text.is_empty() { Err(format!("{name} is missing")) } else { Ok(text) }
    }

    fn one_of(&self, name: &str, choices: &[&'static str]) -> Result<&'static str, String> {
        let choice = choices.iter().find(|choice| self.0[name] == **choice);
        choice.copied().ok_or_else(|| format!("{name} can be: {}", choices.join(", ")))
    }

    fn on(&self) -> Result<bool, &'static str> {
        self.0["on"].as_bool().ok_or("on is true or false")
    }

    /// The text as it is.
    fn path(&self, name: &str) -> Result<&'a str, String> {
        self.0[name].as_str().ok_or_else(|| format!("{name} is missing"))
    }

    fn window(&self, word: Word, way: &str) -> Result<Deed, String> {
        let number = self.number("window", 0, u64::from(u32::MAX))?.to_string();
        let how = run(&["plumora", "window", way, &number]);
        Ok(Deed { named: Named::Window, ..Deed::new(word, number, how) })
    }

    /// The names of the switches are those of the programs themselves.
    fn switch(&self, name: &str, words: &[&str]) -> Result<Deed, String> {
        let way = if self.on()? { "on" } else { "off" };
        Ok(Deed::new(Word::DoSetting, format!("{name}: {way}"), run(&[words, &[way]].concat())))
    }
}

/// Programs, their windows and what they play. `None` is a tool of another group.
fn programs(name: &str, given: &Given) -> Result<Option<Deed>, String> {
    Ok(Some(match name {
        "list_apps" => Deed::new(Word::DoLook, "", run(&["plumora", "apps"])),
        "open_app" => {
            let id = given.text("id")?;
            let how = run(&["plumora", "start", &id]);
            Deed { named: Named::App, ..Deed::new(Word::DoOpen, id, how) }
        }
        "list_app_actions" => {
            let id = given.text("id")?;
            Deed::new(Word::DoLook, "", run(&["plumora", "actions", &id]))
        }
        "app_action" => {
            let (id, action) = (given.text("id")?, given.text("action")?);
            let how = run(&["plumora", "start", &id, &action]);
            Deed { named: Named::Action(action), ..Deed::new(Word::DoOpen, id, how) }
        }
        "open_with" => {
            let (id, file) = (given.text("id")?, there(given.path("path")?)?);
            let how = run(&["plumora", "open", &id, &file.to_string_lossy()]);
            Deed { named: Named::Action(shown(&file)), ..Deed::new(Word::DoOpen, id, how) }
        }
        "end_program" => {
            let number = given.number("pid", 2, 1 << 22)?.to_string();
            let how = run(&["kill", "--", &number]);
            Deed { named: Named::Process, ..Deed::new(Word::DoEnd, number, how) }
        }
        "media" => {
            let name = given.one_of("action", &MEDIA.map(|(name, _)| name))?;
            let what = MEDIA.iter().find(|(known, _)| *known == name).map_or("status", |(_, what)| *what);
            Deed::new(Word::DoMusic, name, How::Job(Job::Media(what)))
        }
        "wait_for" => {
            let seconds =
                if given.0["seconds"].is_null() { 30 } else { given.number("seconds", 1, LONGEST_WAIT)? };
            let what = match given.one_of("what", &["window", "file", "process_end", "network"])? {
                "window" => Wait::Window(given.text("name")?),
                "file" => Wait::File(place_of(given.path("name")?)?),
                "process_end" => {
                    Wait::End(given.text("name")?.parse().map_err(|_| "name is the number of a process")?)
                }
                _ => Wait::Network,
            };
            let about = plain(given.0["name"].as_str().unwrap_or("network"), 80);
            Deed::new(Word::DoLook, about, How::Job(Job::Wait(what, seconds)))
        }
        "list_windows" => Deed::new(Word::DoSeeWindows, "", run(&["plumora", "windows"])),
        "show_window" => given.window(Word::DoShow, "show")?,
        "hide_window" => given.window(Word::DoHide, "hide")?,
        "close_window" => given.window(Word::DoClose, "close")?,
        "size_window" => {
            let way = given.one_of("way", &SIZES)?;
            given.window(Word::DoShow, way)?
        }
        "arrange_windows" => {
            let how = run(&["plumora", "arrange", given.one_of("way", &ARRANGEMENTS)?]);
            Deed::new(Word::DoArrange, "", how)
        }
        "go_to_workspace" => {
            let number = given.number("number", 1, 9)?.to_string();
            let how = run(&["plumora", "workspace", &number]);
            Deed::new(Word::DoSetting, format!("workspace: {number}"), how)
        }
        _ => return Ok(None),
    }))
}

/// Sound, light, the look and the other settings. `None` is a tool of another group.
fn settings(name: &str, given: &Given) -> Result<Option<Deed>, String> {
    Ok(Some(match name {
        "list_screens" => Deed::new(Word::DoLook, "", run(&["wlr-randr"])),
        "list_sound_devices" => Deed::new(Word::DoLook, "", run(&["wpctl", "status"])),
        "list_settings" => Deed::new(Word::DoLook, "", run(&["plumora", "setting"])),
        "set_volume" => {
            let percent = given.number("percent", 0, 100)?;
            let how = run(&["plumora", "volume", &percent.to_string()]);
            Deed::new(Word::DoVolume, format!("{percent}%"), how)
        }
        "set_silent" => {
            let (about, way) = if given.on()? { ("0%", "1") } else { ("sound: on", "0") };
            let word = if way == "1" { Word::DoVolume } else { Word::DoSetting };
            Deed::new(word, about, run(&["wpctl", "set-mute", "@DEFAULT_AUDIO_SINK@", way]))
        }
        "choose_sound_device" => {
            let number = given.number("number", 1, 1 << 20)?.to_string();
            let how = run(&["wpctl", "set-default", &number]);
            Deed::new(Word::DoSetting, format!("sound: {number}"), how)
        }
        "set_brightness" => {
            // A screen that shows nothing would also hide how to undo it.
            let percent = given.number("percent", 0, 100)?.max(5);
            let how = run(&["plumora", "brightness", &percent.to_string()]);
            Deed::new(Word::DoBrightness, format!("{percent}%"), how)
        }
        "set_dark_look" => {
            let (word, way) = if given.on()? { (Word::DoDark, "on") } else { (Word::DoLight, "off") };
            Deed::new(word, "", run(&["plumora", "dark", way]))
        }
        "set_wallpaper" => {
            let file = there(given.path("path")?)?;
            let ends = file.extension().map(|end| end.to_string_lossy().to_lowercase()).unwrap_or_default();
            if !file.is_file() || !["png", "jpg", "jpeg", "webp", "gif"].contains(&ends.as_str()) {
                return Err(format!("{} is not a picture", file.display()));
            }
            let how = run(&["plumora", "wallpaper", &file.to_string_lossy()]);
            Deed::new(Word::DoSetting, format!("wallpaper: {}", shown(&file)), how)
        }
        "change_setting" => {
            let name = given.text("name")?;
            let value = plain(given.0["value"].as_str().ok_or("value is missing")?, 200);
            let how = run(&["plumora", "setting", &name, &value]);
            Deed::new(Word::DoSetting, format!("{name} = {value}"), how)
        }
        "set_power_mode" => {
            let mode = given.one_of("mode", &POWERS)?;
            Deed::new(Word::DoSetting, format!("power: {mode}"), run(&["powerprofilesctl", "set", mode]))
        }
        _ => return Ok(None),
    }))
}

/// Networks and Bluetooth. `None` is a tool of another group.
fn connections(name: &str, given: &Given) -> Result<Option<Deed>, String> {
    Ok(Some(match name {
        "list_wifi" => {
            let fields = "IN-USE,SSID,SIGNAL,SECURITY";
            Deed::new(Word::DoLook, "Wi-Fi", run(&["nmcli", "-f", fields, "device", "wifi", "list"]))
        }
        "set_wifi" => given.switch("Wi-Fi", &["nmcli", "radio", "wifi"])?,
        "connect_network" => {
            let name = given.text("name")?;
            let how = run(&["nmcli", "--wait", "30", "connection", "up", "id", &name]);
            Deed::new(Word::DoConnect, name, how)
        }
        "list_bluetooth" => {
            Deed::new(Word::DoLook, "Bluetooth", run(&["bluetoothctl", "--timeout", "5", "devices"]))
        }
        "set_bluetooth" => given.switch("Bluetooth", &["bluetoothctl", "--timeout", "5", "power"])?,
        "connect_bluetooth" => {
            let address = given.text("address")?;
            let is_part = |part: &str| part.len() == 2 && part.bytes().all(|c| c.is_ascii_hexdigit());
            if address.split(':').count() != 6 || !address.split(':').all(is_part) {
                return Err("address looks like 00:11:22:AA:BB:CC".to_string());
            }
            if given.on()? {
                let how = run(&["bluetoothctl", "--timeout", "20", "connect", &address]);
                Deed::new(Word::DoConnect, format!("Bluetooth {address}"), how)
            } else {
                let how = run(&["bluetoothctl", "--timeout", "10", "disconnect", &address]);
                Deed::new(Word::DoSetting, format!("Bluetooth {address}: off"), how)
            }
        }
        _ => return Ok(None),
    }))
}

/// Files and folders of the person. `None` is a tool of another group.
fn files(name: &str, given: &Given) -> Result<Option<Deed>, String> {
    Ok(Some(match name {
        "find_files" => {
            let words = given.text("words")?;
            let how = run(&["plumora", "find", &words]);
            Deed::new(Word::DoFind, words, how)
        }
        "open_folder" | "open_file" => {
            let file = there(given.path("path")?)?;
            if file.is_dir() != (name == "open_folder") {
                return Err(format!("{} is not a {}", file.display(), &name[5..]));
            }
            let how = How::Start(vec!["xdg-open".to_string(), file.to_string_lossy().into_owned()]);
            // Never free, not even in the folder of a task: a page can go online, and a program runs.
            Deed::new(Word::DoOpen, shown(&file), how)
        }
        "list_files" => {
            let folder = agent::in_folder(given.path("path")?)?;
            Deed::new(Word::DoLook, shown(&folder), How::Job(Job::List(folder)))
        }
        "read_file" => {
            let file = agent::in_folder(given.path("path")?)?;
            Deed::new(Word::DoLook, shown(&file), How::Job(Job::Read(file)))
        }
        "write_file" => {
            let file = agent::in_folder(given.path("path")?)?;
            let text = given.path("text")?.to_string();
            Deed::new(Word::DoWrite, shown(&file), How::Job(Job::Write(file, text)))
        }
        "edit_file" => {
            let file = agent::in_folder(given.path("path")?)?;
            let (old, new) = (given.path("old")?.to_string(), given.path("new")?.to_string());
            if old.is_empty() {
                return Err("old is missing".to_string());
            }
            Deed::new(Word::DoWrite, shown(&file), How::Job(Job::Edit(file, old, new)))
        }
        "copy_file" => {
            let (from, to) = (agent::in_folder(given.path("from")?)?, agent::in_folder(given.path("to")?)?);
            if to.symlink_metadata().is_ok() {
                return Err(format!("{} is there already", to.display()));
            }
            Deed::new(Word::DoWrite, shown(&to), How::Job(Job::Copy(from, to)))
        }
        "create_folder" => {
            let folder = own(given.path("path")?, false)?;
            Deed::new(Word::DoFolder, shown(&folder), run(&["mkdir", "--", &folder.to_string_lossy()]))
        }
        "move_file" => {
            let (from, to) = (own(given.path("from")?, true)?, own(given.path("to")?, false)?);
            let about = format!("{} → {}", shown(&from), shown(&to));
            let files = vec![from.clone(), to.clone()];
            Deed { files, ..Deed::new(Word::DoMove, about, How::Job(Job::Move(from, to))) }
        }
        "trash_file" => {
            let file = own(given.path("path")?, true)?;
            let how = run(&["gio", "trash", "--", &file.to_string_lossy()]);
            let about = shown(&file);
            Deed { files: vec![file], ..Deed::new(Word::DoTrash, about, how) }
        }
        _ => return Ok(None),
    }))
}

/// What is left: messages, the clipboard, the journal, and the computer as a whole. `None` is a tool of another group.
fn others(name: &str, given: &Given) -> Result<Option<Deed>, String> {
    Ok(Some(match name {
        "notify" => {
            let text = plain(given.0["text"].as_str().unwrap_or_default(), LONGEST);
            if text.is_empty() {
                return Err("text is missing".to_string());
            }
            let how =
                run(&["notify-send", "--app-name=AI", "--icon=undora-ai", "--", "AI", &no_markup(&text)]);
            Deed::new(Word::DoLook, "", how)
        }
        // It can take long: the messages of the backup say how it goes.
        "back_up_now" => {
            let words = ["undora", "backup", "now", "--window"].map(str::to_string);
            Deed::new(Word::DoBackup, "", How::Start(words.to_vec()))
        }
        "start_timer" => {
            let seconds = given.number("seconds", 1, 86_400)?;
            let how = run(&["plumora", "timer", &seconds.to_string()]);
            Deed::new(Word::DoTimer, length(seconds), how)
        }
        "copy_text" => {
            let text = given.0["text"].as_str().filter(|text| !text.is_empty()).ok_or("text is missing")?;
            // What is cut off, and each new line, is told: a terminal would run a pasted line.
            let more = text.chars().count().saturating_sub(200);
            let mut about = plain(&text.replace('\n', "⏎"), 200);
            if more > 0 {
                about += &format!(" … +{more}");
            }
            Deed::new(Word::DoCopy, about, How::Copy(text.to_string()))
        }
        "take_screenshot" => Deed::new(Word::DoPicture, "", run(&["undora", "picture", "all"])),
        "open_link" => {
            let address = given.0["address"].as_str().unwrap_or_default();
            let is_web = ["https://", "http://"].iter().any(|start| address.starts_with(start));
            // What the person reads has to be the whole address.
            if !is_web || address.len() > 500 || !address.bytes().all(|c| c.is_ascii_graphic()) {
                return Err("address is a web address of at most 500 letters".to_string());
            }
            Deed::new(Word::DoOpen, address, How::Start(vec!["xdg-open".to_string(), address.to_string()]))
        }
        "read_log" => {
            let lines = if given.0["lines"].is_null() { 60 } else { given.number("lines", 1, 500)? };
            let lines = format!("--lines={lines}");
            let mut words = vec!["journalctl", "--no-pager", "--quiet", "--output=short-iso", &lines];
            let service = given.0["service"].as_str().unwrap_or_default();
            if !service.is_empty() {
                if !crate::requests::is_unit(service) {
                    return Err(format!("{} is not a service", plain(service, 40)));
                }
                words.extend(["--unit", service]);
            }
            let about =
                if service.is_empty() { "journal".to_string() } else { format!("journal: {service}") };
            Deed::new(Word::DoLook, about, run(&words))
        }
        "lock_screen" => Deed::new(Word::DoLock, "", How::Start(vec!["plumora-lock".to_string()])),
        "power" => {
            let (word, way) = match given.one_of("action", &["sleep", "restart", "off"])? {
                "sleep" => (Word::DoSleep, "suspend"),
                "restart" => (Word::DoRestart, "reboot"),
                _ => (Word::DoPowerOff, "poweroff"),
            };
            Deed::new(word, "", run(&["systemctl", way]))
        }
        _ => return Ok(None),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(name: &str, arguments: Value) -> Result<Deed, String> {
        Deed::read(name, &arguments)
    }

    #[test]
    fn errors_are_about_the_program() {
        let told = |error| without_timeout("nmcli", error);
        assert_eq!(told("timeout failed (exit status: 124)"), "nmcli has not answered");
        assert_eq!(told("timeout failed (exit status: 1)"), "nmcli: failed (exit status: 1)");
        assert_eq!(told("timeout: no Wi-Fi"), "nmcli: no Wi-Fi");
    }

    #[test]
    fn only_what_makes_sense_becomes_a_deed() {
        let words = |deed: Result<Deed, String>| match deed.unwrap().how {
            How::Run(words) | How::Start(words) => words.join(" "),
            How::Copy(text) => text,
            How::Job(job) => format!("{job:?}"),
        };
        assert_eq!(words(read("set_volume", json!({"percent": 40}))), "plumora volume 40");
        assert_eq!(words(read("set_brightness", json!({"percent": 0}))), "plumora brightness 5");
        assert_eq!(words(read("arrange_windows", json!({"way": "halves"}))), "plumora arrange halves");
        for way in ["row", "one"] {
            let deed = read("arrange_windows", json!({ "way": way }));
            assert_eq!(words(deed), format!("plumora arrange {way}"));
        }
        assert_eq!(words(read("find_files", json!({"words": "a\u{202e}b\n"}))), "plumora find a b");
        assert_eq!(words(read("set_wifi", json!({"on": false}))), "nmcli radio wifi off");
        assert_eq!(words(read("power", json!({"action": "off"}))), "systemctl poweroff");
        let device = json!({"address": "00:1A:7D:DA:71:13", "on": true});
        assert!(words(read("notify", json!({"text": "<b>a & b"}))).ends_with("&lt;b&gt;a &amp; b"));
        assert!(words(read("connect_bluetooth", device)).ends_with("connect 00:1A:7D:DA:71:13"));
        let refused = [
            ("set_volume", json!({"percent": 101})),
            ("set_volume", json!({"percent": -1})),
            ("set_volume", json!({"percent": "40"})),
            ("set_volume", json!({})),
            ("start_timer", json!({"seconds": 0})),
            ("arrange_windows", json!({"way": "none; reboot"})),
            ("set_dark_look", json!({"on": "yes"})),
            ("open_app", json!({"id": " \n"})),
            ("show_window", json!({"window": 4294967296_u64})),
            ("end_program", json!({"pid": 1})),
            ("end_program", json!({"pid": -1})),
            ("power", json!({"action": "halt"})),
            ("set_power_mode", json!({"mode": "--help"})),
            ("connect_bluetooth", json!({"address": "00:11", "on": true})),
            ("connect_bluetooth", json!({"address": "--agent", "on": true})),
            ("read_log", json!({"service": "--file=/etc/shadow"})),
            ("read_log", json!({"lines": 501})),
            ("open_link", json!({"address": "file:///etc/passwd"})),
            ("open_link", json!({"address": "https://a.example/ b"})),
            ("open_link", json!({"address": "javascript:alert(1)"})),
            ("set_wallpaper", json!({"path": "/etc/passwd"})),
            ("open_file", json!({"path": "notes.txt"})),
            ("trash_file", json!({"path": "/etc/passwd"})),
            ("move_file", json!({"from": "/etc/passwd", "to": "/tmp/x"})),
            ("media", json!({"action": "Quit"})),
            ("size_window", json!({"window": 1, "way": "close"})),
            ("wait_for", json!({"what": "file", "name": "/etc/passwd"})),
            ("wait_for", json!({"what": "process_end", "name": "a"})),
            ("wait_for", json!({"what": "network", "seconds": 600})),
            // Without a task there is no folder for them.
            ("read_file", json!({"path": "/etc/passwd"})),
            ("write_file", json!({"path": "/etc/passwd", "text": ""})),
            ("copy_file", json!({"from": "/etc/passwd", "to": "/tmp/x"})),
            ("nothing", json!({})),
        ];
        for (name, arguments) in refused {
            assert!(read(name, arguments.clone()).is_err(), "{name} {arguments}");
        }
    }

    #[test]
    fn every_tool_is_known() {
        let tools = tools();
        for tool in &tools {
            let result = read(tool.name, json!({}));
            assert_eq!(result.is_ok(), tool.needs.is_empty(), "{}", tool.name);
            assert_ne!(result, Err(format!("there is no tool {}", tool.name)));
            assert!(tool.needs.iter().all(|need| tool.properties.get(need).is_some()), "{}", tool.name);
        }
        let mut names: Vec<_> = tools.iter().map(|tool| tool.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), tools.len());
    }
}
