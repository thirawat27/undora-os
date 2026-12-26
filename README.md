<p align="center"><img src="assets/logo/undora.svg" width="128" alt="The logo of Undora OS"></p>
<h1 align="center">Undora OS</h1>
<p align="center">A Linux desktop that speaks Thai from the start, comes back when it breaks, and moves to a new computer with you.</p>

![The desktop of Undora OS](docs/screenshots/desktop-light.png)

Undora OS is based on Debian 13 (trixie), with its Linux kernel and the usual `apt`.
Its own parts are written in Rust: the desktop, the `undora` command, the services behind it and the sounds.

> [!WARNING]
> **Still in development.** It has been tested in virtual machines only, never on a real computer, and does not
> support Secure Boot yet. The image from `cargo undora build` has the accounts `root` and `user` without a
> password. **Do not hand it out, and do not use it for real work.**

## Highlights

- **Updates that cannot break the computer:** a restore point is made before each change by `apt`. If the
  computer does not start, it goes back by itself.
- **Earlier versions of files:** right-click a file and choose "Earlier versions".
- **Move with one file:** `undora.toml` lists your programs, your settings and the dotfiles you choose.
- **Repair text typed in the wrong layout:** select `l;ylfu`, press Super+Backspace and get `สวัสดี`.
- **One theme for all apps:** switch between light and dark once. GTK, Qt and window frames follow.
- **AI on your terms:** AI programs connect through MCP and must ask before every change. Off at first.
- **Thai from the first start:** the desktop has 14 languages. In Thai it uses the Buddhist calendar, with
  weeks that begin on Monday.

There is more, such as copying text out of pictures, sending files to a phone and opening Windows programs.
[The tools](docs/tools.md) lists all of it, with how to use it and how to turn it off.

## Pictures of the real system

All of them were taken in a virtual machine. Most show the system in Thai.

<table>
<tr>
<td width="50%"><img src="docs/screenshots/desktop-dark.png" alt="Dark mode: one switch for the whole system"><br>Dark mode: one switch for the whole system</td>
<td width="50%"><img src="docs/screenshots/installer.png" alt="The installer: try the system first, then install it"><br>The installer: try the system first, then install it</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/search.png" alt="Press Super and type to find an app"><br>Press Super and type to find an app</td>
<td width="50%"><img src="docs/screenshots/panel.png" alt="The control panel, with the Thai calendar"><br>The control panel, with the Thai calendar</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/versions.png" alt="Earlier versions of a file"><br>Earlier versions of a file</td>
<td width="50%"><img src="docs/screenshots/send.png" alt="Send a file to a phone with a QR code"><br>Send a file to a phone with a QR code</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/ai.png" alt="An AI has to ask before every change"><br>An AI has to ask before every change</td>
<td width="50%"><img src="docs/screenshots/doctor.png" alt="Computer health, and how to repair what is wrong"><br>Computer health, and how to repair what is wrong</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/clipboard.png" alt="Clipboard history"><br>Clipboard history</td>
<td width="50%"><img src="docs/screenshots/tools.png" alt="Undora tools in one place"><br>Undora tools in one place</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/apps.png" alt="The basic apps come from Debian"><br>The basic apps come from Debian</td>
<td width="50%"><img src="docs/screenshots/arabic.png" alt="Languages written from right to left"><br>Languages written from right to left</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/login.png" alt="The login screen"><br>The login screen</td>
<td width="50%"><img src="docs/screenshots/console.png" alt="The terminal without a desktop"><br>The terminal without a desktop</td>
</tr>
</table>

## What an AI can do

Undora has an MCP server built in, so an AI program can work with the system through fixed tools.

| At once | Only after you allow it | Never through this server |
|---|---|---|
| Read the state of the system, disk and memory | Install or remove packages | Run shell commands |
| List failed services and installed packages | Make a restore point, or go back to one | Read or change your files |
| Search for packages, list restore points | Change the time zone | See the screen or use the keyboard |
| Repair text typed in the wrong layout | | Approve its own requests |

To connect one:

1. Turn on the service: `sudo undora ai on`
2. Give a user the right to ask: `sudo adduser <name> undora-ai`, then log in again
3. Set the AI program to start `undora ai serve` as an MCP server

`sudo undora ai off` turns it off. [What an AI can do](docs/ai.md) describes every tool, the approval and the limits.

## Build it and try it

You can build it on Windows through WSL2 with Debian, or directly on Debian. Tested: Windows 11 with WSL2.

### 1. Prepare

- [Rust](https://rustup.rs/) 1.92 or newer, and [Zig](https://ziglang.org/download/) (0.16.0 is used here)
- In Debian, the programs that build and run the image:

```sh
sudo apt install --no-install-recommends mkosi qemu-system-x86 qemu-utils ovmf
```

- The targets of Rust:

```sh
rustup target add x86_64-unknown-linux-musl x86_64-unknown-linux-gnu
```

If WSL has more than one system, set `UNDORA_WSL_DISTRO` to the one to use, such as `Debian`.

### 2. Build and run

| Command | What it does |
|---|---|
| `cargo undora build` | Builds the image. The first time it downloads more than 1 GB of packages |
| `cargo undora run` | Starts the image in the terminal. Changes are gone when it ends |
| `cargo undora unit` | Runs the unit tests of the `undora` command |
| `cargo undora test` | Starts the image and checks the whole system |
| `cargo undora test <name>` | Runs one check, such as `rollback` |

The image is on the Linux side at `~/.cache/undora/output/undora.raw`. `run` shows the terminal only.
To see the desktop, open that file in a virtual machine with UEFI and a screen.

## Everyday commands

```sh
undora doctor                       # what is wrong, and how to repair it
sudo undora restore-point create    # keep the present system
sudo undora restore-point list      # where you can go back to
sudo undora restore-point restore 3 # go back to number 3, at the next start
undora state export ~/my-computer   # write down this computer into a folder
```

Restore points leave out the files in `/home` and are on the same disk, so they do not replace a backup.

## What is where

| Folder | What it holds |
|---|---|
| `crates/undora` | The `undora` command and the `undorad` service |
| `crates/undora-desktop` | The bar, the menu, the control panel and the login screen |
| `crates/undora-sounds` | Makes the sounds of the system from code |
| `tools/undora-dev` | `cargo undora`, which builds and checks the image |
| `image` | The settings of `mkosi` and the files that go into the system |
| `assets` | The logo, the icons and the wallpapers |
| `docs` | The documents |

## Documents

- [The tools](docs/tools.md): how to use each one and how to turn it off
- [What an AI can do](docs/ai.md): the MCP tools, the approval and the limits
- [Roadmap](docs/ROADMAP.md): the state, what is missing, the rules of the design, and measurements
- [Design of stage 1](docs/superpowers/specs/2026-12-25-undora-stage1-bootable-image-design.md): the image and going back

## License

The code of this project is under [GPL-3.0-only](LICENSE). The packages from Debian have licenses of their own.
Undora OS is not a project of Debian and is not endorsed by Debian.
