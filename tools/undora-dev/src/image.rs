//! Builds the image. Everything large lives on the Linux side, in `~/.cache/undora`:
//! NTFS seen through WSL is slow and does not keep Unix permissions.

use crate::arch::Arch;
use crate::linux::{self, quote};
use std::path::PathBuf;
use std::process::Stdio;

/// Programs the build and every virtual machine need, with their Debian packages.
const PROGRAMS: [(&str, &str); 4] =
    [("curl", "curl"), ("mkosi", "mkosi"), ("qemu-img", "qemu-utils"), ("rsvg-convert", "librsvg2-bin")];

/// Where the image and the caches are, on the Linux side.
pub struct Paths {
    pub cache: String,
    pub image: String,
    pub arch: &'static Arch,
}

pub fn paths(arch: &'static Arch) -> Result<Paths, String> {
    let cache = arch.cache(&linux::script("printf %s \"$HOME\"")?);
    Ok(Paths { image: format!("{cache}/output/undora.raw"), cache, arch })
}

/// Fails with the command that installs what is missing.
pub fn check_programs(arch: &Arch) -> Result<(), String> {
    let mut script = String::new();
    for (program, package) in PROGRAMS.iter().chain(arch.programs) {
        let test = if program.starts_with('/') { "test -e" } else { "command -v" };
        script += &format!("{test} {program} >/dev/null || echo {package}; ");
    }
    let missing = linux::script(&script)?;
    missing_message(&missing).map_or(Ok(()), Err)
}

/// Packages run programs of their own while they are installed. For another architecture the kernel
/// hands them to QEMU.
fn check_emulation(arch: &Arch) -> Result<(), String> {
    if arch.is_native() {
        return Ok(());
    }
    linux::script(&format!("test -e /proc/sys/fs/binfmt_misc/qemu-{}", arch.name)).map(|_| ()).map_err(|_| {
        format!(
            "programs for {} do not start here; it needs the Debian package qemu-user-binfmt, and after \
             that: sudo systemctl restart systemd-binfmt",
            arch.debian
        )
    })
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
    linux::script(&format!("test -f {}", quote(&paths.image))).map(|_| ()).map_err(|_| {
        format!("there is no image yet; build one with: cargo undora build {}", paths.arch.debian)
    })
}

/// The folders with what cargo builds and makes, as the Linux side sees them.
struct Parts {
    programs: String,
    desktop: String,
    sounds: String,
    cursors: String,
    wallpapers: String,
}

fn build_parts(arch: &Arch) -> Result<Parts, String> {
    Ok(Parts {
        programs: linux::path(&build_programs(arch)?)?,
        desktop: linux::path(&build_desktop(arch)?)?,
        sounds: linux::path(&make("sounds")?)?,
        cursors: linux::path(&make("cursors")?)?,
        wallpapers: linux::path(&make("wallpapers")?)?,
    })
}

/// The packages of Undora: the desktop, which any Debian can have, and the rest of the system.
const PACKAGES: [&str; 2] = ["undora-desktop", "undora"];

/// Puts the parts of Undora together, in `$cache/source`: the packages with all that an update may
/// replace, and the description of the image with the rest.
fn package_script(paths: &Paths, parts: &Parts) -> Result<String, String> {
    let arch = paths.arch;
    let assets = linux::path(&project().join("assets"))?;
    let source = linux::path(&project().join("image"))?;
    Ok(format!(
        r#"set -eu
cache={cache}
mkdir -p "$cache/work" "$cache/packages"
sh {source}/labwc/build "$cache" {mkosi}
rm -rf "$cache/source" "$cache/undora"
cp -r {source} "$cache/source"
find "$cache/source" -type d -exec chmod 755 {{}} +
find "$cache/source" -type f -exec chmod 644 {{}} +
chmod 755 "$cache/source/mkosi.postinst.chroot"
extra="$cache/source/mkosi.extra"
parts="$cache/source/package"
root="$cache/undora"
{serial}chmod 755 "$extra"/usr/bin/* "$extra"/usr/libexec/* "$extra"/etc/initramfs-tools/scripts/*/*
cp -r "$extra" "$root"
grep -v '^#' "$parts/image-only" | while read -r path; do
    [ -e "$root/$path" ] || {{ echo "image-only names $path, which is not there" >&2; exit 1; }}
    rm -r "$root/$path"
done
# What went into the package comes into the image with it.
(cd "$root" && find . -type f -print0) | (cd "$extra" && xargs -0 rm)
find "$root" "$extra" -type d -empty -delete
cp -r "$cache/labwc/usr" "$root/"
mkdir "$root/usr/share/doc/undora-desktop"
mv "$root/usr/share/doc/undora/labwc" "$root/usr/share/doc/undora-desktop/labwc"
install -D -m 755 {programs}/undora "$root/usr/bin/undora"
install -D -m 755 {programs}/undora-system "$root/usr/libexec/undora-system"
install -D -m 755 {desktop}/undora-desktop "$root/usr/bin/undora-desktop"
install -D -m 644 {desktop}/libundora_icons_screen.so "$root/usr/lib/undora/icons-screen.so"
install -D -m 644 -t "$root/usr/share/backgrounds/undora" {assets}/wallpaper/*.svg
install -D -m 644 -t "$root/usr/share/backgrounds/undora/more" {wallpapers}/*.png
install -D -m 644 -t "$root/usr/share/undora/papers" {wallpapers}/small/*.png
install -D -m 644 -t "$root/usr/share/undora/logo" {assets}/logo/undora.svg {assets}/logo/plumora.svg {assets}/logo/desk-*.svg
install -D -m 644 -t "$root/usr/share/sounds/undora" {sounds}/index.theme
install -D -m 644 -t "$root/usr/share/sounds/undora/stereo" {sounds}/stereo/*.wav
pointer="$root/usr/share/icons/Undora-Pointer"
install -D -m 644 -t "$pointer" {cursors}/index.theme
install -D -m 644 -t "$pointer/cursors" {cursors}/cursors/*
while read -r name other; do ln -s "$name" "$pointer/cursors/$other"; done < {cursors}/links
install -D -m 644 -t "$root/usr/share/undora/icons" {assets}/icons/*.svg
install -D -m 644 -t "$root/usr/share/undora/notices" {assets}/notices/*.svg
for package in {packages}; do
    install -D -m 644 {license} "$root/usr/share/doc/$package/copyright"
done
sh "$parts/generate" "$root"
# Without the key of the person who publishes Undora there is no place for updates yet.
if [ -f "$parts/undora-archive-keyring.asc" ]; then
    install -D -m 644 -t "$root/usr/share/keyrings" "$parts/undora-archive-keyring.asc"
    install -D -m 644 -t "$root/etc/apt/sources.list.d" "$parts/undora.sources"
else
    echo "no image/package/undora-archive-keyring.asc: this Undora gets no updates of its own" >&2
fi
# For dpkg, a settings file of Debian that was moved aside is one that a person deleted, and it
# would ask about ours. So ours has a name of its own, and postinst puts a link in the old place.
grep '^/etc/' "$parts/undora/diverted" | while read -r file; do
    [ -f "$root$file" ] || continue
    mv "$root$file" "$root$file.undora"
done
rm -rf "$cache/split" "$cache"/undora_*.deb "$cache"/undora-desktop_*.deb
sh "$parts/split" "$root" "$cache/split"
for package in {packages}; do
    root="$cache/split/$package"
    size=$(du -sk "$root" | cut -f1)
    mkdir "$root/DEBIAN"
    for part in "$parts/$package"/*; do
        [ "${{part##*/}}" != diverted ] || continue
        sed -e "/^@DIVERTED@$/{{r $parts/undora/diverted" -e "d}}" -e "s/@VERSION@/{ordered}/" \
            -e "s/@SIZE@/$size/" -e "s/@ARCHITECTURE@/{debian}/" \
            -e "s/@SPARE_KERNEL@/$(cat "$parts/spare-kernel")/" "$part" > "$root/DEBIAN/${{part##*/}}"
    done
    chmod 755 "$root"/DEBIAN/p*
    (cd "$root" && find etc -type f | sed 's|^|/|' | sort) > "$root/DEBIAN/conffiles"
    dpkg-deb --root-owner-group -Zxz --build "$root" "$cache/${{package}}_{version}_{debian}.deb"
done
rm -rf "$cache/undora" "$cache/split"
"#,
        cache = quote(&paths.cache),
        license = quote(&linux::path(&project().join("LICENSE"))?),
        source = quote(&source),
        programs = quote(&parts.programs),
        desktop = quote(&parts.desktop),
        sounds = quote(&parts.sounds),
        cursors = quote(&parts.cursors),
        wallpapers = quote(&parts.wallpapers),
        assets = quote(&assets),
        packages = PACKAGES.join(" "),
        version = env!("CARGO_PKG_VERSION"),
        // For dpkg only this is older than the final version: 0.2.0~rc1 comes before 0.2.0.
        ordered = env!("CARGO_PKG_VERSION").replacen('-', "~", 1),
        mkosi = arch.mkosi,
        debian = arch.debian,
        serial = serial_script(arch),
    ))
}

/// The files name the serial port of x86-64; the one of another architecture takes its place.
fn serial_script(arch: &Arch) -> String {
    let port = arch.serial;
    if port == "ttyS0" {
        return String::new();
    }
    format!(
        r#"sed -i "s/ttyS0/{port}/" "$extra/etc/kernel/cmdline" "$parts/image-only" "$cache/source/mkosi.postinst.chroot"
getty="$extra/etc/systemd/system/serial-getty@"
mv "${{getty}}ttyS0.service.d" "${{getty}}{port}.service.d"
"#
    )
}

/// Builds only the packages, which are all that an update needs.
pub fn package(arch: &'static Arch) -> Result<(), String> {
    check_programs(arch)?;
    check_emulation(arch)?;
    let paths = paths(arch)?;
    execute(&package_script(&paths, &build_parts(arch)?)?, "the packages were not built")?;
    for package in PACKAGES {
        println!("built {}/{package}_{}_{}.deb", paths.cache, env!("CARGO_PKG_VERSION"), arch.debian);
    }
    Ok(())
}

/// Builds the image. The one of a release has no root without a password, so the checks cannot
/// take it over; apart from that it is the same.
pub fn build(release: bool, arch: &'static Arch) -> Result<(), String> {
    check_programs(arch)?;
    check_emulation(arch)?;
    let paths = paths(arch)?;
    let script = format!(
        r#"{package}
mkdir -p "$cache/{output}"
mkdir "$extra/undora-packages"
for package in {packages}; do
    cp "$cache/${{package}}_{version}_{debian}.deb" "$extra/undora-packages/"
done
cd "$cache/source"
# The files of the image would fill the memory of WSL as a cache, up to more than Windows can
# give: then WSL stops as a whole. The limit counts this cache too.
limit=
[ ! -d /run/systemd/system ] || limit="systemd-run --quiet --scope --property=MemoryMax=5G"
$limit mkosi --force --architecture={mkosi} --output-directory="$cache/{output}" {options} \
    --package="linux-image-$(cat package/spare-kernel)-{debian}" \
    --package-cache-directory="$cache/packages" --workspace-directory="$cache/work" build
{after}
"#,
        package = package_script(&paths, &build_parts(arch)?)?,
        packages = PACKAGES.join(" "),
        version = env!("CARGO_PKG_VERSION"),
        debian = arch.debian,
        mkosi = arch.mkosi,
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

/// Set while this program stands in for the linker of cargo, to the target of zig.
pub const LINKING: &str = "UNDORA_LINKING";

/// The cargo of rustup, which chooses one toolchain for everything below it. Without that,
/// the file rust-toolchain.toml in some packages makes rustup change the toolchain during a build.
fn cargo() -> std::process::Command {
    std::process::Command::new("cargo")
}

pub fn unit_tests(arch: &Arch) -> Result<(), String> {
    let target = arch.target();
    let this = std::env::current_exe().map_err(|error| error.to_string())?;
    // The quotes of a literal string in TOML: a backslash of Windows stands for itself.
    let runner = format!("target.{target}.runner = ['{}', 'exec']", this.display());
    let status = cargo()
        .args(["test", "--quiet", "--target", &target, "--config", &runner])
        .args(["--package", "undora", "--package", "undora-shared", "--package", "undora-system"])
        .current_dir(project())
        .status()
        .map_err(|error| format!("cannot start cargo: {error}"))?;
    if status.success() { Ok(()) } else { Err("the tests did not pass".to_string()) }
}

/// Builds the desktop and returns its folder. Zig links it, because it knows the glibc of every
/// version on every system.
fn build_desktop(arch: &Arch) -> Result<PathBuf, String> {
    let this = std::env::current_exe().map_err(|error| error.to_string())?;
    let folder = project().join("target");
    let target = arch.desktop_target();
    let status = cargo()
        .args([
            "build",
            "--release",
            "--target",
            &target,
            "--package",
            "undora-desktop",
            "--package",
            "undora-icons-screen",
            "--target-dir",
        ])
        .arg(&folder)
        .current_dir(project())
        .env(arch.linker_variable(), this)
        .env(LINKING, arch.glibc())
        .status()
        .map_err(|error| format!("cannot start cargo: {error}"))?;
    if !status.success() {
        return Err(format!("the desktop did not build; it needs zig, and: rustup target add {target}"));
    }
    Ok(folder.join(target).join("release"))
}

/// Rust asks the linker for ARM64 to avoid an error of the processor Cortex-A53, but zig refuses that.
const REFUSED: &str = "--fix-cortex-a53-843419";

/// The arguments of cargo without what zig refuses, also in the file that holds them if they are long.
fn accepted(arguments: &[String]) -> Result<Vec<&String>, String> {
    for file in arguments.iter().filter_map(|argument| argument.strip_prefix('@')) {
        let failed = |error| format!("{file}: {error}");
        let text = std::fs::read_to_string(file).map_err(failed)?;
        if text.contains(REFUSED) {
            let lines: Vec<&str> = text.lines().filter(|line| !line.contains(REFUSED)).collect();
            std::fs::write(file, lines.join("\n")).map_err(failed)?;
        }
    }
    Ok(arguments.iter().filter(|argument| !argument.ends_with(REFUSED)).collect())
}

/// Links as cargo asks, with zig.
pub fn link(target: &str, arguments: &[String]) -> Result<(), String> {
    let status = std::process::Command::new("zig")
        .args(["cc", "-target", target])
        .args(accepted(arguments)?)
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
fn build_programs(arch: &Arch) -> Result<PathBuf, String> {
    let target = arch.target();
    let status = cargo()
        .args(["build", "--release", "--target", &target])
        .args(["--package", "undora", "--package", "undora-system", "--target-dir"])
        .arg(project().join("target"))
        .current_dir(project())
        .status()
        .map_err(|error| format!("cannot start cargo: {error}"))?;
    if !status.success() {
        return Err(format!(
            "the programs did not build; the target is added with: rustup target add {target}"
        ));
    }
    Ok(project().join("target").join(target).join("release"))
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

    #[test]
    fn only_another_serial_port_changes_the_files() {
        let arch = |name| crate::arch::choose(&[name]).unwrap().0;
        assert_eq!(serial_script(arch("amd64")), "");
        let script = serial_script(arch("arm64"));
        assert!(script.contains("s/ttyS0/ttyAMA0/") && script.contains("\"${getty}ttyAMA0.service.d\"\n"));
    }

    #[test]
    fn zig_does_not_get_what_it_refuses() {
        let file = std::env::temp_dir().join(format!("undora-link-{}", std::process::id()));
        std::fs::write(&file, "-o\n-Wl,--fix-cortex-a53-843419\na b.o\n").unwrap();
        let words = ["-lc", "-Wl,--fix-cortex-a53-843419", &format!("@{}", file.display())];
        let words = words.map(str::to_string);
        let kept = accepted(&words).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert_eq!(kept, [&words[0], &words[2]]);
        assert_eq!(text, "-o\na b.o");
    }
}
