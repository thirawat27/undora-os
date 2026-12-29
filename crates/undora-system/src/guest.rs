//! A guest: anyone may log in without a password, and nothing of it is left after the logout.
//!
//! The home folder is not in /home and is a subvolume of its own, so neither the earlier versions
//! of files nor a restore point keeps what a guest has written.

use crate::run::{give, need_root, output};
use serde_json::Value;
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;

pub const NAME: &str = "undora-guest";
/// The last number for people: programs that look for a free one go on from 1000 as before.
const NUMBER: &str = "60000";
const HOME: &str = "/var/lib/undora/guest";
/// The earlier versions of the files of all people.
const COPIES: &str = "/.snapshots/home";
/// Where the system keeps what the programs of each person said, and what was in their memory at a crash.
/// A person may read their own, and all guests have one number.
const RECORDS: [&str; 2] = ["/var/log/journal", "/var/lib/systemd/coredump"];
/// Where everybody may write.
const OPEN: [&str; 5] = ["/tmp", "/var/tmp", "/dev/shm", "/dev/mqueue", "/run/lock"];

/// Deletes a subvolume with all in it. Its owner can make each of them read-only, which nothing else gets past.
const DELETE: &str = "find \"$1\" -type d -inum 256 -print0 | xargs -0r -I@ btrfs property set -f @ ro false; \
                      btrfs subvolume delete --recursive -- \"$1\"";

pub fn is_on() -> bool {
    output("id", &["-u", NAME]).is_ok()
}

pub fn turn(on: bool) -> Result<String, String> {
    need_root()?;
    if !on {
        if is_on() {
            clean()?;
            output("userdel", &[NAME])?;
            hide_copies(false)?;
        }
        return Ok("guests cannot log in".to_string());
    }
    if !is_on() {
        let open = open_homes(Path::new("/home"));
        if !open.is_empty() {
            return Err(format!(
                "a guest could read {}; close it first: sudo chmod o-rwx {}",
                open.join(" "),
                open.join(" ")
            ));
        }
        let words = ["--uid", NUMBER, "--home-dir", HOME, "--no-create-home", "--shell", "/bin/bash"];
        output("useradd", &[&words[..], &["--comment", "Guest", NAME]].concat())?;
        if let Err(error) = output("passwd", &["--delete", NAME]) {
            let _ = output("userdel", &[NAME]);
            return Err(error);
        }
    }
    hide_copies(true)?;
    Ok("anyone can log in as a guest; the files of a guest are deleted at the logout".to_string())
}

/// The home folders that others may look into.
fn open_homes(folder: &Path) -> Vec<String> {
    let homes = fs::read_dir(folder).into_iter().flatten().flatten();
    let open =
        homes.filter(|home| home.metadata().is_ok_and(|data| data.is_dir() && data.mode() & 0o007 != 0));
    open.map(|home| home.path().display().to_string()).collect()
}

/// A home folder that is closed now can have been open when a version of it was kept, and that one
/// cannot be changed. So the guest does not get there: its group has less than all others.
fn hide_copies(hide: bool) -> Result<(), String> {
    let copies = Path::new(COPIES);
    if copies.parent().is_none_or(|folder| !folder.exists()) {
        return Ok(());
    }
    let fail = |error| format!("{COPIES}: {error}");
    fs::create_dir_all(copies).map_err(fail)?;
    output("chgrp", &[if hide { NAME } else { "root" }, COPIES])?;
    fs::set_permissions(copies, fs::Permissions::from_mode(if hide { 0o705 } else { 0o755 })).map_err(fail)
}

/// Before the session of a guest: an empty home folder, whatever happened to the last one.
pub fn prepare() -> Result<String, String> {
    clean()?;
    hide_copies(true)?;
    fs::create_dir_all("/var/lib/undora").map_err(|error| format!("/var/lib/undora: {error}"))?;
    if output("btrfs", &["subvolume", "create", HOME]).is_err() {
        fs::create_dir(HOME).map_err(|error| format!("{HOME}: {error}"))?;
    }
    output("cp", &["-rT", "--", "/etc/skel", HOME])?;
    output("chown", &["-R", "--no-dereference", &format!("{NAME}:{NAME}"), HOME])?;
    fs::set_permissions(HOME, fs::Permissions::from_mode(0o700))
        .map_err(|error| format!("{HOME}: {error}"))?;
    Ok(String::new())
}

/// After it: ends what still runs and deletes what the guest has left anywhere.
pub fn clean() -> Result<String, String> {
    // It fails when nothing runs, which is the usual case.
    let _ = output("pkill", &["-KILL", "-U", NUMBER]);
    let all = output("findmnt", &["--json", "--list", "--output", "TARGET,OPTIONS"]).unwrap_or_default();
    for place in mounts(&all, NUMBER) {
        let _ = output("umount", &["--lazy", "--", &place]);
    }
    // A guest may make subvolumes in the home folder, and one that holds others is not deleted alone.
    let home = if Path::new(HOME).exists() && output("sh", &["-c", DELETE, "sh", HOME]).is_err() {
        output("rm", &["-rf", "--one-file-system", "--", HOME]).map(|_| ())
    } else {
        Ok(())
    };
    // Whatever is left in one place, the others are empty for the next guest.
    let open = sweep(&OPEN, NUMBER);
    home.and(open).and(forget(&RECORDS, NUMBER)).map(|()| String::new())
}

/// The file systems that this person has mounted, the innermost first. The program behind one is gone, but
/// the folder cannot be deleted before it is taken away.
fn mounts(all: &str, number: &str) -> Vec<String> {
    let all: Value = serde_json::from_str(all).unwrap_or_default();
    let own = format!("user_id={number}");
    let places = all["filesystems"].as_array().into_iter().flatten().rev();
    let places = places.filter(|place| {
        place["options"].as_str().is_some_and(|options| options.split(',').any(|option| option == own))
    });
    places.filter_map(|place| place["target"].as_str().map(str::to_string)).collect()
}

/// Deletes what the system has kept about one person: `user-60000.journal` with the older
/// `user-60000@….journal`, and `core.program.60000.….zst`.
fn forget(places: &[&str], number: &str) -> Result<(), String> {
    let there: Vec<&str> = places.iter().copied().filter(|place| Path::new(place).exists()).collect();
    if there.is_empty() {
        return Ok(());
    }
    // After the person comes the number of the start, and then that of the process, which can be the same.
    let names =
        format!(".*/(user-{number}(@[^/]*)?\\.journal|core\\.[^/]*\\.{number}\\.[0-9a-f]{{32}}\\.[^/]*)");
    let which = ["-xdev", "-regextype", "posix-extended", "-type", "f", "-regex", &names];
    let find = |what: &str| give("find", &[&there[..], &which, &[what]].concat(), b"");
    // As below: the system may take one away at the same time.
    find("-delete")?;
    let left = find("-print")?.stdout;
    if left.is_empty() {
        return Ok(());
    }
    Err(format!("{} cannot be deleted", String::from_utf8_lossy(&left).trim_end()))
}

/// Deletes everything of one person in these places, also what others have put into it. It works in
/// the folder of each file, where nobody can put a link in the way.
fn sweep(places: &[&str], number: &str) -> Result<(), String> {
    let find = |what: &[&str]| give("find", &[places, &["-xdev", "-uid", number], what].concat(), b"");
    // To `rm` a subvolume is another file system. The top of each has this number, and so have few others.
    find(&["-type", "d", "-inum", "256", "-prune", "-execdir", "sh", "-c", DELETE, "sh", "{}", ";"])?;
    find(&["-prune", "-execdir", "rm", "-rf", "--one-file-system", "--", "{}", "+"])?;
    // How it ended says little: the files of others come and go while it looks.
    let left = find(&["-print", "-quit"])?.stdout;
    if left.is_empty() {
        return Ok(());
    }
    Err(format!("{} cannot be deleted", String::from_utf8_lossy(&left).trim_end()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_of_a_guest_stays() {
        let folder = std::env::temp_dir().join(format!("undora-sweep-{}", std::process::id()));
        fs::create_dir_all(folder.join("place/a/b")).unwrap();
        fs::write(folder.join("place/a/b/c"), "").unwrap();
        fs::write(folder.join("outside"), "").unwrap();
        std::os::unix::fs::symlink(folder.join("outside"), folder.join("place/link")).unwrap();
        let own = fs::metadata(&folder).unwrap().uid();
        // Only root can give files away; then one of another person lies in a folder of the guest.
        let number = if own == 0 { 60_000 } else { own };
        for name in ["place/a", "place/link"].iter().filter(|_| own == 0) {
            std::os::unix::fs::lchown(folder.join(name), Some(number), None).unwrap();
        }
        let place = |name: &str| folder.join(name).display().to_string();
        let inside = ["place/a", "place/link", "none"].map(place);
        sweep(&inside.each_ref().map(String::as_str), &number.to_string()).unwrap();
        assert_eq!(fs::read_dir(folder.join("place")).unwrap().count(), 0);
        assert!(folder.join("outside").exists());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_records_of_others_stay() {
        let folder = std::env::temp_dir().join(format!("undora-records-{}", std::process::id()));
        fs::create_dir_all(folder.join("machine")).unwrap();
        let start = "0123456789abcdef0123456789abcdef";
        let crash = |rest: &str| format!("core.a.b.{}.zst", rest.replace("start", start));
        let gone =
            ["machine/user-60000.journal", "machine/user-60000@0-1.journal", &crash("60000.start.7.9")];
        // The last one is of a process with the number of the guest.
        let stay = ["machine/system.journal", "machine/user-600001.journal", &crash("1000.start.60000.9")];
        for name in gone.iter().chain(&stay) {
            fs::write(folder.join(name), "").unwrap();
        }
        forget(&[&folder.to_string_lossy(), "/none"], NUMBER).unwrap();
        assert!(gone.iter().all(|name| !folder.join(name).exists()));
        assert!(stay.iter().all(|name| folder.join(name).exists()));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn only_the_mounts_of_the_guest_are_taken_away() {
        let all = r#"{"filesystems":[{"target":"/","options":"rw,subvol=/@"},
            {"target":"/var/lib/undora/guest/a b","options":"rw,nosuid,user_id=60000,group_id=60000"},
            {"target":"/var/lib/undora/guest/a b/c","options":"rw,user_id=60000"},
            {"target":"/run/user/1000/gvfs","options":"rw,user_id=1000"},
            {"target":"/x","options":"rw,user_id=600001"}]}"#;
        let home = "/var/lib/undora/guest/a b";
        assert_eq!(mounts(all, NUMBER), [format!("{home}/c"), home.to_string()]);
        assert!(mounts("", NUMBER).is_empty());
    }

    #[test]
    fn a_home_that_others_can_read_is_found() {
        let folder = std::env::temp_dir().join(format!("undora-guest-{}", std::process::id()));
        for (name, mode) in [("closed", 0o700), ("open", 0o755), ("group", 0o750)] {
            fs::create_dir_all(folder.join(name)).unwrap();
            fs::set_permissions(folder.join(name), fs::Permissions::from_mode(mode)).unwrap();
        }
        assert_eq!(open_homes(&folder), [folder.join("open").display().to_string()]);
        fs::remove_dir_all(folder).unwrap();
    }
}
