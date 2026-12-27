//! Plumora, the desktop, from its own repository. The image takes the package that is built from the commit in
//! `Cargo.toml`, so what is in it is fixed, and a commit can be checked here before Plumora is released.

use crate::arch::Arch;
use crate::image::{cargo, project};
use std::path::{Path, PathBuf};
use std::process::Command;

/// A folder with Plumora to build instead, for work on both. The crates that Undora OS shares with it need
/// this too: see the README.
const OWN: &str = "UNDORA_PLUMORA";

/// Builds the package of the desktop. It is then in the cache of Plumora: see `Arch::plumora`.
pub fn build(arch: &Arch) -> Result<(), String> {
    let folder = match std::env::var_os(OWN) {
        Some(folder) => PathBuf::from(folder),
        None => fetch()?,
    };
    let status = cargo()
        .args(["run", "--quiet", "--locked", "--package", "plumora-dev", "--", "package", arch.debian])
        .current_dir(&folder)
        .status()
        .map_err(|error| format!("cannot start cargo in {}: {error}", folder.display()))?;
    if status.success() { Ok(()) } else { Err("the desktop was not built".to_string()) }
}

/// Gets that commit of Plumora, and nothing else of its history.
fn fetch() -> Result<PathBuf, String> {
    let file = project().join("Cargo.toml");
    let text = std::fs::read_to_string(&file).map_err(|error| format!("{}: {error}", file.display()))?;
    let (address, commit) = pinned(&text).ok_or("Cargo.toml does not name one commit of Plumora")?;
    let folder = project().join("target").join("plumora");
    if git(&folder, &["rev-parse", "HEAD"]).is_ok_and(|now| now == commit) {
        return Ok(folder);
    }
    std::fs::create_dir_all(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    git(&folder, &["init", "--quiet"])?;
    git(&folder, &["fetch", "--quiet", "--depth=1", &address, &commit])?;
    git(&folder, &["checkout", "--quiet", "--force", "--detach", &commit])?;
    Ok(folder)
}

/// The address and the commit, if all crates of Plumora come from the same one.
fn pinned(text: &str) -> Option<(String, String)> {
    let mut found = text.lines().filter(|line| line.contains("/plumora\"")).map(|line| {
        let part = |name: &str| Some(line.split_once(name)?.1.split('"').nth(1)?.to_string());
        Some((part("git =")?, part("rev =")?))
    });
    let first = found.next()??;
    let is_commit = first.1.len() == 40 && first.1.bytes().all(|sign| sign.is_ascii_hexdigit());
    (is_commit && found.all(|other| other.as_ref() == Some(&first))).then_some(first)
}

fn git(folder: &Path, arguments: &[&str]) -> Result<String, String> {
    // In a folder without a repository of its own, git would work with the one around it.
    let output = Command::new("git")
        .arg("--git-dir")
        .arg(folder.join(".git"))
        .arg("--work-tree")
        .arg(folder)
        .args(arguments)
        .output()
        .map_err(|error| format!("cannot start git: {error}"))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).trim().to_string());
    }
    Err(format!("git {}: {}", arguments.join(" "), String::from_utf8_lossy(&output.stderr).trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_crates_of_the_desktop_come_from_one_commit() {
        let text = std::fs::read_to_string(project().join("Cargo.toml")).unwrap();
        let (address, commit) = pinned(&text).unwrap();
        assert_eq!(address, "https://github.com/thirawat27/plumora");
        assert!(pinned(&text.replacen(&commit, &"0".repeat(40), 1)).is_none());
        assert!(pinned(&text.replace(&commit, "main")).is_none() && pinned("").is_none());
    }
}
