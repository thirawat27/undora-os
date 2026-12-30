# Security

Last updated: 2026-12-28. `undora security`, or "Security" in Undora tools, shows the state of your computer.

## Quantum computers

A large quantum computer could break the way in which most connections agree on their keys. Someone can record a
connection today and read it then. Undora uses the standards against that (ML-KEM, ML-DSA) from the programs of Debian.
It has no cryptography of its own.

| Part | State | How it was checked |
|---|---|---|
| OpenSSL 3.5, with which `apt` opens `https` | Agrees on keys with `X25519MLKEM768` by itself, and knows signatures with ML-DSA | The check `security` makes a real connection inside the image |
| Backups | restic encrypts with AES-256 and the password. One without a password can be read by whoever has the disk. Quantum computers are not known to break a key of this length | From its documentation |
| Firefox | Agrees on keys with `X25519MLKEM768` by itself | From its documentation |
| SSH, after `apt install ssh` | OpenSSH 10 agrees on keys with `mlkem768x25519-sha256` by itself | From its documentation |
| Programs that use GnuTLS, such as the store and Flatpak | Unknown | Not checked |
| Signatures of packages | Those of Debian and of Undora are classical ones. This matters once such a computer exists, not before | - |

Both sides have to know the new way. If a website does not, the connection is as safe as before, but not against a
quantum computer.

## The network

A firewall is on from the start. Another computer reaches a program here only if you have opened its port, and what this
computer asks for itself always gets its answer. These ports are open by themselves:

| Port | What it is for |
|---|---|
| UDP 5353, for the local network only | Avahi, which finds printers and other devices |
| UDP 67, and port 53 of the addresses 10.42.0.0/16 | The hotspot, which gives those who join an address and names. Nothing waits there while it is off |
| 1714-1764 | KDE Connect. Nothing waits there until you turn on "Connect my devices", and a device has to be paired before it can do anything |
| TCP 47800-47809 | "Send to a phone", while its window is there. The file is not encrypted on its way through your network |

```sh
undora firewall                  # shows what is open
sudo undora firewall open 22     # for example for SSH; 5000-5010/udp works too
sudo undora firewall close 22
sudo undora firewall off         # and on again; also in the settings, under Privacy
```

- "Use this computer from another one" in the settings needs `wayvnc`, which is not installed at first, and the port 5900, which the firewall
  keeps closed: `sudo apt install wayvnc`, then `sudo undora firewall open 5900`. Close the port when you turn it off. For use from
  outside, take a VPN and do not open the port to the internet.
- The rules are a table of nftables with the name `undora`. Rules of other programs, such as virtual machines and
  containers, stay as they are, and the firewall does not filter what this computer passes on for them.
- `sudo undora firewall` looks at the rules themselves. Without `sudo` it can only say whether the service is on.
- A network scanner that is found only by WS-Discovery needs the firewall off. Most answer to Avahi too.
- LLMNR is off, because anybody in the same network could answer in the name of another computer.
- The kernel does not follow a computer in the network that tells it to send its data another way.

## The disk

The installer can encrypt the disk: choose "Encrypt system" where you choose the disk, and type a password. The
installer in the terminal asks for it after the disk. The computer then asks for it at every start, before the login.
LUKS 2 does the work, from Debian.

- **Without this password nobody can read the files, and that includes you.** There is no way around it, so keep it safe.
- The kernels and the start menu of the computer are not encrypted.
- It can only be chosen during the installation.

## The start of the computer

Undora starts with Secure Boot on. The first program is shim of Debian, which Microsoft has signed. It starts only a boot
loader and a kernel that Debian has signed, and the kernel then loads only modules that are signed too. Drivers that you
build yourself, such as those of NVIDIA, need [a key of your own](https://wiki.debian.org/SecureBoot#MOK_-_Machine_Owner_Key).
The initramfs is not signed, as in Debian.

## The lock and the login

- **Only the password opens the lock.** PAM checks it in a process of its own. If the lock crashes, the screen stays shut
  and the lock comes back ([how it is made](https://github.com/thirawat27/plumora/blob/main/docs/superpowers/specs/2026-12-28-lock-screen-design.md)).
- **It stands before the computer sleeps.** The computer waits up to 15 seconds for it, set in
  `/usr/lib/systemd/logind.conf.d/undora-sleep.conf`. The 5 seconds of systemd are too few for a lock that hangs: after 5 seconds the
  simple lock, `gtklock`, takes its place. If neither can lock within that time, the computer sleeps all the same.
- **An account without a password is not locked,** because there is nothing to ask for.
- `plumora setting old-lock yes` uses only `gtklock`. It is weaker: a program of yours can end it, and the screen is open.
- **At the login no key opens a program.** Super+Alt+R starts the screen reader there, and nothing else.
- Nothing that is plugged in opens while the screen is locked.

## Programs

- **An extension of the desktop** runs in a closed room: without your files, the network and other programs unless you allowed
  it, with at most 300 MB of memory, half of a processor and 64 processes.
- AppArmor limits what the programs with a profile in Debian may do, for example the print server.
- A program can look into the memory of another one only if it has started it. To debug a running program:
  `sudo sysctl kernel.yama.ptrace_scope=0`, until the next start.
- Security updates of Debian come with all others through `apt`, with a restore point before each one.

## How this is checked

The check `lock` puts the computer to sleep with each of the locks, also with one that hangs, and types a wrong and the right password.
`reader` presses keys at the login, and `extensions` looks at the room from inside and outside.

The check `security` starts the image, lets another computer (a network of its own) try a port while the firewall is on,
open, closed and off, and starts the image a second time on a machine with Secure Boot and the keys of Microsoft. All of
it is done in virtual machines, never on a real computer.
