# What an AI can do on Undora OS

Last updated: 2026-12-26

Undora has a server for the [Model Context Protocol](https://modelcontextprotocol.io/) (MCP) built in.
Any AI program that can start a local MCP server can use it. The AI gets tools with a fixed meaning.
It can look at the system by itself, but **every change waits until a person allows it**.

## What it can do

### At once, without asking

These tools only read. They work with the rights of the user who started the AI program.

| Tool | What the AI gets | You could say |
|---|---|---|
| `system_info` | Version, kernel, processors, memory, disk, time zone and running time | "Is my disk nearly full?" |
| `failed_services` | The parts of the system that failed | "Is anything broken?" |
| `installed_packages` | The packages marked as installed on purpose | "What have I installed?" |
| `search_packages` | Up to 40 packages whose names match | "Find me a program for drawing" |
| `restore_points` | The states the system can go back to | "Can I go back to yesterday?" |
| `fix_layout` | Text typed with the wrong keyboard layout, repaired: `l;ylfu` becomes `สวัสดี` | "What did I mean to type?" |
| `request_status` | What became of a request | "Is it installed yet?" |

### Only after you allow it

| Tool | What happens after your yes |
|---|---|
| `request_install` | Installs 1 to 50 packages from the sources of `apt`. A restore point is made first |
| `request_remove` | Removes 1 to 50 packages. A restore point is made first |
| `request_create_restore_point` | Keeps the present state of the system |
| `request_restore` | Goes back to a restore point at the next start. Files in `/home` stay as they are |
| `request_set_timezone` | Changes the time zone |

### Not through this server

There is no tool to run a shell command, read or change your files, see the screen, use the keyboard or
the mouse, change passwords or accounts, or approve a request.

> [!IMPORTANT]
> This limits what goes through Undora's server. An AI program may have abilities of its own, such as a
> terminal or access to your files. Those run with your rights, and Undora does not limit them.
> Look at the settings of that program too.

## Turn it on

1. Turn on the service that takes requests. It is off at first:

   ```sh
   sudo undora ai on
   ```

2. Let a user ask for changes, then log out and in again:

   ```sh
   sudo adduser <name> undora-ai
   ```

3. Tell the AI program to start `undora ai serve`. Many programs use a file like this one:

   ```json
   {
     "mcpServers": {
       "undora": { "command": "undora", "args": ["ai", "serve"] }
     }
   }
   ```

The reading tools need only step 3.

## Decide on a request

![A window asks before the AI may change anything](screenshots/ai.png)

A window opens on the desktop of an administrator. It shows what the AI asks for, the reason it gives, and
the effect that Undora worked out by itself, such as every package that would be removed.
Allowing it needs the password. The same works in a terminal:

```sh
sudo undora ai requests     # what is waiting
sudo undora ai approve 1    # do it
sudo undora ai deny 1       # do not do it
```

- A request that nobody decides on is void after 10 minutes. At most 10 can wait.
- Each request is decided once. A denied request cannot be approved later.
- Requests and decisions are recorded: `journalctl -u undorad`.

## Turn it off

```sh
sudo undora ai off
```

No changes can be asked for after that. To stop the reading tools too, remove `undora` from the settings of
the AI program.

## What leaves the computer

Undora sends nothing to an AI company. The AI program does get the answers of the tools, and if its model runs
online, those answers go there. A model that runs on your own computer keeps them there.
