//! The checks an image has to pass, as listed in the design of stage 1.

use crate::image::Paths;
use crate::vm::Vm;
use std::time::{Duration, Instant};

type Check = fn(&Paths, &mut Option<Vm>) -> Result<(), String>;

/// Checks do not share a machine, so they run at the same time.
const CHECKS: [(&str, Check); 10] = [
    ("system", system),
    ("kernel", kernel),
    ("rollback", rollback),
    ("offline", offline),
    ("ai", ai),
    ("state", state),
    ("files", files),
    ("fallback", fallback),
    ("tools", tools),
    ("speed", speed),
];

const DOWNLOAD: Duration = Duration::from_secs(400);

pub fn run(paths: &Paths, name: &str) -> Result<(), String> {
    let selected: Vec<_> = CHECKS.iter().filter(|(check, _)| check.contains(name)).collect();
    if selected.is_empty() {
        let names: Vec<_> = CHECKS.iter().map(|(name, _)| *name).collect();
        return Err(format!("no check is named {name}; there are: {}", names.join(", ")));
    }
    let failed = std::thread::scope(|scope| {
        let threads: Vec<_> =
            selected.iter().map(|(name, check)| scope.spawn(move || report(paths, name, *check))).collect();
        threads.into_iter().map(|thread| thread.join().unwrap_or(false)).filter(|passed| !passed).count()
    });
    println!("{} passed, {failed} failed", selected.len() - failed);
    if failed == 0 { Ok(()) } else { Err("the image did not pass".to_string()) }
}

fn report(paths: &Paths, name: &str, check: Check) -> bool {
    let start = Instant::now();
    let mut vm = None;
    let result = check(paths, &mut vm);
    let seconds = start.elapsed().as_secs();
    match result {
        Ok(()) => println!("ok      {name} ({seconds} s)"),
        Err(error) => {
            let log = vm.as_ref().map_or("", |vm| vm.log.as_str());
            let from = log.char_indices().rev().nth(3000).map_or(0, |(index, _)| index);
            println!(
                "FAILED  {name} ({seconds} s): {error}\n--- end of the serial port\n{}\n---",
                &log[from..]
            );
            return false;
        }
    }
    true
}

fn start<'a>(paths: &Paths, vm: &'a mut Option<Vm>, network: bool) -> Result<&'a mut Vm, String> {
    let machine = vm.insert(Vm::start(paths, network)?);
    machine.log_in()?;
    if network {
        machine.load_packages()?;
    }
    Ok(machine)
}

fn expect(condition: bool, message: impl FnOnce() -> String) -> Result<(), String> {
    if condition { Ok(()) } else { Err(message()) }
}

/// Starting, services, network and apt.
fn system(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, true)?;
    if machine.run("systemctl is-system-running --wait").is_err() {
        return Err(format!("failed units:\n{}", machine.run("systemctl --failed --no-legend")?));
    }
    online(machine)?;
    machine.run_for("apt-get update", DOWNLOAD)?;
    let suites = machine.run("apt-get indextargets --format '$(RELEASE)' | sort -u")?;
    for suite in ["trixie", "trixie-security", "trixie-updates"] {
        expect(suites.lines().any(|line| line == suite), || format!("no {suite} in: {suites}"))?;
    }
    machine.run_for("DEBIAN_FRONTEND=noninteractive apt-get install -y hello", DOWNLOAD)?;
    machine.save_packages()?;
    let greeting = machine.run("hello")?;
    expect(greeting == "Hello, world!", || format!("hello printed: {greeting}"))?;
    machine.run("apt-get purge -y hello")?;
    expect(machine.run("command -v hello").is_err(), || "hello is still there".to_string())?;
    machine.run("test -z \"$(dpkg --audit)\"")?;
    vm.take().unwrap().power_off()
}

/// A newer kernel from apt starts, the old one can still be chosen, and removal cleans up.
fn kernel(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, true)?;
    let old = machine.run("uname -r")?;
    let new = install_other_kernel(machine)?;
    machine.reboot()?;
    expect_kernel(machine, &new)?;
    // The boot loader leaves the count of tries out of the name.
    machine.run(&format!("bootctl set-oneshot undora-{old}.conf"))?;
    machine.reboot()?;
    expect_kernel(machine, &old)?;
    machine
        .run_for(&format!("DEBIAN_FRONTEND=noninteractive apt-get purge -y linux-image-{new}"), DOWNLOAD)?;
    let left = machine.run(&format!("find /efi /boot -name '*{new}*'"))?;
    expect(left.is_empty(), || format!("left behind: {left}"))?;
    machine.reboot()?;
    expect_kernel(machine, &old)?;
    vm.take().unwrap().power_off()
}

/// A restore point brings the system back, with its kernel, and leaves the user's files alone.
/// First it is tried from the boot menu, then made permanent, and then that is undone.
fn rollback(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, true)?;
    let old = machine.run("uname -r")?;
    machine.run("undora restore-point create clean system")?;
    let size = machine.run("du -sm /efi/undora-restore | cut -f1")?;
    println!("        the kernel of a restore point takes {size} MB on the EFI partition");

    machine.run("echo mine > /home/letter")?;
    let new = install_other_kernel(machine)?;
    machine.run_for("DEBIAN_FRONTEND=noninteractive apt-get install -y hello", DOWNLOAD)?;
    let points = machine.run("undora restore-point list")?;
    expect(points.contains("apt-get install -y hello"), || format!("apt made no restore point:\n{points}"))?;
    let copies = machine.run("ls /efi/undora-restore")?;
    expect(copies.lines().count() == 1, || format!("the same kernel was copied more than once: {copies}"))?;
    machine.reboot()?;
    expect_kernel(machine, &new)?;
    let purge =
        format!("DEBIAN_FRONTEND=noninteractive apt-get purge -y linux-image-{old} linux-image-amd64");
    machine.run_for(&purge, DOWNLOAD)?;
    expect(machine.run(&format!("test -e /boot/vmlinuz-{old}")).is_err(), || {
        "the old kernel was not removed, so this check proves nothing".to_string()
    })?;

    machine.run("bootctl set-oneshot undora-restore-1.conf")?;
    machine.reboot()?;
    expect_root(machine, "/@snapshots/1/root")?;
    expect_clean(machine, &old)?;
    machine.run("undora restore-point restore 1")?;
    machine.reboot()?;
    expect_root(machine, "/@")?;
    expect_clean(machine, &old)?;

    let points = machine.run("undora restore-point list")?;
    let before = points
        .lines()
        .find(|line| line.contains("before going back"))
        .and_then(|line| line.split_whitespace().next())
        .ok_or_else(|| format!("the replaced system was not kept:\n{points}"))?
        .to_string();
    machine.run(&format!("undora restore-point restore {before}"))?;
    machine.reboot()?;
    expect_root(machine, "/@")?;
    expect_kernel(machine, &new)?;
    machine.run("hello")?;
    machine.run("undora restore-point delete 1")?;
    expect(machine.run("undora restore-point delete 1").is_err(), || "it was deleted twice".to_string())?;
    vm.take().unwrap().power_off()
}

/// The state that the rollback check starts from, apart from the file of the user.
fn expect_clean(machine: &mut Vm, kernel: &str) -> Result<(), String> {
    expect_kernel(machine, kernel)?;
    machine.run("modprobe dummy")?;
    expect(machine.run("command -v hello").is_err(), || "hello is still there".to_string())?;
    machine.run("test -z \"$(dpkg --audit)\"")?;
    let letter = machine.run("cat /home/letter")?;
    expect(letter == "mine", || format!("the user's file has: {letter}"))
}

fn expect_root(machine: &mut Vm, path: &str) -> Result<(), String> {
    let root = machine.run("findmnt -no FSROOT /")?;
    expect(root == path, || format!("the root is {root} instead of {path}"))
}

/// An AI can ask, only an administrator can decide, and what was decided happens.
fn ai(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, true)?;
    online(machine)?;
    machine.run_for("apt-get update", DOWNLOAD)?;
    machine.run("useradd -m friend; useradd -m stranger; usermod -aG undora-ai friend")?;
    let ask = |tool: &str, arguments: &str, user: &str| {
        format!(
            "echo '{{\"id\":1,\"method\":\"tools/call\",\"params\":{{\"name\":\"{tool}\",\"arguments\":{arguments}}}}}' \
             | su {user} -c 'undora ai serve'"
        )
    };
    let install = r#"{"packages":["hello"],"why":"to greet"}"#;
    let refused =
        |answer: String| expect(answer.contains("\"isError\":true"), || format!("not refused: {answer}"));

    let info = machine.run(&ask("system_info", "{}", "friend"))?;
    expect(info.contains("Undora OS") && !info.contains("cannot run") && !info.contains("unknown"), || {
        format!("system_info: {info}")
    })?;
    refused(machine.run(&ask("request_install", install, "friend"))?)?; // Off at first.
    machine.run("undora ai on")?;
    machine.run("until test -S /run/undora/ask.sock -a -S /run/undora/decide.sock; do sleep 0.1; done")?;
    refused(machine.run(&ask("request_install", install, "stranger"))?)?;
    refused(machine.run(&ask("request_install", r#"{"packages":["hello-"],"why":""}"#, "friend"))?)?;
    refused(machine.run(&ask(
        "request_install",
        r#"{"packages":["no-such-package"],"why":""}"#,
        "friend",
    ))?)?;

    let asked = machine.run(&ask("request_install", install, "friend"))?;
    expect(asked.contains("waiting for a person"), || asked.clone())?;
    let waiting = machine.run("undora ai requests")?;
    expect(waiting.contains("install hello") && waiting.contains("Why: to greet"), || waiting.clone())?;
    expect(machine.run("su friend -c 'undora ai approve 1'").is_err(), || {
        "someone without rights approved a request".to_string()
    })?;
    expect(machine.run("command -v hello").is_err(), || "installed without approval".to_string())?;
    machine.run_for("undora ai approve 1", DOWNLOAD)?;
    machine.run("su friend -c hello")?;
    let status = machine.run(&ask("request_status", r#"{"number":1}"#, "friend"))?;
    expect(status.contains("State: done"), || status.clone())?;
    let points = machine.run("undora restore-point list")?;
    expect(points.contains("hello"), || format!("no restore point: {points}"))?;

    machine.run(&ask("request_remove", install, "friend"))?;
    machine.run("undora ai deny 2")?;
    expect(machine.run("undora ai approve 2").is_err(), || "a denied request was approved".to_string())?;
    machine.run("hello")?;
    machine.run("undora ai off")?;
    refused(machine.run(&ask("request_install", install, "friend"))?)?;
    vm.take().unwrap().power_off()
}

/// What was written down on one computer comes back, and a file of the user is not lost.
fn state(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, true)?;
    online(machine)?;
    machine.run_for("apt-get update", DOWNLOAD)?;
    machine.run_for("DEBIAN_FRONTEND=noninteractive apt-get install -y hello", DOWNLOAD)?;
    machine
        .run("mkdir -p ~/.config/a; echo one > ~/.config/a/b; mkdir -p ~/.ssh; echo key > ~/.ssh/config")?;
    machine.run("undora state export /tmp/state ~/.config/a/b")?;
    let file = machine.run("cat /tmp/state/undora.toml")?;
    expect(file.contains("install = [\"hello\"]") && file.contains("Asia/Bangkok"), || file.clone())?;
    expect(machine.run("undora state export /tmp/state ~/.ssh/config").is_err(), || {
        "a file of SSH was exported".to_string()
    })?;
    let diff = machine.run("undora state diff /tmp/state")?;
    expect(diff == "this computer has everything", || diff.clone())?;

    machine.run("apt-get purge -y hello; timedatectl set-timezone UTC; echo two > ~/.config/a/b")?;
    expect(machine.run("echo n | undora state apply /tmp/state").is_err(), || {
        "no was taken as yes".to_string()
    })?;
    expect(machine.run("command -v hello").is_err(), || "changed without a yes".to_string())?;
    machine.run_for("undora state apply /tmp/state --yes", DOWNLOAD)?;
    machine.run("hello")?;
    let zone = machine.run("timedatectl show -P Timezone")?;
    expect(zone == "Asia/Bangkok", || format!("the time zone is {zone}"))?;
    let contents = machine.run("cat ~/.config/a/b ~/.local/state/undora/replaced/*/.config/a/b")?;
    expect(contents == "one\ntwo", || format!("the file and its copy have: {contents}"))?;
    let again = machine.run("undora state apply /tmp/state --yes")?;
    expect(again == "this computer has everything", || again.clone())?;
    vm.take().unwrap().power_off()
}

/// Earlier versions of files are kept, come back under a new name, and never replace a file.
fn files(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, false)?;
    machine.run("systemctl is-active undora-files.timer")?;
    let options = machine.run("findmnt -no OPTIONS /.snapshots")?;
    expect(options.contains("nosuid") && options.contains("nodev"), || options.clone())?;
    machine.run(
        "mkdir -m 700 /home/user/a; echo one > '/home/user/a/my letter.txt'; chown -R user:user /home/user/a",
    )?;
    let keep = "undora files keep";
    let kept = machine.run(keep)?;
    expect(kept.starts_with("kept "), || kept.clone())?;
    let first = kept.trim_start_matches("kept ").to_string();
    machine.run("sleep 1; echo two > '/home/user/a/my letter.txt'")?;
    let kept = machine.run(keep)?;
    expect(kept.starts_with("kept "), || format!("the change was not seen: {kept}"))?;
    let user = |command: &str| format!("su user -c \"{command}\"");
    let restore = user(&format!("undora files restore '/home/user/a/my letter.txt' {first}"));
    let back = machine.run(&restore)?;
    expect(back.starts_with("/home/user/a/my letter (") && back.ends_with(").txt"), || back.clone())?;
    let again = machine.run(&restore)?;
    expect(again != back, || "the second one has replaced the first one".to_string())?;
    let contents = machine.run(&format!("cat '/home/user/a/my letter.txt' '{back}' '{again}'"))?;
    expect(contents == "two\none\none", || format!("the files have: {contents}"))?;
    let owner = machine.run(&format!("stat -c %U '{back}'"))?;
    expect(owner == "user", || format!("the file belongs to {owner}"))?;
    // A stranger may not read there either.
    machine.run("useradd -m stranger")?;
    let folder = format!("/.snapshots/home/{first}/user/a");
    machine.run(&user(&format!("ls {folder}")))?;
    expect(machine.run(&format!("su stranger -c 'ls {folder}'")).is_err(), || {
        "a stranger reads the files of a person".to_string()
    })?;
    expect(machine.run(&format!("touch /.snapshots/home/{first}/x")).is_err(), || {
        "an earlier version can be changed".to_string()
    })?;
    machine.run("rm -r /home/user/a")?;
    let back = machine.run(&restore)?;
    machine.run(&format!("test \"$(cat '{back}')\" = one"))?;
    machine.run("undora files off")?;
    expect(machine.run("systemctl is-active undora-files.timer").is_err(), || "it still runs".to_string())?;
    machine.run("undora files on; undora files list")?;
    vm.take().unwrap().power_off()
}

/// An update that does not start ends in the restore point from before it, without a person. A
/// good one keeps the newest system.
fn fallback(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, true)?;
    online(machine)?;
    machine.run_for("apt-get update", DOWNLOAD)?;
    machine.run_for("DEBIAN_FRONTEND=noninteractive apt-get install -y hello", DOWNLOAD)?;
    let entries = "ls /efi/loader/entries";
    let counted = machine.run(entries)?;
    expect(counted.contains("+2.conf"), || format!("nothing is counted: {counted}"))?;
    machine.reboot()?;
    machine.run("systemctl is-system-running --wait")?;
    let good = machine.run(entries)?;
    expect(!good.contains("+2") && !good.contains("+1"), || format!("a good start was not seen: {good}"))?;
    machine.run("hello")?;

    machine.run("undora restore-point create before a bad update && undora restore-point after-apt")?;
    // As bad as it can be: the first program of the system is gone.
    machine.run("mv /usr/lib/systemd/systemd /usr/lib/systemd/gone")?;
    machine.reboot_for(Duration::from_secs(280))?;
    let root = machine.run("findmnt -no FSROOT /")?;
    expect(root.starts_with("/@snapshots/"), || format!("the root is {root}"))?;
    machine.run("test -x /usr/lib/systemd/systemd; hello")?;
    let note = machine.run("cat /run/undora-fallback")?;
    let number = note.lines().next().unwrap_or_default().to_string();
    expect(note.contains("a bad update"), || format!("the note says: {note}"))?;
    machine.run(&format!("undora restore-point restore {number}"))?;
    machine.reboot()?;
    expect_root(machine, "/@")?;
    expect(machine.run("test -e /run/undora-fallback").is_err(), || "it still says so".to_string())?;

    // One that starts, but ends in the emergency mode.
    machine.run("undora restore-point create before a bad disk && undora restore-point after-apt")?;
    machine.run("echo 'LABEL=gone /gone ext4 x-systemd.device-timeout=3 0 0' >> /etc/fstab")?;
    machine.reboot_for(Duration::from_secs(280))?;
    let note = machine.run("cat /run/undora-fallback")?;
    expect(note.contains("a bad disk"), || format!("the note says: {note}"))?;
    // And systemd itself ends.
    machine.crash()?;
    vm.take().unwrap().power_off()
}

/// The tools of the desktop, in the session of the person. What needs a hand on the mouse is
/// looked at in pictures.
fn tools(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, false)?;
    machine.run("systemctl is-system-running --wait")?;
    machine.run("until pgrep -x undora-desktop; do sleep 0.2; done; sleep 2")?;
    let user = |command: &str| {
        format!(
            "runuser -u user -- env HOME=/home/user XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-0 \
             DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus LANG=th_TH.UTF-8 sh -c '{command}'"
        )
    };
    for program in ["mako", "swayidle", "wl-paste"] {
        machine.run(&format!("pgrep -x {program}"))?;
    }
    // On a new computer nothing was copied yet, which is no failure.
    machine.run(&user("! test -e ~/.cache/cliphist/db && undora clipboard"))?;
    machine.run(&user("undora picture all; sleep 1; ls ~/*/*.png"))?;
    let kinds = machine.run(&user("wl-paste --list-types"))?;
    expect(kinds.contains("image/png"), || format!("the picture was not copied: {kinds}"))?;
    machine.run(&user(
        "printf first | wl-copy; sleep 0.5; printf second | wl-copy; sleep 0.5; cliphist list | grep first",
    ))?;
    // What a password manager marks as secret is not kept.
    machine.run(&user("printf secret | wl-copy --type x-kde-passwordManagerHint; sleep 0.5"))?;
    let kept = machine.run(&user("cliphist list"))?;
    expect(kept.contains("second") && !kept.contains("secret"), || format!("the clipboard kept: {kept}"))?;

    // Thai and English in one line, which Tesseract alone mixes up.
    machine.run("printf '<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"900\" height=\"120\"><rect width=\"900\" height=\"120\" fill=\"white\"/><text x=\"20\" y=\"75\" font-size=\"36\" font-family=\"Noto Sans Thai, Noto Sans\">สวัสดี Undora เปิดไฟล์ report.pdf</text></svg>' | rsvg-convert > /tmp/a.png")?;
    let read = machine.run("LANG=th_TH.UTF-8 undora copy-text /tmp/a.png")?;
    expect(read == "สวัสดี Undora เปิดไฟล์ report.pdf", || {
        format!("read: {read}")
    })?;
    let languages = machine.run("tesseract --list-langs | wc -l")?;
    expect(languages.parse::<u32>().is_ok_and(|count| count >= 15), || format!("{languages} languages"))?;

    // A phone gets the file once.
    machine.run("echo hello > /home/user/a.txt; chown user /home/user/a.txt")?;
    machine.run("ip link add dummy0 type dummy; ip addr add 10.9.8.7/24 dev dummy0; ip link set dummy0 up; ip route add default dev dummy0")?;
    machine.run("cd /home/user; runuser -u user -- env HOME=/home/user LANG=en_US.UTF-8 undora send a.txt > /tmp/send 2>&1 & until grep -o 'http://[^ ]*' /tmp/send > /tmp/address; do sleep 0.2; done")?;
    let page = "http() { exec 3<>/dev/tcp/10.9.8.7/$1; printf 'GET %s HTTP/1.0\\r\\n\\r\\n' $2 >&3; cat <&3; }; a=$(cat /tmp/address); port=${a##*:}; port=${port%%/*}; path=/${a##*/}";
    let got = machine.run(&format!(
        "bash -c \"{}\"",
        format!("{page}; http $port $path/file").replace('$', "\\$").replace('"', "\\\"")
    ))?;
    expect(got.ends_with("hello"), || format!("the phone got: {got}"))?;
    machine.run("sleep 2; ! pgrep -f 'undora send'")?;

    let health = machine.run("LANG=en_US.UTF-8 undora doctor")?;
    println!("        doctor: {}", health.replace('\n', " / "));
    machine.run("systemctl start undora-files.service; systemd-run --unit=bad false; sleep 0.5")?;
    let health = machine.run("LANG=en_US.UTF-8 undora doctor")?;
    expect(health.contains("bad.service"), || format!("a stopped service was not seen: {health}"))?;
    expect(machine.run("undora add bash").is_err(), || "it installs what is not on the list".to_string())?;
    // As the file manager sees it, and as xdg-open does.
    machine.run("printf MZ > /tmp/a.exe")?;
    let kind =
        machine.run("gio info -a standard::content-type /tmp/a.exe | sed -n 's/.*content-type: //p'")?;
    let kind = machine.run(&user(&format!("xdg-mime query default {kind}")))?;
    expect(kind == "undora-windows-program.desktop", || format!("{kind} opens programs for Windows"))?;
    let picture = machine.run(&user("xdg-mime query filetype /tmp/a.png"))?;
    expect(picture == "image/png", || format!("xdg-open takes a picture for {picture}"))?;
    vm.take().unwrap().power_off()
}

/// What a person feels: how long the start takes, and what is left for their programs.
fn speed(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, false)?;
    machine.run(
        "systemctl is-system-running --wait; until pgrep -x undora-desktop; do sleep 0.2; done; sleep 8",
    )?;
    let time = machine.run("systemd-analyze | head -1")?;
    let kilobytes = |machine: &mut Vm, command: &str| -> Result<u64, String> {
        let text = machine.run(command)?;
        text.parse::<u64>().map_err(|_| format!("{command} said: {text}"))
    };
    let desktop = kilobytes(
        machine,
        // What only this program has and Linux cannot take back; pages of files on the disk it can.
        "awk '/^Private_Dirty:/ {print $2}' /proc/$(pgrep -x undora-desktop)/smaps_rollup",
    )?;
    let used = kilobytes(machine, "awk '/^MemTotal/ {t=$2} /^MemAvailable/ {print t-$2}' /proc/meminfo")?;
    println!("        {time}\n        desktop {} MB, everything {} MB", desktop / 1024, used / 1024);
    machine
        .run("systemctl is-active systemd-oomd fstrim.timer; swapon --show=NAME --noheadings | grep zram")?;
    expect(desktop < 100 * 1024, || format!("the desktop takes {} MB", desktop / 1024))?;
    expect(used < 700 * 1024, || format!("{} MB are in use without any program", used / 1024))?;
    vm.take().unwrap().power_off()
}

/// Without a network the system starts all the same, and also after a power failure.
fn offline(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, false)?;
    if machine.run("systemctl is-system-running --wait").is_err() {
        return Err(format!("failed units:\n{}", machine.run("systemctl --failed --no-legend")?));
    }
    let zone = machine.run("date +%z")?;
    expect(zone == "+0700", || format!("the clock is at {zone} instead of Thai time"))?;
    // Pictures of programs that were cut off by a power failure are drawn again.
    let empty = "find /home/user/.cache/undora/icons -size 0 | wc -l";
    machine.run("until ls /home/user/.cache/undora/icons/*.png; do sleep 0.2; done; sleep 5; systemctl stop undora-session")?;
    machine.run("truncate -s 0 /home/user/.cache/undora/icons/*.png")?;
    let before = machine.run(empty)?;
    machine
        .run("systemctl start undora-session; until pgrep -x undora-desktop; do sleep 0.2; done; sleep 8")?;
    let after = machine.run(empty)?;
    expect(before != "0" && after == "0", || format!("{after} of {before} empty pictures are left"))?;
    vm.take().unwrap().power_off()
}

fn online(machine: &mut Vm) -> Result<(), String> {
    machine.run("nm-online -q -t 45")?;
    machine.run("getent hosts deb.debian.org").map(|_| ())
}

fn expect_kernel(machine: &mut Vm, version: &str) -> Result<(), String> {
    let running = machine.run("uname -r")?;
    expect(running == version, || format!("kernel {running} runs instead of {version}"))
}

/// Installs a kernel of another version and returns that version.
fn install_other_kernel(machine: &mut Vm) -> Result<String, String> {
    online(machine)?;
    machine.run_for("apt-get update", DOWNLOAD)?;
    let package = machine.run(
        "apt-cache depends linux-image-amd64=$(apt-cache madison linux-image-amd64 | grep backports | head -1 | cut -d'|' -f2 | tr -d ' ') | sed -n 's/.*Depends: \\(linux-image-\\)/\\1/p' | head -1",
    )?;
    let version = package
        .strip_prefix("linux-image-")
        .ok_or_else(|| format!("no kernel in trixie-backports: {package}"))?
        .to_string();
    machine.run_for(
        &format!("DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends -t trixie-backports {package}"),
        DOWNLOAD,
    )?;
    machine.save_packages()?;
    Ok(version)
}
