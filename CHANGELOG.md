# Changelog

The release on GitHub takes its text from the section with the same version.

## 0.4.0

- 0.3.1 becomes 0.4.0 through the usual updates
- [Plumora 0.3.0](https://github.com/thirawat27/plumora/blob/main/CHANGELOG.md): HDR and color profiles, a calendar server, use from
  another computer, and windows that come back to their place
- The password of a calendar server cannot be kept yet in the very first login of an account, nor by somebody who comes in without
  a password. In the first case, log in once more
- The desktop speaks 128 languages instead of 62. The windows of the system around it, such as the health check and backups,
  still speak 62, and English in the 66 new ones
- To use this computer from another one, install `wayvnc` and open its port: `sudo apt install wayvnc`, then
  `sudo undora firewall open 5900`. [Security](https://github.com/thirawat27/undora-os/blob/main/docs/security.md#the-network) says more

## 0.3.1

- 0.3.0 becomes 0.3.1 through the usual updates
- [Plumora 0.2.2](https://github.com/thirawat27/plumora/blob/main/CHANGELOG.md)
- **Backups:** a backup that could not read every file no longer takes the place of a whole one from the same day.
- **Restore points:** each is whole on the disk before the change that it is for, also when the power goes out in between. Kernels are
  taken away only after the way back is there. "Health" says when an old system is kept, and no longer asks for it again
- **Files from Windows:** when Windows has several people, each has a folder of their own, and files with the same name no longer hide
  each other. It names each folder that it could not read, and each file that was there already
- **Guest login:** a guest could leave something behind that kept the next one out. The journal and the crashes of a guest are deleted too
- **Firewall:** closing a port says when it, or a part of it, stays open. Virtual machines and containers can ask for names of the internet
- **AI:** a raised level ends on time also when the clock is set back. With ten restore points that were not made automatically, an AI needs a person for
  the next one. A task
  that was stopped stays stopped. A repair of packages makes the restore point that was promised
- Without a network, loading the lists of packages and adding a language say that they failed
- The installer on the desktop takes a disk that is sold with 16 GB

## 0.3.0

- The system starts in English instead of Thai, and so does the installer. It still asks for the language, and there are 62 of them
- A system in English on a computer in Thailand no longer writes some dates in Thai: dates follow the language of the system
- **A computer on which nobody has chosen a language becomes English with this update.** That is one with the image written straight to
  its disk: the installer has always written down the chosen language, and that one stays. To have Thai back with its keyboard, choose
  it under Language in the settings, or run `undora language use th_TH.UTF-8`, and log in again
- A finger can stand in for the password, such as at the lock screen. It is off at first; [The tools](https://github.com/thirawat27/undora-os/blob/main/docs/tools.md)
  say how to turn it on. No real reader was there to try it with. A computer with an older version needs `sudo apt install libpam-fprintd` for it
- [Plumora 0.2.1](https://github.com/thirawat27/plumora/blob/main/CHANGELOG.md): the start menu, the panels, messages and small pictures of
  windows come and go as one piece and no longer jump or flicker, and a program that starts moves on the bar until its window comes
- The computer no longer goes to sleep during a film, or while a file is copied, that began just before

## 0.2.1

- The desktop starts in VMware without 3D, where the screen stayed black. With 3D, the installer and the app store open there, which
  ended as soon as they opened. This comes with [Plumora 0.1.1](https://github.com/thirawat27/plumora/blob/main/CHANGELOG.md), and
  the installer now draws with the processor on every computer
- 0.2.0 becomes 0.2.1 through the usual updates

## 0.2.0

Like 0.1.0 it has run only in virtual machines so far, never on a real computer. **0.1.0 does not become 0.2.0 through
`apt`:** the desktop has another name, so install 0.2.0 anew.

- Plumora, the desktop, has a repository, a name and versions of its own, beginning with 0.1.0, and other distributions can have it too. Its
  package, its program and its folders are called `plumora`, and `undora` is the rest of the system. What is new in it stands in [its changelog](https://github.com/thirawat27/plumora/blob/main/CHANGELOG.md)
- The desktop now has messages, a lock and icons of its own, networks with their passwords in the panel, signs of programs in the background,
  appointments, extensions, things on the desktop, and a key for everything. All of it is in that changelog
- A screen reader with a voice is there from the start, also at the login: Super+Alt+R. It speaks all but four of the 62 languages
- No key opens a program before somebody has logged in. Before, some keys of the window manager itself did that at the login
- Before it sleeps, the computer waits up to 15 seconds for the lock instead of 5, so that the simple lock can still
  come when the usual one hangs
- 62 languages instead of 26, in the desktop and in all tools. 48 of them were translated by a machine and not yet read by
  native speakers
- The tools have windows in the look of the desktop. **Computer health** and **Security** begin with what needs your
  attention, each with a button where one can help
- A wallpaper of its own, the wings of a phoenix, light and dark
- Packed files open with a double click and in the menu of the files: .zip, .7z, .rar and all of .tar. It makes them too, but for
  .rar, which no free program can. A .rar with a password needs `unrar`, which is not free: `undora non-free on`
- What a computer with Fedora has from the start is there too: LibreOffice with Writer, Calc and Impress, programs for disks,
  for what fills them, for the log, fonts, clocks and the screens of other computers, Git, drivers for older printers and scanners, new
  firmware through the app store, a safe for the passwords of programs, VPN with OpenVPN and OpenConnect, mobile data, and cards with a chip
- The desktop says when programs have new versions, and a click opens the store. Nothing is installed by itself. `undora updates`
  lists them
- The graphics card decodes videos where it can. Before, the processor did that on every computer
- The hotspot gives those who join an address. Before, they got none
- The earlier versions of a file are shown beside the one of today, with what is different between them
- The look of the desktop, your own keys and the rules for messages move to another computer as well, also when it is light and not dark. Before anything changes, a table shows what is now and what will
  be
- An AI that asks for a change shows what is installed, removed or changed, and why it wants that. The question goes away
  when somebody has answered it in the terminal
- An error says what can be done about it. When the disk for backups was pulled out, it says so in your language
- Two changes of packages without a restart between them no longer lead the way back by itself to a system that does not start
- Earlier versions of files stay when a new one cannot be made, and a guest cannot read those of others
- A program that this computer cannot get no longer keeps the rest away when you move from another one
- After a way back that failed, the computer has one entry for it at the start, not two
- USB sticks, cards and cameras are asked about by the desktop itself; `thunar-volman`, which did it before, is no longer there
- Thunderbolt devices, the sensors of a laptop that turns, and a second graphics card work without installing anything
- `undora` has the commands of the desktop, and hands those of the system over to `undora-system`

**The way back:** the restore points under "Undora diary" take the whole system to before an update
([how](docs/tools.md#the-way-back)). Of the new parts of the desktop, the lock, the messages and the icons can each be exchanged for the
one from before in the settings.

## 0.1.0

The first version. It has run only in virtual machines so far, never on a real computer.

- Debian 13 with a desktop, tools and a look of its own, in 26 languages, with all others of Debian for the programs
- Restore points before every change of packages, and a way back by itself if an update does not start
- An installer that can begin with the programs and settings of an earlier computer
- An ISO for USB sticks and virtual machines, which also starts without the desktop, and an installer in the terminal
- Backups to an external disk, files from Windows, and a guest without a password
- AI programs connect over MCP, from a page in the settings. They can look after the system, the desktop and its settings;
  a person approves each change, or allows more for some hours, and one button stops everything
- Tasks of an AI: it shows its goal and steps, gets one yes, works in one folder, and the bar shows each step live
- An overview of all windows, up to nine workspaces, programs that can be kept on the bar, a window for the settings, and a
  start menu that also finds files and does sums
- Programs can be tried out in a copy of the system before they are installed, and a diary shows what has changed on the
  computer, who did it, and the way back
- Closed programs come back with Super+Z, nests open programs that belong together, and the start menu has a timer
- The newest kernel and firmware from the backports of Debian, now Linux 7.3, with 6.12 beside it as a spare one
- Windows in the overview and at Alt+Tab as they look now, with labwc 0.20.3 instead of the one of Debian 13
- Every screen has workspaces, a bar and an overview of its own, with one mouse and one keyboard for all
- A stage: a screen for others without bar, icons and messages, whose picture can be held
- Windows that arrange themselves if you want, a stash for windows, and movement when they open, close and change places
- Any color for the accent and the pointer, an own picture as the wallpaper, and round corners as you like them
- Mouse pointers of its own in fire orange, and more icons: one for each kind of file, device and tool
- Keys that also resist quantum computers (ML-KEM), checked in every build, and a window that shows what protects the
  computer
- Six more wallpapers to choose from: Plume, Geode, Tide, Ember, Pebbles and Mist
- The date in full on the desktop, the bar, the login and the lock, or in a form that you put together with buttons
- Settings for the lid and the power button, other people, your picture, a start without a password, a magnifier, a trash
  that empties itself, a variable refresh rate, and the way back to the usual look
- A login screen with a clock, a greeting, the keyboard layout, the battery and a warning about Caps Lock, and a lock
  screen that looks the same, with your picture, wallpaper and accent colour
- A large clock on the desktop, with an edge that fits the wallpaper; it goes when a window covers it
- The messages of the day in the panel, and "Do not disturb"
- Messages with 37 icons of their own in 14 colors, and with a preview of a saved picture
- A firewall that is on from the start, an installer that can encrypt the disk, and a start with Secure Boot on
- A window with 24 pages of settings and a search, phones over KDE Connect, and processor time that goes to the program in
  front
- Updates of Undora itself through `apt`
- Panels of frosted glass, an accent colour from the wallpaper, windows in a row, one at a time or in quarters, a corner
  that opens all windows, and programs that open again at the next login
- What plays in the panel and on the keys for music, emoji, a list of all keys, a keyboard on the screen, drawing on
  screenshots, and colors from the screen
- A closed room for programs that are not trusted, and a check of the whole disk every month
- 12 more languages, translated by a machine and not yet read by native speakers, and files with which anybody can add one
