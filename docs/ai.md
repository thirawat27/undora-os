# What an AI can do on Undora OS

Last updated: 2026-12-27

Undora has a server for the [Model Context Protocol](https://modelcontextprotocol.io/) (MCP) built in.
Any AI program that can start a local MCP server can use it. The AI gets tools with a fixed meaning.
It can look at the system by itself, but **every change waits until a person allows it**, unless you raise the
level yourself for some hours.

## What it can do

### Look at the system, without asking

These tools only read. They work with the rights of the user who started the AI program.

| Tool | What the AI gets |
|---|---|
| `system_info`, `health`, `failed_services` | The state of the computer, what is wrong with it, and what helps |
| `processes`, `disks`, `network`, `power_status` | Programs that work the most (their names only), disks, connections, battery |
| `services`, `service_status` | The services that run, and one of them more closely |
| `updates`, `search_packages`, `package_info`, `installed_packages` | Programs that are there, can be had, or have an update |
| `security`, `firewall` | What protects the computer, and the open ports |
| `diary`, `restore_points`, `file_versions` | What has changed, the states the system can go back to, and earlier versions of your files |
| `languages` | All languages that the system can have |
| `fix_layout` | Text typed with the wrong keyboard layout, repaired: `l;ylfu` becomes `สวัสดี` |
| `list_apps`, `list_app_actions`, `list_screens`, `list_sound_devices`, `list_settings` | The programs and what they can do from their icon, screens, speakers and microphones, and every setting of the desktop with its value |
| `request_status` | What became of a request |
| `notify` | Nothing: it shows you a message |

### Use the desktop

At the lowest level a window asks before each of these. A helper does them by itself.

| Tool | What it does |
|---|---|
| `open_app`, `app_action` | Opens a program, or does something from its icon, such as a private window |
| `media` | Plays, pauses or changes what a program plays |
| `list_windows`, `show_window`, `hide_window`, `close_window`, `size_window`, `arrange_windows`, `go_to_workspace` | Windows and workspaces |
| `set_volume`, `set_silent`, `choose_sound_device` | Sound |
| `set_brightness`, `set_dark_look`, `set_wallpaper` | Screen and look |
| `change_setting` | Any setting that `list_settings` shows: colors, bar, clock, windows, mouse, keyboard, messages, night light and more |
| `list_wifi`, `set_wifi`, `connect_network` | Networks that the computer knows already. You enter the password of a new one yourself |
| `list_bluetooth`, `set_bluetooth`, `connect_bluetooth` | Devices that you have paired |
| `set_power_mode`, `lock_screen` | Energy, and the lock |
| `find_files`, `open_folder`, `create_folder`, `back_up_now` | Files by name, and a backup to the disk you chose |
| `start_timer`, `copy_text`, `take_screenshot` | A timer, the clipboard, and a picture that is saved for you. The AI does not see it |
| `read_log` | The last lines of the journal |

### Work on a task

For work with several steps, an AI shows you a goal, its steps, and the folder it needs. You say yes once. Until the
task ends it uses the desktop without more questions, also at the lowest level. A helper begins a task without a folder
by itself; for a folder it asks at every level.

| Tool | What it does |
|---|---|
| `begin_task`, `end_task` | Asks for the yes, for 30 minutes unless it asks for more, 120 at most; a message tells you when it has finished |
| `task_step`, `task_status` | Shows on the bar what it does now, and tells the AI if you have stopped it |
| `list_files`, `read_file`, `write_file`, `edit_file`, `copy_file` | Texts and files in the folder of the task, and nowhere else. The version before a change goes to the trash. A copy that takes longer than 45 seconds goes on, and the AI is told so |
| `wait_for` | Waits for a window, a file, the end of a program or the network, without work for the processor |

- The bar shows the step and how far it is; a click shows all steps, and **Stop**. You can go on with your own work.
- In the folder of the task the AI can also move and trash files without another question. Opening one always asks: a page
  can go online, and a program can run.
- What it reads is known to the AI program, and to its company if the model runs online. The question says so.
- A task without a folder reads no files. The home folder itself and hidden files cannot be a folder of a task.
- If the AI program ends, its task ends too. One task goes on at a time.

### Always ask

A window asks before each of these at every level, because they cannot be undone by a click or can send something out.
The one exception is `move_file` and `trash_file` in the folder of a task.

| Tool | What it does |
|---|---|
| `open_link`, `open_file`, `open_with` | Opens a web page or a file |
| `move_file`, `trash_file` | Moves, renames or trashes one file of your home folder. It never replaces another file, and hidden files cannot be used |
| `end_program` | Ends a program that no longer answers |
| `power` | Sleep, restart, turn off |

### Change the system

These become a request. An administrator allows it with the password, or the level "Automatic" does.

| Tool | What happens after the yes | Automatic |
|---|---|---|
| `request_install`, `request_update` | Installs packages or all updates, after a restore point | By itself, if nothing is removed by it |
| `request_repair_packages` | Finishes an interrupted installation, after a restore point | By itself, if nothing is removed by it |
| `request_refresh_packages` | Loads the new lists of packages | By itself |
| `request_remove`, `request_clean_up` | Removes packages, after a restore point | Asks |
| `request_create_restore_point` | Keeps the present state of the system | By itself |
| `request_restore`, `request_delete_restore_point` | Goes back at the next start, or makes room | Asks |
| `request_service` | Starts, stops or restarts a service, or changes whether it starts with the computer | Only restarts one that failed |
| `request_firewall`, `request_port` | The firewall and its ports | Only what protects more |
| `request_set_hostname`, `request_set_timezone`, `request_add_language` | The name, the time zone, one more language | By itself |
| `request_set_network_time` | Whether the network sets the clock | Only turns it on |

### Not through this server

There is no tool to run a shell command, read or write what is in a file outside the folder of a task, use hidden files,
see the screen, use the keyboard or the mouse, change passwords or accounts, approve a request, or raise the level.

## How much it may do by itself

| Level | Use the desktop | Change the system |
|---|---|---|
| **Ask first**, the usual one | Asks | Asks |
| **Helper** | By itself | Asks |
| **Automatic** | By itself | As in the table above |

- Only an administrator can raise the level, with the password. It counts for the AI of everybody who may ask, not only
  for that of the administrator. It falls back by itself after 8 hours, or after
  the time you set in the terminal, 24 hours at most.
- While the level is raised or a task goes on, "AI" stands on the bar. A click opens its settings.
- **Stop** ends the task, sets the level back and denies what waits. It needs no password. A change of the system that has
  begun goes on to its end, because half of an installation is worse than a whole one.
- What it does on the desktop is written into `~/.local/state/undora/ai.log`, changes of packages into the
  [diary](tools.md), and every request into the journal: `journalctl -u undorad`.

> [!IMPORTANT]
> This limits what goes through Undora's server. An AI program may have abilities of its own, such as a
> terminal or access to your files. Those run with your rights, and Undora does not limit them.
> Look at the settings of that program too.

## Connect an AI program

Undora brings no AI of its own. Any program that can start a local MCP server works.

1. Open "AI programs" in the settings, and turn on "Let AI programs control this computer". It is off at first.
2. Press "Copy the connection", and paste it into the MCP settings of the AI program:

   ```json
   {
     "mcpServers": {
       "undora": { "command": "undora", "args": ["ai", "serve"] }
     }
   }
   ```

3. Choose there how much it may do by itself, if asking every time is too much.

In a terminal, `sudo undora ai on` does the same as the first step. Another user of this computer can ask for changes after
`sudo adduser <name> undora-ai`. Without the first step only the tools that never ask work, except
`request_status`.

## Decide on a request

![A window asks before the AI may change anything](screenshots/ai.png)

A window opens on the desktop of an administrator. It shows what the AI asks for, the reason it gives, and
the effect that Undora worked out by itself, such as every package that would be removed.
Allowing it needs the password. The same works in a terminal, and the window goes away when the request has
been answered there:

```sh
sudo undora ai requests     # what is waiting
sudo undora ai approve 1    # do it
sudo undora ai deny 1       # do not do it
```

- A request that nobody decides on is void after 10 minutes. At most 10 can wait.
- Each request is decided once. A denied request cannot be approved later, and the window does not ask about it again.
- While other packages are being changed, a new request waits up to 30 seconds for that to end. After that the AI is told
  to ask again.
- Undora works the effect out again just before it begins. If other packages would change now, nothing happens, and the AI
  has to ask again.
- Requests and decisions are recorded: `journalctl -u undorad`.

## Turn it off

```sh
sudo undora ai off
```

No changes can be asked for after that. If one is being made, the command waits until it is done.
To stop the reading tools too, remove `undora` from the settings of the AI program.

## What leaves the computer

Undora sends nothing to an AI company. The AI program does get the answers of the tools, and if its model runs
online, those answers go there. A model that runs on your own computer keeps them there.
