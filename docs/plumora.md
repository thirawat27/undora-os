# What Plumora asks of the system

Last updated: 2026-12-27. Plumora is the desktop, the package `undora-desktop`. It also works alone on a Debian 13. The
rest of Undora OS is the package `undora`. This page is the contract between the two: what the desktop calls, what it
gets, and what it does without it. Whoever changes one side looks here first.

## One command, two programs

| Program | Package | What it does |
|---|---|---|
| `/usr/bin/undora` (`crates/undora`) | `undora-desktop` | The tools of the desktop. It hands over everything else |
| `/usr/libexec/undora-system` (`crates/undora-system`) | `undora` | Restore points, backups, accounts, AI and all that works on the whole computer |

`crates/undora-shared` has what both need: running other programs, windows, and `apt`. The words are those of each side: a text
that only the system says is in `crates/undora-system/src/words.rs`, and its translations beyond the 14 languages are in
`/usr/share/undora/system-words`, beside those of the desktop in `/usr/share/undora/words`. A file of a person in
`/usr/local/share/undora/words` counts for both and comes first.

- Everybody calls `undora`: people, the desktop, the services, the hooks of `apt` and polkit. Nobody calls
  `undora-system`, so that a command can change its side without anybody noticing.
- `undora-system` **takes the place** of `undora` (`exec`). The number of the process, the terminal, the input, the
  signals and the exit code are those of one command.
- `undora` hands over what it does not know, also commands that are newer than itself. Only then somebody hears
  "unknown command", with the commands of both: `undora-system` asks `undora commands` for the list of the tools. Without the
  system, the list has only the tools.
- `undora as-admin …` prints `allowed` as soon as polkit has let it through, and then does the rest in the same way.

## How the desktop knows that the system is there

`/usr/share/undora/system` exists. The package `undora` brings it, and the desktop looks for it once at its start.
Without it:

- The settings hide AI programs, a login without a password, guests, other people, the firewall, security, the lid and
  the power button, the Undora tools and the health of the computer. The panel hides the health too.
- The settings offer the languages that the computer has already, and no others of Debian.
- The start menu does not offer to try a program out that is not installed.
- The icons on the desktop are always our own. Those of Xfce cannot be chosen, because its wallpaper would cover ours.
- A command of the system that is called all the same, such as "Earlier versions" in the file manager, ends with 1 and
  "… needs the package `undora`". After a click this is a message on the screen.

## Commands of the system that the desktop calls

The desktop does not wait for them unless it says so here. A window tells the person itself what went wrong.

| Command | Where | What it does or answers |
|---|---|---|
| `undora language` | Settings, *Language* | The desktop waits. One line for each language of Debian: locale, own name with the country, English name, divided by tabs |
| `undora language use <locale>` | Settings, *Language* | Gets what is missing, asks for the password if it has to, and writes `~/.config/undora/language` |
| `undora try <package or words>` | Start menu, when nothing was found | The window that tries a program out |
| `undora doctor --window` | Panel, settings | The health of the computer |
| `undora security --window` | Settings | What protects the computer |
| `undora people --window` | Settings, *Your account* | Adds and removes people |
| `undora tools` | Settings | All tools in one window. It calls `undora color` and `undora draw` of the desktop |
| `undora files versions <file>` | File manager, *Earlier versions* | Brings an earlier version back |
| `undora ai stop` | Settings, *AI programs* | Ends what an AI does, and sets the level to `ask`. No password |
| `pkexec undora as-admin ai on`, `off` | Settings, *AI programs* | Lets AI programs ask, or not |
| `pkexec undora as-admin ai level helper`, `automatic` | Settings, *AI programs* | How much an AI may do by itself |
| `pkexec undora as-admin auto-login on <name>`, `off` | Settings, *Your account* | The login without a password |
| `pkexec undora as-admin guest on`, `off` | Settings, *Your account* | The guest |
| `pkexec undora as-admin firewall on`, `off` | Settings, *Privacy* | The firewall |
| `pkexec undora as-admin button lid`, `power <action>` | Settings | `suspend`, `lock`, `poweroff` or `ignore` |

After those with `pkexec` the desktop does not look at the answer. It reads the state again, from the files below.

## Files of the system that the desktop reads

It only reads them. A file that is missing means "off" or the usual.

| File | What it says |
|---|---|
| `/run/undora/ask.sock` | It exists while AI programs may ask |
| `/run/undora/level.json` | `level` (`ask`, `helper`, `automatic`) and `until`, in seconds since 1970 |
| `$XDG_RUNTIME_DIR/undora-task.json` | The task of an AI: `goal`, `steps`, `step` (from 1), `note`, `until`, `process` |
| `~/.local/state/undora/ai.log` | What an AI did: time, `done` or another word, and what, divided by tabs |
| `/run/undora-firewall` | It exists while the firewall is on |
| `/etc/undora/greetd.toml` | `user = "…"` is who comes in without a password |
| `/etc/systemd/logind.conf.d/undora-buttons.conf` | What the lid and the power button do |
| `/etc/passwd` | The account `undora-guest` exists while guests may log in |
| `/usr/share/undora/mcp.json` | What the settings copy for an AI program |

The session also starts `/usr/libexec/undora-with-system`, `/usr/libexec/undora-desktop-icons` and `/usr/libexec/undora-xfce-icons`,
if they are there. The last one shows the icons of Xfce for those who want them back.

## What the system asks of the desktop

The package `undora` depends on `undora-desktop`, so these are always there.

- The tools `undora picture all`, `color`, `draw`, `input <language>`, `sound <name>`, `windows-program <file>` and
  `prompt …`, and `undora-lock`.
- `undora-session login` and `undora-desktop login` for the login screen.
- `undora-desktop` with `ai changed`, `apps`, `actions`, `start`, `open`, `find`, `windows`, `window`, `arrange`,
  `workspace`, `volume`, `brightness`, `dark`, `wallpaper`, `setting` and `timer`, for [the tools of an AI](ai.md).
- The polkit actions `org.undora.as-admin` and `org.undora.set-own`, which let `/usr/bin/undora` through.
- `undora send` waits at the ports 47800 to 47809, which the firewall leaves open.

## Versions and updates

- `undora` needs `undora-desktop` in the same version. `undora-desktop` never needs `undora`; it only says
  `Breaks: undora (<< its own version)`.
- So `apt` unpacks `undora` first. Until the desktop follows, the old `/usr/bin/undora` works together with the new
  `undora-system`: an `undora` of 0.1 still does everything itself. The other way round, the services, the firewall and
  the hooks of `apt` would call a program that is not there yet. `dpkg` refuses to install that.
- If it happens all the same, for example with `--force-breaks`, the tools work, and the commands of the system say how
  to repair the packages.
- `tools/check-desktop-package.sh` installs the desktop without the system, calls commands of both kinds, and compares
  what they say.
