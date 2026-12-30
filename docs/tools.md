# The tools of Undora OS

Last updated: 2026-12-28. [The desktop](https://github.com/thirawat27/plumora/blob/main/docs/desktop.md) has the settings and all keys, and [The commands](commands.md) what works
in a terminal. Everything runs on your computer and sends nothing anywhere, except where it says so.

| Tool | On the screen | Command | How to turn it off |
|---|---|---|---|
| Repair text typed in the wrong layout | Select the text, then press Super+Backspace | `undora fix-layout <text>` | Take the key away under "Shortcuts" in the settings |
| Earlier versions of files | Right-click in the file manager, "Earlier versions" | `undora files list`, `undora files restore <file> <time>` | `sudo undora files off`, or in Undora tools |
| Updates that cannot break the computer | Works by itself, and asks after you log in | `undora restore-point list` | Remove both lines with `after-apt` from `/etc/apt/apt.conf.d/80undora` |
| Try a program out before you install it | Type its name in the start menu, or Undora tools | `undora try <package>` | Runs only when you call it |
| Run a program that does not see your files | - | `undora contain <program>` | Runs only when you call it |
| Diary of the computer | Undora tools | `undora diary` | Runs only when you call it |
| Computer health | Panel on the right, "Health" | `undora doctor` | Runs only when you call it |
| Check of the disk for damage | Works by itself every month; "Health" shows the last one | `undora doctor` | `sudo systemctl disable --now undora-scrub.timer` |
| Security: what protects the computer, and what does not | Undora tools | `undora security` | Runs only when you call it |
| Copy text out of a picture | Panel on the right, or Super+Shift+T | `undora copy-text` | Runs only when you call it |
| Screenshots | Panel on the right, Super+Shift+S or Print | `undora picture`, `undora picture all` | Runs only when you call it |
| Copy a color from the screen | Undora tools or Super+Shift+C, then click the point | `undora color` | Runs only when you call it |
| Draw and write on a screenshot | Undora tools, or Super+Shift+D | `undora draw` | Runs only when you call it |
| Record the screen | Panel on the right, or Super+Shift+R; again to stop | `undora record` | Runs only when you call it |
| Send a file to a phone | Right-click, "Send to a phone", then scan the QR code | `undora send <file>` | Close the window with the QR code |
| Emoji | Super+. | `plumora emoji` | Runs only when you call it |
| Keyboard on the screen | Ctrl+Super+O, or "Accessibility" in the settings | `plumora keyboard` | The arrow at its lower left |
| Clipboard history | Super+V | `undora clipboard` | "Remember what was copied" under "Privacy" in the settings |
| Backup to another disk | Plug a USB disk in and answer once, or Undora tools | `undora backup use <folder>`, `undora backup now`, `undora backup restore <id>` | `undora backup off`, or in Undora tools |
| Bring files from Windows | Undora tools | `undora from-windows` | Runs only when you call it |
| Guest login | Undora tools | `sudo undora guest on` | `sudo undora guest off` |
| Move to another computer | Undora tools | `undora state export`, `undora state apply` | Runs only when you call it |
| Type Chinese, Japanese and Korean | Choose the language in the settings, then "Install" | `undora input ja`, `ko`, `zh` | Remove `fcitx5` |
| Packed files: .zip, .7z and .tar, and .rar only to open | Double-click one, or right-click files in the file manager | `file-roller <file>` | Remove `file-roller` |
| Message about updates | By itself, some minutes after the login. A click opens the store | `undora updates` | `systemctl --user mask undora-updates.timer` |
| Flathub | Undora tools | `sudo undora flathub on` | `sudo undora flathub off` |
| Non-free programs from Debian | Undora tools | `sudo undora non-free on` | `sudo undora non-free off` |
| Open Windows programs | Double-click an `.exe` or `.msi` file, then "Install" | `undora windows-program <file>` | Remove `wine` |
| All open windows, and the workspaces | The button beside the start menu, or Super+Tab. Super+1 to 9 changes the workspace, with Shift the window goes along; so does a swipe with three fingers | `plumora overview` | Take the keys away under "Shortcuts" in the settings |
| Windows that arrange themselves | Super+T: freely, in halves, a large one with the others beside it, in a row that goes on beside the screen, or one at a time. Super+arrow keys swap two of them, Super+F lets one float, Super+Alt+arrow keys move the focus | `plumora tiling` | Super+T again, or "Multitasking" in the settings |
| Every screen on its own | With two screens, Super+1 to 9 and a swipe change only the screen with the pointer. Super+` goes to the next screen, Super+O sends a window there, Super+Shift+O swaps what two screens show | - | "Each screen has its own workspaces" in the settings |
| A stage for others | Super+P on the screen that others look at: the bar, the icons and messages leave it. Super+Shift+P holds its picture while you prepare the next window. A sign on your own bar shows both | - | Super+P again, or click the sign |
| Put a window aside | Super+Alt+S puts it aside or takes it back, Super+S shows it on any workspace and hides it again | - | Runs only when you do it |
| Bring back the program closed last | Super+Z, or "Just closed" at the bottom of the overview | `plumora rebirth` | Take the key away under "Shortcuts" in the settings |
| Nests: open programs that belong together | At the bottom of the overview | The list is in `~/.config/plumora/nests` | The cross on a nest forgets it |
| Timer, and time to focus | Type `25m` or `1h 30m` in the start menu. "Focus" also holds messages back | - | Click the time on the bar |
| Change the volume or the workspace with the wheel | Turn the wheel on the speaker, or on the rest of the bar. Press it on a program for another window | - | Runs only when you do it |
| Keep a program on the bar | Right-click it on the bar or in the start menu | The list is in `~/.config/plumora/bar` | Right-click it again |
| Find files, settings, sums and units | Type in the start menu, such as `12*3`, `5 km in mi` or `2 ไร่`. Enter copies the result | - | Runs only when you type |
| Settings | The gear in the start menu, or Super+I | `plumora settings` | Runs only when you call it |
| Change your password | "Account" in the settings | `undora password` | Runs only when you call it |
| Connect my devices, with KDE Connect | "Phones and devices" under "Connections" in the settings | `kdeconnect-app` | The same switch; off at first |
| Use this computer from another one, with a VNC program | "Connections" in the settings, after [two steps](security.md#the-network) | - | The same switch, then `sudo undora firewall close 5900`; off at first |
| Screen reader | Super+Alt+R, also at the login, or "Accessibility" in the settings | `plumora screen-reader` | The same key |
| Extensions | "Extensions" in the settings | `plumora extension list`, `on <name>`, `off <name>` | The switch of each one; off at first |
| What happens when something is plugged in | A message asks; "Storage" in the settings changes it | `plumora drives` | "Nothing" for each kind |
| Share the processor and memory by itself | "Resources" under "Storage" in the settings | - | The same switch |
| Lock the screen | Super+L, or the menu for shutting down. It also comes after a pause and before the computer sleeps | `plumora-lock` | "Power" in the settings: never |
| A finger beside the password, with a reader that `libfprint` knows | - | `fprintd-enroll`, then `sudo pam-auth-update --enable fprintd` | `sudo pam-auth-update --disable fprintd`; off at first |
| AI programs that control the computer, with MCP | "AI programs" in the settings; [what they can do](ai.md) | `sudo undora ai on` | The same switch; off at first |
| Requests of an AI | A window asks by itself | `sudo undora ai requests` | `sudo undora ai off` |

What an AI can and cannot do has [a page of its own](ai.md).

## The rules they follow

**Earlier versions of files** keeps a read-only copy of `/home` every hour in which something changed.
It keeps the last 24 versions, the last one of each of 14 days, and the last one of each of 6 months.
When the disk is more than 90 % full, it keeps 6 versions and 3 days.
An old version always comes back as a new file next to the present one. Nothing is written over.
The copies are on the same disk, so they are no backup when the disk fails.
The window shows what is different between the version you choose and the file of today, before you bring anything back.

**Computer health** and **Security** begin with what needs your attention, each with a button where one can help: it
turns something on, keeps a restore point, or shows the files or the log. Below stands what is in order.

**Updates that cannot break the computer:** after `apt` has changed packages, the next start gets two tries,
and one more with the older kernel that is there as a spare. If the login screen or the desktop is not reached, the computer starts the restore point from before
that change by itself. That covers a kernel that stops, a missing systemd, a systemd that fails, and the
emergency mode, where a computer usually waits for a person. After several changes without a restart it is the point from
before the first of them, because only that system is known to start.
The new system is not deleted until a person has answered. Files in `/home` are not taken back.

### The way back

- **The whole system:** "Go back to before this" in "Diary of the computer", or `sudo undora restore-point restore <number>` with
  a number from `undora restore-point list`. It counts from the next start, and your files stay as they are now.
- **Only Undora, to the version before:** the `apt` repository has the last three releases. `apt list -a undora plumora` shows
  them, and `sudo apt install undora=<version> plumora=<version>` installs one. The next update brings the newest again.
  This does not lead back to 0.1.0, whose desktop has another name.
- **Only one part of the desktop:** `plumora setting old-lock yes` brings back the simple lock, `old-messages` the messages of
  mako, and `old-icons` the icons of Xfce. `no` ends that again. They are in the settings too.
- **A desktop that does not start:** Ctrl+Alt+F2 leads to a terminal, where the first two ways work as well.

**Try a program out:** `apt` puts the program into a copy of the system, which takes hardly any space, and it runs there
with an empty home folder. When you close it you are asked whether to keep it. If not, the copy is deleted with everything
the program has written. The system itself is not touched meanwhile, and no service of the program is started, so programs
that need one cannot be tried this way. **This keeps the computer clean; it does not protect it from harmful programs:** a
trial talks to the same desktop as every other program, and only programs from the sources of `apt` can be tried.

**Run a program that does not see your files:** `undora contain` builds a closed room with
[Bubblewrap](https://github.com/containers/bubblewrap). The program can read the system, and it gets windows, sound and the
graphics card. Its home folder and `/tmp` are empty and gone when it ends. It does not see your files, your other programs
or the services of your session, and it has no network.

- `--net` gives it the network, and with it every program on this computer that listens there. Linux 6.12 and newer keep it
  away from the programs for X11.
- `--folder <path>` opens one folder, in which it can change and delete everything. Your whole home folder, hidden folders in
  it such as `~/.config`, and folders of the system are refused.
- Only programs in `/usr` or in the open folder start. One that needs X11 has no window there, and one that knows only
  PulseAudio has no sound: through its socket a program could make the sound service outside load files.

Every other program with a window can take pictures of the screen and type into other windows. One in the room cannot: its
windows come through a door of their own, behind which the desktop offers nothing else. It sees the clipboard only while
you use its window.

**This is no wall against a program that was made to break out.** Through PipeWire it can listen to the microphone, and an
error in the kernel or in the driver of the graphics card can open the room.

**Check of the disk for damage:** once a month Btrfs reads everything on the disk and compares it with its checksums, with
`btrfs scrub`. It gives way to other work and starts only with the power cable in; if that is not so, it tries again a week later.
Btrfs repairs what it has twice, which on one disk is usually only its own lists and not your files. So a backup is still needed.

**Draw and write on a screenshot** opens [Swappy](https://github.com/jtheoof/swappy). Ctrl+S saves into your folder for
pictures, and Ctrl+C copies.

**Diary of the computer** reads what `apt` has written down this month and the month before, and the restore points. "Go
back to before this" needs the restore point from right before the change; only the five newest automatic ones are kept, and the last one from before a change that has not yet started well.

**The wallpaper** changes the colours of its sky from morning to night. The switch "Animations" in the settings stops
that together with all other motion.

**Backup to another disk** copies your home folder each time the chosen disk is plugged in, at most once an hour, and
only what has changed. The disk keeps its format (FAT, exFAT, NTFS, ext4, Btrfs or XFS) and everything on it: the backup
is one folder, `Undora backup`. Old backups go after 14 days, 8 weeks and 12 months. The cache and the trash are left out,
and so are other disks and Btrfs subvolumes inside of the home folder.
Files come back into a new folder and never replace the present ones.
[restic](https://restic.net/) makes the backup, and it is encrypted with your password. **Without the password nobody can
open it.** On this computer the password is kept in `~/.config/undora/backup`, which only you can read. If you choose no
password, anyone who has the disk can read your files.
To use a backup on a new computer, choose the same disk there and type the password.

**Bring files from Windows** reads the Windows on the same computer and changes nothing there. It copies the folders you
tick into a folder "From Windows" inside your own ones, with one folder for each person if Windows has several, writes the bookmarks of Chrome, Edge and Brave as a page that
Firefox can import, and offers programs like those you had. Saved passwords are not copied, and neither are the bookmarks
of Firefox. A disk with BitLocker has to be decrypted in Windows first. Files that are only in OneDrive cannot be copied.

**Move to another computer** writes a folder with `undora.toml`: the programs that you installed with `apt`, the time zone,
whether the desktop is dark or light, its look, the bar, your own keys, the rules for messages, the mouse and the keyboard, and the settings of the terminal and Git. The
other computer first shows a table of how each thing is now and how it will be, and the desktop follows at once. Not in the
folder are documents, a wallpaper of your own, programs from Flathub, the switch of the screen reader, extensions, and passwords.

**Guest login** lets anyone in without a password. A guest has no administrator rights and cannot open the home folders
of others. At the logout, the programs of the guest end and everything saved on the computer is deleted; the next guest
starts with an empty folder even if the power went out. Files that a guest saves on a USB disk stay there, and so does a
Wi-Fi network they have joined.

**Send a file to a phone:** the phone must be in the same network. The link holds a random code, works once, and
ends after 10 minutes, unless a phone is still loading the file. It uses HTTP without encryption, so do not send secret files in a public network.

**Clipboard history** keeps the last 200 entries in `~/.cache/cliphist`. It leaves out what a password manager
marks as secret.

**Updates:** once a day the computer fetches the lists of new versions from the servers of Debian and Undora, as `apt update` does.
To stop that, write `APT::Periodic::Update-Package-Lists "0";` into a new file `/etc/apt/apt.conf.d/90own`. New firmware for the
computer itself is only looked for while the app store is open; it comes from the Linux Vendor Firmware Service.

**Passwords of programs** are in a safe that opens with the password of your login. Without a password at the login, the
safe asks for one of its own when a program wants to use it.

**Packed files** open and are made with File Roller. No free program can make a .rar, and one with a password opens only with
`unrar`, which is not free: `sudo undora non-free on`, and then `sudo apt install unrar`.

**Non-free programs** turns on the parts `contrib` and `non-free` of Debian, for programs such as Steam and the
driver of NVIDIA. Firmware for Wi-Fi and graphics cards is there from the start.

**Flathub, Wine and the input methods** are downloaded from the internet only after a person has agreed.
Wine is for computers with an Intel or AMD processor only; on ARM64 a program for Windows does not open.
