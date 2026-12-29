# Install Undora OS

Last updated: 2026-12-28

> [!WARNING]
> **Undora has never run on a real computer.** The ISO and the installer have only been tested in virtual machines.
> Do not use it on a computer with files that you need.

## What you need

- A 64-bit computer (Intel or AMD) that starts with UEFI, not in the old way (BIOS). Secure Boot can stay on
- A disk with 16 GB or more
- The ISO: `undora-…-amd64.iso`, and `undora-…-amd64.iso.sha256` to check it, from the
  [latest release](https://github.com/thirawat27/undora-os/releases/latest)
- A USB stick that is larger than the ISO. **Everything on it will be deleted**

## Write the stick

**On Windows**, with [Rufus](https://rufus.ie/): choose the stick and the ISO, and press Start. If Rufus asks for the
mode, choose **DD**, not ISO: the stick has to be an exact copy.

**On Linux**, find the name of the stick with `lsblk`, and write to the whole stick, not to a part of it such as `sdX1`.
`dd` does not ask, and a wrong name deletes another disk:

```sh
sha256sum -c undora-*.iso.sha256
sudo dd if=undora-0.3.1-amd64.iso of=/dev/sdX bs=4M conv=fsync status=progress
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

**Let it erase the whole disk.** It may also offer to replace one partition or to install beside another system. Nobody has
tried these two, and they can change the start menu of the system that is there.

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

> [!NOTE]
> The steps below have been done from beginning to end in virtual machines: on Debian 13 with GNOME, and on one that had
> only the terminal. They have never been done on a real computer.

This adds Plumora, the desktop of Undora OS, to a Debian that you use already. Your files, your programs and your other desktops stay as
they are, and you choose at each login which desktop starts. The package `plumora` changes no files of the other
desktops, the login screen or the start, and its settings are kept apart from those of GNOME.

**What you get:** the bar, the start menu, the settings, the tools and the look. **What only the whole system has:** restore
points before each change, and going back by itself when the computer does not start.

Plumora also has packages for Ubuntu 26.04, Arch, Fedora 44 and openSUSE Tumbleweed: see
[Installing Plumora](https://github.com/thirawat27/plumora/blob/main/docs/installing.md).

### What you need

- Debian 13 (trixie), 64-bit, for amd64 or arm64. `cat /etc/debian_version` has to begin with `13`. Other versions of Debian and
  Linux Mint have not been tried, and Ubuntu needs the package named above
- A login screen that lets you choose the desktop, such as GDM (GNOME) or SDDM (KDE). Is there only a terminal? Then follow
  [Debian with only a terminal](#debian-with-only-a-terminal)
- A connection to the internet, and a user who may use `sudo`
- With GNOME on the computer, about 160 MB to download and 600 MB on the disk
- A graphics card with Vulkan is better. Without one, everything moves less smoothly

### The steps

1. **Tell the computer where Undora is.** Download
   [undora-setup.deb](https://thirawat27.github.io/undora-os/undora-setup.deb), open it with a double click, press *Install*, and
   type your password. It holds the key with which our packages are signed and the source for `apt`, and nothing else.

   The app store shows it as `undora-archive-keyring` and marks it as "Potentially Unsafe, Provided by a third party". It says
   so about every file that does not come from Debian itself.

   If a double click does not open an app store, install it in a terminal:

   ```sh
   cd ~/Downloads
   sudo apt install ./undora-setup.deb
   ```

2. **Install the desktop.** Open a terminal and type these two lines:

   ```sh
   sudo apt update
   sudo apt install plumora
   ```

   `apt` lists what it will install and asks once. Press Enter to go on. If it wants to *remove* something, answer `n`
   and look at [what to do](#if-something-does-not-work): that does not belong to these steps.

3. **Log in to it.** Log out, choose your name, and then choose "Plumora" before you type the password. In GDM the choice is
   behind the gear wheel at the bottom right; other login screens have a menu for it. The login screen remembers it. There
   is also "labwc" in the list: that is only the window manager below Plumora, without the bar and the menu.

To go back to your earlier desktop, log out (start menu, the sign for switching off, *Log out*) and choose it in the same
place.

**Updates** come with all others, in the app store or through `sudo apt update` and `sudo apt upgrade`.
Only the desktop of Undora 0.1.0 does not become this one, because it has another name: remove it first.

> [!CAUTION]
> Do not install the package `undora` for this. It makes the whole computer Undora OS.

### Debian with only a terminal

This is for a Debian that was installed without a desktop. It downloads about 630 MB and needs 2.4 GB on the disk, because the
programs of a desktop come with it.

1. Log in, and type these lines. The last one also installs LightDM, a small login screen:

   ```sh
   wget https://thirawat27.github.io/undora-os/undora-setup.deb
   sudo apt install ./undora-setup.deb
   sudo apt update
   sudo apt install plumora lightdm
   ```

2. Restart with `sudo systemctl reboot`. The login screen appears.
3. Type your name, open the list of desktops with the first sign at the top right, choose "Plumora", and type your password.
   LightDM remembers the choice. "Default Xsession" is not a desktop here.

If the terminal appears again after the restart, this computer was told to start with it.
`sudo systemctl set-default graphical.target` and another restart change that.

**Without a login screen:** leave `lightdm` out, restart, log in at the terminal and type `plumora-session`. Logging out leads
back to the terminal.

**Wi-Fi:** a connection that was set up while Debian was installed belongs to `/etc/network/interfaces`, and the settings of
the desktop cannot change it. It goes on working. To hand it over to the desktop, put a `#` before the lines of that device in
the file, restart, and choose the network in the panel.

### If something does not work

| What you see | What to do |
|---|---|
| `Unable to locate package plumora` | Do step 1, then `sudo apt update` again. `apt policy undora-archive-keyring` says whether step 1 has worked |
| `... is not in the sudoers file` | Debian does this if you chose a password for `root`. Type `su -`, and then the commands without `sudo` |
| "Plumora" is not in the login screen | Choose your name first. If it is still not there, restart the computer |
| `held broken packages` or `unmet dependencies`, or `apt` wants to remove something | Usually this is not Debian 13, or it has sources of another version. `apt policy` lists them |
| Something else | [Report it](https://github.com/thirawat27/undora-os/issues) with the text of the error |

### Without `undora-setup.deb`

The same two files can be fetched by hand. `Signed-By` in the second one means that `apt` takes this key for this source only,
and nothing from it without the key:

```sh
sudo apt install ca-certificates wget
sudo wget -O /usr/share/keyrings/undora-archive-keyring.asc \
    https://thirawat27.github.io/undora-os/undora-archive-keyring.asc
sudo wget -O /etc/apt/sources.list.d/undora.sources https://thirawat27.github.io/undora-os/undora.sources
```

### Remove it again

Log in to another desktop first. The second command lists what came with the desktop and is not
needed any more; read the list before you say yes:

```sh
sudo apt purge plumora undora-archive-keyring
sudo apt autoremove --purge
sudo rm -f /etc/apt/sources.list.d/undora.sources /usr/share/keyrings/undora-archive-keyring.asc
sudo apt update
```

`apt` keeps programs that another package suggests, for example Firefox. This removes them too; read the list, because it
also names other programs that came along with something else and that nothing needs:

```sh
sudo apt autoremove --purge -o APT::AutoRemove::SuggestsImportant=false
```

If you have installed LightDM for it, add `lightdm` to the first line. The computer then starts with the terminal again.

What you have set in the desktop stays in your home folder, for example in `~/.config/plumora`.

## In a container

For scripts, tests and a quick look at a terminal, with Docker, on amd64 and arm64:

```sh
docker run --rm -it ghcr.io/thirawat27/undora-os
```

It is the smallest Undora OS: `apt` with everything in Debian, and the packages of Undora. Use it as the base of an image of
your own:

```dockerfile
FROM ghcr.io/thirawat27/undora-os:latest
RUN apt-get update && apt-get install -y --no-install-recommends python3 && rm -rf /var/lib/apt/lists/*
```

- **Names:** `latest` is the newest version. A name with three numbers, such as `1.2.3`, stays with that version, and one with
  two, such as `1.2`, follows its repairs.
- **What is not in it:** the desktop, the `undora` command, a kernel and restore points. A container uses the kernel of the
  computer it runs on, so it cannot start or repair a computer. For that, use the ISO.
- You are `root` in it, as in the images of other distributions.
