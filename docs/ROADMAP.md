# Roadmap of Undora OS

Last updated: 2026-12-26. This page gives the overview and the order. Details of a stage are in its design document.

## What Undora is

A Linux desktop that gets back up by itself when an update breaks it, that lets people try programs before they install
them, and that moves to a new computer as a whole.

| Selling point | State | Stage |
|---|---|---|
| Going back to an earlier system | Done | Base in 1, automatic in 2 |
| Portable state of the computer | Done | 2 (command), 3 (screen), 4 (installer) |
| One theme for all apps | Done | 3 |
| Easy like Windows, but more flexible | Done | 3 |
| Any AI can control the computer, and a person decides how far | Done | 2 (command), 3 (screen) |
| Sounds of its own | Done | 3 |
| Mouse pointers of its own | Done | 3 |
| Works well in 14 languages from the first start, and in 12 more that wait for native speakers | Done | 2 and 3 |
| Says in Thai what will happen before something is installed | Proposal | 3 |

## The stages

1. **Base:** an image that starts, has `apt` and can go back
   ([design document](superpowers/specs/2026-12-25-undora-stage1-bootable-image-design.md))
2. **Identity and state:** name, logo, Thai, our own `apt` repository, automatic restore points and the portable state
3. **Desktop:** bar, launcher, settings, app store and one theme for all apps
4. **Installer:** try it first and then install it, as Ubuntu does, optionally from the state of an earlier computer
5. **Release:** real computers and updates
6. **Final polish:** performance, and then tools that set Undora apart. It begins when stages 1–4 have passed all
   checks, and comes before the release ([details](#final-polish))
7. **The desktop on its own:** packages with which a plain Debian 13 gets only the desktop. They work in virtual machines, but are not finished
   ([details](#the-desktop-on-its-own))

On 2026-12-26, stages 1–4 and 6 work in a virtual machine. The way of updates and releases is written
([how](releasing.md)), but nothing has been released with it yet. Still missing: tests on real
computers. The image of `cargo undora build` is for development only. Do not hand it out: `root` and `user` can log in
without a password.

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
| Icons on the desktop: home, trash, Firefox, the store and more | Put any file or program there, or remove them |
| Super opens the menu, and typing searches | Change every shortcut |
| Snap windows to the edge, Alt+Tab, Super+E, Super+L | Several workspaces, and automatic tiling |
| One settings page with a search | All settings in `undora.toml`, ready to move |

### Look: Float + Solid Minimal
- The bar, the menu and the panels float a little away from the edge, with round corners and a thin shadow.
- Backgrounds are solid at first, so text is always easy to read. The settings can make the panels clearer.
- One accent colour, only for what can be pressed or is selected.
- Undora OS is the bird, and Plumora is one of its feathers. On another Debian the start menu has the feather
  (`assets/logo/plumora.svg`, traced from the picture of the owner beside it).
- Plain, but nothing hidden: important buttons have a label, and it is clear what can be pressed. Where plain would
  make it hard to use, easy wins.
- The desktop shows the time and the date large at the lower right. It goes when a window covers it, and its
  letters have an edge that fits the wallpaper.
- Messages that went by are kept in the panel on the right. "Do not disturb" holds back all but the critical ones.
- Messages and questions are as large as their text, with the picture above it.
- The bar shows the network, the volume and, on a laptop, how full the battery is.
- When a window fills the screen, the bar moves to the edge so that no space is lost.
- The chosen layout is B in `docs/mockups/redesign.html`: one floating bar at the bottom, open apps with their names,
  a menu with categories, and a panel on the right.
- Backgrounds are neutral. Light is the default, and dark is a medium grey, not black. Strong colours are only in the
  icons and the wallpaper.

### Languages
- The desktop has 14 languages in the program and 12 more in files, and changes at once from the settings. Apps follow after the next login.
- On a Thai system the commands in a terminal speak English, because Thai does not fit the cells of a terminal well. Thai
  names and texts are still shown. `touch ~/.config/undora-thai-terminal` brings Thai back there.
- A click with the other button on a program of the bar opens another window, closes the window, or keeps the program there.
- The overview shows all windows and the workspaces. Each window is shown as it looks now. The labwc
  of Debian 13 cannot do that, so the package `undora` brings labwc 0.20.3 with the libraries it needs, built from the sources
  of Debian forky (`image/labwc`). **Their security updates are therefore a duty of this project:** a new version goes into
  `image/labwc/sources`. If this labwc does not start, the session uses the one of Debian and the overview shows icons.
  labwc does not tell which workspace a window is on.
- Every screen has workspaces of its own. For programs, each one is a group of `ext-workspace`, so that other bars
  understand it too. A window that crosses to another screen joins what that screen shows. If a screen is unplugged, its
  windows go to another one, and come back to their workspace with it.
- That labwc also has what we added to it, modelled on Hyprland: windows that arrange themselves, a stash for windows,
  movement and fading, windows without the focus that are less solid, and a swipe with three fingers. The two patches are
  in `image/labwc`, and **a new version of labwc or wlroots needs them to be adapted**. There is no blur behind windows:
  the renderer of wlroots has none, so the glass of our panels shows a softened copy of the wallpaper. The labwc of Debian leaves these settings out, and the windows stay as they are put.
- The keys for sound and brightness show for a moment how loud or how bright it is.
- The start menu also finds files, settings, sums and units, starts a timer, and offers to try a program that is missing. It reads only names, only in the home folder, and
  leaves out hidden files.
- One window for all settings, with a search. [The desktop](desktop.md) describes its 24 pages.
- For languages written from the right, such as Arabic, the bar, the menu and the panels are mirrored.
- Names of days and months come from the locale of the system. Thai uses the Buddhist calendar, with weeks from Monday.
- To add a language: copy `crates/undora-words/new-language.po` to `image/mkosi.extra/usr/share/undora/words` under its code,
  and `crates/undora-system/new-language.po`, the texts of the rest of the system, to `system-words` beside it.
  `cargo undora words` brings these files up to date after a text in the code has changed. The 14 that the image has from
  the start are in the code.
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
- Messages have a set of their own in `assets/notices`: a bubble with one sharp corner, each kind with its color. Red is only for
  errors. The usual names, such as `dialog-warning`, lead to it, so that other programs get it too.
- No code is copied from a local source of Alovira. What is missing is proposed to Alovira.
- Alovira cannot place a window at the edge of the screen on Wayland. `undora-desktop` opens the layer-shell surface and
  lets Alovira draw through `Embedded`, a part marked `unstable` that has to be checked with every new version.
- Panels float and are solid for the most part, as "Float + Solid Minimal" asks for: 28 % of the wallpaper shines
  through, and none if "Frosted glass" is off.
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
disk, user, summary, and only then the installation. [Install Undora OS](installing.md) has the steps.

- `tools/make-iso.sh` makes an ISO for USB sticks and virtual machines out of the image of a release. Its start menu can
  also start without the desktop.
- `undora-install --text` asks in the terminal instead, and so does `undora-install` where there is no desktop. It makes
  the same disk as Calamares, always takes a whole disk, and can leave the computer starting in the terminal.
- Tested in virtual machines: the ISO as a stick, and installing by `--text` on a plain and on an encrypted disk, the
  second also with Secure Boot and a German keyboard. Not tested yet: the ISO in a DVD drive, and Calamares from the ISO.

- Nothing is written to a disk before the summary is confirmed.
- An installed system has the same subvolumes as the image, so it can go back too.
- An installed system must not have the accounts without passwords of the development image.
- On the desktop it can start from the folder with the `undora.toml` of an earlier computer. The first session of the
  new system then shows what would change and asks. If that fails, for example without a network, it asks again at the
  next login.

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
- **By level:** at first it asks before each use of the desktop and each change of the system. An administrator can
  raise the level for some hours: a helper uses the desktop by itself, and "Automatic" also installs and updates.
- **With a task:** one yes for a goal and its steps, and for the files of one folder.
- **With a yes every time:** removing programs, going back, protecting less, opening links and files, ending programs, and
  turning the computer off.
- **Not offered:** free shell commands, reading files outside the folder of a task, and approving its own requests.
- A restore point is made before packages change. Every request and what became of it is logged.
- Off at first; the user turns it on. No data leaves the computer unless the chosen AI is an online service.

## Mouse pointers

Rust code in `crates/undora-cursors` draws them. They are orange, across the color circle from the violet of the desktop,
with a dark line and a white one around it, so that they are seen on every ground. The theme is `Undora-Pointer`.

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
| Memory held by `undora-desktop` | 154 MB | 72–77 MB | The wallpaper goes straight to the compositor, and the C library gives back temporary memory |
| Memory of the whole system without apps | 610 MB | 438–448 MB | The line above, and services nobody uses yet are not started. With the kernel 7.3 and everything that came later, `speed` measured 571 MB on 2026-12-27 |
| The same with Firefox (5 tabs), a PDF, files and a text open | Not measured | 1,048 MB | - |
| Start of the image | 7.8 s | 7.6–8.3 s | No first `ldconfig`, no `systemd-networkd`. The difference is within the noise: not faster, and the goal of a quarter less is not reached |
| Start of an installed system | Not measured | 4.9–5.7 s | - |
| Little memory | No help | Compressed memory, half of the real one | `systemd-zram-generator`, and `systemd-oomd` closes only the app that fills the memory |
| Disk | Defaults of Btrfs | `zstd:1` compression, `noatime`, weekly `fstrim` | - |
| Idle desktop | Not measured | `undora-desktop` and `labwc` did not wake the processor in 20 seconds | - |
| Image | 11 GB 2.9 GB used; 13 GB and 4.2 GB with two kernels and the newer firmware | The same | Nothing was cut: 245 MB of languages and 461 MB of icons compress well and are needed by others |

The `speed` check fails when the desktop holds more than 100 MB, or 130 MB after its views were opened and closed, or
the whole system more than 700 MB.

What was tried after the settings, the overview and the screens were added, one at a time, measured twice or more. The
memory is what only `undora-desktop` holds: after its start, and after the start menu, the panel, the overview and the
settings were opened and closed.

| Idea | Before | After | Verdict |
|---|---|---|---|
| Give free memory back three seconds after a view has closed | 95–105 MB, then 143–146 MB | 73–83 MB, then 82–100 MB | Kept |
| Keep one interface ready for the next view | 110–151 ms to make it for each view | Under 0.01 ms | Kept, although it holds about 30 MB |
| The large clock borrows that interface and has none of its own | 107–108 MB, then 126 MB | 73–78 MB, then 98 MB | Kept: it pays for the line above. At first it ended the desktop when the overview opened, and `speed` now fails when that happens |
| One unit of code with link-time optimization | 2.4 s of processor time for the same views, 99–100 MB | 2.5 s, 99–100 MB | Taken back: 2 MB less on the disk, but no faster |
| Let `labwc` give free memory back at once | 59 MB after 32 rounds of opening every view, 77 MB after 65 | 37 MB after 22 rounds, 54 MB after 55 | Kept |
| Ask the graphics card once for all views what it can do | `labwc` kept 90 KB for each menu that opened and closed | 17 KB | Kept |
| Read the keys that came before a view is drawn again | A key pressed while a view opens was seen after 500–1,000 ms at a scale of 125 % | At most 56 ms | Kept |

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
| 14 | Backup to another disk | Plug a USB disk in and the home folder is backed up, encrypted. The disk keeps its format | `restic`, `udisks2` and udev |
| 15 | Bring files from Windows | Choose folders and bookmarks from the Windows on the same computer, and get similar programs | The NTFS driver of the kernel (`ntfs3` in 6.12, the new `ntfs` in 7.3), `rsync` |
| 16 | Guest login | Anyone can use the computer, and nothing they save stays | A Btrfs subvolume, and the user service of systemd |

- Each one works before the next begins, and this stage ends when all are done.
- Wine is not in the image: the 64-bit part alone is a download of 168 MB and takes 960 MB on the disk (measured
  2026-12-26), without the 32-bit part that old programs need. It would also let harmful `.exe` files run for people who
  never need it.
- Memory and size are measured for each one. What keeps running needs a reason.
- 2 and 3 touch the files of the user and the start of the computer. They get the full set of tests and take the safest
  way: nothing is deleted or overwritten, and they can be turned off.

## The desktop on its own

By the wish of the owner: somebody with a plain Debian 13 installs only Plumora, the desktop of Undora OS, and the
rest of the system stays that of Debian. The packages are split, and in virtual machines the desktop has started on a
plain Debian with GNOME and on one with only a terminal.

| Package | What belongs to it |
|---|---|
| `undora-desktop` | The desktop, our labwc, the session for the login screen, the `undora` command with the tools of the desktop, the look, and the settings of programs in `/etc/xdg/undora` |
| `undora` | The other commands of `undora`, in `undora-system`, restore points on Btrfs with the hook of `apt`, the start of the computer and its way back, `undorad`, the login screen (greetd), the console (kmscon), `/etc/os-release`, the firewall and the settings of the memory |

- `image/package/contents` gives each file to one of them.
- The settings in `/etc/xdg/undora` count only in our session, through `XDG_CONFIG_DIRS`. Those of GSettings count only
  where `XDG_CURRENT_DESKTOP` is `Undora`.
- `/usr/share/undora/system` is there only on Undora OS. The session asks for it before it takes Thai as the language.
  Without it the settings hide what needs the whole system, such as AI control and the firewall, and the `undora` command
  says that these things need the package `undora`. [What Plumora asks of the system](plumora.md) lists all of it.
- `tools/check-desktop-package.sh` installs the desktop on a plain Debian in a folder, removes it, and compares.

What is still missing:

- **A test** with the login screen of KDE; the one of GNOME offers it.

It is done when a plain Debian 13 can install the desktop, choose it at its own login screen, and remove it without a
trace in the rest of the system.

### A repository of its own, first thing in 0.2

Decided by the owner on 2026-12-27: Plumora stays here for 0.1 and gets a repository of its own as the first work of 0.2.
Nothing changes for those who have it: the names of the packages and the address of the `apt` repository stay.

1. **Done:** the `undora` command is divided. `undora` in the package of the desktop has the tools: pictures, recording, text
   out of pictures, the clipboard, typing. What it does not know it hands to `undora-system` of the package `undora`:
   restore points, the diary, languages, `undorad` and all that works on the whole computer.
2. **Done:** [what Plumora asks of the system](plumora.md) is written down, and what it does without it.
3. **The repository is there:** [thirawat27/plumora](https://github.com/thirawat27/plumora), public since 2026-12-27, with
   pictures and without code. Move `crates/undora-desktop`, `crates/undora`, `crates/undora-shared`, `crates/undora-words` and `image/labwc` with their
   history.
4. The image takes Plumora as a package with a fixed version. The checks of the whole system stay here; the new repository
   checks the package on a plain Debian.

## More parts of its own

By the wish of the owner, on 2026-12-27: later versions take fewer parts from other desktops. The bar, the menu, the panel,
the overview, the settings, the emoji and the keyboard on the screen are our own already, written in Rust with Alovira;
Plumora itself uses no library of GTK or KDE. These parts come from others today, in the order in which it pays to
replace them:

| | Part | Today | Why our own |
|---|---|---|---|
| 1 | Icons on the desktop | **Our own** since 2026-12-27, see below. `xfdesktop` stays installed on Undora OS | Seen all day, and a plain Debian had none, because `xfdesktop` paints over our wallpaper there |
| 2 | Lock screen | `gtklock`, with our look | One screen with the login, which is our own already: all languages, the keyboard on the screen, music |
| 3 | Password of the administrator | `mate-polkit` | The look and the words of the desktop where people must trust what they see |
| 4 | Questions and progress | `zenity` | The same look as the settings, and no program to start for each question |
| 5 | Messages | `mako`, with our icons | Answers and several buttons in a message, and one list with the panel |
| 6 | Clipboard history and other lists | `fuzzel` | Pictures and pinned entries, in the look of the start menu |
| 7 | Networks and sound in detail | `nm-connection-editor`, `pavucontrol` | Pages of the settings instead of windows of their own |
| 8 | Pen for screenshots | `swappy`, `slurp` | Choose, draw and save in one step |
| 9 | Task manager | `xfce4-taskmanager` | Grows out of the page "Resources" |
| 10 | File manager | `Thunar` of Xfce | The largest of them, and only when all others are done. Restore points and backups could be part of it |

- **One at a time**, each in a version of its own. The old part stays installed until the new one does everything that
  people use of it, and can be brought back with one setting.
- **The lock screen and the password** protect the computer. They come only after a security review and tests with a
  program that crashes, a screen that is unplugged, and wrong passwords.
- **Memory** is measured before and after. A part that needs more than the one it replaces has to be worth it.
- **What stays with others:** labwc and wlroots with our patches, Firefox, the store, the installer Calamares, printing,
  scanning, KDE Connect, and the programs for text, pictures, music and PDF. Others maintain them well, Debian brings
  their security updates, and none of them is what makes Undora different.

**The icons on the desktop** are drawn by `undora-desktop` in a view of their own (`shell/desk.rs`, `wayland/icons.rs`).
They can be moved, opened, renamed and thrown away with the pointer and the keys, take the names and pictures of programs,
and ask before a program starts that nobody has allowed. Thunar does what needs a window: another name, properties, another
app. In a trial without a graphics card they need 13 MB, and `xfdesktop` 28 MB (PSS, 2026-12-27); what draws them goes back
one second after the last use. A computer with a graphics card has not been measured yet.

`old-icons=yes` in the settings brings `xfdesktop` back on Undora OS. It can go once ours also does what is missing:

- choose several icons at once, and copy and paste them with the keys
- take files from the file manager by dragging, and give them to it
- begin at the right in Arabic, Persian and Hebrew
- show what finds no room on a small screen

### The next versions of Plumora

[The design of the next Plumora](superpowers/specs/2026-12-27-plumora-next-design.md) has goals that can be measured. All of it
comes in one version, 0.2, in four stages; labwc stays, and a compositor of our own is tried beside it. How the desktop gets
[its own repository](superpowers/specs/2026-12-27-plumora-own-repository-design.md):
the command is divided, and [the repository](https://github.com/thirawat27/plumora) is there with pictures of Plumora. Its code
moves in the next steps of that plan.

## The kernels

Decided by the owner on 2026-12-27: the main kernel is the newest one from the backports of Debian, for newer graphics
cards, Wi-Fi and laptops, with the firmware from there. On that day it was Linux 7.3.8. Both come with `apt`, and the
kernel is signed by Debian for Secure Boot. 6.12 of Debian 13 stays beside it in the boot menu.

- **Installed computers** get it with an update, because the package `undora` has the setting of `apt` for it.
- **The spare kernel is a duty of this project.** `linux-image-amd64` follows only the newest kernel, so the package
  `undora` recommends one version of 6.12. `image/package/spare-kernel` names it; before each release the newest one of
  `trixie-security` goes in there.
- **When an update does not start**, the new kernel gets two tries and the spare one a single try before the computer goes
  back to the restore point.
- The backports move on to 7.4 and later by themselves. All checks run before each release, with what is there then.
- **Not tried:** real computers, and drivers that are built on the computer, such as that of NVIDIA.

## Known limits

- `labwc` keeps about 8 KB each time a view of the desktop opens (measured 2026-12-27). Mesa 25.0 asks it for the list of
  everything it offers whenever a surface is set up, and has no way to give that back. The desktop now asks only once for
  all views what the graphics card can do. The rest is in the libraries; a logout frees it.

## Not planned
- A modified kernel, or a new package system in place of `apt`
- Sharing code or apps with other projects of the owner, except the published Alovira library
