# Install Undora OS

Last updated: 2026-12-27

> [!WARNING]
> **Undora has never run on a real computer.** The ISO and the installer have only been tested in virtual machines.
> Do not use it on a computer with files that you need.

## What you need

- A 64-bit computer (Intel or AMD) that starts with UEFI, not in the old way (BIOS). Secure Boot can stay on
- A disk with 16 GB or more
- The ISO. There is none to download yet: [make it yourself](releasing.md#an-iso)
- A USB stick that is larger than the ISO. **Everything on it will be deleted**

## Write the stick

**On Windows**, with [Rufus](https://rufus.ie/): choose the stick and the ISO, and press Start. If Rufus asks for the
mode, choose **DD**, not ISO: the stick has to be an exact copy.

**On Linux**, find the name of the stick with `lsblk`, and write to the whole stick, not to a part of it such as `sdX1`.
`dd` does not ask, and a wrong name deletes another disk:

```sh
sha256sum -c undora.iso.sha256
sudo dd if=undora.iso of=/dev/sdX bs=4M conv=fsync status=progress
```

**In a virtual machine**, put the ISO into the DVD drive and choose UEFI as the firmware.

## Start from it

Choose the stick in the start menu of the computer. Then there are two entries:

| Entry | What starts |
|---|---|
| Undora OS | The desktop, to try the system. It starts by itself after 5 seconds |
| Undora OS without the desktop | The terminal. Log in as `user`; there is no password |

What you do there stays in the memory and is gone after a restart. Nothing is written to a disk before you confirm the
installation.

## Install it on the desktop

Open "Install Undora OS". It first offers to begin with the programs and settings of an earlier computer, from the
folder that `undora state export` has written. Then it asks for the language, the time zone, the keyboard, the disk and
your account, and shows a summary before it begins.

## Install it in the terminal

Type `undora-install`. In a terminal on the desktop, type `undora-install --text`.

- It asks for the language, the time zone, the keyboard, the disk, whether to encrypt it, your name, the name and
  password for the login, the name of the computer, and whether it starts with the desktop or with the terminal only.
- **It always takes a whole disk and deletes everything on it.** It lists only disks of which nothing is in use.
- It begins after you have typed the name of the disk, such as `sda`. Until then Ctrl+C ends it, and nothing was changed.
- It cannot begin with an earlier computer. Use `undora state apply <folder>` after the installation.

At the end it asks whether to start again. Take out the stick when the screen goes dark: many computers start from it
as long as it is there.

## Desktop or terminal, later

The desktop is always installed, also if the computer starts with the terminal. Change it at any time; it counts from
the next start:

```sh
sudo systemctl set-default multi-user.target   # the terminal
sudo systemctl set-default graphical.target    # the desktop
```

[Going back by itself](tools.md) after an update that does not start works with both.

## Install only the desktop on Debian 13

> [!IMPORTANT]
> **This does not work yet.** The packages can be downloaded only after the first release, and there is none so far. The
> desktop has been installed and removed on a plain Debian in a folder, but nobody has logged in to it there.

A computer with Debian 13 (trixie), for amd64 or arm64, can have the desktop beside the ones it has. The package
`undora-desktop` changes no files of the other desktops, the login screen or the start. One thing is still open: our desktop
writes its theme into your settings, which GNOME reads too.

1. Get the key with which the packages are signed, and the source for `apt`:

   ```sh
   sudo apt install ca-certificates wget
   sudo wget -O /usr/share/keyrings/undora-archive-keyring.asc \
       https://thirawat27.github.io/undora-os/undora-archive-keyring.asc
   sudo wget -O /etc/apt/sources.list.d/undora.sources https://thirawat27.github.io/undora-os/undora.sources
   ```

   `cat /etc/apt/sources.list.d/undora.sources` now shows this. `Signed-By` means that `apt` takes this key for this source
   only, and nothing from it without the key:

   ```
   # The updates of Undora itself. Everything else comes from Debian.
   Types: deb
   URIs: https://thirawat27.github.io/undora-os
   Suites: trixie
   Components: main
   Signed-By: /usr/share/keyrings/undora-archive-keyring.asc
   ```

2. Install the desktop:

   ```sh
   sudo apt update
   sudo apt install undora-desktop
   ```

3. Log out, and choose "Undora" at the login screen.

Updates come with all others through `sudo apt update` and `sudo apt upgrade`. Do not install the package `undora` for this:
it makes the whole computer Undora OS.

**To remove it again**, log in to another desktop first. The second command lists what came with the desktop and is not
needed any more; read the list before you say yes:

```sh
sudo apt purge undora-desktop
sudo apt autoremove --purge
sudo rm /etc/apt/sources.list.d/undora.sources /usr/share/keyrings/undora-archive-keyring.asc
sudo apt update
```

What you have set in the desktop stays in your home folder, for example in `~/.config/undora`.
