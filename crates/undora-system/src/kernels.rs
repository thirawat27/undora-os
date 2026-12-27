//! The kernels of a system, and the copies of them that belong to restore points.
//!
//! A kernel and its initrd are copied to `/efi/undora-restore/<name>`, apart from the files that apt
//! manages, because apt removes old kernels. Restore points with the same kernel share one copy.

use crate::doctor;
use crate::restore::remove_if_there;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

const COPIES: &str = "/efi/undora-restore";
/// Space that stays free on the EFI partition, for the next kernel that apt installs.
pub const ROOM_FOR_NEXT: u64 = 150 << 20;

/// The versions of the kernels in a system, oldest first.
pub fn list(system: &Path) -> Result<Vec<String>, String> {
    let mut found: Vec<String> = names(&system.join("boot"))?
        .iter()
        .filter_map(|name| name.strip_prefix("vmlinuz-"))
        .map(str::to_string)
        .collect();
    found.sort_by_cached_key(|version| version_key(version));
    Ok(found)
}

/// Numbers in a version compare as numbers: 6.9 is older than 6.12.
pub fn version_key(version: &str) -> Vec<u64> {
    version.split(|c: char| !c.is_ascii_digit()).filter_map(|part| part.parse().ok()).collect()
}

/// The names of everything in a folder.
pub fn names(folder: &Path) -> Result<Vec<String>, String> {
    let entries = fs::read_dir(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    Ok(entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect())
}

/// A kernel and its initrd, and their names in a copy.
fn files(system: &str, kernel: &str) -> [(PathBuf, &'static str); 2] {
    let boot = Path::new(system).join("boot");
    [(boot.join(format!("vmlinuz-{kernel}")), "linux"), (boot.join(format!("initrd.img-{kernel}")), "initrd")]
}

/// What has to be free for one more copy.
fn needed(files: &[(PathBuf, &str); 2]) -> io::Result<u64> {
    Ok(fs::metadata(&files[0].0)?.len() + fs::metadata(&files[1].0)?.len() + ROOM_FOR_NEXT)
}

fn available() -> u64 {
    doctor::space("/efi").map_or(0, |(_, free)| free)
}

/// Whether another kernel could still be copied.
pub fn has_room(system: &str, kernel: &str) -> bool {
    needed(&files(system, kernel)).is_ok_and(|needed| available() >= needed)
}

/// Copies a kernel to the EFI partition, unless the same one is there, and returns its folder.
pub fn copy(system: &str, kernel: &str) -> Result<String, String> {
    let files = files(system, kernel);
    let copies = Path::new(COPIES);
    let work = || -> io::Result<Result<String, String>> {
        fs::create_dir_all(copies)?;
        let mut free = 1;
        for folder in fs::read_dir(copies)? {
            let folder = folder?;
            let name = folder.file_name().to_string_lossy().into_owned();
            if let Some(number) = name.strip_prefix('k').and_then(|number| number.parse::<u32>().ok()) {
                free = free.max(number + 1);
                if same(&files[0].0, &folder.path().join("linux"))?
                    && same(&files[1].0, &folder.path().join("initrd"))?
                {
                    return Ok(Ok(name));
                }
            }
        }
        let (needed, available) = (needed(&files)?, available());
        if available < needed {
            return Ok(Err(format!(
                "the EFI partition has {} MB left, and a restore point needs {} MB; delete an old one first",
                available >> 20,
                needed >> 20
            )));
        }
        let name = format!("k{free}");
        let unfinished = copies.join("unfinished");
        let _ = fs::remove_dir_all(&unfinished);
        fs::create_dir(&unfinished)?;
        for (from, to) in &files {
            fs::copy(from, unfinished.join(to))?;
            File::open(unfinished.join(to))?.sync_all()?;
        }
        fs::rename(&unfinished, copies.join(&name))?;
        Ok(Ok(name))
    };
    work().map_err(|error| format!("cannot copy the kernel to the EFI partition: {error}"))?
}

/// Whether two files have the same contents. A file that is not there differs from every other.
fn same(one: &Path, other: &Path) -> io::Result<bool> {
    let Ok(length) = fs::metadata(other).map(|data| data.len()) else { return Ok(false) };
    if fs::metadata(one)?.len() != length {
        return Ok(false);
    }
    let (mut one, mut other) = (File::open(one)?, File::open(other)?);
    let (mut a, mut b) = (vec![0; 1 << 16], vec![0; 1 << 16]);
    let mut left = length as usize;
    while left > 0 {
        let count = left.min(a.len());
        one.read_exact(&mut a[..count])?;
        other.read_exact(&mut b[..count])?;
        if a[..count] != b[..count] {
            return Ok(false);
        }
        left -= count;
    }
    Ok(true)
}

/// Removes the copies that no restore point uses.
pub fn remove_unused(used: &[String]) -> Result<(), String> {
    remove_others(Path::new(COPIES), used)
}

fn remove_others(folder: &Path, used: &[String]) -> Result<(), String> {
    let copies = match fs::read_dir(folder) {
        // The first restore point has failed before there was a copy.
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        copies => copies.map_err(|error| format!("{}: {error}", folder.display()))?,
    };
    for copy in copies.flatten() {
        if !used.contains(&copy.file_name().to_string_lossy().into_owned()) {
            remove_if_there(fs::remove_dir_all(copy.path()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_ordered_as_numbers() {
        let mut versions = ["6.12.10-amd64", "6.9.1-amd64", "6.12.9-amd64"];
        versions.sort_by_cached_key(|version| version_key(version));
        assert_eq!(versions, ["6.9.1-amd64", "6.12.9-amd64", "6.12.10-amd64"]);
    }

    #[test]
    fn only_copies_that_nobody_uses_go() {
        let folder = std::env::temp_dir().join(format!("undora-kernels-{}", std::process::id()));
        assert_eq!(remove_others(&folder, &[]), Ok(()), "there is no copy yet");
        for name in ["k1", "k2", "unfinished"] {
            fs::create_dir_all(folder.join(name)).unwrap();
        }
        remove_others(&folder, &["k2".to_string()]).unwrap();
        assert_eq!(names(&folder).unwrap(), ["k2"]);
        fs::remove_dir_all(folder).unwrap();
    }
}
