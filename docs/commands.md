# The commands of Undora OS

Last updated: 2026-12-28. Everything here can be done on the screen too; [The tools](tools.md) says where.
`undora` without anything shows most of its commands in the terminal.

`sudo` stands before the commands that change the system for everyone.

Where only the desktop is installed, on another Debian, the commands that need the whole system say so: restore points, AI,
earlier versions of files, backups, accounts, the firewall and the like belong to the package `undora`.

## Go back

| Command | What it does |
|---|---|
| `sudo undora restore-point create [reason]` | Keeps the system as it is now |
| `undora restore-point list` | Shows what you can go back to |
| `sudo undora restore-point restore <number>` | Goes back, with the next start. Files in `/home` stay as they are |
| `sudo undora restore-point delete <number>` | Forgets one |
| `undora diary` | What has changed, when, by whom, and the way back |

## Your files

| Command | What it does |
|---|---|
| `undora files list` | The earlier versions of `/home` |
| `undora files restore <file> <time>` | Puts a version beside the present file |
| `sudo undora files on`, `off` | Keeps a version every hour, or no new ones |
| `undora backup use <folder>` | Backs your files up to that disk; asks for a password. Without one, whoever has the disk can read the backup |
| `undora backup now`, `list`, `off` | Backs up at once, shows the backups, stops |
| `undora backup restore <id> [name]` | Brings a backup, or a part of it, into a new folder |
| `undora from-windows` | Copies files from a Windows on this computer |
| `undora send <file...>` | Shows a QR code with which a phone loads the file, once |

## Programs

| Command | What it does |
|---|---|
| `undora try <package>` | Runs a program in a copy of the system, before you install it |
| `undora contain [--net] [--folder <path>] <program> [argument...]` | Runs a program that does not see your files and has no network. [What it does not protect](tools.md#the-rules-they-follow) |
| `sudo undora flathub on`, `off` | Shows the programs of Flathub in the store |
| `sudo undora non-free on`, `off` | Lets `apt` install what Debian keeps apart, such as Steam |
| `undora windows-program <file>` | Opens an `.exe` or `.msi` file, and offers to install Wine first |
| `undora input ja`, `ko`, `zh` | Installs the input method of that language |

## Move to another computer

| Command | What it does |
|---|---|
| `undora state export <folder> [file...]` | Writes the programs, the settings and these dotfiles down |
| `undora state diff <folder>` | Shows what this computer lacks |
| `undora state apply <folder> [--yes]` | Makes this computer the same |

"Move to another computer" in Undora tools adds the look of the desktop, the bar, your own keys, the rules for messages, the mouse and the keyboard by itself. The
command writes down only the dotfiles that you name, such as `~/.config/plumora/style` for the look.

## The computer and its people

| Command | What it does |
|---|---|
| `undora doctor` | Says what is wrong, what helps, and when the disk was last checked for damage |
| `undora updates` | Lists the packages with a new version |
| `undora security` | What protects this computer, and what does not |
| `undora firewall` | Shows whether the firewall is on, and the open ports |
| `sudo undora firewall on`, `off` | Turns it on or off |
| `sudo undora firewall open <port>`, `close <port>` | Lets the network reach a port, such as `22/tcp`, or stops that |
| `undora language` | Lists all languages of Debian |
| `undora language use <name>` | Speaks that language after the next login, and gets what is missing |
| `sudo undora language add <name>` | Adds one, such as `he_IL.UTF-8`, with the words of the programs |
| `undora password` | Changes your own password |
| `undora people` | Lists who uses this computer; `--window` adds and removes people |
| `sudo undora people add <name> <full name>` | Makes an account. The password is the first line of the input. `add-administrator` also lets them manage the computer, and `remove` takes the account away but keeps the files. While they are in `/home`, nobody else can get the same name |
| `sudo undora auto-login on <name>`, `off` | Lets one person in without a password after the start. Whoever starts the computer can then read their files |
| `sudo undora button lid\|power <action>` | What the lid and the power button do: `suspend`, `lock`, `poweroff` or `ignore` |
| `sudo undora guest on`, `off` | Lets anyone in without a password; nothing they save stays |

## Text, pictures and the clipboard

| Command | What it does |
|---|---|
| `undora fix-layout <text>` | Repairs text that was typed with the wrong keyboard layout |
| `undora copy-text [picture]` | Copies the text in a part of the screen, or prints that of a picture |
| `undora picture [all]` | A picture of a part of the screen, or of everything |
| `undora color` | Copies the color of a point on the screen, such as `#8576ea` |
| `undora draw` | A picture of a part of the screen, to draw and write on |
| `undora record` | Records a part of the screen; the second time ends it |
| `undora clipboard` | Shows what was copied before |

## An AI

| Command | What it does |
|---|---|
| `sudo undora ai on`, `off` | Lets an AI ask for changes, or stops that. Off at first |
| `sudo undora ai level [name] [hours]` | Shows or sets how much an AI may do by itself: `ask`, `helper` or `automatic`, for 8 hours unless you say otherwise, 24 at most |
| `undora ai stop` | Ends everything an AI does now, and sets the level back to `ask` |
| `undora ai serve` | The connection for an AI program, which starts it by itself |
| `sudo undora ai requests` | Shows what the AI asks for |
| `sudo undora ai approve <number>`, `deny <number>` | Answers it |

[What an AI can do](ai.md) has the details.

## The desktop

These speak to the desktop that is running, so that you can put them on keys of your own.

| Command | What it opens or changes |
|---|---|
| `plumora menu`, `panel`, `overview`, `settings`, `languages` | That part of the desktop |
| `plumora messages`, `tray`, `run`, `drives` | The messages, the signs of programs in the background, the line for a command, what is plugged in |
| `plumora emoji`, `shortcuts`, `keyboard` | The emoji, the list of keys, the keyboard on the screen |
| `plumora screen-reader` | Starts the screen reader, or ends it |
| `plumora setting` | Lists all settings of the desktop with their values; `plumora setting <name> <value>` changes one, such as `old-lock yes` |
| `plumora extension list`, `install <folder or file>`, `on <name>`, `off <name>`, `remove <name>` | The extensions |
| `plumora fast <program>` | Starts a program on the fast graphics card |
| `plumora tiling` | The next way to arrange windows |
| `plumora rebirth` | Brings back the program closed last |
| `plumora wallpaper <picture>` | The wallpaper |
| `plumora louder`, `quieter`, `mute`, `brighter`, `darker` | Sound and brightness |
| `plumora play`, `pause`, `next`, `previous` | What a program plays; `play` also pauses |
| `plumora page` | A window that a script asks for ([how](https://github.com/thirawat27/plumora/blob/main/docs/desktop.md#questions-from-a-script)) |
| `plumora read-again` | Takes over what another program has written into the settings of the desktop |
| `plumora-lock` | Locks the screen, and comes back once nothing of the desktop can be seen |
