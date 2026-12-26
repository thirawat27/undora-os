//! The architectures that Undora is built for, and the names that other programs give them.

/// One kind of processor.
#[derive(Debug, PartialEq)]
pub struct Arch {
    /// In the names of Debian's packages, and as the last word of a command.
    pub debian: &'static str,
    /// For mkosi.
    pub mkosi: &'static str,
    /// For Rust, QEMU and the folders of libraries.
    pub name: &'static str,
    /// The serial port, on which the checks work.
    pub serial: &'static str,
    /// What the virtual machine needs, with the Debian packages.
    pub programs: &'static [(&'static str, &'static str)],
    pub firmware: Firmware,
}

/// The firmware of the virtual machine, and a copy of its empty memory.
#[derive(Debug, PartialEq)]
pub struct Firmware {
    pub code: &'static str,
    pub memory: &'static str,
    /// The same with Secure Boot and the keys of Microsoft.
    pub checked_code: &'static str,
    pub checked_memory: &'static str,
}

static ARCHES: [Arch; 2] = [
    Arch {
        debian: "amd64",
        mkosi: "x86-64",
        name: "x86_64",
        serial: "ttyS0",
        programs: &[("qemu-system-x86_64", "qemu-system-x86"), ("/usr/share/OVMF/OVMF_CODE_4M.fd", "ovmf")],
        firmware: Firmware {
            code: "/usr/share/OVMF/OVMF_CODE_4M.fd",
            memory: "/usr/share/OVMF/OVMF_VARS_4M.fd",
            checked_code: "/usr/share/OVMF/OVMF_CODE_4M.ms.fd",
            checked_memory: "/usr/share/OVMF/OVMF_VARS_4M.ms.fd",
        },
    },
    Arch {
        debian: "arm64",
        mkosi: "arm64",
        name: "aarch64",
        serial: "ttyAMA0",
        programs: &[
            ("qemu-system-aarch64", "qemu-system-arm"),
            ("/usr/share/AAVMF/AAVMF_CODE.fd", "qemu-efi-aarch64"),
            // The network card needs it, but the package of QEMU for ARM only recommends it.
            ("/usr/share/qemu/efi-virtio.rom", "ipxe-qemu"),
        ],
        firmware: Firmware {
            code: "/usr/share/AAVMF/AAVMF_CODE.fd",
            memory: "/usr/share/AAVMF/AAVMF_VARS.fd",
            checked_code: "/usr/share/AAVMF/AAVMF_CODE.ms.fd",
            checked_memory: "/usr/share/AAVMF/AAVMF_VARS.ms.fd",
        },
    },
];

/// Takes the architecture from the end of a command. Without one it is that of this computer.
pub fn choose<'a>(words: &'a [&'a str]) -> Result<(&'static Arch, &'a [&'a str]), String> {
    if let Some((last, rest)) = words.split_last()
        && let Some(arch) = ARCHES.iter().find(|arch| arch.debian == *last)
    {
        return Ok((arch, rest));
    }
    of_computer(std::env::consts::ARCH).map(|arch| (arch, words))
}

fn of_computer(name: &str) -> Result<&'static Arch, String> {
    ARCHES.iter().find(|arch| arch.name == name).ok_or_else(|| {
        let known = ARCHES.each_ref().map(|arch| arch.debian).join(" or ");
        format!("this computer is {name}; name the architecture to build: {known}")
    })
}

impl Arch {
    /// Whether this computer runs its programs without emulation.
    pub fn is_native(&self) -> bool {
        self.name == std::env::consts::ARCH
    }

    /// The target of Rust for static programs.
    pub fn target(&self) -> String {
        format!("{}-unknown-linux-musl", self.name)
    }

    /// For programs that load the graphics driver, which a static program cannot do.
    pub fn desktop_target(&self) -> String {
        format!("{}-unknown-linux-gnu", self.name)
    }

    /// The variable with which cargo takes another linker for the desktop.
    pub fn linker_variable(&self) -> String {
        format!("CARGO_TARGET_{}_UNKNOWN_LINUX_GNU_LINKER", self.name.to_uppercase())
    }

    /// The folder in `/usr/lib` for the libraries of this architecture.
    pub fn libraries(&self) -> String {
        format!("{}-linux-gnu", self.name)
    }

    /// The target of zig, with the version of glibc in Debian trixie.
    pub fn glibc(&self) -> String {
        format!("{}.2.41", self.libraries())
    }

    /// The folder for the image and the caches. That of x86-64 was there first and has no name.
    pub fn cache(&self, home: &str) -> String {
        let folder = if self.debian == "amd64" { String::new() } else { format!("/{}", self.debian) };
        format!("{home}/.cache/undora{folder}")
    }

    /// The options of QEMU for a machine, `checked` with Secure Boot.
    pub fn machine(&self, checked: bool) -> String {
        self.machine_with(checked, if self.is_native() { "kvm:tcg" } else { "tcg" })
    }

    fn machine_with(&self, checked: bool, accel: &str) -> String {
        let code = if checked { self.firmware.checked_code } else { self.firmware.code };
        let kind = match (self.name, checked) {
            ("x86_64", false) => format!("q35,accel={accel} -cpu max -smp 2 -m 2048"),
            // Only its firmware may write into the memory with the keys.
            ("x86_64", true) => format!(
                "q35,accel={accel},smm=on -cpu max -smp 2 -m 2048 \
                 -global driver=cfi.pflash01,property=secure,value=on"
            ),
            // This machine has no screen, keyboard and mouse by itself.
            _ => format!(
                "virt,gic-version=max,accel={accel} -cpu max -smp 2 -m 2048 \
                 -device virtio-gpu-pci -device qemu-xhci -device usb-kbd -device usb-tablet"
            ),
        };
        format!("-machine {kind} -device virtio-rng-pci -drive if=pflash,format=raw,readonly=on,file={code}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_word_chooses_the_architecture() {
        let (arch, rest) = choose(&["build", "arm64"]).unwrap();
        assert_eq!((arch.name, rest), ("aarch64", &["build"][..]));
        let (arch, rest) = choose(&["test", "rollback", "amd64"]).unwrap();
        assert_eq!((arch.name, rest), ("x86_64", &["test", "rollback"][..]));
        // Only the last word, and only the names of Debian.
        let here = of_computer(std::env::consts::ARCH).unwrap();
        for words in [&["build"][..], &["arm64", "build"], &["build", "aarch64"], &[]] {
            assert_eq!(choose(words).unwrap(), (here, words));
        }
    }

    #[test]
    fn a_computer_builds_for_itself() {
        assert_eq!(of_computer("x86_64").unwrap().debian, "amd64");
        assert_eq!(of_computer("aarch64").unwrap().debian, "arm64");
        assert!(of_computer("riscv64").unwrap_err().contains("amd64 or arm64"));
    }

    #[test]
    fn names_for_x86_64_stay_as_they_were() {
        let arch = of_computer("x86_64").unwrap();
        assert_eq!(arch.target(), "x86_64-unknown-linux-musl");
        assert_eq!(arch.desktop_target(), "x86_64-unknown-linux-gnu");
        assert_eq!(arch.glibc(), "x86_64-linux-gnu.2.41");
        assert_eq!(arch.linker_variable(), "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER");
        assert_eq!(arch.cache("/root"), "/root/.cache/undora");
        assert_eq!(
            arch.machine_with(false, "kvm:tcg"),
            "-machine q35,accel=kvm:tcg -cpu max -smp 2 -m 2048 -device virtio-rng-pci \
             -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd"
        );
        assert_eq!(
            arch.machine_with(true, "kvm:tcg"),
            "-machine q35,accel=kvm:tcg,smm=on -cpu max -smp 2 -m 2048 \
             -global driver=cfi.pflash01,property=secure,value=on -device virtio-rng-pci \
             -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.ms.fd"
        );
    }

    #[test]
    fn arm64_has_names_and_a_folder_of_its_own() {
        let arch = of_computer("aarch64").unwrap();
        assert_eq!(arch.target(), "aarch64-unknown-linux-musl");
        assert_eq!(arch.glibc(), "aarch64-linux-gnu.2.41");
        assert_eq!(arch.linker_variable(), "CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER");
        assert_eq!(arch.cache("/root"), "/root/.cache/undora/arm64");
        let machine = arch.machine_with(true, "tcg");
        assert!(machine.starts_with("-machine virt,") && machine.contains("accel=tcg "));
        assert!(machine.ends_with("file=/usr/share/AAVMF/AAVMF_CODE.ms.fd"));
    }

    #[test]
    fn only_the_architecture_of_this_computer_gets_kvm() {
        for arch in &ARCHES {
            assert_eq!(arch.machine(false).contains("kvm"), arch.is_native());
        }
    }
}
