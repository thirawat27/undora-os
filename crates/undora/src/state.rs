//! The portable state: one folder with `undora.toml` and the dotfiles, from which another
//! computer gets the same programs and settings.
//!
//! The file describes and never commands: it has no place for a script, because people
//! also use the files of others.

use crate::requests::{Action, plain};
use crate::run::{output, show};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeSet;
use std::fs;
use std::io::{IsTerminal, Write};
use std::path::{Component, Path, PathBuf};

const FILE: &str = "undora.toml";
/// The packages that every Undora has; the image writes this list.
const BASE: &str = "/usr/share/undora/base-packages";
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
        system: System { timezone: Some(output("timedatectl", &["show", "-P", "Timezone"])?) },
        dotfiles: Vec::new(),
    };
    let file = folder.join(FILE);
    if file.exists() {
        // Dotfiles that were chosen before stay chosen; their contents are read again.
        state.dotfiles = read(folder)?.dotfiles;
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
        let contents = read_dotfile(&target(&home, dotfile)?)?;
        write(&folder.join(&dotfile.source), &contents)?;
    }
    let text = toml::to_string(&state).map_err(|error| error.to_string())?;
    write(&file, text.as_bytes())?;
    Ok(format!(
        "{}: {} packages and {} dotfiles",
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
    for change in &changes {
        match change {
            Change::Install(packages) => {
                install(packages)?;
            }
            Change::Timezone(zone) => as_root(&["timedatectl", "set-timezone", zone])?,
            Change::Create(dotfile) | Change::Replace(dotfile) => {
                let target = target(&home, dotfile)?;
                if target.exists() {
                    write(&replaced.join(&dotfile.target[2..]), &read_any(&target)?)?;
                }
                write(&target, &read_dotfile(&folder.join(&dotfile.source))?)?;
            }
        }
    }
    let kept = changes.iter().any(|change| matches!(change, Change::Replace(_)));
    Ok(if kept {
        format!("done; the files from before are in {}", replaced.display())
    } else {
        "done".to_string()
    })
}

/// Installs packages of apt, whose hook makes a restore point.
pub fn install(packages: &[String]) -> Result<(), String> {
    // A new computer has no lists of packages yet. Both steps are one command, so that the
    // password is asked for once.
    const BOTH: &str = "apt-get -q update && exec apt-get install -y -- \"$@\"";
    let mut words = vec!["sh", "-c", BOTH, "sh"];
    words.extend(packages.iter().map(String::as_str));
    as_root(&words)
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

impl State {
    /// The file may come from someone else: every word has to be what it seems.
    fn check(&self) -> Result<(), String> {
        for packages in self.packages.install.chunks(50) {
            Action::from_json(&json!({ "action": "install", "packages": packages }))?;
        }
        if let Some(zone) = &self.system.timezone {
            Action::from_json(&json!({ "action": "set_timezone", "timezone": zone }))?;
        }
        for dotfile in &self.dotfiles {
            let target = dotfile.target.strip_prefix("~/").unwrap_or_default();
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
    let installed: BTreeSet<&str> = installed
        .lines()
        .filter_map(|line| line.strip_prefix("ii "))
        .map(|name| name.split(':').next().unwrap_or(name))
        .collect();
    let missing: Vec<String> =
        state.packages.install.iter().filter(|name| !installed.contains(name.as_str())).cloned().collect();
    if !missing.is_empty() {
        changes.push(Change::Install(missing));
    }
    if let Some(zone) = &state.system.timezone
        && *zone != output("timedatectl", &["show", "-P", "Timezone"])?
    {
        changes.push(Change::Timezone(zone.clone()));
    }
    let home = home()?;
    for dotfile in &state.dotfiles {
        let target = target(&home, dotfile)?;
        let wanted = read_dotfile(&folder.join(&dotfile.source))?;
        if !target.exists() {
            changes.push(Change::Create(dotfile.clone()));
        } else if read_any(&target)? != wanted {
            changes.push(Change::Replace(dotfile.clone()));
        }
    }
    Ok(changes)
}

fn describe(changes: &[Change]) -> String {
    let lines = changes.iter().map(|change| match change {
        Change::Install(packages) => format!("  install   {}", packages.join(" ")),
        Change::Timezone(zone) => format!("  time zone {zone}"),
        Change::Create(dotfile) => format!("  create    {}", dotfile.target),
        Change::Replace(dotfile) => format!("  replace   {} (it differs; a copy is kept)", dotfile.target),
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// Where a dotfile goes. A link on the way must not lead out of the home folder.
fn target(home: &Path, dotfile: &Dotfile) -> Result<PathBuf, String> {
    let path = home.join(&dotfile.target[2..]);
    let real_home = home.canonicalize().map_err(|error| format!("{}: {error}", home.display()))?;
    let there = path.ancestors().find(|folder| folder.exists()).unwrap_or(home);
    let real = there.canonicalize().map_err(|error| format!("{}: {error}", there.display()))?;
    if real.starts_with(real_home) && !path.is_dir() {
        Ok(path)
    } else {
        Err(format!("{} is not a file in the home folder", dotfile.target))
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
        .and_then(|()| fs::write(path, contents))
        .map_err(|error| format!("{}: {error}", path.display()))
}

fn as_root(words: &[&str]) -> Result<(), String> {
    if output("id", &["-u"])? == "0" {
        return show(words[0], &words[1..]);
    }
    // Without a terminal, sudo cannot ask for the password; pkexec opens a window.
    show(if std::io::stdin().is_terminal() { "sudo" } else { "pkexec" }, words)
}

fn confirmed() -> Result<bool, String> {
    print!("Make these changes? [y/N] ");
    let _ = std::io::stdout().flush();
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer).map_err(|error| error.to_string())?;
    Ok(["y", "yes"].contains(&answer.trim().to_lowercase().as_str()))
}

fn home() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|home| home.is_absolute())
        .ok_or("HOME is not set".to_string())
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
            system: System { timezone: Some("Asia/Bangkok".into()) },
            dotfiles: vec![Dotfile { source: "dotfiles/.gitconfig".into(), target: "~/.gitconfig".into() }],
        };
        assert_eq!(parse(&toml::to_string(&state).unwrap()), Ok(state));
        assert!(parse("version = 1").is_ok());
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
