# The tools of Undora OS

Last updated: 2026-12-26. Everything runs on your computer and sends nothing anywhere, except where it says so.

| Tool | On the screen | Command | How to turn it off |
|---|---|---|---|
| Repair text typed in the wrong layout | Select the text, then press Super+Backspace | `undora fix-layout <text>` | Remove the shortcut from `~/.config/labwc/rc.xml` |
| Earlier versions of files | Right-click in the file manager, "Earlier versions" | `undora files list`, `undora files restore <file> <time>` | `sudo undora files off`, or in Undora tools |
| Updates that cannot break the computer | Works by itself, and asks after you log in | `undora restore-point list` | Remove the `Post-Invoke` line from `/etc/apt/apt.conf.d/80undora` |
| Computer health | Panel on the right, "Health" | `undora doctor` | Runs only when you call it |
| Copy text out of a picture | Panel on the right, or Super+Shift+T | `undora copy-text` | Runs only when you call it |
| Screenshots | Panel on the right, Super+Shift+S or Print | `undora picture`, `undora picture all` | Runs only when you call it |
| Record the screen | Panel on the right, or Super+Shift+R; again to stop | `undora record` | Runs only when you call it |
| Send a file to a phone | Right-click, "Send to a phone", then scan the QR code | `undora send <file>` | Close the window with the QR code |
| Clipboard history | Super+V | `undora clipboard` | Remove the `wl-paste` lines from the autostart of labwc |
| Move to another computer | Undora tools | `undora state export`, `undora state apply` | Runs only when you call it |
| Type Chinese, Japanese and Korean | Choose the language in the panel on the right, then "Install" | `undora input ja`, `ko`, `zh` | Remove `fcitx5` |
| Flathub | Undora tools | `sudo undora flathub on` | `sudo undora flathub off` |
| Open Windows programs | Double-click an `.exe` or `.msi` file, then "Install" | `undora windows-program <file>` | Remove `wine` |
| Lock the screen | Super+L, or the menu for shutting down | `undora-lock` | Remove the `swayidle` line from the autostart of labwc |
| Requests of an AI | A window asks by itself | `sudo undora ai requests` | `sudo undora ai off` |

What an AI can and cannot do has [a page of its own](ai.md).

## The rules they follow

**Earlier versions of files** keeps a read-only copy of `/home` every hour in which something changed.
It keeps the last 24 versions, the last one of each of 14 days, and the last one of each of 6 months.
When the disk is more than 90 % full, it keeps 6 versions and 3 days.
An old version always comes back as a new file next to the present one. Nothing is written over.
The copies are on the same disk, so they are no backup when the disk fails.

**Updates that cannot break the computer:** after `apt` has changed packages, the next start gets two tries for
each kernel. If the login screen or the desktop is not reached, the computer starts the restore point from before
that change by itself. That covers a kernel that stops, a missing systemd, a systemd that fails, and the
emergency mode, where a computer usually waits for a person.
The new system is not deleted until a person has answered. Files in `/home` are not taken back.

**Send a file to a phone:** the phone must be in the same network. The link holds a random code, works once, and
ends after 10 minutes. It uses HTTP without encryption, so do not send secret files in a public network.

**Clipboard history** keeps the last 200 entries in `~/.cache/cliphist`. It leaves out what a password manager
marks as secret.

**Flathub, Wine and the input methods** are downloaded from the internet only after a person has agreed.
