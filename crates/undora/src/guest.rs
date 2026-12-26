//! A guest: anyone may log in without a password, and nothing of it is left after the logout.
//!
//! The home folder is not in /home and is a subvolume of its own, so neither the earlier versions
//! of files nor a restore point keeps what a guest has written.

use crate::run::output;
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;

pub const NAME: &str = "undora-guest";
/// The last number for people: programs that look for a free one go on from 1000 as before.
const NUMBER: &str = "60000";
const HOME: &str = "/var/lib/undora/guest";

pub fn is_on() -> bool {
    output("id", &["-u", NAME]).is_ok()
}

pub fn turn(on: bool) -> Result<String, String> {
    if output("id", &["-u"])? != "0" {
        return Err("this needs the rights of an administrator".to_string());
    }
    if !on {
        if is_on() {
            clean()?;
            output("userdel", &[NAME])?;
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
    Ok("anyone can log in as a guest; the files of a guest are deleted at the logout".to_string())
}

/// The home folders that others may look into.
fn open_homes(folder: &Path) -> Vec<String> {
    let homes = fs::read_dir(folder).into_iter().flatten().flatten();
    let open =
        homes.filter(|home| home.metadata().is_ok_and(|data| data.is_dir() && data.mode() & 0o007 != 0));
    open.map(|home| home.path().display().to_string()).collect()
}

/// Before the session of a guest: an empty home folder, whatever happened to the last one.
pub fn prepare() -> Result<String, String> {
    clean()?;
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
    if Path::new(HOME).exists() && output("btrfs", &["subvolume", "delete", HOME]).is_err() {
        output("rm", &["-rf", "--one-file-system", "--", HOME])?;
    }
    output("find", &["/tmp", "/var/tmp", "/dev/shm", "-xdev", "-uid", NUMBER, "-delete"])?;
    Ok(String::new())
}

#[cfg(test)]
mod tests {
    use super::*;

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
