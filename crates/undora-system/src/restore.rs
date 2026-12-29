//! Restore points: the whole system as it was, with the kernel that belongs to it.
//!
//! A restore point is a Btrfs snapshot in `/.snapshots/<number>/root`, an `info` file beside it,
//! and an entry in the boot menu, with a kernel of its own (see `kernels`).
//!
//! The boot menu always starts `/@`. Going back prepares everything beside it, and the last step
//! alone changes what `/@` is: until then a failure leaves the computer as it was.

use crate::boot::{self, ENTRIES};
use crate::kernels;
use crate::run::output;
use std::ffi::{CString, c_int, c_long, c_uint};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const SNAPSHOTS: &str = "/.snapshots";
/// How the reason of the restore point begins that keeps the system from before going back.
pub const WENT_BACK: &str = "before going back to: ";
/// The whole file system, above the subvolumes, while a restore works on it.
const TOP: &str = "/run/undora/top";
/// The restore point that the next start will use, until then.
const NEXT: &str = "/run/undora-next";
/// Restore points that were made automatically; older ones are removed.
const KEEP_AUTOMATIC: usize = 5;
#[derive(Debug, PartialEq)]
pub struct Info {
    pub number: u32,
    pub created: String,
    pub reason: String,
    pub kernel: String,
    pub automatic: bool,
    /// Whether the system in it had started well before it was made. One from between two changes can
    /// already hold what does not start.
    pub is_proven: bool,
    /// The folder in `/efi/undora-restore`.
    copy: String,
}

impl Info {
    fn to_text(&self) -> String {
        format!(
            "created={}\nreason={}\nkernel={}\nautomatic={}\nproven={}\ncopy={}\n",
            self.created, self.reason, self.kernel, self.automatic, self.is_proven, self.copy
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
            is_proven: field("proven")? == "true",
            copy: field("copy")?,
        })
    }
}

/// All restore points, oldest first.
pub fn list() -> Result<Vec<Info>, String> {
    let mut points = Vec::new();
    for number in numbers()? {
        // Without one of the two a crash has left it; it is not a restore point.
        let folder = folder(number);
        if let (Ok(text), true) = (fs::read_to_string(folder.join("info")), folder.join("root").exists()) {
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
    for number in numbers()? {
        if is_unfinished(&folder(number)) {
            remove(number)?;
        }
    }
    let snapshot = |number| {
        let root = folder(number).join("root");
        output("btrfs", &["subvolume", "snapshot", "/", &root.to_string_lossy()]).map(|_| ())
    };
    let kind = Kind { automatic, is_proven: !boot::is_on_trial()? };
    let mut made = add("/", reason, kind, snapshot);
    if automatic {
        // The kernels of old ones can fill the EFI partition. One stays until there is a new one.
        while made.is_err() && !kernels::has_room("/", &kernel_of("/")?) && remove_oldest(1)? {
            made = add("/", reason, kind, snapshot);
        }
        while made.is_ok() && remove_oldest(KEEP_AUTOMATIC)? {}
    }
    made
}

/// Removes the oldest automatic restore point if there are more than `keep`, and says whether it did.
fn remove_oldest(keep: usize) -> Result<bool, String> {
    let points = list()?;
    let oldest = oldest_beyond(&points, keep);
    oldest.map_or(Ok(false), |number| remove(number).map(|()| true))
}

/// The last one with a system that starts stays, however many were made after it.
fn oldest_beyond(points: &[Info], keep: usize) -> Option<u32> {
    let automatic: Vec<&Info> = points.iter().filter(|point| point.automatic).collect();
    let safe = automatic.iter().rfind(|point| point.is_proven).map(|point| point.number);
    let oldest = automatic.iter().map(|point| point.number).find(|number| Some(*number) != safe);
    // Where none is safe, the oldest one may go as well.
    oldest.filter(|_| automatic.len() > keep)
}

/// Whether a crash has left this before it was a restore point; its info can also be there and empty.
/// Nothing starts from it: the entry in the boot menu comes last.
fn is_unfinished(folder: &Path) -> bool {
    let is_gone = |name: &str| {
        fs::symlink_metadata(folder.join(name)).is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
    };
    is_gone("info") || is_gone("root") || fs::metadata(folder.join("info")).is_ok_and(|info| info.len() == 0)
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
    if result.is_ok() {
        // Without it the windows only ask once more.
        let _ = fs::write(NEXT, number.to_string());
    }
    result
}

/// Whether this restore point is already the system of the next start.
pub fn is_next(number: u32) -> bool {
    fs::read_to_string(NEXT).is_ok_and(|text| text == number.to_string())
}

fn replace_system(number: u32, info: &Info) -> Result<Info, String> {
    let system = format!("{TOP}/@");
    let new = format!("{TOP}/@new");
    let inside = |number: u32| format!("{TOP}/@snapshots/{number}/root");
    if Path::new(&new).exists() {
        output("btrfs", &["subvolume", "delete", &new])?;
    }
    output("btrfs", &["subvolume", "snapshot", &inside(number), &new])?;
    let kernels = kernels::list(Path::new(&new))?;
    let entries = boot::entries()?;
    let ready = install_kernels(&new, &kernels).and_then(|()| {
        // The new restore point holds a copy of the chosen one until the two change places.
        let reason = format!("{WENT_BACK}{}", info.reason.trim_start_matches(WENT_BACK));
        // Often one goes back because this system does not start.
        let kind = Kind { automatic: false, is_proven: false };
        let before = add(&system, &reason, kind, |number| {
            fs::rename(&new, inside(number)).map_err(|error| format!("cannot put {new} there: {error}"))
        })?;
        output("sync", &[])?;
        if let Err(error) = exchange(&system, &inside(before.number)) {
            let _ = remove(before.number);
            return Err(error);
        }
        Ok(before)
    });
    if ready.is_err() && Path::new(&new).exists() {
        let _ = output("btrfs", &["subvolume", "delete", &new]);
    }
    let before = match ready {
        Ok(before) => before,
        Err(error) => {
            // The menu already has the kernels of the other system. It gets back those of this one.
            let back = kernels::list(Path::new(&system)).and_then(|own| {
                let own_ones = install_kernels(&system, &own);
                let others = kernels
                    .iter()
                    .filter(|kernel| !own.contains(kernel))
                    .try_for_each(|other| output("kernel-install", &["remove", other]).map(|_| ()));
                // One whose starts are counted got a second entry, which does not count. That one goes
                // whatever has failed before: it would start this system without a way back.
                boot::entries()?
                    .iter()
                    .filter(|entry| is_second(entry, &entries))
                    .try_for_each(|entry| remove_if_there(fs::remove_file(&entry.file)))?;
                own_ones.and(others)
            });
            // Else what was taken away here would be there again if the power went out now.
            let _ = output("sync", &[]);
            return Err(match back {
                Ok(()) => error,
                Err(second) => format!("{error}\n{second}"),
            });
        }
    };
    // From here on the work is done. What cannot be tidied up costs a line in the menu.
    // The kernels of the replaced system go only once the disk knows that it is replaced.
    let tidy = output("sync", &[]).and_then(|_| tidy_menu(&kernels)).and_then(|()| output("sync", &[]));
    if let Err(error) = tidy {
        eprintln!("undora: {error}");
    }
    Ok(before)
}

/// Whether an entry of the boot menu was not there before, and another one starts the same kernel.
fn is_second(entry: &boot::Entry, before: &[boot::Entry]) -> bool {
    before.iter().all(|old| old.file != entry.file) && before.iter().any(|old| old.kernel == entry.kernel)
}

/// Puts the kernels of a system that does not run yet into the boot menu.
fn install_kernels(system: &str, kernels: &[String]) -> Result<(), String> {
    if kernels.is_empty() {
        return Err("there is no kernel in this restore point".to_string());
    }
    const FOLDERS: [&str; 4] = ["dev", "proc", "sys", "efi"];
    let result = FOLDERS
        .iter()
        .try_for_each(|folder| {
            let (from, to) = (format!("/{folder}"), format!("{system}/{folder}"));
            output("mount", &["--rbind", "--make-rslave", &from, &to]).map(|_| ())
        })
        .and_then(|()| {
            kernels.iter().try_for_each(|kernel| {
                let image = format!("/boot/vmlinuz-{kernel}");
                output("chroot", &[system, "kernel-install", "add", kernel, &image]).map(|_| ())
            })
        });
    for folder in FOLDERS {
        // It fails for one that was not mounted.
        let _ = output("umount", &["-R", &format!("{system}/{folder}")]);
    }
    result
}

/// Lets two folders change places in one step: there is no moment without a system.
pub fn exchange(one: &str, other: &str) -> Result<(), String> {
    const EXCHANGE: c_uint = 2; // RENAME_EXCHANGE
    rename(one, other, EXCHANGE).map_err(|error| format!("cannot exchange {one} and {other}: {error}"))
}

/// Gives a file or a folder a name that nothing has. If something has it, all stays as it is.
pub fn rename_new(old: &str, new: &str) -> Result<(), String> {
    const NO_REPLACE: c_uint = 1; // RENAME_NOREPLACE
    rename(old, new, NO_REPLACE).map_err(|error| format!("{new}: {error}"))
}

fn rename(one: &str, other: &str, how: c_uint) -> io::Result<()> {
    const HERE: c_int = -100; // AT_FDCWD
    #[cfg(target_arch = "x86_64")]
    const RENAMEAT2: c_long = 316;
    #[cfg(target_arch = "aarch64")]
    const RENAMEAT2: c_long = 276;
    unsafe extern "C" {
        fn syscall(number: c_long, ...) -> c_long;
    }
    let (from, to) = (CString::new(one)?, CString::new(other)?);
    // SAFETY: both paths end with a zero and live until the call is over.
    match unsafe { syscall(RENAMEAT2, HERE, from.as_ptr(), HERE, to.as_ptr(), how) } {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

/// After going back: the menu has only the kernels of this system.
fn tidy_menu(kernels: &[String]) -> Result<(), String> {
    for old in boot::entries()? {
        if !kernels.contains(&old.kernel) {
            output("kernel-install", &["remove", &old.kernel])?;
        } else if old.left.is_some() {
            // The starts of the system that was replaced do not count for this one.
            remove_if_there(fs::remove_file(&old.file))?;
        }
    }
    Ok(())
}

/// The number of the restore point that is running, if it is one.
pub fn running() -> Result<Option<u32>, String> {
    Ok(number_of_root(&output("findmnt", &["-no", "FSROOT", "/"])?))
}

fn number_of_root(root: &str) -> Option<u32> {
    root.strip_prefix("/@snapshots/")?.strip_suffix("/root")?.parse().ok()
}

/// The kernel for a restore point: the one that runs, or the newest.
fn kernel_of(system: &str) -> Result<String, String> {
    let kernels = kernels::list(Path::new(system))?;
    let current = output("uname", &["-r"])?;
    let running = kernels.iter().find(|kernel| **kernel == current);
    Ok(running.or(kernels.last()).ok_or("there is no kernel in /boot")?.clone())
}

#[derive(Clone, Copy)]
struct Kind {
    automatic: bool,
    is_proven: bool,
}

/// Adds a restore point of the system in `system`; `keep` puts its files into the folder with the number.
fn add(
    system: &str,
    reason: &str,
    kind: Kind,
    keep: impl FnOnce(u32) -> Result<(), String>,
) -> Result<Info, String> {
    let kernel = kernel_of(system)?;
    let number = numbers()?.last().map_or(1, |last| last + 1);
    let folder = folder(number);
    fs::create_dir_all(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let made = (|| {
        let info = Info {
            number,
            created: output("date", &["+%Y-%m-%d %H:%M"])?,
            reason: reason.split_whitespace().collect::<Vec<_>>().join(" "),
            copy: kernels::copy(system, &kernel)?,
            kernel,
            automatic: kind.automatic,
            is_proven: kind.is_proven,
        };
        let options = fs::read_to_string("/etc/kernel/cmdline")
            .map_err(|error| format!("/etc/kernel/cmdline: {error}"))?;
        let entry_text = entry_text(&info, options.trim())?;
        write(&folder.join("info"), &info.to_text())?;
        keep(number)?;
        write(&entry(number), &entry_text)?;
        // The names on the EFI partition too: the change that this point is for can end in the dark.
        output("sync", &["-f", ENTRIES])?;
        Ok(info)
    })();
    if made.is_err() {
        let _ = remove(number);
    }
    made
}

/// The boot menu takes the first entry of which no count has run out: by the key, then the highest version.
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
        "title Go back to {}: {}\nversion {}\nsort-key {key}\nlinux /undora-restore/{copy}/linux\ninitrd /undora-restore/{copy}/initrd\noptions {options}\n",
        info.created,
        info.reason,
        info.number,
        copy = info.copy,
        key = if info.is_proven { "zz-undora" } else { "zz-undora-later" },
    ))
}

/// Removes a restore point: first from the boot menu, so that no entry leads nowhere.
fn remove(number: u32) -> Result<(), String> {
    let folder = folder(number);
    let root = folder.join("root");
    if root.exists() {
        // Only one that was the system has any, such as the machines of systemd-nspawn. They are nowhere else.
        let inside = output("btrfs", &["subvolume", "list", "-o", &root.to_string_lossy()])?;
        let inside: Vec<&str> =
            inside.lines().filter_map(|line| line.split_once(" path ")).map(|line| line.1).collect();
        if !inside.is_empty() {
            return Err(format!("restore point {number} holds other subvolumes: {}", inside.join(", ")));
        }
    }
    remove_if_there(fs::remove_file(entry(number)))?;
    if root.exists() {
        output("btrfs", &["subvolume", "delete", &root.to_string_lossy()])?;
    }
    remove_if_there(fs::remove_dir_all(&folder))?;
    let used: Vec<String> = list()?.into_iter().map(|point| point.copy).collect();
    kernels::remove_unused(&used)
}

pub fn remove_if_there(result: io::Result<()>) -> Result<(), String> {
    match result {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(format!("cannot remove: {error}")),
        _ => Ok(()),
    }
}

pub fn find(number: u32) -> Result<Info, String> {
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
        kernels::names(Path::new(SNAPSHOTS))?.iter().filter_map(|name| name.parse().ok()).collect();
    numbers.sort_unstable();
    Ok(numbers)
}

/// Writes a file that is on the disk before anything else happens.
fn write(path: &Path, text: &str) -> Result<(), String> {
    let work = || {
        let mut file = File::create(path)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()
    };
    work().map_err(|error| format!("{}: {error}", path.display()))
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

    #[test]
    fn a_counted_kernel_keeps_one_entry() {
        let entry = |file: &str, kernel: &str, left| boot::Entry {
            file: file.into(),
            kernel: kernel.to_string(),
            left,
        };
        let before = [entry("a+2.conf", "a", Some(2)), entry("b.conf", "b", None)];
        assert!(is_second(&entry("a.conf", "a", None), &before));
        for stays in [entry("a+2.conf", "a", Some(2)), entry("b.conf", "b", None), entry("c.conf", "c", None)]
        {
            assert!(!is_second(&stays, &before), "{}", stays.file.display());
        }
    }

    fn info() -> Info {
        Info {
            number: 7,
            created: "2026-12-25 14:20".into(),
            reason: "apt install gimp=2".into(),
            kernel: "6.12.1-amd64".into(),
            automatic: true,
            is_proven: true,
            copy: "k3".into(),
        }
    }

    #[test]
    fn info_survives_the_file() {
        assert_eq!(Info::from_text(7, &info().to_text()), Some(info()));
        let later = Info { is_proven: false, ..info() };
        assert_eq!(Info::from_text(7, &later.to_text()), Some(later));
        assert_eq!(Info::from_text(7, "created=now\n"), None);
    }

    #[test]
    fn the_entry_starts_the_snapshot_with_its_own_kernel() {
        let text = entry_text(&info(), "root=LABEL=undora rootflags=subvol=@ rw").unwrap();
        assert!(text.contains("options root=LABEL=undora rootflags=subvol=@snapshots/7/root rw\n"));
        assert!(text.contains("linux /undora-restore/k3/linux\n"));
        assert!(entry_text(&info(), "root=LABEL=undora rw").is_err());
        // The menu compares the keys as texts, and only then the numbers.
        let key = |text: &str| text.lines().find(|line| line.starts_with("sort-key ")).unwrap().to_string();
        let later = Info { number: 8, is_proven: false, ..info() };
        assert!(key(&text) < key(&entry_text(&later, "rootflags=subvol=@").unwrap()));
    }

    #[test]
    fn only_the_oldest_automatic_one_goes() {
        let point = |number, automatic| Info { number, automatic, ..info() };
        let points = [point(1, false), point(2, true), point(3, false), point(5, true)];
        assert_eq!([0, 1, 2].map(|keep| oldest_beyond(&points, keep)), [Some(2), Some(2), None]);
        assert_eq!(oldest_beyond(&points[..1], 0), None);
    }

    #[test]
    fn the_last_one_that_starts_stays() {
        let point = |number, is_proven| Info { number, is_proven, ..info() };
        let points: Vec<Info> = (1..9).map(|number| point(number, number < 3)).collect();
        assert_eq!(oldest_beyond(&points, 5), Some(1));
        assert_eq!(oldest_beyond(&points[1..], 5), Some(3), "2 is the last one before the changes");
        assert_eq!(oldest_beyond(&points[1..3], 1), Some(3));
        assert_eq!(oldest_beyond(&points[1..2], 1), None);
        assert_eq!(oldest_beyond(&points[2..], 5), Some(3), "none of them has started");
    }

    #[test]
    fn two_folders_change_places_or_stay() {
        let folder = std::env::temp_dir().join(format!("undora-exchange-{}", std::process::id()));
        for name in ["system", "other"] {
            fs::create_dir_all(folder.join(name)).unwrap();
            fs::write(folder.join(name).join("name"), name).unwrap();
        }
        let path = |name: &str| folder.join(name).to_string_lossy().into_owned();
        let is = |place: &str| fs::read_to_string(folder.join(place).join("name")).unwrap();
        assert!(exchange(&path("system"), &path("none")).is_err());
        assert_eq!(is("system"), "system");
        exchange(&path("system"), &path("other")).unwrap();
        assert_eq!((is("system"), is("other")), ("other".to_string(), "system".to_string()));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn what_a_crash_has_left_is_known() {
        let folder = std::env::temp_dir().join(format!("undora-unfinished-{}", std::process::id()));
        fs::create_dir_all(folder.join("root")).unwrap();
        assert!(is_unfinished(&folder), "no info");
        fs::write(folder.join("info"), "").unwrap();
        assert!(is_unfinished(&folder), "an info without its text");
        write(&folder.join("info"), &info().to_text()).unwrap();
        assert!(!is_unfinished(&folder));
        fs::remove_dir(folder.join("root")).unwrap();
        assert!(is_unfinished(&folder), "no system");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_running_restore_point_is_known_by_its_root() {
        assert_eq!(number_of_root("/@snapshots/12/root"), Some(12));
        assert_eq!(number_of_root("/@"), None);
    }
}
