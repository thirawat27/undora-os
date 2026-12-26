//! Builds the image. Everything large lives on the Linux side, in `~/.cache/undora`:
//! NTFS seen through WSL is slow and does not keep Unix permissions.

use crate::linux::{self, quote};
use std::path::PathBuf;
use std::process::Stdio;

/// Programs the build and the virtual machine need, with their Debian packages.
const PROGRAMS: [(&str, &str); 4] = [
    ("mkosi", "mkosi"),
    ("qemu-system-x86_64", "qemu-system-x86"),
    ("qemu-img", "qemu-utils"),
    ("/usr/share/OVMF/OVMF_CODE_4M.fd", "ovmf"),
];

/// Where the image and the caches are, on the Linux side.
pub struct Paths {
    pub cache: String,
    pub image: String,
}

pub fn paths() -> Result<Paths, String> {
    let home = linux::script("printf %s \"$HOME\"")?;
    let cache = format!("{home}/.cache/undora");
    Ok(Paths { image: format!("{cache}/output/undora.raw"), cache })
}

/// Fails with the command that installs what is missing.
pub fn check_programs() -> Result<(), String> {
    let mut script = String::new();
    for (program, package) in PROGRAMS {
        let test = if program.starts_with('/') { "test -e" } else { "command -v" };
        script += &format!("{test} {program} >/dev/null || echo {package}; ");
    }
    let missing = linux::script(&script)?;
    missing_message(&missing).map_or(Ok(()), Err)
}

fn missing_message(missing: &str) -> Option<String> {
    let packages: Vec<&str> = missing.split_whitespace().collect();
    if packages.is_empty() {
        return None;
    }
    let packages = packages.join(" ");
    let place = if cfg!(windows) { " in WSL" } else { "" };
    Some(format!(
        "missing Debian packages: {packages}\ninstall them{place} with:\n  \
         sudo apt install --no-install-recommends {packages}"
    ))
}

pub fn require_image(paths: &Paths) -> Result<(), String> {
    linux::script(&format!("test -f {}", quote(&paths.image)))
        .map(|_| ())
        .map_err(|_| "there is no image yet; build one with: cargo undora build".to_string())
}

pub fn build() -> Result<(), String> {
    check_programs()?;
    let paths = paths()?;
    let programs = linux::path(&build_programs()?)?;
    let desktop = linux::path(&build_desktop()?)?;
    let sounds = linux::path(&make_sounds()?)?;
    let assets = linux::path(&project().join("assets"))?;
    let source = linux::path(&project().join("image"))?;
    let script = format!(
        r#"set -eu
cache={cache}
mkdir -p "$cache/output" "$cache/packages" "$cache/work"
rm -rf "$cache/source"
cp -r {source} "$cache/source"
find "$cache/source" -type d -exec chmod 755 {{}} +
find "$cache/source" -type f -exec chmod 644 {{}} +
chmod 755 "$cache/source/mkosi.postinst.chroot"
extra="$cache/source/mkosi.extra"
chmod 755 "$extra"/usr/bin/* "$extra"/usr/libexec/*
install -D -m 755 {programs}/undora "$extra/usr/bin/undora"
install -D -m 755 {desktop}/undora-desktop "$extra/usr/bin/undora-desktop"
install -D -m 644 -t "$extra/usr/share/backgrounds/undora" {assets}/wallpaper/*.svg
install -D -m 644 -t "$extra/usr/share/undora/logo" {assets}/logo/undora.svg
install -D -m 644 -t "$extra/usr/share/sounds/undora" {sounds}/index.theme
install -D -m 644 -t "$extra/usr/share/sounds/undora/stereo" {sounds}/stereo/*.wav
install -D -m 644 -t "$extra/usr/share/undora/icons" {assets}/icons/*.svg
cd "$cache/source"
exec mkosi --force --output-directory="$cache/output" \
    --package-cache-directory="$cache/packages" --workspace-directory="$cache/work" build
"#,
        cache = quote(&paths.cache),
        source = quote(&source),
        programs = quote(&programs),
        desktop = quote(&desktop),
        sounds = quote(&sounds),
        assets = quote(&assets),
    );
    let status = linux::command("sh")
        .args(["-c", &script])
        .stdin(Stdio::null())
        .status()
        .map_err(|error| format!("cannot start the build: {error}"))?;
    if !status.success() {
        return Err("mkosi failed; its messages are above".to_string());
    }
    println!("built {}", paths.image);
    Ok(())
}

const TARGET: &str = "x86_64-unknown-linux-musl";
/// For programs that load the graphics driver, which a static program cannot do.
const DESKTOP_TARGET: &str = "x86_64-unknown-linux-gnu";
/// The version of glibc in Debian trixie.
const GLIBC: &str = "x86_64-linux-gnu.2.41";
/// Set while this program stands in for the linker of cargo.
pub const LINKING: &str = "UNDORA_LINKING";

/// The cargo of rustup, which chooses one toolchain for everything below it. Without that,
/// the file rust-toolchain.toml in some packages makes rustup change the toolchain during a build.
fn cargo() -> std::process::Command {
    std::process::Command::new("cargo")
}

pub fn unit_tests() -> Result<(), String> {
    let this = std::env::current_exe().map_err(|error| error.to_string())?;
    // The quotes of a literal string in TOML: a backslash of Windows stands for itself.
    let runner = format!("target.{TARGET}.runner = ['{}', 'exec']", this.display());
    let status = cargo()
        .args(["test", "--quiet", "--target", TARGET, "--package", "undora", "--config", &runner])
        .current_dir(project())
        .status()
        .map_err(|error| format!("cannot start cargo: {error}"))?;
    if status.success() { Ok(()) } else { Err("the tests did not pass".to_string()) }
}

/// Builds the desktop and returns its folder. Zig links it, because it knows the glibc of every
/// version on every system.
fn build_desktop() -> Result<PathBuf, String> {
    let this = std::env::current_exe().map_err(|error| error.to_string())?;
    let target = project().join("target");
    let status = cargo()
        .args([
            "build",
            "--release",
            "--target",
            DESKTOP_TARGET,
            "--package",
            "undora-desktop",
            "--target-dir",
        ])
        .arg(&target)
        .current_dir(project())
        .env("CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER", this)
        .env(LINKING, "1")
        .status()
        .map_err(|error| format!("cannot start cargo: {error}"))?;
    if !status.success() {
        return Err(format!(
            "the desktop did not build; it needs zig, and: rustup target add {DESKTOP_TARGET}"
        ));
    }
    Ok(target.join(DESKTOP_TARGET).join("release"))
}

/// Links as cargo asks, with zig.
pub fn link(arguments: &[String]) -> Result<(), String> {
    let status = std::process::Command::new("zig")
        .args(["cc", "-target", GLIBC])
        .args(arguments)
        .status()
        .map_err(|error| format!("cannot start zig: {error}"))?;
    if status.success() { Ok(()) } else { Err("zig could not link the program".to_string()) }
}

/// Computes the sounds from their notes and returns their folder.
fn make_sounds() -> Result<PathBuf, String> {
    let folder = project().join("target").join("sounds");
    let status = cargo()
        .args(["run", "--quiet", "--release", "--package", "undora-sounds", "--"])
        .arg(&folder)
        .current_dir(project())
        .status()
        .map_err(|error| format!("cannot start cargo: {error}"))?;
    if status.success() { Ok(folder) } else { Err("the sounds were not made".to_string()) }
}

/// Builds the programs of Undora for the image and returns their folder.
fn build_programs() -> Result<PathBuf, String> {
    let status = cargo()
        .args(["build", "--release", "--target", TARGET, "--package", "undora", "--target-dir"])
        .arg(project().join("target"))
        .current_dir(project())
        .status()
        .map_err(|error| format!("cannot start cargo: {error}"))?;
    if !status.success() {
        return Err(format!(
            "the programs did not build; the target is added with: rustup target add {TARGET}"
        ));
    }
    Ok(project().join("target").join(TARGET).join("release"))
}

fn project() -> PathBuf {
    // Not `canonicalize`: zig cannot read the paths with `\\?\` that it makes on Windows.
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).unwrap().to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_programs_come_with_the_command_that_installs_them() {
        assert_eq!(missing_message("\n"), None);
        let message = missing_message("mkosi\novmf").unwrap();
        assert!(message.contains("apt install --no-install-recommends mkosi ovmf"));
    }
}
