# The next Plumora: design of the system

Date: 2026-12-27. State: the owner has chosen the compositor (way A, with C as an experiment beside it) and
that everything planned for 0.2 to 0.5 comes in one version, 0.2.
The repository of its own comes first: [its design](2026-12-27-plumora-own-repository-design.md).

## Goal

The owner wants the new Plumora to be better in every respect. That is only true if it can be measured, so each respect gets
a number or a test, and no version may be worse in any of them than the one before.

| Respect | Today | Goal | How we know |
|---|---|---|---|
| Light | The desktop holds 76 MB after the start, the whole system 574 MB | Less than KDE Plasma and GNOME on the same computer, and not more than today with every new feature | The check `speed`; first of all, KDE, GNOME and Hyprland are measured in the same virtual machine |
| Smooth | Not measured on a real graphics card | No lost picture at 60 Hz and 120 Hz while windows move and panels open | The times of the pictures, on a real computer |
| Beautiful | Glass shows the wallpaper, not what is behind it | Real blur, and movement that follows the finger | Pictures of every view, compared in each build |
| Easy | 24 pages with a search, a list of keys | Each daily task within three steps without reading | Five people who have never seen it |
| For everybody | Large text, magnifier, contrast, a keyboard on the screen | A screen reader reads every view; sticky and slow keys | A test that walks through the tree of every view |
| Safe | A closed room for programs, a lock from another project | Extensions cannot read files or the screen; the lock stays shut when it crashes | Tests that try to break in |
| Never lost | Programs open again, but empty | Windows come back in their place, and the desktop can restart without anybody noticing | Tests that end each part while it is used |
| Extensible | No extensions | A small program in any language can add to the bar, the menu and the panel | Three extensions of our own use the same door |

**Where it will not win soon:** KDE and GNOME have run on far more kinds of hardware, for many years, with many more people.
Only real computers and time help there. HDR and color profiles are large works of their own, and KDE is
[far ahead](https://phoronix.com/news/kde-plasma-6.7-hdr-icc).

## The parts

```
 programs          extensions, each in a closed room
    │ Wayland          │ lines of JSON over a socket
┌───┴──────────────────┴──────────────────────────────┐
│ compositor: windows, workspaces, input, movement     │  labwc with our patches today
└───┬───────────────┬───────────────┬─────────────────┘
    │ layer-shell   │ session-lock  │ own small protocol
┌───┴────────┐ ┌────┴─────┐ ┌───────┴────────┐
│ shell      │ │ lock and │ │ guard: password │  each a process of its own: if one
│ bar, menu, │ │ login    │ │ of the admin    │  ends, the others stay
│ panel, ... │ └────┬─────┘ └───────┬────────┘
└───┬────────┘      │               │
┌───┴───────────────┴───────────────┴────────┐
│ common: settings, words, look, icons, Alovira│  crates, no process
└───┬────────────────────────────────────────┘
    │ the contract: what the desktop asks of a system
 Undora OS (restore points, trials, health), or a plain Debian without them
```

1. **One list of settings (done).** A setting was written in up to nine places: how it is kept, read and written, its usual value,
   its row, its limits, its search words, what it does, and the tool for an AI. Now a table describes each one once: name, kind,
   limits, usual value, words, pages, and what follows from a change. There are three tables of one form (`src/setting.rs`): the
   look in `style`, mouse and keyboard in `system/hands`, and what is kept elsewhere in `shell/settings/others`. The files, the
   rows, the search, the command `undora-desktop setting` and the tool for an AI come from them. A new setting is one entry, its
   name in `Act`, and its place in a card of its page; a test names the page where it is missing. What other programs keep and
   the desktop only shows, such as screens, sound devices and the firewall, stays with its page.
2. **Parts that fail alone.** The lock, the login and the question for the password do not share a process with the bar. The
   shell writes down what it needs to come back, and starts again without closing a program.
3. **Extensions outside, not inside.** An extension is a program in the room of `undora contain`. It says in JSON what it wants to
   show (text, icon, button, slider), and the shell draws it in our look. It gets only what its file asks for and the person has
   allowed. An extension that hangs or crashes cannot take the desktop with it. The price: it cannot draw freely.
4. **Accessibility from the start.** Alovira already describes its widgets for screen readers through AccessKit, but only in
   windows of its own. `Embedded`, which draws our panels, has to give that out too, and the compositor has to offer the
   interface through which Orca hears keys, as [niri does](https://niri-wm.github.io/niri/Accessibility.html).
5. **Standards before own ways.** `ext-background-effect-v1` for blur and `xdg-session-management-v1` for windows that come back
   to their place: [Plasma 6.7 has both](https://kde.org/announcements/plasma/6/6.7.0/), so programs will learn them.

## The large decision: what puts the windows on the screen

Our changes to labwc and wlroots are about 1,900 added lines today, and each new version of them has to be adapted. Tabs for
windows, blur and movement that follows the finger would make that much more.

| | Way | Good | Bad |
|---|---|---|---|
| **A** | Keep labwc with our patches | Works today, proven by 23 checks | Every new feature makes the patches larger. No blur in the renderer |
| B | labwc with [SceneFX](https://github.com/wlrfx/scenefx) as the renderer | Blur, shadows and round corners without our own shaders | Its page says that it is not ready for others than SwayFX, and it is one more part whose security updates are our duty |
| C | A compositor of our own in Rust with [Smithay](https://github.com/Smithay/smithay), as COSMIC and niri have | Everything is ours, in one language; blur, tabs and movement without patches | By far the largest work of the project. Months in which nothing new is seen, and all errors with hardware are found again |

**Chosen: A now, and C as an experiment beside it, with an end.** Version 0.2 stays with labwc, and what the shell asks of it goes
through one small part of the code, so that the compositor can be changed. Beside that a compositor on Smithay is tried. It replaces
labwc only when it passes all checks, needs no more memory, and has run on three real computers. If it does not get there,
nothing is lost but the experiment.

## Version 0.2, in stages

Everything comes in one version. The stages give the order of the work; each ends with all checks passed, on `main`, and is
no release of its own.

| Stage | What people will see | What is built below |
|---|---|---|
| 1 | Icons on the desktop of our own, also on a plain Debian; a color for every emoji | Repository of its own; one list of settings; KDE, GNOME and Hyprland measured; first real computers |
| 2 | Lock screen, password question and dialogs of our own; screen reader, sticky keys | Parts that fail alone; accessibility through `Embedded` |
| 3 | Tabs for windows; windows come back to their place; messages with answers | `xdg-session-management`; the experiment with Smithay is judged |
| 4 | Extensions; own task manager; blur, only if the compositor of the experiment is ready | The door for extensions |

- **What this costs:** there is a long time between 0.1 and 0.2, and errors of all stages meet in one version. So pre-releases
  (`0.2.0-alpha.1` and so on) can be downloaded after each stage; they do not reach installed systems through `apt`.
- **Repairs do not wait:** security updates and repairs come as 0.1.1, 0.1.2 and so on, from a branch `0.1`.
- **The experiment does not hold 0.2 up.** If it is not ready, 0.2 comes with labwc and without blur.

Version 1.0 brings nothing new: every goal of the table above is met on real computers.

## The experiment with Smithay

State: 2026-12-27. It is in [`experiments/compositor`](../../../experiments/compositor/README.md), a workspace of its own that no
build, image or package contains. It opens a window in another session and shows one program there.

**What worked**

- A terminal in it was on the screen, a key and a click reached it, and the session ended with it. `tests/nested.sh` proves that by
  the colors in pictures of the outer screen; it fails when the keys are held back.
- Menus, two windows, another size of the outer window, and Xwayland as the outer session also worked, each tried once by hand.
- Smithay can be tested without a screen: a test is a program that talks to the compositor in the same process. The first run of
  these tests found a real error of ours: a window below was not told that it had lost the keyboard.
- It uses no measurable processor time while nothing changes.

**What did not work, or was not tried**

- WSL has no graphics card, so OpenGL was computed by the processor. Nothing is known yet about a real screen, a real
  card, lost pictures, or hardware at all.
- Programs that draw with OpenGL get no memory of the card (`linux-dmabuf`) yet.
- The released Smithay is old: 0.7.1 is of December 2026, but it is the state of June 2025 with two changes. The main branch is 576
  changes ahead. niri and COSMIC both build from fixed commits of git, and so would we from the third step below on.

**What it cost**

| | Measured |
|---|---|
| Our code | 572 lines, and 328 lines of tests |
| Crates | 204 in the lock file, 105 of them built for Linux. 26 are not in the lock file of Undora, which has 382 |
| Program | 5.3 MB, stripped |
| Build | 48 to 50 seconds from nothing, 6 after a change (release, Ryzen 7 8845HS, 16 threads) |
| To build | Only `libxkbcommon` is linked. The next steps would add `libinput`, `libseat`, `libudev` and `libgbm` |

| Memory with one terminal | PSS | RSS | Draws with |
|---|---|---|---|
| The experiment, before its window opens | 3 MB | 5 MB | nothing |
| The experiment, in a window of 960 by 600 | 109 MB | 116 MB | OpenGL, computed by the processor |
| labwc 0.20.3 with our patches, without a screen | 20 MB | 25 MB | pixman, 1280 by 720 |
| labwc 0.8.3 of Debian, without a screen | 19 MB | 24 MB | pixman, 1280 by 720 |

The two are **not comparable yet**: 65 of the 109 MB are the libraries of Mesa and LLVM, and more is what these take while they
run. labwc does not load them here, because without a graphics card it draws with pixman, and the window of Smithay
only draws with OpenGL. A fair number needs both on the same screen with the same renderer; that is step 2.

**What the desktop needs from a compositor, and who has it**

| Needed by | What | Smithay 0.7.1 |
|---|---|---|
| All views | layer-shell, cursor-shape, `wl_shm`, outputs, seat | Yes |
| Bar, overview | List of windows, and to activate, close, minimize and maximize them (`wlr-foreign-toplevel-management`) | No. niri has it in its own code |
| Overview, bar | `ext-workspace` | No. niri and COSMIC have it in their own code |
| Pictures of windows | `ext-foreign-toplevel-list` | Yes |
| | `ext-image-copy-capture`, `ext-image-capture-source` | Only on the main branch |
| Keyboard on the screen, emoji (`wtype`) | `virtual-keyboard` | Yes |
| `undora contain` | `security-context` | Yes; which protocols are kept from whom is our filter |
| Lock (`gtklock`), idle (`swayidle`) | `ext-session-lock`, `ext-idle-notify` | Yes |
| Clipboard (`wl-copy`, `wl-paste`) | data-control | Yes |
| Screens (`wlr-randr`, `wlopm`), night light (`gammastep`) | Output management, power, gamma | No. niri has the first and the last, COSMIC the first two |
| Screenshots (`grim`) | `wlr-screencopy` or `ext-image-copy-capture` | No; the second only on the main branch |
| X11 programs | Xwayland | Yes, but the handling of these windows is ours |
| Blur (stage 4) | `ext-background-effect` | Only the protocol, on the main branch. The shader is ours |

| What labwc or our patches give | Smithay 0.7.1 |
|---|---|
| Real screens, cards, input devices, session | Building blocks. Its example `anvil` needs 1,668 lines to put them together |
| Title bars, moving, snapping, keys, rules, menu, magnifier | The protocol for title bars, swipes as events, and enlarging of pictures. All behavior is ours |
| Round corners, windows that are less solid | The hooks: own shaders, and an opacity for each picture |
| Windows that arrange themselves, stash, movement, workspaces of every screen, stage | Nothing. It is ours today as well: about 1,900 lines of C to write again in Rust |

labwc itself has about 45,700 lines of C on top of wlroots. We need only a part of it, but that part is the real size of this
work, not the protocols. niri has the GPL-3.0-or-later and COSMIC the GPL-3.0-only, so their code for a protocol can be used here
with their notice.

**What comes next, in an order that pays**

1. **Our own bar in the window**: layer-shell, cursor-shape, virtual-keyboard, and `linux-dmabuf`, because the shell draws with the
   graphics card. All of it is in Smithay, and the real shell can then be tried against the experiment.
2. **A real screen, and the number that decides**: DRM, libinput and a session in the virtual machine, then memory and
   lost pictures against labwc with the same renderer. If it needs more memory there and we cannot say why, **the experiment
   ends here**, before the expensive part.
3. **Windows and workspaces for the bar and the overview**: the protocols that Smithay lacks, and a fixed commit of git for the
   pictures of windows.
4. **Behavior**: title bars, moving, keys, arranging, movement, the stage and the stash. By far the largest step.
5. **The rest of a day**: lock, idle, screens, night light, screenshots, X11 programs.
6. **What labwc cannot do**: blur and tabs. Then all 23 checks, and three real computers.

## Way back

- Every new part that replaces an old one comes in 0.2 together with it, with a setting that brings the old one back. The old
  one leaves in a later version.
- The files of the settings stay readable: a new version reads the old form, and an old version ignores what it does not know.

## Decided on 2026-12-27

1. The compositor: labwc stays, and one of our own is tried beside it.
2. One version 0.2 holds what was planned for 0.2 to 0.5.
