//! Builds the image. Everything large lives on the Linux side, in `~/.cache/undora`:
//! NTFS seen through WSL is slow and does not keep Unix permissions.

use crate::arch::Arch;
use crate::linux::{self, quote};
use crate::plumora;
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

/// Puts Undora together, in `$cache/source`: its package with all that an update may replace, and the
/// description of the image with the rest. `$cache` then also has the package of the desktop.
fn package_script(paths: &Paths, programs: &str) -> Result<String, String> {
    let arch = paths.arch;
    let source = linux::path(&project().join("image"))?;
    let home = linux::script("printf %s \"$HOME\"")?;
    Ok(format!(
        r#"set -eu
cache={cache}
mkdir -p "$cache/work" "$cache/packages"
rm -rf "$cache/source" "$cache/undora" "$cache/desktop" "$cache"/undora_*.deb "$cache"/undora-desktop_*.deb
cp {plumora}/undora-desktop_*_{debian}.deb "$cache/"
desktop=$(echo "$cache"/undora-desktop_*_{debian}.deb)
dpkg-deb --extract "$desktop" "$cache/desktop"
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
install -D -m 755 {programs}/undora-system "$root/usr/libexec/undora-system"
install -D -m 644 {license} "$root/usr/share/doc/undora/copyright"
sh "$parts/generate" "$root" "$cache/desktop"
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
# dpkg refuses to install a file that belongs to the desktop already.
for folder in "$cache/desktop" "$root"; do (cd "$folder" && find . ! -type d); done | sort | uniq -d > "$cache/twice"
[ ! -s "$cache/twice" ] || {{ echo "in undora and in undora-desktop:" >&2; cat "$cache/twice" >&2; exit 1; }}
rm "$cache/twice"
size=$(du -sk "$root" | cut -f1)
mkdir "$root/DEBIAN"
for part in "$parts/undora"/*; do
    [ "${{part##*/}}" != diverted ] || continue
    sed -e "/^@DIVERTED@$/{{r $parts/undora/diverted" -e "d}}" -e "s/@VERSION@/{ordered}/" \
        -e "s/@DESKTOP@/$(dpkg-deb --field "$desktop" Version)/" -e "s/@SIZE@/$size/" \
        -e "s/@ARCHITECTURE@/{debian}/" -e "s/@SPARE_KERNEL@/$(cat "$parts/spare-kernel")/" \
        "$part" > "$root/DEBIAN/${{part##*/}}"
done
chmod 755 "$root"/DEBIAN/p*
(cd "$root" && find etc -type f | sed 's|^|/|' | sort) > "$root/DEBIAN/conffiles"
dpkg-deb --root-owner-group -Zxz --build "$root" "$cache/undora_{version}_{debian}.deb"
rm -rf "$cache/undora" "$cache/desktop"
"#,
        cache = quote(&paths.cache),
        plumora = quote(&arch.plumora(&home)),
        license = quote(&linux::path(&project().join("LICENSE"))?),
        source = quote(&source),
        programs = quote(programs),
        version = env!("CARGO_PKG_VERSION"),
        // For dpkg only this is older than the final version: 0.2.0~rc1 comes before 0.2.0.
        ordered = env!("CARGO_PKG_VERSION").replacen('-', "~", 1),
        debian = arch.debian,
        serial = serial_script(arch),
    ))
}

/// Builds the desktop and the program of the system, and says how to make the packages out of them.
fn prepare(paths: &Paths) -> Result<String, String> {
    plumora::build(paths.arch)?;
    package_script(paths, &linux::path(&build_program(paths.arch)?)?)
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
    execute(&prepare(&paths)?, "the packages were not built")?;
    println!(
        "built, in {}:\n{}",
        paths.cache,
        linux::script(&format!("cd {} && ls *.deb", quote(&paths.cache)))?
    );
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
cp "$cache"/undora_*_{debian}.deb "$cache"/undora-desktop_*_{debian}.deb "$extra/undora-packages/"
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
        package = prepare(&paths)?,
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

/// The cargo of rustup, which chooses one toolchain for everything below it. Without that,
/// the file rust-toolchain.toml in some packages makes rustup change the toolchain during a build.
pub fn cargo() -> std::process::Command {
    std::process::Command::new("cargo")
}

pub fn unit_tests(arch: &Arch) -> Result<(), String> {
    let target = arch.target();
    let this = std::env::current_exe().map_err(|error| error.to_string())?;
    // The quotes of a literal string in TOML: a backslash of Windows stands for itself.
    let runner = format!("target.{target}.runner = ['{}', 'exec']", this.display());
    let status = cargo()
        .args(["test", "--quiet", "--target", &target, "--config", &runner])
        .args(["--package", "undora-system"])
        .current_dir(project())
        .status()
        .map_err(|error| format!("cannot start cargo: {error}"))?;
    if status.success() { Ok(()) } else { Err("the tests did not pass".to_string()) }
}

/// Builds the program of the system and returns its folder.
fn build_program(arch: &Arch) -> Result<PathBuf, String> {
    let target = arch.target();
    let status = cargo()
        .args(["build", "--release", "--target", &target])
        .args(["--package", "undora-system", "--target-dir"])
        .arg(project().join("target"))
        .current_dir(project())
        .status()
        .map_err(|error| format!("cannot start cargo: {error}"))?;
    if !status.success() {
        return Err(format!(
            "the program did not build; the target is added with: rustup target add {target}"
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
}
