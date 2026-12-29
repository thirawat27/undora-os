//! The portable state: one folder with `undora.toml` and the dotfiles, from which another
//! computer gets the same programs and settings.
//!
//! The file describes and never commands: it has no place for a script, because people
//! also use the files of others.

use crate::requests::{Action, is_package, plain};
use crate::run::{home, is_root, need_root, output, show};
use crate::words::Word;
use crate::{apt, dialog};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeSet;
use std::fs;
use std::io::{IsTerminal, Write};
use std::path::{Component, Path, PathBuf};
use undora_shared::page::{self, Row};

const FILE: &str = "undora.toml";
/// The packages that every Undora has; the image writes this list.
const BASE: &str = "/usr/share/undora/base-packages";
/// Where the desktop keeps whether it is dark.
const INTERFACE: &str = "org.gnome.desktop.interface";
const LARGEST_DOTFILE: u64 = 1 << 20;

#[derive(Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    version: u32,
    #[serde(default)]
    packages: Packages,
    #[serde(default)]
    system: System,
    #[serde(default)]
    dotfiles: Vec<Dotfile>,
}

#[derive(Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Packages {
    #[serde(default)]
    install: Vec<String>,
}

#[derive(Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct System {
    timezone: Option<String>,
    /// Nothing where the desktop has no look, such as on a system without it.
    dark: Option<bool>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Dotfile {
    /// In the folder of the state.
    source: String,
    /// Begins with `~/`.
    target: String,
}

#[derive(Debug, PartialEq)]
enum Change {
    Install(Vec<String>),
    Timezone(String),
    Dark(bool),
    Create(Dotfile),
    /// The file is there and has other contents.
    Replace(Dotfile),
}

pub fn export<T: AsRef<str>>(folder: &Path, dotfiles: &[T]) -> Result<String, String> {
    let home = home()?;
    let base = fs::read_to_string(BASE).map_err(|error| format!("{BASE}: {error}"))?;
    let base: BTreeSet<&str> = base.lines().collect();
    let chosen = output("apt-mark", &["showmanual"])?;
    let mut state = State {
        version: 1,
        packages: Packages {
            install: chosen.lines().filter(|name| !base.contains(name)).map(str::to_string).collect(),
        },
        system: System {
            timezone: Some(output("timedatectl", &["show", "-P", "Timezone"])?),
            dark: is_dark(),
        },
        dotfiles: Vec::new(),
    };
    let file = folder.join(FILE);
    // Dotfiles that were chosen before stay chosen; their contents are read again. One that is no longer
    // there leaves the list. A full disk may have left the list empty.
    let mut gone = Vec::new();
    if fs::metadata(&file).is_ok_and(|data| data.len() > 0) {
        for dotfile in read(folder)?.dotfiles {
            if target(&home, &dotfile)?.exists() {
                state.dotfiles.push(dotfile);
            } else {
                gone.push(dotfile.target);
            }
        }
    }
    for name in dotfiles.iter().map(AsRef::as_ref) {
        let path = std::path::absolute(name).map_err(|error| format!("{name}: {error}"))?;
        let inside = path.strip_prefix(&home).map_err(|_| format!("{name} is not in {}", home.display()))?;
        let inside = inside.to_str().ok_or_else(|| format!("{name}: the name is not valid Unicode"))?;
        let dotfile = Dotfile { source: format!("dotfiles/{inside}"), target: format!("~/{inside}") };
        if !state.dotfiles.contains(&dotfile) {
            state.dotfiles.push(dotfile);
        }
    }
    state.check()?;
    for dotfile in &state.dotfiles {
        let contents = read_dotfile(&behind_link(&home, target(&home, dotfile)?)?)?;
        write(&folder.join(&dotfile.source), &contents)?;
    }
    let text = toml::to_string(&state).map_err(|error| error.to_string())?;
    write(&file, text.as_bytes())?;
    let gone =
        if gone.is_empty() { String::new() } else { format!("; no longer there: {}", gone.join(", ")) };
    Ok(format!(
        "{}: {} packages and {} dotfiles{gone}",
        file.display(),
        state.packages.install.len(),
        state.dotfiles.len()
    ))
}

pub fn diff(folder: &Path) -> Result<String, String> {
    Ok(changes_as_text(folder)?.unwrap_or("this computer has everything".to_string()))
}

/// What `apply` would do, or nothing if this computer has everything.
pub fn changes_as_text(folder: &Path) -> Result<Option<String>, String> {
    let changes = changes(folder, &read(folder)?)?;
    Ok((!changes.is_empty()).then(|| describe(&changes)))
}

/// The same for a window: what it is, how it is now, and how it will be. Also whether something is replaced.
pub fn changes_as_rows(folder: &Path) -> Result<(Vec<Row>, bool), String> {
    let changes = changes(folder, &read(folder)?)?;
    let zone = output("timedatectl", &["show", "-P", "Timezone"])?;
    Ok((rows(&changes, &zone), changes.iter().any(is_replaced)))
}

pub fn apply(folder: &Path, sure: bool) -> Result<String, String> {
    let changes = changes(folder, &read(folder)?)?;
    if changes.is_empty() {
        return Ok("this computer has everything".to_string());
    }
    println!("{}", describe(&changes));
    if !sure && !confirmed()? {
        return Err("nothing was changed".to_string());
    }
    let home = home()?;
    let stamp = output("date", &["+%Y-%m-%d-%H%M%S"])?;
    let replaced = home.join(".local/state/undora/replaced").join(stamp);
    let mut packages: &[String] = &[];
    for change in &changes {
        match change {
            // They come last: one that cannot be had here must not keep the rest away.
            Change::Install(missing) => packages = missing,
            Change::Timezone(zone) => as_root(&["timedatectl", "set-timezone", zone])?,
            Change::Dark(dark) => {
                let scheme = if *dark { "prefer-dark" } else { "prefer-light" };
                show("gsettings", &["set", INTERFACE, "color-scheme", scheme])?;
            }
            Change::Create(dotfile) | Change::Replace(dotfile) => {
                let target = target(&home, dotfile)?;
                if target.exists() {
                    write(&replaced.join(&dotfile.target[2..]), &read_any(&target)?)?;
                }
                write(&target, &read_source(folder, dotfile)?)?;
            }
        }
    }
    if changes.iter().any(is_of_desktop) {
        // Without a session there is no desktop, and the next one reads the files when it starts.
        let _ = output("plumora", &["read-again"]);
    }
    if !packages.is_empty() {
        install(packages, Word::MoveComputer.say(), &packages.join(", "))?;
    }
    Ok(if changes.iter().any(is_replaced) {
        format!("done; the files from before are in {}", replaced.display())
    } else {
        "done".to_string()
    })
}

/// Installs packages of apt. Without a terminal, windows ask for the password, and then say what is
/// being installed.
pub fn install(packages: &[String], title: &str, names: &str) -> Result<(), String> {
    if is_root() || std::io::stdin().is_terminal() {
        return install_here(packages);
    }
    let words: Vec<&str> =
        ["state", "install"].into_iter().chain(packages.iter().map(String::as_str)).collect();
    let done = dialog::wait_for_admin(title, &Word::Installing.with(names), &words)?;
    done.ok_or_else(|| "nothing was installed without the password".to_string())
}

/// The side of root of `install`.
pub fn install_checked(packages: &[&str]) -> Result<String, String> {
    need_root()?;
    let packages: Vec<String> = packages.iter().map(|name| name.to_string()).collect();
    check_packages(&packages)?;
    install_here(&packages)?;
    Ok(String::new())
}

/// Whether apt can get `$one`. A package from elsewhere has a name here at most.
const KNOWN: &str = "LC_ALL=C apt-cache policy \"$one\" | grep -q '^  Candidate: [^(]'";

/// Installs what this computer can get. If something is left, apt says at the end what that is.
/// The hook of apt makes a restore point.
fn install_here(packages: &[String]) -> Result<(), String> {
    // A new computer has no lists of packages yet. Both steps are one command, so that the
    // password is asked for once.
    // At a terminal a person can answer the questions of apt.
    let get = if std::io::stdin().is_terminal() { "apt-get -y" } else { apt::GET };
    let script = format!(
        "for kind in $1; do dpkg --add-architecture \"$kind\" || exit; done; shift; \
         {get} update || exit; all=\"$*\"; \
         for one; do shift; ! {KNOWN} || set -- \"$@\" \"$one\"; done; \
         [ $# -eq 0 ] || {get} install -- \"$@\" || exit; \
         [ \"$*\" = \"$all\" ] || exec {get} install -- $all"
    );
    let own = output("dpkg", &["--print-architecture"])?;
    let kinds = foreign(packages, &own).into_iter().collect::<Vec<_>>().join(" ");
    let mut words = vec!["sh", "-c", &script, "sh", &kinds];
    words.extend(packages.iter().map(String::as_str));
    as_root(&words)
}

/// The processors for which Debian has packages.
const KINDS: [&str; 9] =
    ["amd64", "arm64", "armel", "armhf", "i386", "mips64el", "ppc64el", "riscv64", "s390x"];

/// A name such as `wine32:i386` in its two parts; most have only one.
fn parts(name: &str) -> (&str, Option<&str>) {
    name.split_once(':').map_or((name, None), |(name, kind)| (name, Some(kind)))
}

/// The other processors whose packages are among these.
fn foreign<'a>(packages: &'a [String], own: &str) -> BTreeSet<&'a str> {
    packages.iter().filter_map(|name| parts(name).1).filter(|kind| *kind != own).collect()
}

/// Those that are not in the output of dpkg-query, which has lines such as `ii wine32:i386`.
fn missing(wanted: &[String], installed: &str) -> Vec<String> {
    // The second letter is the state; the first one says whether it may be updated.
    let there: BTreeSet<&str> =
        installed.lines().filter_map(|line| line.get(1..)?.strip_prefix("i ")).collect();
    let bare: BTreeSet<&str> = there.iter().map(|name| parts(name).0).collect();
    wanted
        .iter()
        .filter(|name| !there.contains(name.as_str()) && !bare.contains(name.as_str()))
        .cloned()
        .collect()
}

fn read(folder: &Path) -> Result<State, String> {
    let file = folder.join(FILE);
    let text = fs::read_to_string(&file).map_err(|error| format!("{}: {error}", file.display()))?;
    parse(&text).map_err(|error| format!("{}: {error}", file.display()))
}

fn parse(text: &str) -> Result<State, String> {
    let state: State = toml::from_str(text).map_err(|error| error.to_string())?;
    if state.version != 1 {
        return Err(format!("version {} is not known here; this Undora may be too old", state.version));
    }
    state.check()?;
    Ok(state)
}

fn check_packages(packages: &[String]) -> Result<(), String> {
    for package in packages {
        let (name, kind) = parts(package);
        if !is_package(name) || kind.is_some_and(|kind| !KINDS.contains(&kind)) {
            return Err(format!("{:?} is not a package", plain(package, 40)));
        }
    }
    Ok(())
}

impl State {
    /// The file may come from someone else: every word has to be what it seems.
    fn check(&self) -> Result<(), String> {
        check_packages(&self.packages.install)?;
        if let Some(zone) = &self.system.timezone {
            Action::from_json(&json!({ "action": "set_timezone", "timezone": zone }))?;
        }
        let mut targets = BTreeSet::new();
        for dotfile in &self.dotfiles {
            let target = dotfile.target.strip_prefix("~/").unwrap_or_default();
            // The second one would replace the copy of what was there before the first one.
            if !targets.insert(Path::new(target).components().collect::<PathBuf>()) {
                return Err(format!("{:?} is there twice", plain(&dotfile.target, 80)));
            }
            for (path, text) in [(&dotfile.source, dotfile.source.as_str()), (&dotfile.target, target)] {
                let ordinary = Path::new(text).components().all(|part| matches!(part, Component::Normal(_)));
                if text.is_empty() || !ordinary || plain(text, usize::MAX) != text {
                    return Err(format!("{:?} is not a place for a dotfile", plain(path, 80)));
                }
            }
            if is_secret(target) || is_secret(&dotfile.source) {
                return Err(format!("{} may hold a secret, which does not belong here", dotfile.target));
            }
        }
        Ok(())
    }
}

/// Files that programs use for keys and passwords.
fn is_secret(path: &str) -> bool {
    const FOLDERS: [&str; 7] = [".ssh", ".gnupg", ".aws", ".kube", ".docker", ".password-store", "keyrings"];
    const FILES: [&str; 6] = [".netrc", ".git-credentials", ".pgpass", ".env", ".npmrc", ".pypirc"];
    const WORDS: [&str; 6] = ["id_rsa", "id_ed25519", "id_ecdsa", "credential", "token", "secret"];
    let path = path.to_lowercase();
    path.split('/').any(|part| FOLDERS.contains(&part) || FILES.contains(&part))
        || WORDS.iter().any(|word| path.contains(word))
        || [".pem", ".key", ".kdbx"].iter().any(|end| path.ends_with(end))
}

fn changes(folder: &Path, state: &State) -> Result<Vec<Change>, String> {
    let mut changes = Vec::new();
    let installed = output("dpkg-query", &["-W", "-f", "${db:Status-Abbrev}${binary:Package}\\n"])?;
    let missing = missing(&state.packages.install, &installed);
    if !missing.is_empty() {
        changes.push(Change::Install(missing));
    }
    if let Some(zone) = &state.system.timezone
        && *zone != output("timedatectl", &["show", "-P", "Timezone"])?
    {
        changes.push(Change::Timezone(zone.clone()));
    }
    if let Some(dark) = state.system.dark
        && is_dark().is_some_and(|now| now != dark)
    {
        changes.push(Change::Dark(dark));
    }
    let home = home()?;
    for dotfile in &state.dotfiles {
        let target = target(&home, dotfile)?;
        let wanted = read_source(folder, dotfile)?;
        if !target.exists() {
            changes.push(Change::Create(dotfile.clone()));
        } else if read_any(&target)? != wanted {
            changes.push(Change::Replace(dotfile.clone()));
        }
    }
    Ok(changes)
}

fn is_dark() -> Option<bool> {
    output("gsettings", &["get", INTERFACE, "color-scheme"]).ok().map(|scheme| scheme.contains("dark"))
}

/// Whether the desktop has to know of it at once.
fn is_of_desktop(change: &Change) -> bool {
    match change {
        Change::Dark(_) => true,
        Change::Create(dotfile) | Change::Replace(dotfile) => {
            dotfile.target.starts_with("~/.config/plumora/")
        }
        Change::Install(_) | Change::Timezone(_) => false,
    }
}

fn is_replaced(change: &Change) -> bool {
    matches!(change, Change::Replace(_))
}

/// The picture, and what a person calls the settings in a file. For another one the place says the most.
fn name_of(target: &str) -> Option<(&'static str, Word)> {
    Some(match target.strip_prefix("~/.config/")? {
        "plumora/style" => ("palette", Word::Desktop),
        "plumora/bar" => ("bar", Word::Bar),
        "plumora/hands" => ("mouse", Word::Mouse),
        "plumora/animations" => ("windows-arranged", Word::Animations),
        "plumora/message-corner" | "plumora/message-time" | "plumora/message-programs" => {
            ("message", Word::Notifications)
        }
        "plumora/language" => ("language", Word::Language),
        "labwc/environment" => ("keyboard", Word::Keyboard),
        "plumora/shortcuts" | "labwc/rc.xml" => ("shortcuts", Word::Shortcuts),
        "foot/foot.ini" => ("terminal", Word::Terminal),
        "mimeapps.list" => ("program", Word::Apps),
        "gtk-3.0/bookmarks" => ("files", Word::Files),
        _ => return None,
    })
}

/// The end of a long path says the most, and a window would leave out just that.
fn end_of(path: &str) -> String {
    const LONGEST: usize = 28;
    let length = path.chars().count();
    if length <= LONGEST {
        return path.to_string();
    }
    format!("…{}", path.chars().skip(length + 1 - LONGEST).collect::<String>())
}

fn rows(changes: &[Change], zone: &str) -> Vec<Row> {
    let row = |icon: &str, name: &str, now: &str, after: &str| Row {
        now: now.to_string(),
        value: after.to_string(),
        ..Row::new("", icon, name)
    };
    let of_file = |dotfile: &Dotfile, now: Word| {
        let known = name_of(&dotfile.target).map(|(icon, name)| (icon, name.say()));
        let path = end_of(&dotfile.target);
        let (icon, name) = known.unwrap_or((page::drawing_of(&dotfile.target), &path));
        row(icon, name, now.say(), Word::FromFolder.say())
    };
    let switch = |on: bool| if on { Word::On } else { Word::Off }.say();
    let mut rows = Vec::new();
    for change in changes {
        match change {
            Change::Install(packages) => {
                rows.extend(packages.iter().map(|name| row("file-package", name, "–", Word::Install.say())));
            }
            Change::Timezone(new) => rows.push(row("clock", Word::TimeZone.say(), zone, new)),
            Change::Dark(dark) => {
                rows.push(row("display", Word::DarkMode.say(), switch(!dark), switch(*dark)))
            }
            Change::Create(dotfile) => rows.push(of_file(dotfile, Word::Usual)),
            Change::Replace(dotfile) => rows.push(of_file(dotfile, Word::YourOwn)),
        }
    }
    // The place and the time of messages are in two files.
    rows.dedup_by(|next, before| next.name == before.name);
    rows
}

fn describe(changes: &[Change]) -> String {
    let lines = changes.iter().map(|change| match change {
        Change::Install(packages) => format!("  install   {}", packages.join(" ")),
        Change::Timezone(zone) => format!("  time zone {zone}"),
        Change::Dark(dark) => format!("  look      {}", if *dark { "dark" } else { "light" }),
        Change::Create(dotfile) => format!("  create    {}", dotfile.target),
        Change::Replace(dotfile) => format!("  replace   {} (it differs; a copy is kept)", dotfile.target),
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// Where a dotfile goes. A link on the way must not lead out of the home folder.
fn target(home: &Path, dotfile: &Dotfile) -> Result<PathBuf, String> {
    let path = home.join(&dotfile.target[2..]);
    let real_home = home.canonicalize().map_err(|error| format!("{}: {error}", home.display()))?;
    // A link that leads to nothing would make a file there.
    if path.is_symlink() && !path.exists() {
        return Err(format!("{} is a link to something that is not there", dotfile.target));
    }
    let there = path.ancestors().find(|folder| folder.exists()).unwrap_or(home);
    let real = there.canonicalize().map_err(|error| format!("{}: {error}", there.display()))?;
    if real.starts_with(real_home) && !path.is_dir() {
        Ok(path)
    } else {
        Err(format!("{} is not a file in the home folder", dotfile.target))
    }
}

/// The file that a link of the person themselves leads to. Many keep their dotfiles in one folder.
fn behind_link(home: &Path, path: PathBuf) -> Result<PathBuf, String> {
    if !path.is_symlink() {
        return Ok(path);
    }
    let fail = |path: &Path, error: std::io::Error| format!("{}: {error}", path.display());
    let real = path.canonicalize().map_err(|error| fail(&path, error))?;
    let home = home.canonicalize().map_err(|error| fail(home, error))?;
    match real.strip_prefix(home) {
        Ok(inside) if !is_secret(&inside.to_string_lossy()) => Ok(real),
        _ => Err(format!("{} leads to a file that does not belong here", path.display())),
    }
}

/// A dotfile in the folder of a state. That folder can be of someone else: no link in it counts.
fn read_source(folder: &Path, dotfile: &Dotfile) -> Result<Vec<u8>, String> {
    let path = folder.join(&dotfile.source);
    let is_inside = folder.canonicalize().and_then(|real| Ok(path.canonicalize()?.starts_with(real)));
    match is_inside {
        Ok(true) => read_dotfile(&path),
        Ok(false) => Err(format!("{} leads out of the folder", path.display())),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

fn read_dotfile(path: &Path) -> Result<Vec<u8>, String> {
    let data = fs::symlink_metadata(path).map_err(|error| format!("{}: {error}", path.display()))?;
    if !data.is_file() || data.len() > LARGEST_DOTFILE {
        return Err(format!("{} is not a file of up to 1 MB", path.display()));
    }
    let contents = read_any(path)?;
    let marker = b"PRIVATE KEY-----";
    if contents.windows(marker.len()).any(|part| part == marker) {
        return Err(format!("{} holds a private key, which does not belong here", path.display()));
    }
    Ok(contents)
}

fn read_any(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| format!("{}: {error}", path.display()))
}

fn write(path: &Path, contents: &[u8]) -> Result<(), String> {
    let folder = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(folder)
        .and_then(|()| undora_shared::files::write_whole(path, contents))
        .map_err(|error| format!("{}: {error}", path.display()))
}

/// At a terminal, sudo asks for the password. Without one, `timedatectl` opens a window for it.
fn as_root(words: &[&str]) -> Result<(), String> {
    if is_root() || !std::io::stdin().is_terminal() {
        return show(words[0], &words[1..]);
    }
    show("sudo", words)
}

fn confirmed() -> Result<bool, String> {
    print!("Make these changes? [y/N] ");
    let _ = std::io::stdout().flush();
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer).map_err(|error| error.to_string())?;
    Ok(["y", "yes"].contains(&answer.trim().to_lowercase().as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_dotfile(source: &str, target: &str) -> Result<State, String> {
        parse(&format!("version = 1\n[[dotfiles]]\nsource = {source:?}\ntarget = {target:?}\n"))
    }

    #[test]
    fn a_state_survives_the_file() {
        let state = State {
            version: 1,
            packages: Packages { install: vec!["git".into()] },
            system: System { timezone: Some("Asia/Bangkok".into()), dark: Some(true) },
            dotfiles: vec![Dotfile { source: "dotfiles/.gitconfig".into(), target: "~/.gitconfig".into() }],
        };
        assert_eq!(parse(&toml::to_string(&state).unwrap()), Ok(state));
        assert!(parse("version = 1").is_ok());
    }

    #[test]
    fn a_light_look_is_written_down_too() {
        let look = |dark| State { version: 1, system: System { timezone: None, dark }, ..State::default() };
        assert!(toml::to_string(&look(Some(false))).unwrap().contains("dark = false"));
        assert!(!toml::to_string(&look(None)).unwrap().contains("dark"));
    }

    #[test]
    fn a_window_compares_what_is_now_with_what_will_be() {
        let dotfile = |target: &str| Dotfile { source: "dotfiles/a".into(), target: target.into() };
        let changes = [
            Change::Install(vec!["git".into(), "vlc".into()]),
            Change::Timezone("Asia/Bangkok".into()),
            Change::Dark(true),
            Change::Create(dotfile("~/.config/plumora/style")),
            Change::Replace(dotfile("~/.config/plumora/bar")),
            Change::Create(dotfile("~/.config/plumora/message-corner")),
            Change::Replace(dotfile("~/.config/plumora/message-time")),
            Change::Replace(dotfile("~/.bashrc")),
            Change::Replace(dotfile("~/.config/some-program/profiles/default.conf")),
        ];
        let folder = Word::FromFolder.say();
        let expected = [
            ["file-package", "git", "–", Word::Install.say()],
            ["file-package", "vlc", "–", Word::Install.say()],
            ["clock", Word::TimeZone.say(), "Etc/UTC", "Asia/Bangkok"],
            ["display", Word::DarkMode.say(), Word::Off.say(), Word::On.say()],
            ["palette", Word::Desktop.say(), Word::Usual.say(), folder],
            ["bar", Word::Bar.say(), Word::YourOwn.say(), folder],
            ["message", Word::Notifications.say(), Word::Usual.say(), folder],
            ["file-text", "~/.bashrc", Word::YourOwn.say(), folder],
            ["file-text", "…ogram/profiles/default.conf", Word::YourOwn.say(), folder],
        ];
        let rows = rows(&changes, "Etc/UTC");
        let seen = rows.iter().map(|row| [&*row.icon, &*row.name, &*row.now, &*row.value]);
        assert_eq!(seen.collect::<Vec<_>>(), expected);
    }

    #[test]
    fn the_desktop_hears_only_of_what_is_its_own() {
        let dotfile = |target: &str| Dotfile { source: "dotfiles/a".into(), target: target.into() };
        for own in [Change::Dark(false), Change::Replace(dotfile("~/.config/plumora/style"))] {
            assert!(is_of_desktop(&own), "{own:?}");
        }
        for other in [Change::Timezone("UTC".into()), Change::Create(dotfile("~/.bashrc"))] {
            assert!(!is_of_desktop(&other), "{other:?}");
        }
    }

    #[test]
    fn files_of_others_cannot_do_more_than_they_say() {
        assert!(parse("version = 2").is_err());
        assert!(parse("version = 1\nrun = \"id\"").is_err());
        assert!(parse("version = 1\n[packages]\ninstall = [\"vim-\"]").is_err());
        assert!(parse("version = 1\n[packages]\ninstall = [\"-oDpkg::Pre-Invoke=id\"]").is_err());
        assert!(with_dotfile("dotfiles/a", "~/.config/a").is_ok());
        for target in ["/etc/passwd", "~/../a", "~/", "~", "a", "~//etc/passwd", "~/a\u{1b}[2J"] {
            assert!(with_dotfile("dotfiles/a", target).is_err(), "{target}");
        }
        let twice = |one: &str, other: &str| {
            let file = |target: &str| format!("[[dotfiles]]\nsource = \"a\"\ntarget = {target:?}\n");
            parse(&format!("version = 1\n{}{}", file(one), file(other)))
        };
        assert!(twice("~/.bashrc", "~/.profile").is_ok());
        assert!(twice("~/.bashrc", "~/.bashrc").is_err() && twice("~/a/b", "~/a//./b").is_err());
        for source in ["/etc/passwd", "../a", ""] {
            assert!(with_dotfile(source, "~/a").is_err(), "{source}");
        }
    }

    #[test]
    fn secrets_stay_at_home() {
        for path in [".ssh/config", ".config/gh/Token", ".netrc", "a/server.pem", ".local/share/keyrings/x"] {
            assert!(with_dotfile("dotfiles/a", &format!("~/{path}")).is_err(), "{path}");
        }
        for path in [".bashrc", ".config/foot/foot.ini", ".gitconfig"] {
            assert!(with_dotfile("dotfiles/a", &format!("~/{path}")).is_ok(), "{path}");
        }
    }

    #[test]
    fn packages_for_another_processor_are_known() {
        let state = |name: &str| parse(&format!("version = 1\n[packages]\ninstall = [{name:?}]"));
        assert!(state("wine32:i386").is_ok() && state("git").is_ok());
        for wrong in ["wine32:", "wine32:pdp11", ":i386", "vim-:i386", "a:i386:i386", "-o:i386"] {
            assert!(state(wrong).is_err(), "{wrong}");
        }
        let names = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
        let there = "ii git\nii libc6:amd64\nii libc6:i386\nhi vim\nrc wine32:i386\n";
        assert_eq!(missing(&names(&["git", "libc6:i386", "libc6", "vim"]), there), names(&[]));
        assert_eq!(missing(&names(&["wine32:i386", "git"]), there), ["wine32:i386"]);
        assert_eq!(missing(&names(&["wine32:i386"]), "ii wine32:i386"), names(&[]));
        let wanted = names(&["wine32:i386", "git:amd64", "zlib:i386", "vim"]);
        assert_eq!(foreign(&wanted, "amd64").into_iter().collect::<Vec<_>>(), ["i386"]);
    }

    #[test]
    fn a_dotfile_can_be_a_link_in_the_home_folder() {
        let folder = std::env::temp_dir().join(format!("undora-link-{}", std::process::id()));
        let home = folder.join("home");
        fs::create_dir_all(home.join("dots")).unwrap();
        fs::create_dir_all(home.join(".ssh")).unwrap();
        for file in ["home/dots/bashrc", "home/.ssh/config", "outside"] {
            fs::write(folder.join(file), file).unwrap();
        }
        let link = |to: &str, name: &str| {
            std::os::unix::fs::symlink(folder.join(to), home.join(name)).unwrap();
            home.join(name)
        };
        let real = behind_link(&home, link("home/dots/bashrc", ".bashrc")).unwrap();
        assert_eq!(read_dotfile(&real), Ok(b"home/dots/bashrc".to_vec()));
        assert!(behind_link(&home, link("home/.ssh/config", "a")).is_err());
        assert!(behind_link(&home, link("outside", "b")).is_err());
        // For a state of others: neither into the home folder of somebody, nor out of it.
        let dotfile = |name: &str| Dotfile { source: name.into(), target: format!("~/{name}") };
        link("not-there", "c");
        assert!(target(&home, &dotfile("c")).is_err());
        assert!(read_source(&home.join("dots"), &dotfile("bashrc")).is_ok());
        std::os::unix::fs::symlink(home.join(".ssh"), home.join("dots/deep")).unwrap();
        assert!(read_source(&home.join("dots"), &dotfile("deep/config")).is_err());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_link_does_not_lead_out_of_the_home_folder() {
        let folder = std::env::temp_dir().join(format!("undora-state-{}", std::process::id()));
        let home = folder.join("home");
        fs::create_dir_all(&home).unwrap();
        std::os::unix::fs::symlink("/etc", home.join("out")).unwrap();
        let dotfile = |target: &str| Dotfile { source: "a".into(), target: target.into() };
        assert!(target(&home, &dotfile("~/out/passwd")).is_err());
        assert!(target(&home, &dotfile("~/new/file")).is_ok());
        fs::remove_dir_all(folder).unwrap();
    }
}
