# Install Undora OS

Last updated: 2026-12-26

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
