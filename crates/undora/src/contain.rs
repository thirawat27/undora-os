//! Starts a program in a closed room, which Bubblewrap builds from the namespaces of the kernel. It
//! sees the system, but not the files of the person, the other programs or the network.
//!
//! Its windows come through a door of their own, behind which the compositor gives nothing but windows:
//! other programs may take pictures of the screen and type for the person. A program that is made to
//! break out still has the kernel and the graphics card to try.

use crate::run;
use std::ffi::{OsStr, OsString};
use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

/// Where programs are, outside and in the room.
const PROGRAMS: [&str; 4] = ["/usr/local/bin", "/usr/bin", "/usr/local/games", "/usr/games"];
/// The runtime folder in the room, with nothing but the sockets of the windows and the sound.
const RUNTIME: &str = "/run/room";
/// The only variables that go along: the language and the look. Others can hold secrets.
const GIVEN: [&str; 13] = [
    "LANG",
    "LANGUAGE",
    "LC_ALL",
    "TZ",
    "TERM",
    "COLORTERM",
    "XCURSOR_THEME",
    "XCURSOR_SIZE",
    "XDG_CONFIG_DIRS",
    "MOZ_ENABLE_WAYLAND",
    "QT_QPA_PLATFORM",
    "QT_QPA_PLATFORMTHEME",
    "ADW_DISABLE_PORTAL",
];
/// Folders of the system. Who may write there, or talk to what is there, leaves the room.
const SYSTEM: [&str; 16] = [
    "/bin",
    "/boot",
    "/dev",
    "/efi",
    "/etc",
    "/lib",
    "/lib64",
    "/opt",
    "/proc",
    "/root",
    "/run",
    "/sbin",
    "/.snapshots",
    "/sys",
    "/usr",
    "/var",
];

/// What the person has asked for.
#[derive(Debug, PartialEq)]
struct Order<'a> {
    net: bool,
    folder: Option<&'a str>,
    program: &'a str,
    arguments: &'a [&'a str],
}

/// Everything that the room is built from. The paths are the real ones, without links.
struct Room<'a> {
    home: PathBuf,
    /// The sockets of the windows and of PipeWire.
    wayland: Option<PathBuf>,
    sound: Option<PathBuf>,
    /// Where the network finds the addresses of names.
    names: PathBuf,
    variables: Vec<(&'static str, OsString)>,
    net: bool,
    folder: Option<PathBuf>,
    program: PathBuf,
    arguments: &'a [&'a str],
}

/// Runs the program and ends as it does.
pub fn start(words: &[&str]) -> Result<String, String> {
    let order = read(words)?;
    if run::is_root() {
        return Err("a room for root would not be closed; start it without sudo".to_string());
    }
    run::need("bwrap", "bubblewrap")?;
    let home = real(&run::home()?)?;
    let folder = order.folder.map(|folder| own_folder(folder, &home)).transpose()?;
    let program = find(order.program, folder.as_deref())?;
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    let socket = |name: OsString| Some(runtime.as_ref()?.join(name)).filter(|socket| socket.exists());
    let has_windows = std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty());
    let door = runtime.as_deref().filter(|_| has_windows).map(open_door).transpose()?;
    let room = Room {
        home,
        wayland: door.as_ref().map(|(_, socket)| socket.clone()),
        sound: socket("pipewire-0".into()),
        names: real(Path::new("/etc/resolv.conf")).unwrap_or_default(),
        variables: GIVEN.iter().filter_map(|name| Some((*name, std::env::var_os(name)?))).collect(),
        net: order.net,
        folder,
        program,
        arguments: order.arguments,
    };
    // This program waits: the room ends with the one that has opened it.
    let status = Command::new("bwrap")
        .args(build(&room))
        .status()
        .map_err(|error| format!("cannot run bwrap: {error}"));
    if let Some((mut door, _)) = door {
        drop(door.stdin.take());
        _ = door.wait();
    }
    let status = status?;
    std::process::exit(status.code().unwrap_or(1))
}

/// Lets the desktop open the door to the windows, which it keeps open as long as this program holds its
/// input. Without a door there is no room: the usual socket would show it the whole screen.
fn open_door(runtime: &Path) -> Result<(Child, PathBuf), String> {
    let path = runtime.join(format!("undora-room-{}", std::process::id()));
    let mut order = Command::new("undora-desktop");
    let order = order.arg("door").arg(&path).stdin(Stdio::piped()).stdout(Stdio::piped());
    let mut door = order.spawn().map_err(|error| format!("cannot run undora-desktop: {error}"))?;
    let mut answer = String::new();
    let said = door.stdout.take().map(|said| BufReader::new(said).read_line(&mut answer));
    if said.is_some_and(|said| said.is_ok()) && answer == "open\n" {
        return Ok((door, path));
    }
    _ = door.wait();
    Err("this desktop cannot keep a program away from the screen, so nothing was started".to_string())
}

/// Our own options stand before the program; all that follows belongs to it.
fn read<'a>(words: &'a [&'a str]) -> Result<Order<'a>, String> {
    let (mut net, mut folder, mut rest) = (false, None, words);
    loop {
        match rest {
            ["--net", after @ ..] => {
                net = true;
                rest = after;
            }
            ["--folder", ..] if folder.is_some() => return Err("only one folder can be open".to_string()),
            ["--folder", path, after @ ..] => {
                folder = Some(*path);
                rest = after;
            }
            ["--", program, arguments @ ..] => return Ok(Order { net, folder, program, arguments }),
            [option, ..] if option.starts_with('-') => {
                return Err(format!("{option}: the options are --net and --folder <path>, then the program"));
            }
            [program, arguments @ ..] if !program.is_empty() => {
                return Ok(Order { net, folder, program, arguments });
            }
            _ => return Err("which program? Such as: undora contain --net firefox".to_string()),
        }
    }
}

fn real(path: &Path) -> Result<PathBuf, String> {
    path.canonicalize().map_err(|error| format!("{}: {error}", path.display()))
}

/// The one folder that the program may write to.
fn own_folder(name: &str, home: &Path) -> Result<PathBuf, String> {
    let folder = real(Path::new(name))?;
    if !folder.is_dir() {
        return Err(format!("{} is not a folder", folder.display()));
    }
    check_folder(&folder, home)?;
    Ok(folder)
}

/// Refuses a folder through which the program would reach more than what is in it. Both are real
/// paths, so no link leads around this.
fn check_folder(folder: &Path, home: &Path) -> Result<(), String> {
    let refuse = |why: &str| Err(format!("{} {why}; choose a folder with files of yours", folder.display()));
    if home.starts_with(folder) {
        return refuse("holds your whole home folder");
    }
    if let Ok(inside) = folder.strip_prefix(home) {
        // What is written there is started or read later on, outside of the room.
        let is_hidden = inside.as_os_str().as_encoded_bytes().starts_with(b".");
        return if is_hidden { refuse("belongs to the settings of your programs") } else { Ok(()) };
    }
    // Such as /srv, or /media with all disks: the root, and one name below it.
    if SYSTEM.iter().any(|system| folder.starts_with(system)) || folder.components().count() <= 2 {
        return refuse("belongs to the system");
    }
    Ok(())
}

/// The full path of a program, which never looks like an option.
fn find(name: &str, folder: Option<&Path>) -> Result<PathBuf, String> {
    let is_program =
        |path: &PathBuf| path.metadata().is_ok_and(|it| it.is_file() && it.permissions().mode() & 0o111 != 0);
    let place = if name.contains('/') {
        let path = std::path::absolute(name).map_err(|error| format!("{name}: {error}"))?;
        let (Some(parent), Some(file)) = (path.parent(), path.file_name()) else {
            return Err(format!("{name} is not a program"));
        };
        Some(real(parent)?.join(file))
    } else {
        PROGRAMS.iter().map(|place| Path::new(place).join(name)).find(is_program)
    };
    let place = place.ok_or_else(|| format!("there is no program {name}"))?;
    if !is_program(&place) {
        return Err(format!("{} is not a program", place.display()));
    }
    // The room has nothing else, so the program would not be found there.
    let is_there = |path: &Path| path.starts_with("/usr") || folder.is_some_and(|it| path.starts_with(it));
    if !is_there(&place) || !is_there(&real(&place)?) {
        return Err(format!("{} is outside of the room; open its folder with --folder", place.display()));
    }
    Ok(place)
}

/// The words for Bubblewrap. It follows them one after the other, and later ones lie over earlier ones.
fn build(room: &Room) -> Vec<OsString> {
    let mut all: Vec<OsString> = Vec::new();
    let mut add = |words: &[&dyn AsRef<OsStr>]| all.extend(words.iter().map(|word| word.as_ref().into()));

    add(&[&"--unshare-all", &"--new-session", &"--die-with-parent"]);
    if room.net {
        add(&[&"--share-net"]);
    }
    add(&[&"--clearenv"]);
    for (name, value) in &room.variables {
        add(&[&"--setenv", name, value]);
    }
    add(&[&"--setenv", &"PATH", &PROGRAMS.join(":")]);
    add(&[&"--setenv", &"HOME", &room.home]);
    add(&[&"--setenv", &"XDG_RUNTIME_DIR", &RUNTIME]);

    // The system, which nobody can change from here.
    for folder in ["/usr", "/etc"] {
        add(&[&"--ro-bind", &folder, &folder]);
    }
    for name in ["bin", "sbin", "lib", "lib64"] {
        add(&[&"--symlink", &format!("usr/{name}"), &format!("/{name}")]);
    }
    add(&[&"--proc", &"/proc", &"--dev", &"/dev"]);
    // The graphics card, and where its driver looks for what card it is.
    add(&[&"--dev-bind-try", &"/dev/dri", &"/dev/dri"]);
    for folder in ["/sys/dev/char", "/sys/devices", "/sys/bus/pci", "/sys/class/drm", "/var/cache/fontconfig"]
    {
        add(&[&"--ro-bind-try", &folder, &folder]);
    }
    if room.net && room.names.starts_with("/run") {
        add(&[&"--ro-bind", &room.names, &room.names]);
    }

    // Empty, and gone with the program.
    add(&[&"--tmpfs", &"/tmp", &"--perms", &"0700", &"--tmpfs", &room.home]);
    add(&[&"--perms", &"0700", &"--dir", &RUNTIME]);
    if let Some(socket) = &room.wayland {
        add(&[&"--ro-bind", socket, &format!("{RUNTIME}/wayland-0")]);
        add(&[&"--setenv", &"WAYLAND_DISPLAY", &"wayland-0", &"--setenv", &"XDG_SESSION_TYPE", &"wayland"]);
    }
    if let Some(socket) = &room.sound {
        add(&[&"--ro-bind", socket, &format!("{RUNTIME}/pipewire-0")]);
    }
    if let Some(folder) = &room.folder {
        add(&[&"--bind", folder, folder]);
    }
    add(&[&"--chdir", room.folder.as_ref().unwrap_or(&room.home)]);
    add(&[&"--", &room.program]);
    all.extend(room.arguments.iter().map(OsString::from));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room<'a>() -> Room<'a> {
        Room {
            home: "/home/mali".into(),
            wayland: Some("/run/user/1000/wayland-1".into()),
            sound: Some("/run/user/1000/pipewire-0".into()),
            names: "/run/systemd/resolve/stub-resolv.conf".into(),
            variables: vec![("LANG", "th_TH.UTF-8".into())],
            net: false,
            folder: None,
            program: "/usr/bin/foot".into(),
            arguments: &[],
        }
    }

    fn line(room: &Room) -> String {
        let words: Vec<_> = build(room).iter().map(|word| word.to_string_lossy().into_owned()).collect();
        format!(" {} ", words.join(" "))
    }

    #[test]
    fn a_room_is_closed_at_first() {
        let line = line(&room());
        for part in [
            " --unshare-all ",
            " --new-session ",
            " --die-with-parent ",
            " --clearenv --setenv LANG th_TH.UTF-8 ",
            " --ro-bind /usr /usr ",
            " --ro-bind /etc /etc ",
            " --tmpfs /tmp ",
            " --perms 0700 --tmpfs /home/mali ",
            " --ro-bind /run/user/1000/wayland-1 /run/room/wayland-0 ",
            " --chdir /home/mali -- /usr/bin/foot ",
        ] {
            assert!(line.contains(part), "{part} is not in {line}");
        }
        // Neither the network, nor a place to write to, nor the bus of the session.
        for part in ["--share-net", "resolv.conf", " --bind", "bus ", "/pulse", " /run/user/1000 ", " / "] {
            assert!(!line.contains(part), "{part} is in {line}");
        }
        assert!(!GIVEN.contains(&"DBUS_SESSION_BUS_ADDRESS") && !GIVEN.contains(&"DISPLAY"));
    }

    #[test]
    fn the_network_comes_only_when_asked_for() {
        let line = line(&Room { net: true, ..room() });
        // It takes back a part of the words before it.
        assert!(line.find(" --unshare-all ").unwrap() < line.find(" --share-net ").unwrap());
        let names = "/run/systemd/resolve/stub-resolv.conf";
        assert!(line.contains(&format!(" --ro-bind {names} {names} ")));
        // The folder /etc is there already.
        let own = Room { net: true, names: "/etc/resolv.conf".into(), ..room() };
        assert!(!self::line(&own).contains("resolv.conf"));
    }

    #[test]
    fn the_open_folder_lies_over_the_empty_home() {
        let line = line(&Room { folder: Some("/home/mali/งาน ก".into()), ..room() });
        let bind = line.find(" --bind /home/mali/งาน ก /home/mali/งาน ก ").unwrap();
        assert!(line.find(" --tmpfs /home/mali ").unwrap() < bind);
        assert_eq!(line.matches(" --bind ").count(), 1);
        assert!(line.contains(" --chdir /home/mali/งาน ก -- "));
    }

    #[test]
    fn a_room_without_windows_has_no_socket() {
        let line = line(&Room { wayland: None, sound: None, ..room() });
        assert!(!line.contains("wayland") && !line.contains("pipewire"));
    }

    #[test]
    fn options_belong_to_who_they_stand_behind() {
        let order = |net, folder, program, arguments| Ok(Order { net, folder, program, arguments });
        assert_eq!(read(&["foot"]), order(false, None, "foot", &[]));
        assert_eq!(
            read(&["--net", "--folder", "-x", "foot", "--net", "--", "-e"]),
            order(true, Some("-x"), "foot", &["--net", "--", "-e"])
        );
        assert_eq!(read(&["--", "--foot", "-e"]), order(false, None, "--foot", &["-e"]));
        for wrong in [
            &[][..],
            &[""],
            &["--"],
            &["--net"],
            &["--folder"],
            &["--folder", "a"],
            &["--folder", "a", "--folder", "b", "foot"],
            &["--share-net", "foot"],
            &["-foot"],
        ] {
            assert!(read(wrong).is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn a_name_with_a_dash_is_no_option_of_bubblewrap() {
        let folder = std::env::temp_dir().join(format!("undora-contain-{}", std::process::id()));
        let program = folder.join("--share-net");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(&program, "").unwrap();
        let (folder, name) = (folder.canonicalize().unwrap(), program.to_str().unwrap());
        assert!(find(name, Some(&folder)).unwrap_err().contains("is not a program"));
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(find(name, Some(&folder)), Ok(folder.join("--share-net")));
        // The same one is not there when its folder is closed.
        assert!(find(name, None).unwrap_err().contains("outside"));
        std::fs::remove_dir_all(&folder).unwrap();
        let words = build(&Room { program: "/usr/bin/a".into(), arguments: &["--bind", "/", "/"], ..room() });
        assert_eq!(words[words.len() - 5..], ["--", "/usr/bin/a", "--bind", "/", "/"]);
    }

    #[test]
    fn a_missing_program_is_told_before_the_room_is_built() {
        assert_eq!(find("no-such-program", None), Err("there is no program no-such-program".to_string()));
        assert!(find("/usr/bin/no-such-program", None).is_err());
        assert!(find("/no-such-folder/a", None).is_err() && find("/", None).is_err());
        assert!(find("..", None).is_err() && find("/usr/bin", None).is_err());
        assert_eq!(find("sh", None), Ok("/usr/bin/sh".into()));
        assert_eq!(find("/bin/sh", None), Ok("/usr/bin/sh".into()));
    }

    #[test]
    fn a_folder_that_opens_more_is_refused() {
        let check = |folder: &str| check_folder(Path::new(folder), Path::new("/home/mali"));
        for folder in [
            "/",
            "/home",
            "/home/mali",
            "/home/mali/.config",
            "/home/mali/.local/share",
            "/etc",
            "/etc/xdg",
            "/usr/local",
            "/run/user/1000",
            "/var/lib",
            "/.snapshots/home",
            "/media",
            "/tmp",
        ] {
            assert!(check(folder).is_err(), "{folder}");
        }
        for folder in ["/home/mali/Work", "/home/mali/a/.git", "/home/mali-2", "/media/mali/USB", "/tmp/a"] {
            assert_eq!(check(folder), Ok(()), "{folder}");
        }
        let home = Path::new("/home/mali");
        assert!(own_folder("/no-such-folder", home).is_err() && own_folder("/etc/passwd", home).is_err());
        // The names that lead there by another way.
        assert!(own_folder("/tmp/../etc", home).is_err() && own_folder("/bin", home).is_err());
    }
}
