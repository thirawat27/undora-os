# Roadmap of Undora OS

Last updated: 2026-12-26. This page gives the overview and the order. Details of a stage are in its design document.

## What Undora is

A Linux desktop that Thai people can use right away, that comes back when it breaks, and that moves to a new
computer as a whole.

| Selling point | State | Stage |
|---|---|---|
| Going back to an earlier system | Done | Base in 1, automatic in 2 |
| Portable state of the computer | Command and screen done, installer not yet | 2 (command), 3 (screen), 4 (installer) |
| One theme for all apps | Done | 3 |
| Easy like Windows, but more flexible | Done | 3 |
| Any AI can control the computer, with a person who approves | Done | 2 (command), 3 (screen) |
| Sounds of its own | Done | 3 |
| Thai works well from the first start | Done | 2 and 3 |
| Says in Thai what will happen before something is installed | Proposal | 3 |

## The stages

1. **Base:** an image that starts, has `apt` and can go back
   ([design document](superpowers/specs/2026-12-25-undora-stage1-bootable-image-design.md))
2. **Identity and state:** name, logo, Thai, our own `apt` repository, automatic restore points and the portable state
3. **Desktop:** bar, launcher, settings, app store and one theme for all apps
4. **Installer:** try it first and then install it, as Ubuntu does, optionally from the state of an earlier computer
5. **Release:** real computers, Secure Boot and updates
6. **Final polish:** performance, and then tools that set Undora apart. It begins when stages 1–4 have passed all
   checks, and comes before the release ([details](#final-polish))

On 2026-12-26, stages 1–4 and 6 work in a virtual machine. Still missing: our own `apt` repository, installing from
the state of an earlier computer, and all of stage 5. It has never run on a real computer. The image that is built now
is for development only. Do not hand it out: `root` and `user` can log in without a password.

## Portable state (Declarative Dotfiles & Portable OS State)

One file describes what this computer has. Used on a new computer, it brings back the same environment.

### What the user sees

```toml
# undora.toml, as `undora state export` writes it
version = 1

[packages]
install = ["git", "gimp", "vlc"]

[system]
timezone = "Asia/Bangkok"

[[dotfiles]]
source = "dotfiles/.gitconfig"
target = "~/.gitconfig"
```

| Command | What it does |
|---|---|
| `undora state export` | Writes the file from this computer |
| `undora state diff` | Shows how this computer differs from the file, and changes nothing |
| `undora state apply` | Shows what will change, waits for a yes, makes a restore point and does it |

### Rules
- `export` keeps only packages that the user meant to install, not those that came along.
- Dotfiles are only the files the user chooses. It never sweeps up `/home`, and never keeps SSH keys, passwords or tokens.
- If a target file was changed, the user decides. Nothing is overwritten silently.
- A second `apply` changes nothing. It does not remove what the file did not install, unless the user says so.
- What belongs to one computer, such as drivers, partitions and its name, is not in the main file.
- The first version cannot run scripts from the file, because a file from someone else would then run code.
- `apt` sources from outside must be shown clearly and confirmed separately. They are not supported yet.

### Limits
- You get the same programs, but in the versions Debian has that day. It is not a bit-for-bit copy as in NixOS.
- A restore point covers the system but not `/home`, so old dotfiles are kept separately before they are replaced.
- Documents and pictures do not move. That is the job of a backup.

## Desktop: easy like Windows, but more flexible

Someone who comes from Windows must be able to open programs, switch windows, join a Wi-Fi network and shut down without
reading a manual. The right column is the goal; not all of it has a screen yet.

| Familiar at once | Flexible when wanted |
|---|---|
| Bar at the bottom, start menu and system tray | Move the bar to any edge and choose what it shows |
| Super opens the menu, and typing searches | Change every shortcut |
| Snap windows to the edge, Alt+Tab, Super+E, Super+L | Several workspaces, and automatic tiling |
| One settings page with a search | All settings in `undora.toml`, ready to move |

### Look: Float + Solid Minimal
- The bar, the menu and the panels float a little away from the edge, with round corners and a thin shadow.
- Backgrounds are solid, without glass or transparency, so text is always easy to read.
- One accent colour, only for what can be pressed or is selected.
- Plain, but nothing hidden: important buttons have a label, and it is clear what can be pressed. Where plain would
  make it hard to use, easy wins.
- When a window fills the screen, the bar moves to the edge so that no space is lost.
- The chosen layout is B in `docs/mockups/redesign.html`: one floating bar at the bottom, open apps with their names,
  a menu with categories, and a panel on the right.
- Backgrounds are neutral. Light is the default, and dark is a medium grey, not black. Strong colours are only in the
  icons and the wallpaper.

### Languages
- The desktop has 14 languages and changes at once from the panel on the right. Apps follow after the next login.
- For languages written from the right, such as Arabic, the bar, the menu and the panels are mirrored.
- Names of days and months come from the locale of the system. Thai uses the Buddhist calendar, with weeks from Monday.
- To add a language: `crates/undora-desktop/src/words.rs`, the list of locales in `image/mkosi.postinst.chroot`, and the
  names of the apps in `image/mkosi.extra/usr/share/undora/applications`.
- After choosing Chinese, Japanese or Korean, the system offers to install the input method (`fcitx5`).

### Rules
- Every daily task must be possible without a terminal.
- There is always a way back to the defaults.
- No logos, icons or pictures of Windows are copied.
- The owner of the project sees sketches of the screens before stage 3 is built.

### What draws the screen
- The desktop itself (bar, menu, control panel) uses [Alovira](https://crates.io/crates/alovira) from crates.io. All apps
  come from Debian.
- App icons come in two kinds:
  - Apps with a brand of their own, such as Firefox, and all apps the user adds, keep the real logo from their package. It
    is not redrawn and gets no frame.
  - Basic tools that Undora names by their job, such as Files and Calculator, use Undora's icons in `assets/icons`.
- No code is copied from a local source of Alovira. What is missing is proposed to Alovira.
- Alovira cannot place a window at the edge of the screen on Wayland. `undora-desktop` opens the layer-shell surface and
  lets Alovira draw through `Embedded`, a part marked `unstable` that has to be checked with every new version.
- Surfaces are solid (`Finish::plain`), as "Float + Solid Minimal" asks for.
- The default fonts are Noto Sans, Noto Sans Thai, and Noto Sans Mono in the terminal.
- Vulkan is needed. Without a graphics card that supports it, Mesa draws with the processor, which is slower.

## The basic apps

All of them come from Debian; none are written here. Each can be removed or replaced.
GTK 3 apps come first, because they follow almost all colours of the theme.

| Job | App |
|---|---|
| Files, archives | Thunar, Xarchiver |
| Web | Firefox ESR |
| Text, PDF, pictures | Mousepad, Atril, Ristretto |
| Music and video | Celluloid |
| Calculator | Galculator |
| Screenshots and screen recording | `undora picture` and `undora record`, which call grim, slurp and wf-recorder |
| Printing and scanning | CUPS, system-config-printer, Simple Scan |
| Bluetooth | Blueman |
| What the computer is doing | Xfce Task Manager |
| App store | GNOME Software |
| Terminal | foot |

Alovira is used for the desktop itself only: the bar, the start menu, the control panel and the login screen.

## Installer, as in Ubuntu

Start from USB and try it first. The installer is Calamares from Debian, dressed as Undora: language, time zone, keyboard,
disk, user, summary, and only then the installation.

- Nothing is written to a disk before the summary is confirmed.
- An installed system has the same subvolumes as the image, so it can go back too.
- An installed system must not have the accounts without passwords of the development image.
- Starting from `undora.toml` comes after the normal installation has passed its tests.

## One theme for all apps (Native Cross-Toolkit Theming)

Choose a theme once, and apps from several toolkits follow.

### How it works
One theme file sets colours, fonts, corners, icons and the cursor. Undora turns it into the settings of each toolkit, and
announces dark mode and the accent colour through the
[Settings portal](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Settings.html),
the common standard of Linux desktops.

| Target | How far it goes | How |
|---|---|---|
| Undora's own parts, bar, window frames | Completely | Read the theme file |
| Plain GTK 3 and GTK 4 | Almost all colours and shapes | A CSS theme |
| libadwaita (newer GNOME apps) | Dark mode and accent colour | Settings portal |
| Qt 6 | Colours, fonts, icons | `qt6-gtk-platformtheme` reads the settings of GTK (Qt 5 needs `qt5-gtk-platformtheme`) |
| Terminals | All colours | Settings files for the supported programs |
| Browsers and Electron apps | Mostly only dark or light | Settings portal |
| Flatpak | Depends on the toolkit of the app | Settings portal, and themes installed separately |

### Rules
- libadwaita is [not made to take a theme from the system](https://blogs.gnome.org/alatiera/2021/09/18/the-truth-they-are-not-telling-you-about-themes/),
  so only the supported way is used, and the CSS of an app is never forced.
- Settings files that the user changed are not overwritten, and each toolkit can be turned off.
- Every theme must pass the contrast rules for text before it can be used.
- Supported apps change at once. The user is told which ones have to be opened again.

## Native control by an AI

Undora is not tied to one AI company. It offers the open standard [MCP](https://modelcontextprotocol.io/), so an AI that
supports it can work with the system through fixed tools instead of guessing from pictures of the screen.
[What an AI can do](ai.md) lists the tools.

| Part | Job |
|---|---|
| `undora ai serve` | Talks to the AI through MCP, with the rights of an ordinary user |
| `undorad` | The service with root rights: takes requests, waits for a person, then acts |
| `undora ai window` | The window on the desktop of an administrator. It opens by itself, and allowing needs the password |
| `undora ai approve` | A command for people. It needs administrator rights; an AI cannot approve its own request through MCP |

- **At once:** read about the computer, packages, restore points and failed services.
- **With approval every time:** install or remove programs, go back, and change settings.
- **Not offered:** free shell commands, reading private files, and turning off the log.
- A restore point is made before packages change. Every request and its result is logged.
- Off at first; the user turns it on. No data leaves the computer unless the chosen AI is an online service.

## Sounds

All sounds and music are made by Rust code in this project, so there are no copyright problems and they can be changed.
- Short music: logging in and logging out
- Short sounds: message, success, error, device in and out, volume, battery low, and an AI that asks
- All share one scale and one tone: soft, short, never in the way
- They use the [standard structure of sound themes](https://specifications.freedesktop.org/sound-theme-spec/latest/), so
  other Linux apps can use them too. Each one can be turned off.

## Final polish

### Performance
Measure before every change and note both numbers. What does not get better is taken back.

Measured on 2026-12-26 in a virtual machine with 3 GB of memory and no graphics card. Not measured on a real computer yet.

| What | Before | After | What was done |
|---|---|---|---|
| Memory held by `undora-desktop` | 154 MB | 72–76 MB | The wallpaper goes straight to the compositor, and the C library gives back temporary memory |
| Memory of the whole system without apps | 610 MB | 438–448 MB | The line above, and services nobody uses yet are not started |
| The same with Firefox (5 tabs), a PDF, files and a text open | Not measured | 1,048 MB | - |
| Start of the image | 7.8 s | 7.6–8.3 s | No first `ldconfig`, no `systemd-networkd`. The difference is within the noise: not faster, and the goal of a quarter less is not reached |
| Start of an installed system | Not measured | 4.9–5.7 s | - |
| Little memory | No help | Compressed memory, half of the real one | `systemd-zram-generator`, and `systemd-oomd` closes only the app that fills the memory |
| Disk | Defaults of Btrfs | `zstd:1` compression, `noatime`, weekly `fstrim` | - |
| Idle desktop | Not measured | `undora-desktop` and `labwc` did not wake the processor in 20 seconds | - |
| Image | 11 GB, 2.9 GB used | The same | Nothing was cut: 245 MB of languages and 461 MB of icons compress well and are needed by others |

The `speed` check fails when the desktop holds more than 100 MB or the whole system more than 700 MB.

### Tools that set it apart
How to use each one and how to turn it off is in [tools.md](tools.md).

The owner of the project asked for all of them (2026-12-26); the number only gives the order. Programs from Debian do the
work, and Rust connects them.

| Order | Tool | What the user gets | Made with |
|---|---|---|---|
| 1 | Repair the wrong layout | Type `l;ylfu`, select it, press one shortcut and get `สวัสดี`, and the other way round | Key tables in `undora`, `wl-clipboard`, `wtype` |
| 2 | Earlier versions of files | Right-click a file or folder and bring back an earlier version | Btrfs snapshots of `/home`, and the menu of Thunar |
| 3 | Updates that cannot break the computer | If it does not start after an update, it goes back by itself and says what happened | Restore points before `apt`, and boot counting of systemd-boot |
| 4 | Computer health | `undora doctor` says what is wrong in plain words and how to repair it. Also in the panel | systemd, Btrfs, disk and network |
| 5 | Copy text out of a picture | Draw a frame and paste the Thai or English text, all on the computer | `grim`, `slurp`, `tesseract-ocr`, `tesseract-ocr-tha` |
| 6 | Send a file to a phone with a QR code | Right-click, send, scan. No app; the link works once in the same network | A small part of `undora` |
| 7 | Clipboard history | Super+V shows what was copied. Password fields are left out | `cliphist`, `wl-clipboard` |
| 8 | Move from the screen | Write and read `undora.toml`, and see the changes first | The `undora state` command |
| 9 | A complete control panel | Bluetooth, brightness, power mode, night light and screen recording | `bluez`, `gammastep`, `wf-recorder`, `power-profiles-daemon` |
| 10 | Type Chinese, Japanese and Korean | Use these languages, not only read them | `fcitx5`, installed when the language is chosen |
| 11 | Printers and scanners | Plug in and use | `cups`, `simple-scan` |
| 12 | A larger app store | Turn on Flathub. Off at first | `flatpak` and the plugin of GNOME Software |
| 13 | Open Windows programs | Double-click an `.exe`; the system offers to install Wine and then opens it | `wine` from Debian |

- Each one works before the next begins, and this stage ends when all are done.
- Wine is not in the image: the 64-bit part alone is a download of 168 MB and takes 960 MB on the disk (measured
  2026-12-26), without the 32-bit part that old programs need. It would also let harmful `.exe` files run for people who
  never need it.
- Memory and size are measured for each one. What keeps running needs a reason.
- 2 and 3 touch the files of the user and the start of the computer. They get the full set of tests and take the safest
  way: nothing is deleted or overwritten, and they can be turned off.

## Not planned
- A modified kernel, or a new package system in place of `apt`
- Sharing code or apps with other projects of the owner, except the published Alovira library
