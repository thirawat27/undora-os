//! Restore points: the whole system as it was, with the kernel that belongs to it.
//!
//! A restore point is a Btrfs snapshot in `/.snapshots/<number>/root`, an `info` file beside it,
//! and an entry in the boot menu. The kernel and its initrd are copied to `/efi/undora-restore/<name>`,
//! apart from the files that apt manages, because apt removes old kernels. Restore points with
//! the same kernel share one copy.

use crate::boot;
use crate::run::output;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

const SNAPSHOTS: &str = "/.snapshots";
const BOOT_COPIES: &str = "/efi/undora-restore";
const ENTRIES: &str = "/efi/loader/entries";
/// The whole file system, above the subvolumes, while a restore works on it.
const TOP: &str = "/run/undora/top";
/// Restore points that were made automatically; older ones are removed.
const KEEP_AUTOMATIC: usize = 5;
/// Space that stays free on the EFI partition, for the next kernel that apt installs.
const RESERVE: u64 = 150 << 20;

#[derive(Debug, PartialEq)]
pub struct Info {
    pub number: u32,
    pub created: String,
    pub reason: String,
    pub kernel: String,
    pub automatic: bool,
    /// The folder in `/efi/undora-restore`.
    copy: String,
}

impl Info {
    fn to_text(&self) -> String {
        format!(
            "created={}\nreason={}\nkernel={}\nautomatic={}\ncopy={}\n",
            self.created, self.reason, self.kernel, self.automatic, self.copy
        )
    }

    pub fn from_text(number: u32, text: &str) -> Option<Info> {
        let field = |name: &str| {
            text.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix('=')).map(str::to_string)
        };
        Some(Info {
            number,
            created: field("created")?,
            reason: field("reason")?,
            kernel: field("kernel")?,
            automatic: field("automatic")? == "true",
            copy: field("copy")?,
        })
    }
}

/// All restore points, oldest first.
pub fn list() -> Result<Vec<Info>, String> {
    let mut points = Vec::new();
    for number in numbers()? {
        // A folder without a readable `info` was left by a crash; it is not a restore point.
        if let Ok(text) = fs::read_to_string(folder(number).join("info")) {
            points.extend(Info::from_text(number, &text));
        }
    }
    Ok(points)
}

pub fn create(reason: &str, automatic: bool) -> Result<Info, String> {
    let _lock = lock()?;
    if let Some(number) = running()? {
        return Err(format!("restore point {number} is running now; make it permanent first"));
    }
    let info = add("/", reason, automatic, |root| {
        output("btrfs", &["subvolume", "snapshot", "/", root]).map(|_| ())
    })?;
    if automatic {
        let points = list()?;
        let old: Vec<u32> = points.iter().filter(|point| point.automatic).map(|point| point.number).collect();
        for number in &old[..old.len().saturating_sub(KEEP_AUTOMATIC)] {
            remove(*number)?;
        }
    }
    Ok(info)
}

pub fn delete(number: u32) -> Result<(), String> {
    let _lock = lock()?;
    if running()? == Some(number) {
        return Err(format!("restore point {number} is running now"));
    }
    find(number)?;
    remove(number)
}

/// Makes a restore point the system. What was the system becomes a restore point itself,
/// so this can be undone. Takes effect with the next start.
pub fn restore(number: u32) -> Result<Info, String> {
    let _lock = lock()?;
    let info = find(number)?;
    fs::create_dir_all(TOP).map_err(|error| format!("{TOP}: {error}"))?;
    let source = output("findmnt", &["-nvo", "SOURCE", "/"])?;
    output("mount", &["-o", "subvolid=5", &source, TOP])?;
    let result = replace_system(number, &info);
    let _ = output("umount", &["-R", TOP]);
    result
}

fn replace_system(number: u32, info: &Info) -> Result<Info, String> {
    let system = format!("{TOP}/@");
    let new = format!("{TOP}/@new");
    if Path::new(&new).exists() {
        output("btrfs", &["subvolume", "delete", &new])?;
    }
    output("btrfs", &["subvolume", "snapshot", &format!("{TOP}/@snapshots/{number}/root"), &new])?;
    let before = add(&system, &format!("before going back to: {}", info.reason), false, |root| {
        let target = format!("{TOP}/@snapshots/{}", root.strip_prefix(SNAPSHOTS).unwrap_or(root));
        fs::rename(&system, target).map_err(|error| format!("cannot set the system aside: {error}"))
    })?;
    fs::rename(&new, &system).map_err(|error| format!("cannot put the system back: {error}"))?;

    let kernels = kernels(Path::new(&system))?;
    for old in boot::entries()? {
        if !kernels.contains(&old.kernel) {
            output("kernel-install", &["remove", &old.kernel])?;
        }
    }
    for folder in ["dev", "proc", "sys", "efi"] {
        output("mount", &["--rbind", "--make-rslave", &format!("/{folder}"), &format!("{system}/{folder}")])?;
    }
    for kernel in &kernels {
        let image = format!("/boot/vmlinuz-{kernel}");
        output("chroot", &[&system, "kernel-install", "add", kernel, &image])?;
    }
    // The starts of the system that was replaced do not count for this one.
    for old in boot::entries()?.iter().filter(|entry| entry.left.is_some()) {
        remove_if_there(fs::remove_file(&old.file))?;
    }
    output("sync", &[])?;
    Ok(before)
}

/// The number of the restore point that is running, if it is one.
pub fn running() -> Result<Option<u32>, String> {
    Ok(number_of_root(&output("findmnt", &["-no", "FSROOT", "/"])?))
}

fn number_of_root(root: &str) -> Option<u32> {
    root.strip_prefix("/@snapshots/")?.strip_suffix("/root")?.parse().ok()
}

/// Adds a restore point of the system in `system`; `keep` puts its files at the path it is given.
fn add(
    system: &str,
    reason: &str,
    automatic: bool,
    keep: impl FnOnce(&str) -> Result<(), String>,
) -> Result<Info, String> {
    let kernels = kernels(Path::new(system))?;
    let current = output("uname", &["-r"])?;
    let kernel = kernels
        .iter()
        .find(|kernel| **kernel == current)
        .or(kernels.last())
        .ok_or("there is no kernel in /boot")?
        .clone();
    let number = numbers()?.last().map_or(1, |last| last + 1);
    let folder = folder(number);
    fs::create_dir_all(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let made = (|| {
        let info = Info {
            number,
            created: output("date", &["+%Y-%m-%d %H:%M"])?,
            reason: reason.split_whitespace().collect::<Vec<_>>().join(" "),
            copy: copy_kernel(system, &kernel)?,
            kernel,
            automatic,
        };
        keep(&format!("{SNAPSHOTS}/{number}/root"))?;
        write(&folder.join("info"), &info.to_text())?;
        let options = fs::read_to_string("/etc/kernel/cmdline")
            .map_err(|error| format!("/etc/kernel/cmdline: {error}"))?;
        write(&entry(number), &entry_text(&info, options.trim())?)?;
        Ok(info)
    })();
    if made.is_err() {
        let _ = remove(number);
    }
    made
}

fn entry_text(info: &Info, options: &str) -> Result<String, String> {
    let system = "rootflags=subvol=@";
    if !options.split(' ').any(|option| option == system) {
        return Err(format!("the kernel command line has no {system}: {options}"));
    }
    let options = options
        .split(' ')
        .map(|option| {
            if option == system {
                format!("{system}snapshots/{}/root", info.number)
            } else {
                option.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    Ok(format!(
        "title Go back to {}: {}\nversion {}\nsort-key zz-undora\nlinux /undora-restore/{copy}/linux\ninitrd /undora-restore/{copy}/initrd\noptions {options}\n",
        info.created,
        info.reason,
        info.number,
        copy = info.copy,
    ))
}

/// Copies a kernel to the EFI partition, unless the same one is there, and returns its folder.
fn copy_kernel(system: &str, kernel: &str) -> Result<String, String> {
    let boot = Path::new(system).join("boot");
    let files = [
        (boot.join(format!("vmlinuz-{kernel}")), "linux"),
        (boot.join(format!("initrd.img-{kernel}")), "initrd"),
    ];
    let copies = Path::new(BOOT_COPIES);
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
        let size = fs::metadata(&files[0].0)?.len() + fs::metadata(&files[1].0)?.len();
        let available = match output("df", &["--output=avail", "-B1", "/efi"]) {
            Ok(text) => text.lines().last().and_then(|line| line.trim().parse::<u64>().ok()).unwrap_or(0),
            Err(error) => return Ok(Err(error)),
        };
        if available < size + RESERVE {
            return Ok(Err(format!(
                "the EFI partition has {} MB left, and a restore point needs {} MB; delete an old one first",
                available >> 20,
                (size + RESERVE) >> 20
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

/// Removes a restore point: first from the boot menu, so that no entry leads nowhere.
fn remove(number: u32) -> Result<(), String> {
    remove_if_there(fs::remove_file(entry(number)))?;
    let folder = folder(number);
    let root = folder.join("root");
    if root.exists() {
        output("btrfs", &["subvolume", "delete", &root.to_string_lossy()])?;
    }
    remove_if_there(fs::remove_dir_all(&folder))?;
    let used: Vec<String> = list()?.into_iter().map(|point| point.copy).collect();
    for copy in fs::read_dir(BOOT_COPIES).map_err(|error| format!("{BOOT_COPIES}: {error}"))?.flatten() {
        if !used.contains(&copy.file_name().to_string_lossy().into_owned()) {
            remove_if_there(fs::remove_dir_all(copy.path()))?;
        }
    }
    Ok(())
}

fn remove_if_there(result: io::Result<()>) -> Result<(), String> {
    match result {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(format!("cannot remove: {error}")),
        _ => Ok(()),
    }
}

fn find(number: u32) -> Result<Info, String> {
    list()?
        .into_iter()
        .find(|point| point.number == number)
        .ok_or_else(|| format!("there is no restore point {number}"))
}

fn folder(number: u32) -> PathBuf {
    Path::new(SNAPSHOTS).join(number.to_string())
}

fn entry(number: u32) -> PathBuf {
    Path::new(ENTRIES).join(format!("undora-restore-{number}.conf"))
}

fn numbers() -> Result<Vec<u32>, String> {
    let mut numbers: Vec<u32> =
        names(Path::new(SNAPSHOTS))?.iter().filter_map(|name| name.parse().ok()).collect();
    numbers.sort_unstable();
    Ok(numbers)
}

/// The versions of the kernels in a system, oldest first.
fn kernels(system: &Path) -> Result<Vec<String>, String> {
    let mut found: Vec<String> = names(&system.join("boot"))?
        .iter()
        .filter_map(|name| name.strip_prefix("vmlinuz-"))
        .map(str::to_string)
        .collect();
    found.sort_by_cached_key(|version| version_key(version));
    Ok(found)
}

/// Numbers in a version compare as numbers: 6.9 is older than 6.12.
fn version_key(version: &str) -> Vec<u64> {
    version.split(|c: char| !c.is_ascii_digit()).filter_map(|part| part.parse().ok()).collect()
}

fn names(folder: &Path) -> Result<Vec<String>, String> {
    let entries = fs::read_dir(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    Ok(entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect())
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))
}

/// One change at a time: apt and a person may both ask for a restore point.
fn lock() -> Result<File, String> {
    let path = "/run/undora-restore.lock";
    let file = File::create(path).map_err(|error| format!("{path}: {error}; this needs root"))?;
    file.lock().map_err(|error| format!("{path}: {error}"))?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info() -> Info {
        Info {
            number: 7,
            created: "2026-12-25 14:20".into(),
            reason: "apt install gimp=2".into(),
            kernel: "6.12.1-amd64".into(),
            automatic: true,
            copy: "k3".into(),
        }
    }

    #[test]
    fn info_survives_the_file() {
        assert_eq!(Info::from_text(7, &info().to_text()), Some(info()));
        assert_eq!(Info::from_text(7, "created=now\n"), None);
    }

    #[test]
    fn the_entry_starts_the_snapshot_with_its_own_kernel() {
        let text = entry_text(&info(), "root=LABEL=undora rootflags=subvol=@ rw").unwrap();
        assert!(text.contains("options root=LABEL=undora rootflags=subvol=@snapshots/7/root rw\n"));
        assert!(text.contains("linux /undora-restore/k3/linux\n"));
        assert!(entry_text(&info(), "root=LABEL=undora rw").is_err());
    }

    #[test]
    fn versions_are_ordered_as_numbers() {
        let mut versions = ["6.12.10-amd64", "6.9.1-amd64", "6.12.9-amd64"];
        versions.sort_by_cached_key(|version| version_key(version));
        assert_eq!(versions, ["6.9.1-amd64", "6.12.9-amd64", "6.12.10-amd64"]);
    }

    #[test]
    fn the_running_restore_point_is_known_by_its_root() {
        assert_eq!(number_of_root("/@snapshots/12/root"), Some(12));
        assert_eq!(number_of_root("/@"), None);
    }
}
