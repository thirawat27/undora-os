<p align="center"><img src="assets/logo/undora.svg" width="128" alt="The logo of Undora OS"></p>
<h1 align="center">Undora OS</h1>
<p align="center">A Linux desktop that gets back up by itself after a bad update, lets you try programs before you install them, and moves to a new computer with you.</p>
<p align="center">Made by <a href="https://github.com/thirawat27">Thirawat27</a></p>

![Half a minute with Undora OS: the start menu, windows that arrange themselves, the overview, the panel, dark mode and the accent color](docs/screenshots/tour.webp)

Undora OS keeps a way back before every change of its programs. If the computer does not start after an update, it takes
that way by itself. You install programs with the usual `apt` or from the store, with everything that Debian has.
Its own parts are written in Rust: Plumora, which is its desktop, the `undora` command, the services behind it, the mouse pointers and the sounds.

> [!IMPORTANT]
> **Development is paused.** The work goes into [Plumora](https://github.com/thirawat27/plumora), the desktop of Undora OS,
> which also runs on other distributions. Until Undora OS is taken up again, it gets no new features, and newer versions of
> Plumora do not come to it.

> [!WARNING]
> **An early version.** It has been tested in virtual machines only, not yet on a real computer. Try it from a USB stick
> first, and back up your files before you install it.

## Highlights

- **Updates that cannot break the computer:** a restore point is made before each change by `apt`. If the
  computer does not start, it goes back by itself.
- **Try before you install:** type the name of a program in the start menu and run it in a copy of the system.
  Afterwards you keep it, or nothing of it is left.
- **A diary of the computer:** what changed, when, and whether you or an AI did it, with the way back beside it.
- **Every screen is a desktop of its own:** each one has its own workspaces, bar and overview, with one mouse and one
  keyboard for all. Change the workspace on one screen, and the others stay as they are.
- **A stage for others:** Super+P keeps the bar, icons and messages off the projector, and Super+Shift+P holds its
  picture while you prepare what comes next.
- **Windows that arrange themselves:** Super+T shares the screen between them, in halves, in a row or one at a time.
- **Usable without seeing the screen:** Super+Alt+R starts a screen reader that reads the whole desktop aloud, also at the
  login. Every part is reached with the keyboard, keys can stay pressed, and the number pad can move the pointer.
- **Extensions in a closed room:** the weather, breaks and the time elsewhere are there, and anybody can write one. Each
  gets only what you allowed, and no more than its share of the computer.
- **A lock that stays shut:** it stands before the computer sleeps, and a crash does not open it. Leave a note on it for
  others, and see what plays and how much you have missed.
- **A closed room for programs you do not trust:** `undora contain` runs one without your files, without the network and
  without a look at the rest of the screen.
- **Programs rise again:** Super+Z brings back what you closed last. A nest opens a whole set of programs together.
- **Earlier versions of files:** right-click a file and choose "Earlier versions".
- **Backup by plugging a disk in:** the home folder is kept encrypted on any USB disk, which keeps its own files.
- **Come from Windows with your files:** copy folders and bookmarks from the Windows on the same computer.
- **A guest login:** anyone can use the computer without a password, and nothing they save stays.
- **Move with one file:** `undora.toml` lists your programs, the look of your desktop and the dotfiles you choose.
- **Repair text typed in the wrong layout:** select `l;ylfu`, press Super+Backspace and get `สวัสดี`.
- **One theme for all apps:** switch between light and dark once. GTK, Qt and window frames follow.
- **Ready for quantum computers:** `apt` and other programs with OpenSSL agree on keys with ML-KEM where the other side
  can. [Security](docs/security.md) says what is protected and what is not yet.
- **AI on your terms:** connect any AI program through MCP. Its tools reach programs, windows, sound, network, settings,
  packages and services, and it asks before every change unless you allow it more for some hours. Say yes once to a whole
  task, and the bar shows each step and stops it. Off at first.
- **At home in 128 languages:** the desktop speaks them, and the tools of the system 62 of them, with the calendar, the first day of the week and the
  direction of writing of each. Any other is one file that you can write yourself. The programs have all of Debian's.

## Everything it can do

| | |
|---|---|
| **Plumora, the desktop** | Floating bar with previews of windows, start menu with search and favorites, panel, overview, icons, signs of programs in the background, a clock that fits the wallpaper, a sky that follows the time of day, notes, photos and more things for the desktop ([guide](https://github.com/thirawat27/plumora/blob/main/docs/desktop.md)) |
| **Windows** | Arranged freely, in halves or quarters, as main and side, in a row or one at a time, up to nine workspaces with names, a place to put windows aside, corners and swipes that do what you choose, movement, and frames in the accent colour |
| **Several screens** | A desktop for each screen, jumping between them, swapping them, a stage with a held picture, mirroring, and windows that return when a screen is plugged in again |
| **Your own look** | Light and dark, also by the time of day, any colour for accent, pointer and background, own pictures that change by themselves, the bar above or below, hidden or in the middle, fonts, round corners, solid panels or frosted glass, text size, and contrast |
| **Settings** | More than 30 pages with one search: where windows open and their buttons go, every key of the desktop and keys of your own, what starts at the login, night light, and the name of the computer |
| **Messages** | With their pictures, all buttons and a line for an answer, together for each program in the panel, rules for each program, and "Do not disturb" by itself |
| **Calendar** | Appointments from files, from the web, from a server such as Nextcloud and your own, with a reminder before them |
| **Accessibility** | A screen reader, sticky, slow and repeated keys, a pointer moved by keys, clicks by resting, a flash in place of sounds, a magnifier, more contrast, and a keyboard on the screen |
| **Search** | Programs, open windows, actions, files, settings, sums, units, timers, and programs that are not installed yet |
| **New computers** | A recent kernel for new graphics cards, Wi-Fi and laptops, which starts with Secure Boot on, and a long-term one as a spare in the boot menu |
| **Safety net** | Restore points before each change, going back by itself, earlier versions of files, encrypted backups, a diary, a health check, and a check of the whole disk every month |
| **Programs** | LibreOffice, Firefox and tools for files, pictures, music and disks from the start, `apt` and the store with everything in Debian, a message when there are updates, a trial before installing, and on request Flathub, non-free programs and Windows programs through Wine |
| **Moving in** | Files and bookmarks from Windows, the programs and settings of an earlier computer, and an installer that lets you try first |
| **Devices** | Firmware for Wi-Fi and graphics, new firmware for the computer itself in the store, mobile data, networks with their passwords, VPN and a hotspot in the panel, printers, scanners, Bluetooth, sound for each program, a question when a USB stick, a card or a camera is plugged in, touchpads, pens, files to a phone by QR code, and KDE Connect |
| **Tools** | Screenshots with a pen, screen recording, colors from the screen, emoji, music in the panel, a keyboard on the screen, text out of pictures in 14 languages, clipboard history, repair of the wrong layout, timer and focus |
| **Resources** | The program in front goes first, compressed memory, energy modes, staying awake when you or a film want it, times of their own for the cable and the battery, and if the memory is full, only the program that fills it is closed |
| **Privacy** | Nothing is sent anywhere by itself, only the lists of new versions are fetched, a guest login that leaves nothing, a lock screen, and keys that resist quantum computers |
| **AI** | An MCP server with fixed tools, three levels of what an AI may do by itself, tasks in one folder, and a button that stops it |
| **Languages** | 128, of which 114 were translated by a machine and wait for native speakers. In 66 of them the tools of the system still speak English; Arabic, Hebrew, Persian, Urdu and five more from right to left, the Thai calendar, and input for Chinese, Japanese and Korean |

[The desktop](https://github.com/thirawat27/plumora/blob/main/docs/desktop.md) has all keys and every page of the settings, [The tools](docs/tools.md) says how to use each
tool and how to turn it off, and [The commands](docs/commands.md) lists what works in a terminal.

### The keys to know first

| Key | What it does | Key | What it does |
|---|---|---|---|
| Super | Start menu and search | Super+T | Arrange the windows |
| Super+Tab | Overview | Super+1 to 9 | Workspace |
| Super+A | Panel | Super+\` | Next screen |
| Super+N | Messages | Super+L | Lock the screen |
| Alt+F2 | Run a command | Super+Alt+R | Screen reader |
| Super+I | Settings | Super+P | Stage for others |
| Super+V | Clipboard history | Super+Z | Bring back what was closed |
| Super+Shift+S | Screenshot | Super+Backspace | Repair the wrong layout |
| Super+. | Emoji | Super+/ | All keys |

### What it cannot do yet

- It has not run on a real computer. Secure Boot, the encrypted disk and the firewall have been tested in virtual
  machines only.
- The screen reader has not been tried by people who need one. It has a voice for 91 of the 128 languages, and
  none for the others, such as Filipino, Khmer, Lao and Mongolian.
- The glass of the panels shows the wallpaper, not the windows behind them. There are no tabs for windows.
- The graphics card should support Vulkan. Without one, the processor draws and everything moves less smoothly.

## Pictures of the real system

All of them were taken in a virtual machine. The system speaks English in them, and Arabic in the two that
show writing from right to left.

<table>
<tr>
<td width="50%"><img src="docs/screenshots/desktop-light.png" alt="The desktop"><br>The desktop</td>
<td width="50%"><img src="docs/screenshots/desktop-dark.png" alt="Dark mode: one switch for the whole system"><br>Dark mode: one switch for the whole system</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/menu.png" alt="The start menu"><br>The start menu</td>
<td width="50%"><img src="docs/screenshots/search.png" alt="Type to find a program, a file or a setting, or to do a sum"><br>Type to find a program, a file or a setting, or to do a sum</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/panel.png" alt="The control panel, with the calendar"><br>The control panel, with the calendar</td>
<td width="50%"><img src="docs/screenshots/notices.png" alt="Messages, each with an icon of its own"><br>Messages, each with an icon of its own</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/overview.png" alt="All windows at once as they look now, and four workspaces"><br>All windows at once as they look now, and four workspaces</td>
<td width="50%"><img src="docs/screenshots/tiled.png" alt="Windows that arrange themselves, if you want"><br>Windows that arrange themselves, if you want</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/settings.png" alt="The settings in one place"><br>The settings in one place</td>
<td width="50%"><img src="docs/screenshots/settings-dark.png" alt="Any color for the accent, here in dark mode"><br>Any color for the accent, here in dark mode</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/settings-bar.png" alt="The bar as you like it"><br>The bar as you like it</td>
<td width="50%"><img src="docs/screenshots/languages.png" alt="The languages, with a search"><br>The languages, with a search</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/try.png" alt="Try a program out before it is installed"><br>Try a program out before it is installed</td>
<td width="50%"><img src="docs/screenshots/try-keep.png" alt="Afterwards, keep it or leave no trace of it"><br>Afterwards, keep it or leave no trace of it</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/ai.png" alt="At first an AI has to ask before every change"><br>At first an AI has to ask before every change</td>
<td width="50%"><img src="docs/screenshots/ai-settings.png" alt="You choose what an AI may do"><br>You choose what an AI may do</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/versions.png" alt="Earlier versions of a file"><br>Earlier versions of a file</td>
<td width="50%"><img src="docs/screenshots/diary.png" alt="What has changed on the computer, and the way back"><br>What has changed on the computer, and the way back</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/doctor.png" alt="Computer health, and how to repair what is wrong"><br>Computer health, and how to repair what is wrong</td>
<td width="50%"><img src="docs/screenshots/security.png" alt="What protects the computer, and what does not"><br>What protects the computer, and what does not</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/send.png" alt="Send a file to a phone with a QR code"><br>Send a file to a phone with a QR code</td>
<td width="50%"><img src="docs/screenshots/clipboard.png" alt="Clipboard history"><br>Clipboard history</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/tools.png" alt="Undora tools in one place"><br>Undora tools in one place</td>
<td width="50%"><img src="docs/screenshots/people.png" alt="Other people on the same computer"><br>Other people on the same computer</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/login.png" alt="The login screen"><br>The login screen</td>
<td width="50%"><img src="docs/screenshots/lock.png" alt="The lock screen, in your color"><br>The lock screen, in your color</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/login-arabic.png" alt="The login in Arabic"><br>The login in Arabic</td>
<td width="50%"><img src="docs/screenshots/arabic.png" alt="Languages written from right to left"><br>Languages written from right to left</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/installer.png" alt="The installer: try the system first, then install it"><br>The installer: try the system first, then install it</td>
<td width="50%"><img src="docs/screenshots/apps.png" alt="The basic apps come from Debian"><br>The basic apps come from Debian</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/terminal.png" alt="The terminal"><br>The terminal</td>
<td width="50%"><img src="docs/screenshots/console.png" alt="The terminal without a desktop"><br>The terminal without a desktop</td>
</tr>
</table>

## What an AI can do

Undora has an MCP server built in, so an AI program can work with the system through fixed tools.

It can read the state of the system without asking. An administrator chooses how much more it may do by itself:

| Level | Use the desktop: programs, windows, sound, settings, network | Change the system: packages, services, firewall |
|---|---|---|
| **Ask first**, the usual one | Asks each time | Asks each time, and needs the password |
| **Helper** | By itself | Asks each time, and needs the password |
| **Automatic** | By itself | Installs and updates by itself. Asks before it removes something, goes back, protects less, or touches a service, except to restart one that failed |

- **A task** gets one yes for its goal and steps, also at the lowest level. It ends after two hours at most. Changes of the
  system still follow the level. If it names a folder, the AI can read, write, move and trash the files in it, and it always
  asks for that folder.
- **It always asks**, at every level, before it opens a link or a file, moves or trashes a file outside the folder of its
  task, ends a program, or turns the computer off.
- **There is no tool** to run a shell command, read or write what is in other files, see the screen, use the keyboard, or
  approve its own requests.
- A higher level ends by itself, after 8 hours unless you choose another time. **Stop** ends it at once.

This limits only what goes through Undora. An AI program that has a terminal of its own has your rights there.

To connect one, open "AI programs" in the settings, turn it on, and paste the connection into the AI program. The same
switch turns it off. [What an AI can do](docs/ai.md) describes every tool, the approval and the limits.

## Install it

Download the ISO from the [latest release](https://github.com/thirawat27/undora-os/releases/latest), write it to a USB stick, and
start the computer from it. You can try the system first, and install it on the desktop or in the terminal.
[Install Undora OS](docs/installing.md) has the steps. They have only been tested in virtual machines.

**Only Plumora, the desktop, on a Debian 13 that you have already:** download one small file, open it to
install it, and then install the package `plumora`. Your files and your other desktops stay as they are.
[The steps](docs/installing.md#install-only-the-desktop-on-debian-13), also for Ubuntu, Arch, Fedora and openSUSE

**In a container,** for scripts and tests, on amd64 and arm64:

```sh
docker run --rm -it ghcr.io/thirawat27/undora-os
```

This is a terminal with `apt`, everything in Debian and the packages of Undora. There is no desktop in it, and no restore points:
a container has the kernel of the computer it runs on. [More about it](docs/installing.md#in-a-container)

## Build it and try it

You can build it on Windows through WSL2 with Debian, or directly on Debian. Tested: Windows 11 with WSL2.
The image of `cargo undora build` is for development only: `root` and `user` can log in without a password. Do not hand it out.

### 1. Prepare

- [Rust](https://rustup.rs/) 1.92 or newer, and [Zig](https://ziglang.org/download/) (0.17.1 is used here)
  - Nothing here is written in Zig. `zig cc` only links the Rust desktop for Linux, so that it can be built on Windows
    without a separate Linux toolchain. It is not part of the system
- In Debian, the programs that build and run the image:

```sh
sudo apt install --no-install-recommends ca-certificates curl librsvg2-bin mkosi ovmf qemu-system-x86 \
    qemu-utils apt-utils gnupg xz-utils
```

  The last three are for the check `updates` and for `cargo undora release`. If you build directly on Debian, Rust also
  needs `gcc` and `libc6-dev`.

- The targets of Rust:

```sh
rustup target add x86_64-unknown-linux-musl x86_64-unknown-linux-gnu
```

For ARM64 computers with UEFI, the same with other names. This image was started and checked in an emulated
computer only, not on a real one. There the check `desktop` fails, because it wants every view within a second and the
emulated processor needs about twelve. It is built best on such a computer:

```sh
sudo apt install --no-install-recommends librsvg2-bin mkosi qemu-system-arm qemu-utils qemu-efi-aarch64 ipxe-qemu
rustup target add aarch64-unknown-linux-musl aarch64-unknown-linux-gnu
```

To build for another architecture than that of the computer, Debian also needs `qemu-user-binfmt`, which runs the
programs of the packages slowly.

If WSL has more than one system, set `UNDORA_WSL_DISTRO` to the one to use, such as `Debian`.

### 2. Build and run

| Command | What it does |
|---|---|
| `cargo undora build` | Builds the image. The first time it downloads more than 1 GB of packages |
| `cargo undora package` | Builds only the packages `plumora` and `undora`, with which installed systems are updated |
| `cargo undora release` | Builds the image for a USB stick, in which nobody can log in as `root` without a password |
| `sudo sh tools/make-iso.sh <undora.raw> <new file.iso>` | Makes an ISO out of the image of `release`, in Debian ([how](docs/releasing.md#an-iso)) |
| `cargo undora run` | Starts the image in the terminal. Changes are gone when it ends |
| `cargo undora unit` | Runs the unit tests of `undora-system` |
| `cargo undora test` | Starts the image and checks the whole system |
| `cargo undora test <name>` | Runs one check, such as `rollback` |

The last word can be the architecture, `amd64` or `arm64`, as in `cargo undora build arm64`. Without it, it is that of the
computer.

**To work on the desktop too,** get [Plumora](https://github.com/thirawat27/plumora) and name its folder:

```sh
UNDORA_PLUMORA=../plumora cargo undora build
```

If you also change a crate that both use, add this to `.cargo/config.toml`, and do not commit it or the change it makes in `Cargo.lock`:

```toml
[patch."https://github.com/thirawat27/plumora"]
undora-shared = { path = "../plumora/crates/undora-shared" }
undora-words = { path = "../plumora/crates/undora-words" }
```

The image is on the Linux side at `~/.cache/undora/output/undora.raw`, and the one for ARM64 at
`~/.cache/undora/arm64/output/undora.raw`. `run` shows the terminal only.
To see the desktop, open that file in a virtual machine with UEFI and a screen.

## Everyday commands

```sh
undora doctor                       # what is wrong, and how to repair it
sudo undora restore-point create    # keep the present system
sudo undora restore-point list      # where you can go back to
sudo undora restore-point restore 3 # go back to number 3, at the next start
undora try gimp                     # run a program before you install it
undora diary                        # what has changed, and who did it
undora state export ~/my-computer   # write down this computer into a folder
```

Restore points leave out the files in `/home` and are on the same disk, so they do not replace a backup.
For that, plug a USB disk in or see [Backup to another disk](docs/tools.md).

## What is where

| Folder | What it holds |
|---|---|
| [thirawat27/plumora](https://github.com/thirawat27/plumora) | Plumora, the desktop, with the `undora` command, the icons, the sounds and the wallpapers. `Cargo.toml` names the commit that goes into the image |
| `crates/undora-system` | What the command hands over to the rest of the system: restore points, backups, AI and the `undorad` service |
| `tools/undora-dev` | `cargo undora`, which builds and checks the image |
| `tools` | The scripts that make the ISO and the `apt` repository |
| `image` | The settings of `mkosi` and the files that go into the system |
| `docker` | The image for containers |
| `assets` | The logo |
| `web` | The web page |
| `docs` | The documents |

## Documents

- [Install Undora OS](docs/installing.md): the USB stick, both ways to install, and the desktop or the terminal
- [The desktop](https://github.com/thirawat27/plumora/blob/main/docs/desktop.md): windows, screens, every page of the settings, and all keys
- [The tools](docs/tools.md): how to use each one and how to turn it off
- [The commands](docs/commands.md): what works in a terminal
- [What Plumora asks of the system](https://github.com/thirawat27/plumora/blob/main/docs/plumora.md): the contract between the desktop and the rest, for who changes one
- [Security](docs/security.md): quantum computers, the network, and what is missing
- [What an AI can do](docs/ai.md): the MCP tools, the approval and the limits
- [Updates and releases](docs/releasing.md): the signing key, how a version is made, and the way back
- [Changelog](CHANGELOG.md)
- [Roadmap](docs/ROADMAP.md): the state, what is missing, the rules of the design, and measurements
- [Design of stage 1](docs/superpowers/specs/2026-12-25-undora-stage1-bootable-image-design.md): the image and going back

## Author

Undora OS is made by [Thirawat27](https://github.com/thirawat27). Follow the profile on GitHub to hear about new versions.

## License

The code of this project is under [GPL-3.0-only](LICENSE). The packages from Debian have licenses of their own.
Undora OS is not a project of Debian and is not endorsed by Debian.
