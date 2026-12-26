# Undora OS stage 1: an image that starts and has apt

Date: 2026-12-25. State: approved. This is the design as it was approved; the present state is in the
[roadmap](../../ROADMAP.md).

## Goal and reason

Undora is a desktop system with the Linux kernel and `apt`, based on Debian 13 (trixie). Its own parts are written in Rust.

Stage 1 makes a firm base: an image that is built with one command, starts, can install programs, and
**still starts after `apt` has updated the kernel**. The last point matters most, because every later stage depends on it.

Undora differs from other distributions in that it can go back when it breaks. This stage therefore also has to prove
that the disk layout and the boot process support that.

### In this stage
- A disk image for x86_64 with UEFI that starts to a text screen in QEMU
- The tool `undora`, written in Rust, with the commands `build`, `run` and `test`
- Automatic tests that start the real system in QEMU
- A Btrfs disk that can hold restore points, and a test which proves that an earlier one starts even after the kernel changed

### Not in this stage
- Stage 2: the Rust tool that makes restore points before every `apt`, deletes old ones and makes the boot menu
  (here the test does these steps itself, to prove that they work)
- Stage 2: name and logo in `os-release`, Thai, `.deb` packages and our own `apt` repository
- Stage 2: the portable state; stage 3: one theme for all apps (see the [roadmap](../../ROADMAP.md))
- Stages 3 to 5: desktop, installer, real computers, Secure Boot, release
- Old BIOS, and ARM
- Other projects of the owner: Undora is separate, shares no code or apps with them, and does not change them

### What counts as a failure even if it starts
- Changing or forking Debian's `apt`, `dpkg`, `systemd` or kernel
- Having to repair boot files by hand after a kernel update
- Handing out the image of this stage, because root gets in without a password

## Approaches that were considered

| Approach | Gain | Loss |
|---|---|---|
| **A. Debian + our own layer (chosen)** | `apt` and security fixes come from Debian | Bound to the releases of Debian |
| B. A read-only system, updated as a whole image | Easy to go back | Conflicts with the usual `apt install` |
| C. Build everything, then add `apt` | Teaches the most | All packages have to be maintained |

The owner of the project chose A, as a desktop system, on 2026-12-25 and approved this document the same day.

## Design

### Folders

```
undora-os/
├── Cargo.toml
├── .cargo/config.toml     # makes `cargo undora ...` work
├── image/
│   ├── mkosi.conf         # packages and settings of the image
│   ├── mkosi.repart/      # partitions
│   └── mkosi.extra/       # files that are laid over the system
├── tools/undora-dev/      # the Rust tool
└── docs/
```

### The tool `undora`

| Command | What it does |
|---|---|
| `cargo undora build` | Builds the image with `mkosi` |
| `cargo undora run` | Starts the image in QEMU for a person. Changes are gone when it ends |
| `cargo undora test` | Starts it in QEMU and checks everything under "What has to pass" |

- On Windows it calls `mkosi` and QEMU inside WSL. On Linux it calls them directly.
- The source is on drive D, but the working files and the image are in the ext4 of WSL (`~/.cache/undora/`), because NTFS
  through WSL keeps Linux file rights only partly and is slower.
- If a program is missing, it names the package and the command to install it, and stops. It installs nothing itself.

### What is in the image
- `mkosi` 25.3 from Debian, with `Distribution=debian` and `Release=trixie` written out
- Main packages: `linux-image-amd64`, `initramfs-tools`, `systemd`, `systemd-boot`, `apt`,
  `btrfs-progs`, `network-manager`, `ca-certificates`
- `apt` sources: trixie, trixie-updates and trixie-security. Backports are off
- Name `undora`, time zone Asia/Bangkok, language `C.UTF-8`
- root is logged in automatically, on the screen and the serial port, in the development image only. No SSH

### Disk and boot
- GPT with two partitions: an ESP of 1 GB (room for several kernels) and Btrfs, on a disk of 8 GB
- The ESP is mounted at `/efi`, so that `/boot` is in Btrfs and is kept with a restore point
- Btrfs has these subvolumes:

| Subvolume | Mounted at | Goes back with the system? |
|---|---|---|
| `@` | `/` | Yes, with the database of `dpkg`, so that the list of packages matches the files |
| `@home` | `/home` | No. The user's files must not disappear |
| `@log` | `/var/log` | No. It is needed to find out what broke |
| `@snapshots` | `/.snapshots` | Holds the restore points |

- The boot entry names `rootflags=subvol=@`. The entry of a restore point names the subvolume of that point.
- `systemd-boot` is used, because Debian's package has scripts in `/etc/kernel/postinst.d/`, `/etc/kernel/postrm.d/` and
  `/etc/initramfs/post-update.d/` that call `kernel-install` whenever `apt` changes the kernel.
- The boot part of `mkosi` is off (`Bootable=no`), and a build script calls Debian's `kernel-install` instead. `mkosi` writes
  boot entries in a form of its own that `apt` does not look after.

### Going back
The kernel is on the ESP, but its modules are in Btrfs, and both must have the same version. Therefore:

1. When a restore point is made, the kernel and initrd in use are copied to a folder of that point on the ESP, apart from
   what `kernel-install` looks after. When `apt` removes the old kernel, the files of the restore point stay.
2. The boot entry of the point refers to this kernel and to the subvolume of the point.
3. Before a new point is made, the free space on the ESP is checked. If it is not enough, it stops and says why. It must never
   write half of it.

A restore point is not a backup, because it is on the same disk. If the disk fails, both are lost.

## What has to pass

`cargo undora test` works through the serial port, on a temporary copy of the image.

1. It reaches the prompt within 120 seconds, and `systemctl is-system-running` says `running`
2. It gets an IP address and can look up names
3. `apt update` works and sees all three sources
4. `apt install hello` works, the program runs, and it can be removed
5. Install another kernel from trixie-backports (on in the test only) and restart; `uname -r` shows the new one
6. The old kernel can be chosen and starts
7. After the new kernel is removed, its boot entry and files are gone and the system still starts
8. Going back: make a restore point, write a file in `/home`, install `hello`, change the kernel and remove the old one. Then
   start the restore point: the old kernel runs and can load modules, `hello` is gone, `dpkg --audit` finds nothing, and the
   file in `/home` is still there
9. Failures: without a network it still reaches the prompt; a missing image or program gives a message that says what to do; a
   system that hangs runs into a time limit and QEMU is closed properly

What needs no start, such as turning Windows paths into WSL paths and reading the serial port, has unit tests.

## Risks and the way back

| Risk | Answer |
|---|---|
| The boot entries of `mkosi` may not have the form of `kernel-install`; the manual does not say | Prove 5 to 8 first. If they fail, let `kernel-install` make the entries during the build. If that fails too, come back and propose GRUB |
| The ESP fills up with kernels of several points | Measure the size of one point here, and set the largest number of points from it in stage 2 |
| `df` may show the wrong free space on Btrfs, because restore points hold old files | Use `btrfs filesystem usage` in the tests and in the tool of stage 2 |
| Builds on different days get different versions, because the manual of `mkosi` 25.3 has no `Snapshot=` | Keep a list of the packages and their versions with every image |

This work touches no real partition of the computer. To undo it, delete `~/.cache/undora/` and remove the packages that were
installed in WSL.

## Checked on 2026-12-25
- WSL on this computer can create and mount Btrfs, and a restore point keeps the old contents (tried on a 300 MB disk file)
- `btrfs-progs` in Debian 13 is 6.14; `DefaultSubvolume=` of `systemd-repart` needs 6.12 or newer
- No image of Undora had been built or started yet

## What has to be installed in WSL

`mkosi`, `qemu-system-x86` and `ovmf`, with what they depend on, all from Debian.

## Decided by the author, open to change
- `systemd-boot` instead of GRUB
- `/home` and `/var/log` do not go back with the system
- The tool is in Rust from the first stage
- `network-manager`, because the desktop of stage 3 needs it
- Thai waits for stage 2, because the text screen of Linux cannot place Thai vowels and tone marks
- The license is GPL-3.0

## Left to the builder
The modules inside `tools/undora-dev`, the Rust libraries, and the details of the QEMU settings
