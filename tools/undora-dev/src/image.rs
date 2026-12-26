//! Builds the image. Everything large lives on the Linux side, in `~/.cache/undora`:
//! NTFS seen through WSL is slow and does not keep Unix permissions.

use crate::linux::{self, quote};
use std::path::PathBuf;
use std::process::Stdio;

/// Programs the build and the virtual machine need, with their Debian packages.
const PROGRAMS: [(&str, &str); 5] = [
    ("curl", "curl"),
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

/// Puts the parts of Undora together, in `$cache/source`: the package `undora` with all that an
/// update may replace, and the description of the image with the rest.
fn package_script(paths: &Paths) -> Result<String, String> {
    let programs = linux::path(&build_programs()?)?;
    let desktop = linux::path(&build_desktop()?)?;
    let sounds = linux::path(&make("sounds")?)?;
    let cursors = linux::path(&make("cursors")?)?;
    let wallpapers = linux::path(&make("wallpapers")?)?;
    let assets = linux::path(&project().join("assets"))?;
    let source = linux::path(&project().join("image"))?;
    Ok(format!(
        r#"set -eu
cache={cache}
mkdir -p "$cache/work" "$cache/packages"
sh {source}/labwc/build "$cache"
rm -rf "$cache/source" "$cache/undora"
cp -r {source} "$cache/source"
find "$cache/source" -type d -exec chmod 755 {{}} +
find "$cache/source" -type f -exec chmod 644 {{}} +
chmod 755 "$cache/source/mkosi.postinst.chroot"
extra="$cache/source/mkosi.extra"
parts="$cache/source/package"
root="$cache/undora"
chmod 755 "$extra"/usr/bin/* "$extra"/usr/libexec/* "$extra"/etc/initramfs-tools/scripts/*/*
cp -r "$extra" "$root"
grep -v '^#' "$parts/image-only" | while read -r path; do
    [ -e "$root/$path" ] || {{ echo "image-only names $path, which is not there" >&2; exit 1; }}
    rm -r "$root/$path"
done
# What went into the package comes into the image with it.
(cd "$root" && find . -type f -print0) | (cd "$extra" && xargs -0 rm)
find "$root" "$extra" -type d -empty -delete
cp -r "$cache/labwc/usr" "$root/"
install -D -m 755 {programs}/undora "$root/usr/bin/undora"
install -D -m 755 {desktop}/undora-desktop "$root/usr/bin/undora-desktop"
install -D -m 644 {desktop}/libundora_icons_screen.so "$root/usr/lib/undora/icons-screen.so"
install -D -m 644 -t "$root/usr/share/backgrounds/undora" {assets}/wallpaper/*.svg
install -D -m 644 -t "$root/usr/share/backgrounds/undora/more" {wallpapers}/*.png
install -D -m 644 -t "$root/usr/share/undora/papers" {wallpapers}/small/*.png
install -D -m 644 -t "$root/usr/share/undora/logo" {assets}/logo/undora.svg {assets}/logo/desk-*.svg
install -D -m 644 -t "$root/usr/share/sounds/undora" {sounds}/index.theme
install -D -m 644 -t "$root/usr/share/sounds/undora/stereo" {sounds}/stereo/*.wav
pointer="$root/usr/share/icons/Undora-Pointer"
install -D -m 644 -t "$pointer" {cursors}/index.theme
install -D -m 644 -t "$pointer/cursors" {cursors}/cursors/*
while read -r name other; do ln -s "$name" "$pointer/cursors/$other"; done < {cursors}/links
install -D -m 644 -t "$root/usr/share/undora/icons" {assets}/icons/*.svg
install -D -m 644 -t "$root/usr/share/undora/notices" {assets}/notices/*.svg
install -D -m 644 {license} "$root/usr/share/doc/undora/copyright"
# Without the key of the person who publishes Undora there is no place for updates yet.
if [ -f "$parts/undora-archive-keyring.asc" ]; then
    install -D -m 644 -t "$root/usr/share/keyrings" "$parts/undora-archive-keyring.asc"
    install -D -m 644 -t "$root/etc/apt/sources.list.d" "$parts/undora.sources"
else
    echo "no image/package/undora-archive-keyring.asc: this Undora gets no updates of its own" >&2
fi
# For dpkg, a settings file of Debian that was moved aside is one that a person deleted, and it
# would ask about ours. So ours has a name of its own, and postinst puts a link in the old place.
grep '^/etc/' "$parts/diverted" | while read -r file; do
    [ -f "$root$file" ] || continue
    mv "$root$file" "$root$file.undora"
done
size=$(du -sk "$root" | cut -f1)
mkdir "$root/DEBIAN"
for part in control triggers preinst postinst postrm; do
    sed -e "/^@DIVERTED@$/{{r $parts/diverted" -e "d}}" -e "s/@VERSION@/{version}/" -e "s/@SIZE@/$size/" \
        "$parts/$part" > "$root/DEBIAN/$part"
done
chmod 755 "$root"/DEBIAN/p*
(cd "$root" && find etc -type f | sed 's|^|/|' | sort) > "$root/DEBIAN/conffiles"
rm -f "$cache"/undora_*.deb
dpkg-deb --root-owner-group -Zxz --build "$root" "$cache/undora_{version}_amd64.deb"
rm -rf "$root"
"#,
        cache = quote(&paths.cache),
        license = quote(&linux::path(&project().join("LICENSE"))?),
        source = quote(&source),
        programs = quote(&programs),
        desktop = quote(&desktop),
        sounds = quote(&sounds),
        cursors = quote(&cursors),
        wallpapers = quote(&wallpapers),
        assets = quote(&assets),
        version = env!("CARGO_PKG_VERSION"),
    ))
}

/// Builds only the package, which is all that an update needs.
pub fn package() -> Result<(), String> {
    check_programs()?;
    let paths = paths()?;
    execute(&package_script(&paths)?, "the package was not built")?;
    println!("built {}/undora_{}_amd64.deb", paths.cache, env!("CARGO_PKG_VERSION"));
    Ok(())
}

/// Builds the image. The one of a release has no root without a password, so the checks cannot
/// take it over; apart from that it is the same.
pub fn build(release: bool) -> Result<(), String> {
    check_programs()?;
    let paths = paths()?;
    let script = format!(
        r#"{package}
mkdir -p "$cache/{output}"
cp "$cache/undora_{version}_amd64.deb" "$extra/undora.deb"
cd "$cache/source"
# The files of the image would fill the memory of WSL as a cache, up to more than Windows can
# give: then WSL stops as a whole. The limit counts this cache too.
limit=
[ ! -d /run/systemd/system ] || limit="systemd-run --quiet --scope --property=MemoryMax=5G"
$limit mkosi --force --output-directory="$cache/{output}" {options} \
    --package-cache-directory="$cache/packages" --workspace-directory="$cache/work" build
{after}
"#,
        package = package_script(&paths)?,
        version = env!("CARGO_PKG_VERSION"),
        output = if release { "release" } else { "output" },
        options = if release {
            "--environment=UNDORA_RELEASE=1 --autologin=no --root-password='hashed:!*'"
        } else {
            ""
        },
        after = if release {
            "$limit xz --threads=0 -2 --force --keep \"$cache/release/undora.raw\"\n\
             cd \"$cache/release\" && sha256sum undora.raw.xz | tee undora.raw.xz.sha256"
        } else {
            ""
        },
    );
    execute(&script, "mkosi failed; its messages are above")?;
    if release {
        println!("built {}/release/undora.raw.xz", paths.cache);
    } else {
        println!("built {}", paths.image);
    }
    Ok(())
}

fn execute(script: &str, failure: &str) -> Result<(), String> {
    let status = linux::command("sh")
        .args(["-c", script])
        .stdin(Stdio::null())
        .status()
        .map_err(|error| format!("cannot start the build: {error}"))?;
    if status.success() { Ok(()) } else { Err(failure.to_string()) }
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
            "--package",
            "undora-icons-screen",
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

/// Makes the sounds or the pointers from code and returns their folder.
fn make(what: &str) -> Result<PathBuf, String> {
    let folder = project().join("target").join(what);
    let status = cargo()
        .args(["run", "--quiet", "--release", "--package", &format!("undora-{what}"), "--"])
        .arg(&folder)
        .current_dir(project())
        .status()
        .map_err(|error| format!("cannot start cargo: {error}"))?;
    if status.success() { Ok(folder) } else { Err(format!("the {what} were not made")) }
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

pub fn project() -> PathBuf {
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
