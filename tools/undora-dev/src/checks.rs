//! The checks an image has to pass.

use crate::image::Paths;
use crate::linux::{self, quote};
use crate::vm::Vm;
use std::time::{Duration, Instant};

type Check = fn(&Paths, &mut Option<Vm>) -> Result<(), String>;

/// Checks do not share a machine, so they run at the same time.
const CHECKS: [(&str, Check); 30] = [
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
    ("wifi", wifi),
    ("non-free", non_free),
    ("backup", backup),
    ("windows", windows),
    ("guest", guest),
    ("people", people),
    ("languages", languages),
    ("icons", icons),
    ("desktop", desktop),
    ("trial", trial),
    ("security", security),
    ("lock", lock),
    ("reader", reader),
    ("messages", messages),
    ("tray", tray),
    ("extensions", extensions),
    ("devices", devices),
    ("power", power),
    ("updates", updates),
    ("accidents", accidents),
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
    // The new one starts by itself, and the spare one is beside it.
    let main = machine.run("uname -r")?;
    let old = only_spare_kernel(machine, paths.arch.debian)?;
    expect(main != old, || format!("{main} is the only kernel"))?;
    let new = install_other_kernel(machine, paths.arch.debian)?;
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
    let old = only_spare_kernel(machine, paths.arch.debian)?;
    machine.run("undora restore-point create clean system")?;
    let size = machine.run("du -sm /efi/undora-restore | cut -f1")?;
    println!("        the kernel of a restore point takes {size} MB on the EFI partition");

    machine.run("echo mine > /home/letter")?;
    let new = install_other_kernel(machine, paths.arch.debian)?;
    machine.run_for("DEBIAN_FRONTEND=noninteractive apt-get install -y hello", DOWNLOAD)?;
    let points = machine.run("undora restore-point list")?;
    expect(points.contains("apt-get install -y hello"), || format!("apt made no restore point:\n{points}"))?;
    let copies = machine.run("ls /efi/undora-restore")?;
    expect(copies.lines().count() == 1, || format!("the same kernel was copied more than once: {copies}"))?;
    machine.reboot()?;
    expect_kernel(machine, &new)?;
    let purge = format!(
        "DEBIAN_FRONTEND=noninteractive apt-get purge -y linux-image-{old} linux-image-{}",
        paths.arch.debian
    );
    machine.run_for(&purge, DOWNLOAD)?;
    expect(machine.run(&format!("test -e /boot/vmlinuz-{old}")).is_err(), || {
        "the old kernel was not removed, so this check proves nothing".to_string()
    })?;

    machine.run("bootctl set-oneshot undora-restore-1.conf")?;
    machine.reboot()?;
    expect_root(machine, "/@snapshots/1/root")?;
    expect_clean(machine, &old)?;
    // Going back that fails changes nothing.
    machine.run(
        "echo here > /still; mv /etc/kernel/cmdline /etc/kernel/away; echo quiet > /etc/kernel/cmdline",
    )?;
    let count = "undora restore-point list | wc -l";
    let points = machine.run(count)?;
    expect(machine.run("undora restore-point restore 1").is_err(), || {
        "it went back without a root".to_string()
    })?;
    machine
        .run("mv /etc/kernel/away /etc/kernel/cmdline; mount --mkdir -o subvolid=5 LABEL=undora /run/top")?;
    machine.run("test -d /run/top/@/usr && test ! -e /run/top/@new && umount /run/top")?;
    expect(machine.run(count)? == points, || "a restore point was left behind".to_string())?;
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
    levels(machine, &ask, &refused)?;
    machine.run("undora ai off")?;
    refused(machine.run(&ask("request_install", install, "friend"))?)?;
    vm.take().unwrap().power_off()
}

/// The levels: what an AI may do by itself, what still needs a yes, and how all of it ends.
fn levels(
    machine: &mut Vm,
    ask: &dyn Fn(&str, &str, &str) -> String,
    refused: &dyn Fn(String) -> Result<(), String>,
) -> Result<(), String> {
    let small = r#"{"packages":["sl"],"why":"for fun"}"#;
    for command in
        ["su friend -c 'undora ai level automatic'", "undora ai level all", "undora ai level helper 25"]
    {
        expect(machine.run(command).is_err(), || format!("this was done: {command}"))?;
    }
    let level = |machine: &mut Vm, name: &str| {
        let said = machine.run("cat /run/undora/level.json")?;
        expect(said.contains(&format!("\"{name}\"")), || format!("the level is {said}, not {name}"))
    };
    level(machine, "ask")?;
    // A helper moves windows, and still asks before it installs.
    machine.run("undora ai level helper")?;
    level(machine, "helper")?;
    let asked = machine.run(&ask("request_install", small, "friend"))?;
    expect(asked.contains("waiting for a person"), || asked.clone())?;
    machine.run("undora ai deny 3")?;

    machine.run("undora ai level automatic 1")?;
    refused(machine.run(&ask("request_install", small, "stranger"))?)?;
    machine.run(&ask("request_install", small, "friend"))?;
    machine.run_for("timeout 300 sh -c 'until test -x /usr/games/sl; do sleep 1; done'", DOWNLOAD)?;
    machine.run("undora restore-point list | grep -w sl")?;
    // What takes something away always asks. The program is there before apt is done with it, and
    // the request waits for that.
    let asked = machine.run(&ask("request_remove", small, "friend"))?;
    expect(asked.contains("waiting for a person"), || asked.clone())?;
    machine.run("test -x /usr/games/sl")?;

    // The same for what protects the computer, and for services that work.
    for (tool, arguments) in [
        ("request_firewall", r#"{"on":false,"why":""}"#),
        ("request_port", r#"{"port":"2222/tcp","open":true,"why":""}"#),
        ("request_service", r#"{"service":"systemd-timesyncd","way":"stop","why":""}"#),
    ] {
        let asked = machine.run(&ask(tool, arguments, "friend"))?;
        expect(asked.contains("waiting for a person"), || format!("{tool}: {asked}"))?;
    }
    machine.run("systemctl is-active systemd-timesyncd && nft list ruleset | grep -q 'policy drop'")?;
    refused(machine.run(&ask(
        "request_service",
        r#"{"service":"undorad","way":"stop","why":""}"#,
        "friend",
    ))?)?;
    machine.run("undora ai approve 6; undora ai approve 7; undora ai approve 8")?;
    machine.run("! systemctl is-active systemd-timesyncd && ! nft list ruleset | grep -q 'policy drop'")?;
    machine.run(&ask("request_firewall", r#"{"on":true,"why":""}"#, "friend"))?;
    machine.run(&ask("request_set_hostname", r#"{"hostname":"phoenix","why":""}"#, "friend"))?;
    machine.run("timeout 30 sh -c 'until nft list ruleset | grep -q 2222 && test $(uname -n) = phoenix; do sleep 0.5; done'")?;

    // The stop works at once, for the one it works for too, and the time runs out by itself.
    machine.run("su friend -c 'undora ai stop'")?;
    level(machine, "ask")?;
    expect(machine.run("undora ai approve 5").is_err(), || "a stopped request was approved".to_string())?;
    machine.run("undora ai level automatic 1; timedatectl set-ntp false; date -s '+2 hours'")?;
    let asked = machine.run(&ask("request_install", r#"{"packages":["cowsay"],"why":""}"#, "friend"))?;
    expect(asked.contains("waiting for a person"), || format!("after its time: {asked}"))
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

    // A new computer has no lists of packages.
    machine.run("apt-get purge -y hello; rm -rf /var/lib/apt/lists/*; timedatectl set-timezone UTC; echo two > ~/.config/a/b")?;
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

    // A program that came from elsewhere does not keep the rest away.
    machine.run("apt-get purge -y hello; timedatectl set-timezone UTC; sed -i 's/\"hello\"/\"from-elsewhere\", \"hello\"/' /tmp/state/undora.toml")?;
    let error =
        machine.run_for("undora state apply /tmp/state --yes 2>&1", DOWNLOAD).err().unwrap_or_default();
    expect(error.contains("from-elsewhere"), || format!("it is not said what is missing: {error}"))?;
    machine.run("hello && test \"$(timedatectl show -P Timezone)\" = Asia/Bangkok")?;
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
    // A swap file lets nobody make another copy. That is no reason to delete the old ones.
    machine.run(
        "for one in 1 2 3 4 5 6; do echo $one > /home/user/a/more; sync; undora files keep; sleep 1; done",
    )?;
    let count = "ls /.snapshots/home | wc -l";
    let before = machine.run(count)?;
    machine.run("btrfs filesystem mkswapfile --size 16m /home/swap && swapon /home/swap && echo new > /home/user/a/more && sync")?;
    expect(machine.run(keep).is_err(), || "a copy with a swap file".to_string())?;
    let after = machine.run(&format!("swapoff /home/swap; rm /home/swap; {count}"))?;
    expect(before == after, || format!("there were {before} copies, now {after}"))?;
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
    // The spare kernel has not started, so nobody knows about that one yet.
    let good = machine.run(&format!("{entries} | grep -F \"$(uname -r)\""))?;
    expect(!good.contains("+2") && !good.contains("+1"), || format!("a good start was not seen: {good}"))?;
    machine.run("hello")?;

    machine.run("undora restore-point create before a bad update && undora restore-point after-apt")?;
    // As bad as it can be: the first program of the system is gone.
    machine.run("mv /usr/lib/systemd/systemd /usr/lib/systemd/gone")?;
    // Another change before the computer starts again: the point from before it is just as bad.
    machine.run("undora restore-point before-apt && undora restore-point after-apt")?;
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
    machine.run("until pgrep -x plumora; do sleep 0.2; done; sleep 2")?;
    for program in ["swayidle", "wl-paste"] {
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

    // A program in the closed room sees neither the files of the person nor the network.
    machine.run(&user(
        "cd; echo hidden > ~/hidden; test $(undora contain echo inside) = inside && ! undora contain cat ~/hidden",
    ))?;
    let cards = machine.run(&user("undora contain ls /sys/class/net; undora contain cat /proc/net/dev"))?;
    expect(!cards.contains("eth") && !cards.contains("enp"), || format!("the room has a network: {cards}"))?;

    // The disk is read once, and not again before a month is over.
    machine.run("undora scrub due && systemctl start undora-scrub.service && ! undora scrub due")?;
    let health = machine.run(&user("LANG=en_US.UTF-8 undora doctor"))?;
    expect(health.contains("no damage found"), || format!("the health says: {health}"))?;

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

/// Two radios that exist only in the kernel: one makes a network, the other joins it.
fn wifi(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, false)?;
    machine
        .run("modprobe mac80211_hwsim radios=2; until test -d /sys/class/net/wlan1; do sleep 0.2; done")?;
    machine.run("until nmcli -g GENERAL.STATE device show wlan1 | grep -q '^30'; do sleep 0.5; done")?;
    let network = |device: &str, name: &str, address: &str, more: &str| {
        format!(
            "nmcli connection add type wifi ifname {device} con-name {name} autoconnect no ssid Undora \
             ipv4.method manual ipv4.addresses {address}/24 ipv6.method disabled wifi-sec.key-mgmt wpa-psk \
             wifi-sec.psk 'sawasdee' {more}"
        )
    };
    machine.run(&network("wlan0", "place", "10.8.7.1", "802-11-wireless.mode ap 802-11-wireless.band bg"))?;
    machine.run("nmcli connection up place")?;
    let seen = machine.run(
        "for i in 1 2 3 4 5 6 7 8; do nmcli device wifi rescan ifname wlan1 || true; sleep 2; \
         nmcli -g SSID device wifi list ifname wlan1 | grep -x Undora && break; done",
    )?;
    expect(seen.contains("Undora"), || format!("the network was not found: {seen}"))?;
    machine.run(&network("wlan1", "guest", "10.8.7.2", ""))?;
    machine.run("nmcli connection up guest")?;
    let state = machine.run("nmcli -g GENERAL.STATE device show wlan1")?;
    expect(state.starts_with("100"), || format!("the state is {state}"))?;
    // This computer gives its connection to others, as the button in the panel does: whoever joins gets an
    // address, through the firewall.
    machine.run("nmcli connection down guest; nmcli connection down place; undora firewall on")?;
    machine.run(
        "nmcli connection add type wifi ifname wlan0 con-name shared autoconnect no ssid Shared ipv4.method shared \
         ipv6.method ignore wifi-sec.key-mgmt wpa-psk wifi-sec.psk 'sawasdee' 802-11-wireless.mode ap && \
         nmcli connection up shared && \
         nmcli connection add type wifi ifname wlan1 con-name joined autoconnect no ssid Shared \
         wifi-sec.key-mgmt wpa-psk wifi-sec.psk 'sawasdee' && \
         for i in 1 2 3 4 5 6; do nmcli device wifi rescan ifname wlan1 || true; sleep 2; \
         nmcli connection up joined && break; done",
    )?;
    let address = machine.run("nmcli -g IP4.ADDRESS device show wlan1")?;
    expect(address.starts_with("10.42."), || format!("a guest of the hotspot has the address {address}"))?;
    // A real card needs these files; the radios above do not.
    machine.run("ls /lib/firmware/iwlwifi-*.ucode* /lib/firmware/rtw89 /lib/firmware/ath11k /lib/firmware/amdgpu > /dev/null")?;
    vm.take().unwrap().power_off()
}

/// A backup to a disk with another file system, and what goes wrong with such disks.
fn backup(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, false)?;
    machine.run(
        "truncate -s 300M /var/tmp/disk && mkfs.vfat -n WORK /var/tmp/disk && mkdir -p /mnt/disk && \
         mount -o uid=user,gid=user /var/tmp/disk /mnt/disk && echo mine > /mnt/disk/before.txt",
    )?;
    let user = |command: &str| format!("su - user -c \"{command}\"");
    machine.run(&user(
        "mkdir -p a/[b]; echo one > 'a/[b]/จดหมาย.txt'; echo nobody-else-reads-this > other; mkdir -p .cache; echo no > .cache/x",
    ))?;
    expect(machine.run(&user("undora backup now")).is_err(), || "a backup without a disk".to_string())?;
    expect(machine.run(&user("echo | undora backup use /home/user")).is_err(), || {
        "the disk of the files themselves was taken".to_string()
    })?;
    machine.run(&user("echo 'pass word' | undora backup use /mnt/disk"))?;
    let mode = machine.run("stat -c %a /home/user/.config/undora/backup")?;
    expect(mode == "600", || format!("the password has the mode {mode}"))?;
    machine.run(&user("undora backup now"))?;
    let list = machine.run(&user("undora backup list"))?;
    let id = list.split(' ').next().unwrap_or_default().to_string();
    expect(list.lines().count() == 1 && id.len() == 8, || list.clone())?;
    // Long enough that it does not turn up in the encrypted bytes by chance.
    let secret = "grep -rqa nobody-else-reads-this";
    machine.run(&format!("{secret} /home/user"))?;
    expect(machine.run(&format!("{secret} /mnt/disk")).is_err(), || {
        "the backup is not encrypted".to_string()
    })?;

    machine.run(&user("echo two > 'a/[b]/จดหมาย.txt'"))?;
    let part = machine.run(&user(&format!("undora backup restore {id} a")))?;
    let all = machine.run(&user(&format!("undora backup restore {id}")))?;
    expect(part != all && part.starts_with("/home/user/"), || format!("{part}, {all}"))?;
    let contents =
        machine.run(&format!("cat '/home/user/a/[b]/จดหมาย.txt' '{part}/a/[b]/จดหมาย.txt' '{all}/other'"))?;
    expect(contents == "two\none\nnobody-else-reads-this", || format!("the files have: {contents}"))?;
    machine.run(&format!("test ! -e '{part}/other' && test ! -e '{all}/.cache'"))?;
    expect(machine.run(&user(&format!("undora backup restore {id} ../etc"))).is_err(), || {
        "a part outside of the home folder".to_string()
    })?;

    // Another person, or a new computer: only the password opens it, and a wrong one changes nothing.
    machine.run("rm /home/user/.config/undora/backup")?;
    expect(machine.run(&user("echo wrong | undora backup use /mnt/disk")).is_err(), || {
        "a wrong password was taken".to_string()
    })?;
    machine.run("test ! -e /home/user/.config/undora/backup")?;
    machine.run(&user("echo 'pass word' | undora backup use /mnt/disk && undora backup list"))?;
    // The disk is full: it says so, and what was kept before is still good.
    machine.run(&user("head -c 400M /dev/urandom > big"))?;
    expect(machine.run_for(&user("undora backup now"), DOWNLOAD).is_err(), || {
        "a full disk was no failure".to_string()
    })?;
    machine.run("rm /home/user/big")?;
    machine.run(&user(&format!("undora backup restore {id} other")))?;
    machine.run("umount /mnt/disk")?;
    expect(machine.run(&user("undora backup now")).is_err(), || {
        "a backup to a disk that is gone".to_string()
    })?;
    machine.run("mount /var/tmp/disk /mnt/disk && test \"$(cat /mnt/disk/before.txt)\" = mine")?;
    machine.run(&user("undora backup off"))?;
    machine.run(
        "systemctl cat user@60000.service > /dev/null; test -e /usr/lib/systemd/user/undora-backup.service",
    )?;
    vm.take().unwrap().power_off()
}

/// A disk like that of Windows can be read. The windows of the tool are tried by hand.
fn windows(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, true)?;
    let none = machine.run("lsblk -rno FSTYPE | grep -c ntfs || true")?;
    expect(none == "0", || format!("{none} disks with Windows in an empty machine"))?;
    machine.run("command -v rsync udisksctl xdg-user-dir")?;
    // The kernel has the driver, whose name is not the same in all versions. Only the program that
    // makes such a disk is missing.
    online(machine)?;
    machine.run_for("apt-get update", DOWNLOAD)?;
    machine.run_for(
        "DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends ntfs-3g",
        DOWNLOAD,
    )?;
    machine.save_packages()?;
    machine.run(
        "truncate -s 300M /var/tmp/disk && losetup /dev/loop7 /var/tmp/disk && mkntfs -Q -F /dev/loop7",
    )?;
    machine.run_for("apt-get purge -y ntfs-3g && udevadm settle", DOWNLOAD)?;
    let mount = |options: &str| {
        format!(
            "udisksctl mount --no-user-interaction {options} --block-device /dev/loop7 && P=$(findmnt -no TARGET /dev/loop7)"
        )
    };
    machine.run(&format!(
        "{} && mkdir -p \"$P/Users/Somchai/งาน\" && echo สวัสดี > \"$P/Users/Somchai/งาน/รายงาน.txt\" && umount /dev/loop7",
        mount("")
    ))?;
    let read = format!("{} && cat \"$P/Users/Somchai/งาน/รายงาน.txt\"", mount("--options ro"));
    let read = machine.run(&read)?;
    expect(read.ends_with("สวัสดี"), || format!("the disk of Windows says: {read}"))?;
    expect(machine.run("touch \"$(findmnt -no TARGET /dev/loop7)/x\"").is_err(), || {
        "the disk of Windows can be changed".to_string()
    })?;
    vm.take().unwrap().power_off()
}

/// A guest gets in without a password and leaves nothing behind.
fn guest(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, false)?;
    let home = "/var/lib/undora/guest";
    expect(machine.run("su user -c 'undora guest on'").is_err(), || {
        "a person without rights did it".to_string()
    })?;
    machine.run("chmod 755 /home/user; echo secret > /home/user/secret; undora files keep")?;
    expect(machine.run("undora guest on").is_err(), || {
        "a home that others can read was accepted".to_string()
    })?;
    machine.run("chmod 700 /home/user; echo secret > /home/user/secret; undora guest on; undora guest on")?;
    let groups = machine.run("id -nG undora-guest")?;
    expect(groups == "undora-guest", || format!("a guest is in {groups}"))?;
    // PAM starts a session, as the login screen does.
    let session = |command: &str| {
        format!(
            "systemd-run --quiet --wait --pipe --uid=undora-guest --property=PAMName=login sh -c '{command}'"
        )
    };
    machine.run(&session(
        "test -O $HOME && touch $HOME/mine /tmp/mine /var/tmp/mine /dev/shm/mine /run/lock/mine && (setsid sleep 900 > /dev/null 2>&1 &)",
    ))?;
    // One subvolume in another, which neither a plain delete nor `rm` in one file system takes away.
    machine.run(&session(
        "mkdir /var/tmp/deep && for new in $HOME/one $HOME/one/two /var/tmp/deep/one; do btrfs subvolume create $new || exit; done; \
         touch /var/tmp/deep/one/file; for new in $HOME/one/two $HOME/one /var/tmp/deep/one; do btrfs property set $new ro true || exit; done",
    ))?;
    expect(machine.run(&session("cat /home/user/secret")).is_err(), || {
        "a guest reads the files of others".to_string()
    })?;
    // Its folder was open when this version was kept.
    let old = "cat /.snapshots/home/*/user/secret";
    machine.run(&format!("su user -c '{old}'"))?;
    expect(machine.run(&session(old)).is_err(), || "a guest reads earlier versions".to_string())?;
    expect(machine.run(&session("sudo -n true")).is_err(), || "a guest has the rights of root".to_string())?;
    expect(machine.run(&session("loginctl enable-linger")).is_err(), || {
        "a guest can stay after the logout".to_string()
    })?;
    // The logout alone ends all of it, also the program in the background.
    machine.run(
        "timeout 60 sh -c 'until [ \"$(systemctl show -P ActiveState user@60000)\" = inactive ]; do sleep 1; done'",
    )?;
    machine.run(&format!(
        "test ! -e {home} && test ! -e /tmp/mine && test ! -e /var/tmp/mine && test ! -e /var/tmp/deep && test ! -e /dev/shm/mine && \
         test ! -e /run/lock/mine"
    ))?;
    expect(machine.run("pgrep -U 60000").is_err(), || "a program of the guest still runs".to_string())?;
    // Many short visits in a row leave nothing either.
    let visit = session("touch $HOME/mine /tmp/mine");
    machine.run(&format!("for visit in 1 2 3 4 5 6 7 8; do {visit} || exit 1; done"))?;
    machine
        .run(&format!("timeout 30 sh -c 'while test -e {home} || test -e /tmp/mine; do sleep 1; done'"))?;
    // The next one begins with an empty folder, also after the power went away.
    machine.run(&format!("mkdir -p {home}; touch {home}/old"))?;
    machine.run(&session("test -O $HOME/.bashrc && test ! -e $HOME/old"))?;
    // The next person gets the usual number.
    machine.run("useradd -m next")?;
    let number = machine.run("id -u next")?;
    expect(number == "1001", || format!("the next person has the number {number}"))?;
    machine.run("undora guest off; ! id undora-guest 2> /dev/null; cat /home/user/secret")?;
    vm.take().unwrap().power_off()
}

/// Other people on the computer, the start without a password, and the buttons of the computer.
fn people(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, false)?;
    let refused = [
        "su user -c \"printf 'x\\n' | undora people add other Other\"",
        "printf 'x\\n' | undora people add 'Bad Name' Bad",
        "printf '\\n' | undora people add other Other",
        "undora people remove user",
        "undora auto-login on nobody-here",
        "undora button lid reboot",
        "su user -c 'undora auto-login on user'",
    ];
    for command in refused {
        expect(machine.run(command).is_err(), || format!("this was done: {command}"))?;
    }
    machine.run("printf 'orange tree\\n' | undora people add mali 'Mali Srisuk'")?;
    let rights = machine.run("stat -c %a /home/mali; getent shadow mali | cut -d : -f 2 | cut -c 1-2")?;
    expect(rights.split_whitespace().eq(["700", "$y"]), || format!("the home and the password: {rights}"))?;
    expect(machine.run("id -nG mali | grep -w sudo").is_err(), || "mali may change the system".to_string())?;

    // As in an installation, where the login screen stands at the start.
    machine.run("systemctl disable undora-session; systemctl enable greetd; undora auto-login on mali")?;
    machine.run("undora button lid lock; undora button power ignore")?;
    let lid =
        "busctl get-property org.freedesktop.login1 /org/freedesktop/login1 org.freedesktop.login1.Manager";
    machine.reboot()?;
    let comes = |name: &str| {
        format!("timeout 60 sh -c 'until pgrep -u {name} -x plumora; do sleep 0.5; done' > /dev/null")
    };
    machine.run(&comes("mali"))?;
    let said = machine.run(&format!("{lid} HandleLidSwitch HandlePowerKey"))?;
    expect(said.contains("lock") && said.contains("ignore"), || format!("the buttons do {said}"))?;

    // Who goes takes the start without a password along, and the files stay.
    machine.run("loginctl terminate-user mali; sleep 3; undora people remove mali; test -d /home/mali")?;
    machine.reboot()?;
    machine.run(&comes("_greetd"))?;
    expect(machine.run("pgrep -u user -x plumora").is_err(), || {
        "somebody came in without a password".to_string()
    })?;
    // The next one gets neither these files nor the number to which they belong.
    let add = |name: &str| format!("printf 'orange tree\\n' | undora people add {name} Other");
    expect(machine.run(&add("mali")).is_err(), || "a new person got the files of another".to_string())?;
    machine.run(&add("noah"))?;
    let numbers = machine.run("stat -c %u /home/mali; id -u noah")?;
    expect(numbers.split_whitespace().eq(["1001", "1002"]), || format!("the numbers are {numbers}"))?;
    // Everybody may change their own password, and nobody that of another.
    let policy = machine.run("pkaction --action-id org.undora.set-own --verbose")?;
    expect(policy.contains("auth_self") && policy.contains("exec.argv1 -> set-own"), || policy.clone())?;
    // The question for the password of an administrator is in words, and needs that password.
    let policy = machine.run("pkaction --action-id org.undora.as-admin --verbose")?;
    expect(policy.matches("auth_admin").count() == 3 && policy.contains("exec.argv1 -> as-admin"), || {
        policy.clone()
    })?;
    machine.run("test \"$(undora as-admin firewall | tail -n +2)\" = \"$(undora firewall)\"")?;
    machine.run("printf 'green tree\\n' | PKEXEC_UID=1002 undora set-own password")?;
    expect(machine.run("printf 'x\\n' | PKEXEC_UID=0 undora set-own password").is_err(), || {
        "the password of root can be changed".to_string()
    })?;
    vm.take().unwrap().power_off()
}

/// Any language of Debian, with its keyboard and the words of the programs.
fn languages(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, true)?;
    online(machine)?;
    let list = machine.run("undora language | wc -l; undora language | grep '^he_IL'")?;
    let count = list.lines().next().and_then(|count| count.trim().parse::<u32>().ok());
    expect(count.is_some_and(|count| count > 300) && list.contains("עברית"), || list.clone())?;
    for command in [
        "undora language add xx_YY",
        "undora language add 'he_IL.UTF-8;id'",
        "undora language add th_TH",
        "su user -c 'undora language add he_IL.UTF-8'",
    ] {
        expect(machine.run(command).is_err(), || format!("this was done: {command}"))?;
    }
    // Terminals speak English on a Thai system, but not the desktop, which greetd starts by this file.
    let speaks = machine.run(
        r#"for sh in "dash -c" "bash -ic"; do env -i LANG=th_TH.UTF-8 $sh '. /etc/profile.d/undora-language.sh; echo "[$LC_MESSAGES]"' 2> /dev/null; done"#,
    )?;
    expect(speaks.split_whitespace().eq(["[]", "[en_US.UTF-8]"]), || speaks.clone())?;
    // The desktop has its own fourteen, and each of them is built.
    let wanted = machine.run("grep -vc '^#' /etc/locale.gen")?;
    expect(wanted.trim() == "14", || format!("languages in the list: {wanted}"))?;
    let missing = machine.run(
        "for name in $(sed -n 's/^\\([^# ][^ ]*\\)\\.UTF-8 .*/\\1/p' /etc/locale.gen); do \
         locale -a | grep -qx \"$name.utf8\" || echo $name; done",
    )?;
    expect(missing.trim().is_empty(), || format!("not built: {missing}"))?;

    // Nobody has chosen a language here, so the session speaks English. One that the installer writes down counts.
    let session = "until pgrep -u user -x plumora; do sleep 0.5; done > /dev/null; sleep 2; \
         tr '\\0' '\\n' < /proc/$(pgrep -u user -x plumora | head -1)/environ | grep -E '^(LANG|XKB_DEFAULT_LAYOUT)=' | sort";
    let said = machine.run(session)?;
    expect(said.lines().eq(["LANG=en_US.UTF-8", "XKB_DEFAULT_LAYOUT=us"]), || {
        format!("without a language: {said}")
    })?;
    machine.run("echo LANG=th_TH.UTF-8 > /etc/locale.conf; systemctl restart undora-session")?;
    let said = machine.run(session)?;
    expect(said.lines().eq(["LANG=th_TH.UTF-8", "XKB_DEFAULT_LAYOUT=us,th"]), || {
        format!("with Thai: {said}")
    })?;
    machine.run("rm /etc/locale.conf")?;

    // The installer takes the form of dates from the time zone, but they stay in the language of the system.
    for (dates, left) in [("th_TH", ""), ("en_GB", "LC_TIME=en_GB.UTF-8")] {
        let said = machine.run(&format!(
            "cp /etc/default/locale /tmp/locale 2>/dev/null; \
             printf 'LANG=en_US.UTF-8\\nLC_PAPER=th_TH.UTF-8\\nLC_TIME={dates}.UTF-8\\n' > /etc/default/locale; \
             /usr/libexec/undora-setup dates; cat /etc/default/locale; \
             rm /etc/default/locale; ! test -e /tmp/locale || mv /tmp/locale /etc/default/locale"
        ))?;
        expect(said.trim() == format!("LANG=en_US.UTF-8\nLC_PAPER=th_TH.UTF-8\n{left}").trim(), || {
            format!("dates of {dates}: {said}")
        })?;
    }

    machine.run_for("undora language add he_IL.UTF-8", DOWNLOAD)?;
    machine.run_for("undora language add he_IL.UTF-8", DOWNLOAD)?;
    let lines = machine.run("grep -c '^he_IL' /etc/locale.gen")?;
    expect(lines.trim() == "1", || format!("{lines} lines for one language"))?;
    machine.run("dpkg -s firefox-esr-l10n-he hunspell-he > /dev/null; locale -a | grep he_IL")?;

    // Its words come from a file, and those of every other language that has one.
    let said = machine.run("LANG=he_IL.UTF-8 undora doctor; LANG=en_US.UTF-8 undora doctor")?;
    expect(said.chars().any(|letter| ('א'..='ת').contains(&letter)), || format!("in Hebrew: {said}"))?;

    // Its programs, its dates and its keyboard are there.
    machine.run(
        "su user -c 'mkdir -p ~/.config/plumora; echo he_IL.UTF-8 > ~/.config/plumora/language'; \
         pkill -u user -x plumora; systemctl restart undora-session",
    )?;
    let session = machine.run(
        "timeout 60 sh -c 'until pgrep -u user -x plumora; do sleep 0.5; done' > /dev/null; sleep 2; \
         tr '\\0' '\\n' < /proc/$(pgrep -u user -x plumora | head -1)/environ | grep -E '^(LANG|XKB_DEFAULT_LAYOUT)='",
    )?;
    expect(session.contains("LANG=he_IL.UTF-8") && session.contains("LAYOUT=us,il"), || session.clone())?;
    vm.take().unwrap().power_off()
}

/// A compressed file of RAR 5, `test_read_format_rar5_compressed.rar` of the tests of libarchive.
const PACKED: &str = "\
    UmFyIRoHAQDz4YLrCwEFBwAGAQGAgIAAicZf2iYCAwvpAgSwCaSDAs1wynyABQEIdGVzdC5iaW4KAxOLV6xb+BitHsr0ZQEnZWBU\
    H1V2Xb+UknHJz2WWWQxw2WWTGMWSE4ZCSSThkJCSSSQk45JJIQhJJCEJJJCSSEISEs21b3t9Mw6AfR0Drj+eup/3Qf732vfdea86\
    X+gAQAEAyCCfn49vX08vHv7uzr6uno5+Xk4+Lh4N/d3NrZ19bV1NPS0M/NzMrJyMfGxcTDwb+9vLu5uLe2tbSzsrGvrq2rqqmnpa\
    SjoqGgn52cm5mXlpSTSyUjIR6FAfjoyKiYc6cNmoaEgoB+fHt6eHZ0c3Jxb21raWdlY2FfXVtZV1VTITf1/I/QJT6JTn+ESXRYow\
    Z5YXajgppimUF+ZC0XadRjLDOMCoR/+glMZpCl9lUKxWVguLAZFoNy4HdeEGwA8xBIyCeZhWNAumoZbYN5uHg4Bgcg+uYROgpnYY\
    DwNt6Hu9h1fQjfxYQI0YMecKHk0Jg2L44OY6HCIEqeGFFjtjQ/nxUIBsIQ0IhNIxnJAvJQAdd1ZRAwUEAA==\
    ";

/// The icons on the desktop: there from the start, gone for good when the person removes them, and those of
/// Xfce for whoever wants them back.
fn icons(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, false)?;
    let soon = |what: &str| format!("timeout 30 sh -c \"until {what}; do sleep 0.2; done\"");
    // The first session makes the folder, in its language, and then puts the programs into it.
    machine.run(&soon("test -e /home/user/.config/undora/desktop-icons"))?;
    let desktop = machine.run("su - user -c 'xdg-user-dir DESKTOP'")?;
    // Our own icons write down where each of them stands.
    let stands = |program: &str| format!("grep -q ' {program}.desktop$' /home/user/.config/plumora/icons");
    for program in ["firefox-esr", "org.gnome.Software", "org.xfce.mousepad", "undora-tools", "calamares"] {
        machine.run(&format!("test -x '{desktop}/{program}.desktop'"))?;
        machine.run(&soon(&stands(program)))?;
    }
    machine.run("! pgrep -x xfdesktop")?;
    machine.run(&format!("rm '{desktop}/firefox-esr.desktop'"))?;
    machine.run(&soon(&format!("! {}", stands("firefox-esr"))))?;
    machine.run(&format!("systemctl restart undora-session; {}", soon("pgrep -x plumora")))?;
    machine.run(&format!(
        "sleep 3; test ! -e '{desktop}/firefox-esr.desktop' && test -e '{desktop}/undora-tools.desktop' \
         && ! {} && {}",
        stands("firefox-esr"),
        stands("undora-tools")
    ))?;

    // Packed files open with a double click, also .rar, which the 7z of Debian lists but cannot unpack.
    let person = "runuser -u user -- env HOME=/home/user XDG_RUNTIME_DIR=/run/user/$(id -u user) WAYLAND_DISPLAY=wayland-0";
    machine.run("dpkg -s thunar-archive-plugin > /dev/null")?;
    for kind in ["zip", "x-7z-compressed", "vnd.rar", "x-tar"] {
        machine.run(&format!(
            "{person} xdg-mime query default application/{kind} | grep -x org.gnome.FileRoller.desktop"
        ))?;
    }
    machine.run(&format!("{person} sh -c 'echo {PACKED} | base64 -d > /tmp/packed.rar'"))?;
    machine.run(&format!(
        "{person} DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus \
         sh -c 'mkdir /tmp/unpacked && timeout 30 file-roller --extract-to=/tmp/unpacked /tmp/packed.rar'"
    ))?;
    machine.run("test $(cat /tmp/unpacked/test.bin | wc -c) = 1200")?;

    // Those of Xfce come back with a setting, and go with it.
    let wait = "timeout 60 sh -c 'until pgrep -x xfdesktop; do sleep 0.2; done' && sleep 3";
    for _ in 0..2 {
        machine.run(&format!("{person} plumora setting old-icons yes; {wait}"))?;
        machine.run("test $(pgrep -xc xfdesktop) = 1")?;
        machine.run(&format!("{person} plumora setting old-icons no; sleep 5; ! pgrep -x xfdesktop"))?;
    }
    machine.run(&format!("{person} plumora setting old-icons yes; {wait}"))?;
    machine.run("grep -q icons-screen.so /proc/$(pgrep -x xfdesktop)/maps")?;
    // What it starts must not load the library: `sh` has the functions here, so that it can start.
    let left = machine.run(
        "LD_PRELOAD='/usr/lib/plumora/icons-screen.so libxfce4windowing-0.so.0 libgtk-3.so.0' sh -c 'env; echo end' \
         | grep -E '^LD_PRELOAD|^end'",
    )?;
    expect(left == "end", || format!("programs on the desktop get {left}"))?;
    machine.run(&format!("systemctl restart undora-session; {wait}"))?;
    // The services of the person went on meanwhile. An empty setting takes the dark look away from them.
    let settings = machine.run(
        "runuser -u user -- env XDG_RUNTIME_DIR=/run/user/$(id -u user) systemctl --user show-environment",
    )?;
    expect(settings.contains("/etc/xdg/plumora") && !settings.contains("DCONF_PROFILE="), || {
        format!("the second session gives its services: {settings}")
    })?;
    // labwc reads its settings again whenever they change, and the icons stay the same program.
    machine.run(&format!(
        "before=$(pgrep -x xfdesktop); for way in main none main none; do \
         {person} plumora arrange $way; sleep 1; done; test \"$(pgrep -x xfdesktop)\" = \"$before\""
    ))?;
    // It starts again after a crash, and does not outlive its session.
    machine.run(&format!("pkill -SEGV -x xfdesktop; sleep 0.5; {wait}"))?;
    // Nobody logs in here: after logging out, the desktop comes back by itself.
    machine.run(&format!(
        "before=$(pgrep -ox plumora); LABWC_PID=$(pgrep -u user -x labwc) runuser -u user -- labwc --exit; \
         timeout 30 sh -c \"while pgrep -x plumora | grep -qx $before; do sleep 0.2; done\" && {wait} && pgrep -x plumora"
    ))?;
    machine.run("systemctl stop undora-session; sleep 3; ! pgrep -x xfdesktop")?;
    vm.take().unwrap().power_off()
}

/// The desktop answers while a window covers it. A card shows that: its picture is deleted when
/// something else opens.
fn desktop(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, false)?;
    machine.run("until pgrep -x plumora; do sleep 0.2; done; sleep 5")?;
    let person = "runuser -u user -- env HOME=/home/user XDG_RUNTIME_DIR=/run/user/$(id -u user) \
                  WAYLAND_DISPLAY=wayland-0";
    let before = machine.run("pgrep -x plumora")?;
    // Without a graphics card the first opening of a view after the installation takes a second or more: what
    // draws it is still being compiled. Later it takes less than a tenth of that.
    let answers = format!(
        "for view in menu panel overview settings shortcuts emoji languages menu; do \
         {person} sh -c 'cp /usr/share/plumora/logo/undora-64.png $XDG_RUNTIME_DIR/card.png; \
         plumora card $XDG_RUNTIME_DIR/card.png Card && sleep 1 && test -e $XDG_RUNTIME_DIR/card.png && \
         plumora '$view' && timeout 6 sh -c \"while test -e $XDG_RUNTIME_DIR/card.png; do sleep 0.1; done\"; \
         gone=$?; sleep 1; exit $gone' || {{ echo $view does not open; exit 1; }}; done"
    );
    machine.run(&format!("({answers})"))?;
    machine.run(&format!("{person} sh -c 'plumora keyboard; sleep 1; plumora keyboard'"))?;
    machine.run(&format!("{person} sh -c 'foot --maximized >/dev/null 2>&1 </dev/null &'; sleep 3"))?;
    machine.run(&format!("({answers})"))?;
    machine.run(&format!("{person} sh -c 'wlr-randr --output $(wlr-randr | sed \"s/ .*//;q\") --scale 1.25'; sleep 3; ({answers})"))?;
    // The portal, with which programs open files, refuses those that may do more than itself.
    machine.run("grep -q '^CapPrm:\t0*$' /proc/$(pgrep -x plumora)/status || { echo The session has capabilities; exit 1; }")?;
    // The sound goes before other work, so that it has no gaps when the computer is busy.
    machine
        .run("ps -eLo cls,comm | grep -q 'RR *data-loop' || { echo The sound has no priority; exit 1; }")?;
    // Windows that arrange themselves share the screen: the first one gets narrower.
    let columns = "tail -n 1 /home/user/size | cut -d ' ' -f 2";
    machine.run(&format!(
        "pkill -x foot; {person} sh -c 'wlr-randr --output $(wlr-randr | sed \"s/ .*//;q\") --scale 1; \
         plumora tiling; cd; foot sh -c \"while sleep 0.2; do stty size > /home/user/size; done\" >/dev/null 2>&1 </dev/null &'; sleep 4"
    ))?;
    let alone = machine.run(columns)?;
    machine.run(&format!("{person} sh -c 'cd; foot >/dev/null 2>&1 </dev/null &'; sleep 4"))?;
    let shared = machine.run(columns)?;
    let number = |text: &str| text.trim().parse::<u32>().unwrap_or(0);
    expect(number(&shared) > 0 && number(&shared) * 3 < number(&alone) * 2, || {
        format!("the windows do not arrange themselves: {alone} and then {shared} columns")
    })?;
    let after = machine.run("pgrep -x plumora")?;
    expect(before == after, || "the desktop has ended and started again".to_string())?;
    vm.take().unwrap().power_off()
}

/// Connections resist quantum computers without any setting, nothing but the search for printers
/// listens to the network, and the pictures and pointers of the windows are there.
fn security(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, false)?;
    machine.run(
        "cd /tmp && openssl req -x509 -newkey ML-DSA-65 -nodes -keyout key -out sign -days 2 -subj /CN=localhost && \
         (openssl s_server -accept 4433 -key key -cert sign -tls1_3 -quiet > /dev/null 2>&1 &) && \
         until ss -tln | grep -q :4433; do sleep 0.1; done",
    )?;
    let said = machine.run("echo | openssl s_client -connect localhost:4433 -CAfile /tmp/sign 2>&1")?;
    for wanted in ["group: X25519MLKEM768", "signature type: mldsa65", "Verify return code: 0"] {
        expect(said.contains(wanted), || format!("the connection has no {wanted}: {said}"))?;
    }
    machine.run("ldd /usr/lib/apt/methods/https | grep -q libssl.so.3 && pkill openssl")?;

    let open =
        "ss -tulnpH | grep -v avahi-daemon | awk '{ print $5 }' | grep -vE '^(127\\.|\\[::1\\])' || true";
    let open = machine.run(open)?;
    expect(open.is_empty(), || format!("the network can reach {open}"))?;

    let said = machine.run("undora security")?;
    let wanted = said.starts_with("+ ")
        && said.contains("+ The firewall is on")
        && said.contains("! The disk is not encrypted")
        && said.contains("! Secure Boot is off");
    expect(wanted, || format!("undora security says: {said}"))?;

    // Another computer, which is a network of its own here, asks for a port on which something waits.
    machine.run(
        "ip netns add other && ip link add near type veth peer name far netns other && \
         ip address add 10.98.0.1/24 dev near && ip link set near up && \
         ip -n other address add 10.98.0.2/24 dev far && ip -n other link set far up && \
         (cd /tmp && openssl s_server -accept 4433 -key key -cert sign -quiet > /dev/null 2>&1 &) && \
         until ss -tln | grep -q :4433; do sleep 0.1; done",
    )?;
    let reach = |machine: &mut Vm, what: &str, wanted: bool| {
        let ask = "ip netns exec other timeout 2 bash -c '</dev/tcp/10.98.0.1/4433' 2>/dev/null";
        let reached = machine.run(ask).is_ok();
        expect(reached == wanted, || format!("{what}: another computer reaches the port: {reached}"))
    };
    reach(machine, "at first", false)?;
    machine.run("! systemctl is-enabled nftables.service && nft list ruleset | grep -q 'policy drop'")?;
    machine.run("undora firewall open 4433")?;
    reach(machine, "open", true)?;
    machine.run("undora firewall close 4433/tcp")?;
    reach(machine, "closed again", false)?;
    machine.run("undora firewall off && ! systemctl is-enabled undora-firewall")?;
    reach(machine, "off", true)?;
    machine.run("undora firewall on && systemctl is-enabled undora-firewall")?;
    // Somebody else takes the rules away: this is seen, and can be repaired.
    machine.run("nft flush ruleset; undora firewall | grep -q off && undora firewall on | grep -q on")?;
    reach(machine, "on again", false)?;
    expect(machine.run("undora firewall open '22 accept'").is_err(), || {
        "a port can be anything".to_string()
    })?;
    expect(machine.run("runuser -u user -- undora firewall off").is_err(), || {
        "everybody can turn the firewall off".to_string()
    })?;

    // What Debian confines stays confined, and the kernel keeps its places to itself.
    machine.run(
        "grep -q '(enforce)' /sys/kernel/security/apparmor/profiles && \
         test \"$(sysctl -n kernel.yama.ptrace_scope kernel.kptr_restrict fs.protected_regular | xargs)\" = '1 1 2'",
    )?;
    machine.run("! grep -v '^0$' /proc/sys/net/ipv6/conf/*/accept_redirects")?;

    machine.run(
        "cd /usr/share && for name in $(ls plumora/icons); do test -s plumora/pictures/${name%.svg}.png && \
         test -e icons/Plumora/scalable/apps/undora-$name || exit 1; done && \
         test -z \"$(find -L icons/Plumora icons/Plumora-Pointer -type l)\" && \
         test -s icons/Plumora-Pointer/cursors/left_ptr && \
         test -e plumora/message-icons/48/notices/undora-update.svg && \
         test -e plumora/message-icons/other/48/apps/undora-ai.svg && \
         test -z \"$(find -L plumora/message-icons -type l)\" && \
         for name in plume geode tide ember pebbles mist; do test -s backgrounds/plumora/more/$name.png && \
         test -s plumora/papers/$name.png || exit 1; done",
    )?;
    vm.take().unwrap().power_off()?;

    // A computer that starts only what is signed.
    let machine = vm.insert(Vm::start_checked(paths)?);
    machine.log_in()?;
    let said = machine.run("undora security")?;
    expect(said.contains("+ Secure Boot is on"), || format!("undora security says: {said}"))?;
    machine.run("dmesg | grep -qi 'secure boot enabled'")?;
    vm.take().unwrap().power_off()
}

/// The screen is locked before the computer sleeps, by our own lock or by the simple one behind it, and only
/// the password opens it.
fn lock(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, false)?;
    machine.run("echo user:orange | chpasswd")?;
    machine.run(&soon("systemd-inhibit --list --no-legend | grep -q swayidle"))?;
    // Longer than our own lock needs to give up and to call the other one.
    let time = machine.run(
        "busctl get-property org.freedesktop.login1 /org/freedesktop/login1 org.freedesktop.login1.Manager \
         InhibitDelayMaxUSec",
    )?;
    expect(time == "t 15000000", || format!("the computer waits {time} microseconds before it sleeps"))?;

    prepare_sleep(machine)?;
    let stood = sleep_once(machine, "systemctl suspend")?;
    expect(stood == "plumora-locked", || format!("these locks stood when it slept: {stood}"))?;
    machine.run("pgrep -x plumora-locked")?;
    machine.type_text("apple\n")?;
    machine.run(&soon("journalctl -b --no-pager | grep -q 'authentication failure.* user=user'"))?;
    machine.run("pgrep -x plumora-locked")?;
    unlock(machine)?;

    // Somebody stops the lock screen while it stands: its guard wakes it.
    machine.run("loginctl lock-sessions")?;
    machine.run(&soon("pgrep -x plumora-locked"))?;
    machine.run("pkill -STOP -x plumora-locked")?;
    machine.run(&soon("ps -o stat= -C plumora-locked | grep -q '^[SRD]'"))?;
    unlock(machine)?;

    // A finger beside the password is off at first, and without a reader the password still counts at once.
    machine.run("! grep -q pam_fprintd /etc/pam.d/common-auth")?;
    machine.run("DEBIAN_FRONTEND=noninteractive pam-auth-update --enable fprintd && grep -q pam_fprintd /etc/pam.d/common-auth")?;
    machine.run("loginctl lock-sessions")?;
    machine.run(&soon("pgrep -x plumora-locked"))?;
    unlock(machine)?;
    machine.run("DEBIAN_FRONTEND=noninteractive pam-auth-update --disable fprintd && ! grep -q pam_fprintd /etc/pam.d/common-auth")?;

    // Our own lock hangs before it can lock. It is quick, so whoever stops it has to look all the time.
    // The zero before the name leaves the commands of this check alone, which name it too.
    machine.run(
        "printf 'import os\\nhere = set(os.listdir(\"/proc\"))\\nwhile True:\\n for number in set(os.listdir(\"/proc\")) - here:\\n  \
         try:\\n   if bytes(1) + b\"lock-guard\" in open(\"/proc/\" + number + \"/cmdline\", \"rb\").read(): os.kill(int(number), 19)\\n  \
         except OSError: pass\\n' > /root/hang.py",
    )?;
    let hang = "systemd-run --quiet --unit=hang -p CPUSchedulingPolicy=rr -p CPUSchedulingPriority=50 \
                python3 /root/hang.py && sleep 1";
    machine.run(hang)?;
    let mut stood = sleep_once(machine, "systemctl suspend")?;
    for _ in 0..4 {
        // Now and then it has locked before it was stopped, and that is just as well.
        if stood != "plumora-locked" {
            break;
        }
        // Whoever stops it has to go first, or it is stopped again at once and hears no password.
        machine.run("systemctl stop hang; pkill -CONT -f 'exe[ ]lock-guard'")?;
        unlock(machine)?;
        machine.run(hang)?;
        stood = sleep_once(machine, "systemctl suspend")?;
    }
    expect(stood.contains("gtklock"), || {
        format!("with our lock stopped, these stood when it slept: {stood}")
    })?;
    machine.run("systemctl stop hang; pkill -KILL -f 'exe[ ]lock-guard'; pgrep -x gtklock")?;
    unlock(machine)?;
    expect(machine.run("journalctl -b -u systemd-logind | grep 'inhibitor timeout'").is_err(), || {
        "the computer did not wait for the lock".to_string()
    })?;

    // The simple one alone, for whoever wants it.
    set(machine, "old-lock", "yes")?;
    machine.run("loginctl lock-sessions")?;
    machine.run(&soon("pgrep -x gtklock"))?;
    machine.run("! pgrep -x 'plumora-guard|plumora-locked'")?;
    unlock(machine)?;
    set(machine, "old-lock", "no")?;
    machine.run("loginctl lock-sessions")?;
    machine.run(&soon("pgrep -x plumora-locked"))?;
    unlock(machine)?;
    vm.take().unwrap().power_off()
}

/// The screen reader starts with every session, and with its keys also before anybody has logged in. There,
/// no key opens a program.
fn reader(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, false)?;
    let is_enabled = "busctl --user get-property org.a11y.Bus /org/a11y/bus org.a11y.Status IsEnabled";
    machine.run(&soon("test -S /run/user/1000/plumora"))?;
    set(machine, "screen-reader", "yes")?;
    machine.run(&soon("pgrep -u user -x orca"))?;
    // It has a voice, and the programs know that somebody listens.
    machine.run(&soon("pgrep -u user -x speech-dispatch"))?;
    machine.run(&soon(&format!("{} | grep -q true", user(is_enabled))))?;
    machine.run("systemctl stop undora-session; pkill -u user -x orca; true")?;
    machine.run(&soon("! pgrep -u user -x orca"))?;
    machine.run("systemctl start undora-session")?;
    machine.run(&soon(&user("plumora windows")))?;
    machine.run(&soon("pgrep -u user -x orca"))?;
    set(machine, "screen-reader", "no")?;
    machine.run(&soon("! pgrep -u user -x orca"))?;
    machine.run(&soon(&format!("{} | grep -q false", user(is_enabled))))?;
    // While it starts, Orca does not hear that it shall end. This one never does.
    machine.run(
        "printf '#!/bin/sh\\ntrap \"\" TERM\\nwhile sleep 1; do :; done\\n' > /usr/local/bin/orca && chmod +x /usr/local/bin/orca",
    )?;
    set(machine, "screen-reader", "yes")?;
    machine.run(&soon("pgrep -u user -x orca"))?;
    set(machine, "screen-reader", "no")?;
    machine.run(&soon("! pgrep -u user -x orca"))?;
    machine.run("rm /usr/local/bin/orca")?;

    // With a password, or Enter would open the session.
    machine.run("echo user:orange | chpasswd; systemctl disable undora-session; systemctl enable greetd")?;
    machine.reboot()?;
    machine.run(&soon("pgrep -u _greetd -x plumora"))?;
    // The login hears keys only when it stands on the screen, which nobody can see from here.
    let has_started = within(5, "pgrep -u _greetd -x orca");
    for _ in 0..10 {
        machine.press("meta_l-alt-r")?;
        if machine.run(&has_started).is_ok() {
            break;
        }
    }
    machine.run("pgrep -u _greetd -x orca")?;
    // What labwc does by itself, if nobody has told it anything about keys.
    for keys in ["meta_l-ret", "alt-f3", "meta_l-e"] {
        machine.press(keys)?;
    }
    machine.run(&soon("pgrep -u _greetd -x speech-dispatch"))?;
    let opened = machine.run("pgrep -u _greetd -l 'foot|term|thunar|fuzzel' || true")?;
    expect(opened.is_empty(), || format!("before the login, keys open {opened}"))?;
    // Whoever hears the login can also get in. The login takes a moment after the Enter from before.
    let is_in = within(15, "pgrep -u user -x plumora");
    for _ in 0..3 {
        machine.type_text("orange\n")?;
        if machine.run(&is_in).is_ok() {
            break;
        }
    }
    machine.run("pgrep -u user -x plumora")?;
    machine.run(&soon("! pgrep -u _greetd -x orca"))?;
    vm.take().unwrap().power_off()
}

/// Messages of programs reach the desktop. While it is gone, and for whoever wants it, mako shows them. An
/// appointment brings one too.
fn messages(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, false)?;
    machine.run(&shown_by("plumora"))?;
    let number = machine.run(&user("notify-send -p Hello World"))?;
    expect(number.parse::<u32>().is_ok_and(|number| number > 0), || format!("the number is {number}"))?;
    // The program hears that its message was closed.
    machine.run(&user(
        "notify-send -p -w Hello World > /tmp/number & until test -s /tmp/number; do sleep 0.1; done; \
         busctl --user call org.freedesktop.Notifications /org/freedesktop/Notifications \
         org.freedesktop.Notifications CloseNotification u $(cat /tmp/number) && timeout 20 tail --pid=$! -f /dev/null",
    ))?;

    // The bus starts mako when a message comes and nobody is there. The desktop takes its place back.
    machine.run("chmod a-x /usr/bin/plumora && pkill -KILL -u user -x plumora")?;
    machine.run(&user("notify-send Nobody-here Text; makoctl list | grep -q Nobody-here"))?;
    machine.run("chmod a+x /usr/bin/plumora")?;
    machine.run(&shown_by("plumora"))?;
    machine.run(&soon("! pgrep -x mako"))?;

    set(machine, "old-messages", "yes")?;
    machine.run(&shown_by("mako"))?;
    // The files are read when the desktop starts, and a look at the clock comes with every minute.
    machine.run(
        "at=$(date -d '+8 minutes' +%Y%m%dT%H%M%S); folder=/home/user/.local/share/calendars; \
         runuser -u user -- mkdir -p $folder; printf 'BEGIN:VCALENDAR\\r\\nVERSION:2.0\\r\\nBEGIN:VEVENT\\r\\nUID:a\\r\\n\
         DTSTART:%s\\r\\nDURATION:PT30M\\r\\nSUMMARY:Dentist\\r\\nEND:VEVENT\\r\\nEND:VCALENDAR\\r\\n' $at > $folder/a.ics; \
         pkill -u user -x plumora",
    )?;
    machine.run_for(&within(200, &user("makoctl list | grep -q Dentist")), Duration::from_secs(210))?;
    set(machine, "old-messages", "no")?;
    machine.run(&shown_by("plumora"))?;
    vm.take().unwrap().power_off()
}

/// A program that runs in the background has its sign, also after the desktop has started again.
fn tray(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, false)?;
    // The names on the bus of all that have one, and the programs behind them.
    let sign = "for name in $(busctl --user get-property org.kde.StatusNotifierWatcher /StatusNotifierWatcher \
                org.kde.StatusNotifierWatcher RegisteredStatusNotifierItems | grep -o '\"[^\"/]*' | tr -d '\"'); do \
                busctl --user status $name; done | grep -q ^Comm=kdeconnect";
    let sign = user(sign);
    machine.run(&soon("test -S /run/user/1000/plumora"))?;
    machine.run(&user("systemd-run --user --quiet --unit=sign kdeconnect-indicator"))?;
    machine.run(&soon(&sign))?;
    let before = machine.run("pgrep -ou user -x plumora")?;
    machine.run("pkill -KILL -u user -x plumora")?;
    machine.run(&soon(&sign))?;
    let after = machine.run("pgrep -ou user -x plumora")?;
    expect(before != after, || "the desktop did not start again".to_string())?;
    machine.run(&user("systemctl --user stop sign"))?;
    machine.run(&soon(&format!("! {sign}")))?;
    vm.take().unwrap().power_off()
}

/// An extension runs in a closed room, and systemd gives it no more than its share.
fn extensions(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, false)?;
    machine.run(&soon("test -S /run/user/1000/plumora"))?;
    machine
        .run("ip link add dummy0 type dummy; echo treasure > /home/user/secret; mkdir /home/user/hello")?;
    let name = "org.example.hello";
    let about = format!(
        r#"{{"plumora":1,"id":"{name}","version":"1","name":"Hello","run":["sh","hello.sh"],"shows":["bar"]}}"#
    );
    let program = r#"echo '{"plumora": 1}'
echo '{"type": "bar", "icon": "smile", "text": "1"}'
{ ls /sys/class/net; cat /proc/net/dev /home/user/secret; touch /extension/x; echo end; } > /data/seen 2>&1
while read -r line; do :; done
"#;
    // At a place without a file, as the X11 programs have it.
    let knock = "import socket
try:
    socket.socket(socket.AF_UNIX).connect(chr(0) + 'undora-check')
    print('open')
except OSError as error:
    print(type(error).__name__)
";
    for (file, text) in [("extension.json", about.as_str()), ("hello.sh", program), ("knock.py", knock)] {
        machine.run(&format!("printf %s {} > /home/user/hello/{file}", quote(text)))?;
    }
    machine.run(&format!(
        "mv /home/user/hello /home/user/{name} && chown -R user /home/user/{name} /home/user/secret"
    ))?;
    machine.run(&user(&format!("plumora extension install ~/{name}")))?;
    let is_on = format!("plumora extension on {name}; plumora extension list | grep -q '^{name}.*on$'");
    machine.run(&soon(&user(&is_on)))?;
    let places = "/home/user/.local/share/plumora";
    machine.run(&soon(&format!("grep -qx end {places}/extension-data/{name}/seen")))?;
    let seen = machine.run(&format!("cat {places}/extension-data/{name}/seen"))?;
    for hidden in ["dummy0", "treasure"] {
        expect(!seen.contains(hidden), || format!("the extension got at the {hidden}: {seen}"))?;
    }
    machine.run(&format!("test ! -e {places}/extensions/{name}/x"))?;
    // For everything in the room together.
    let limits = machine.run(
        "cd /sys/fs/cgroup$(cut -d : -f 3 /proc/$(pgrep -u user -nxf 'sh hello.sh')/cgroup) && \
         cat memory.max memory.swap.max pids.max cpu.max",
    )?;
    expect(limits.lines().eq(["314572800", "0", "64", "50000 100000"]), || format!("the limits: {limits}"))?;

    // A program of the person listens there. The kernel keeps a room with the network away from it; one
    // without the network has no such places at all.
    machine.run(&user(
        "systemd-run --user --quiet --unit=ear python3 -c \"import socket, time; s = socket.socket(socket.AF_UNIX); \
         s.bind(chr(0) + 'undora-check'); s.listen(); time.sleep(900)\"",
    ))?;
    let knock = format!("python3 ~/{name}/knock.py");
    machine.run(&soon(&format!("test \"$({})\" = open", user(&knock))))?;
    for (net, wanted) in [("--net", "PermissionError"), ("", "ConnectionRefusedError")] {
        let said = machine.run(&user(&format!(
            "undora contain --extension {name} {places}/extensions/{name} {places}/extension-data/{name} {net} -- \
             python3 knock.py"
        )))?;
        expect(said.ends_with(wanted), || format!("a room with {net:?} knocks and gets: {said}"))?;
    }
    machine.run(&user(&format!("plumora extension off {name}")))?;
    machine.run(&soon("! pgrep -u user -xf 'sh hello.sh'"))?;
    vm.take().unwrap().power_off()
}

/// A stick that comes and goes, and a network that asks for a password.
fn devices(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, false)?;
    machine.run("echo user:orange | chpasswd")?;
    machine.run(&soon("test -S /run/user/1000/plumora"))?;
    // Mako can tell what it shows.
    set(machine, "old-messages", "yes")?;
    machine.run(&shown_by("mako"))?;
    machine.plug_stick()?;
    machine.run(&soon("test -b /dev/disk/by-id/usb-*undora*"))?;
    machine.run(
        "mkfs.vfat -I -n STICK /dev/disk/by-id/usb-*undora* && mount /dev/disk/by-id/usb-*undora* /mnt && \
         echo hello > /mnt/letter.txt && umount /mnt",
    )?;
    machine.pull_stick()?;
    machine.run(&soon("! ls /dev/disk/by-id/usb-*undora*"))?;

    // At first there is only a question.
    let place = "findmnt -no TARGET -S LABEL=STICK";
    let asks = soon(&user("makoctl list | grep -q STICK"));
    machine.plug_stick()?;
    machine.run(&asks)?;
    machine.run(&format!("! {place}"))?;
    machine.pull_stick()?;
    machine.run(&soon(&user("! makoctl list | grep -q STICK")))?;
    // Then it opens by itself, but not behind the lock.
    machine.run(&user("echo stick=open > ~/.config/plumora/plugged-in"))?;
    machine.run("loginctl lock-sessions")?;
    machine.run(&soon("pgrep -x plumora-locked"))?;
    machine.plug_stick()?;
    machine.run(&asks)?;
    machine.run(&format!("! {place}"))?;
    machine.pull_stick()?;
    machine.run(&soon("! ls /dev/disk/by-id/usb-*undora*"))?;
    unlock(machine)?;
    machine.plug_stick()?;
    machine.run(&soon(place))?;
    let read = machine.run(&user(&format!("cat \"$({place})/letter.txt\"")))?;
    expect(read == "hello", || format!("the stick says: {read}"))?;
    // Somebody pulls it out without a word.
    machine.pull_stick()?;
    machine.run(&soon(&format!("! {place}")))?;

    // A network of a company, on a cable whose other end says nothing: NetworkManager asks for the password,
    // and goes on when it has got one.
    machine.run(
        "nmcli connection add type ethernet ifname near con-name company autoconnect no 802-1x.eap peap \
         802-1x.phase2-auth mschapv2 802-1x.identity mali 802-1x.password-flags 2 ipv4.method manual \
         ipv4.addresses 10.8.7.1/24 ipv6.method disabled && \
         ip link add near type veth peer name far && ip link set far up && ip link set near up && \
         nmcli device set near managed yes",
    )?;
    machine.run(&soon("nmcli -g GENERAL.STATE device show near | grep -q '^30'"))?;
    machine.run(&user(
        "systemd-run --user --quiet --wait --pipe busctl call org.freedesktop.NetworkManager /org/freedesktop/NetworkManager \
         org.freedesktop.NetworkManager ActivateConnection ooo \
         $(nmcli -g DBUS-PATH,NAME connection show | grep :company | cut -d : -f 1) \
         $(nmcli -g GENERAL.DBUS-PATH device show near) /",
    ))?;
    let changed =
        |change: &str| format!("journalctl -b -u NetworkManager | grep -q '(near): state change: {change}'");
    machine.run(&soon(&changed("[a-z]* -> need-auth")))?;
    // The question takes the keyboard when it stands on the screen, which nobody can see from here.
    for _ in 0..10 {
        machine.type_text("secret\n")?;
        if machine.run(&within(3, &changed("need-auth -> prepare"))).is_ok() {
            break;
        }
    }
    machine.run(&changed("need-auth -> prepare"))?;
    vm.take().unwrap().power_off()
}

/// The computer sleeps when nobody needs it, and not while a program works.
fn power(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, false)?;
    machine.run(&soon("systemd-inhibit --list --no-legend | grep -q swayidle"))?;
    // The desktop answers a moment after its helpers have started.
    machine.run(&soon(&user("plumora windows")))?;
    machine.run(
        "busctl call org.freedesktop.UPower /org/freedesktop/UPower org.freedesktop.UPower EnumerateDevices",
    )?;
    prepare_sleep(machine)?;
    // This is what happens when nobody has touched the computer for a while.
    let idle = user("plumora idle sleep");
    sleep_once(machine, &idle)?;

    // A film, as a browser says it. When it ends, the computer sleeps after all.
    // Without a name the connection would end at once, and the wish with it.
    let asks = "busctl --user call org.freedesktop.PowerManagement /org/freedesktop/PowerManagement/Inhibit \
                org.freedesktop.PowerManagement.Inhibit HasInhibit";
    machine.run(&user(
        "systemd-run --user --quiet --unit=film python3 -c \"import time; from gi.repository import Gio, GLib; \
         bus = Gio.bus_get_sync(Gio.BusType.SESSION); bus.call_sync('org.freedesktop.ScreenSaver', '/org/freedesktop/ScreenSaver', \
         'org.freedesktop.ScreenSaver', 'Inhibit', GLib.Variant('(ss)', ('Film', 'It plays')), None, 0, -1, None); \
         time.sleep(900)\"",
    ))?;
    machine.run(&soon(&user(&format!("{asks} | grep -q true"))))?;
    machine.run(&format!("rm /run/slept; {idle}"))?;
    // The desktop has read this order when it answers the next one. What it slept is counted below.
    machine.run(&user("plumora windows"))?;
    sleep_once(machine, &user("systemctl --user stop film"))?;

    // A program that must not be interrupted, such as an update.
    machine.run(
        "systemd-run --quiet --unit=work systemd-inhibit --what=sleep --who=Work --why=Work sleep 900",
    )?;
    machine.run(&soon("systemd-inhibit --list --no-legend | grep -q Work"))?;
    machine.run(&format!("rm /run/slept; {idle}"))?;
    machine.run(&user("plumora windows"))?;
    machine.run("systemctl stop work")?;
    sleep_once(machine, &idle)?;
    let times = machine.run("wc -l < /run/sleeps")?;
    expect(times == "3", || format!("it slept {times} times instead of 3"))?;
    vm.take().unwrap().power_off()
}

/// A command of the person at the screen, whose session it finds.
fn user(command: &str) -> String {
    format!(
        "runuser -u user -- env HOME=/home/user XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-0 \
         DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus LANG=th_TH.UTF-8 sh -c {}",
        quote(command)
    )
}

/// Waits until a command succeeds, but ends before the machine loses its patience.
fn soon(command: &str) -> String {
    within(50, command)
}

fn within(seconds: u32, command: &str) -> String {
    format!("timeout {seconds} sh -c {}", quote(&format!("until {command}; do sleep 0.2; done")))
}

/// Waits until this program shows the messages of others.
fn shown_by(program: &str) -> String {
    let owner = user(
        "busctl --user call org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus \
         GetConnectionUnixProcessID s org.freedesktop.Notifications",
    );
    soon(&format!("grep -qx {program} /proc/$({owner} | cut -d \" \" -f 2)/comm"))
}

/// Changes a setting of the desktop, which writes it down a moment later.
fn set(machine: &mut Vm, name: &str, value: &str) -> Result<(), String> {
    machine.run(&user(&format!("plumora setting {name} {value}")))?;
    machine.run(&soon(&format!("{} | grep -qx {name}={value}", user("plumora setting")))).map(|_| ())
}

/// Lets the kernel come back five seconds after everything stands still, instead of turning the computer off. All
/// that comes before is real. The last program to run writes down which locks are there.
fn prepare_sleep(machine: &mut Vm) -> Result<(), String> {
    machine
        .run(
            "echo freezer > /sys/power/pm_test && mkdir -p /usr/lib/systemd/system-sleep && \
             cd /usr/lib/systemd/system-sleep && \
             printf '#!/bin/sh\\ntest $1 != pre || pgrep -lx \"plumora-locked|gtklock\" | cut -d \" \" -f 2 | sort -u > /run/slept; test $1 != pre || echo >> /run/sleeps\\n' > check && \
             chmod 755 check",
        )
        .map(|_| ())
}

/// Does what makes the computer sleep, waits until it is awake again, and tells which locks stood.
fn sleep_once(machine: &mut Vm, command: &str) -> Result<String, String> {
    machine.run(&format!("rm -f /run/slept; {command}"))?;
    machine.run(&soon(
        "test -e /run/slept && test $(systemctl show -P ActiveState systemd-suspend) = inactive",
    ))?;
    machine.run("cat /run/slept")
}

/// Types the password. The lock takes a moment to stand, and another one after a wrong password.
fn unlock(machine: &mut Vm) -> Result<(), String> {
    let gone =
        "timeout 8 sh -c 'while pgrep -x \"plumora-guard|plumora-locked|gtklock\"; do sleep 0.2; done'";
    for _ in 0..5 {
        machine.press("esc")?;
        machine.type_text("orange\n")?;
        if machine.run(gone).is_ok() {
            return Ok(());
        }
    }
    Err("the password does not open the lock".to_string())
}

/// A program is tried out in a copy of the system: nothing of it is left, unless it is kept, and the
/// diary knows about it.
fn trial(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, false)?;
    machine.run("until pgrep -x plumora; do sleep 0.2; done")?;
    // In the folder of the games, where a program is found only as after a login.
    let program = "#!/bin/sh\\nset -e\\ntest ! -e $HOME/own.txt\\ntouch $HOME/left\\nfoot true\\n\
                   id -un > $XDG_RUNTIME_DIR/try-me\\n";
    machine.run(&format!(
        "cd /srv && mkdir -p new/DEBIAN new/usr/games new/usr/share/applications && \
         printf 'Package: try-me\\nVersion: 1\\nArchitecture: all\\nMaintainer: a <a@example.org>\\nDescription: A test\\n' > new/DEBIAN/control && \
         printf '[Desktop Entry]\\nType=Application\\nName=Try me\\nExec=try-me %%U\\n' > new/usr/share/applications/try-me.desktop && \
         printf '{program}' > new/usr/games/try-me && chmod 755 new/usr/games/try-me && \
         dpkg-deb --root-owner-group --build new try-me.deb && \
         (cat new/DEBIAN/control; echo Filename: ./try-me.deb; echo Size: $(stat -c %s try-me.deb); \
          echo SHA256: $(sha256sum try-me.deb | cut -d ' ' -f 1)) > Packages && \
         rm /etc/apt/sources.list.d/* && \
         echo 'deb [trusted=yes] file:/srv ./' > /etc/apt/sources.list.d/test.list && \
         touch /home/user/own.txt"
    ))?;
    let serve = "PKEXEC_UID=$(id -u user) undora try --serve try-me wayland-0 :0 C.UTF-8";
    let nothing = "test ! -e /.snapshots/try && test ! -e /home/user/left";
    // Someone who logs out meanwhile gives no answer, which keeps nothing.
    for answer in ["discard\\n", ""] {
        let said = machine.run(&format!("printf '{answer}' | {serve}"))?;
        expect(said == "ready\nended", || format!("the trial said: {said}"))?;
        let ran = machine.run("cat /run/user/$(id -u user)/try-me; rm /run/user/$(id -u user)/try-me")?;
        expect(ran == "user", || format!("it ran as {ran}"))?;
        machine.run(&format!("{nothing} && ! test -e /usr/games/try-me && ! dpkg -s try-me"))?;
    }
    expect(machine.run(&serve.replace("try-me", "no-such-program")).is_err(), || {
        "a trial of nothing goes well".to_string()
    })?;
    machine.run(nothing)?;

    let said = machine.run(&format!("printf 'keep\\n' | {serve}"))?;
    expect(said == "ready\nended\nkept", || format!("the trial said: {said}"))?;
    machine.run(&format!("{nothing} && dpkg -s try-me"))?;
    let diary = machine.run("runuser -u user -- undora diary")?;
    let newest = diary.lines().next().unwrap_or_default();
    expect(newest.contains("installed try-me") && newest.contains("[restore point "), || {
        format!("the diary says: {diary}")
    })?;
    vm.take().unwrap().power_off()
}

/// A newer Undora comes through apt from a signed repository, and the way back works. The key and
/// the newer version are made up for this; apart from that it is what a release does.
fn updates(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    make_updates(paths)?;
    let machine = start(paths, vm, false)?;
    machine.run(
        "mkdir -p /run/packages && modprobe 9pnet_virtio && \
         mount -t 9p -o trans=virtio,version=9p2000.L,ro packages /run/packages && \
         cp -r /run/packages/updates /srv/updates && umount /run/packages && \
         cp /srv/updates/key.asc /usr/share/keyrings/undora-archive-keyring.asc && \
         rm /etc/apt/sources.list.d/*",
    )?;
    // Someone who changes the repository gets nowhere without the key.
    machine.run(&source_of("changed"))?;
    expect(machine.run("apt-get update --error-on=any").is_err(), || {
        "apt took a repository that was changed".to_string()
    })?;
    expect(machine.run("apt-cache madison undora | grep 100.0").is_err(), || {
        "apt offers a version nobody signed".to_string()
    })?;

    let old = machine.run("dpkg-query -W -f '${Version}' undora")?;
    update_keeps_changes(machine)?;
    go_back_to(machine, &old)?;
    vm.take().unwrap().power_off()
}

/// Makes two repositories with a newer Undora: a good one, and one that somebody has changed.
fn make_updates(paths: &Paths) -> Result<(), String> {
    let folder = format!("{}/test-packages/updates", paths.cache);
    linux::script(&format!(
        r#"set -eu
rm -rf {folder}
mkdir -p {folder}
work=$(mktemp -d)
trap 'gpgconf --homedir "$work/key" --kill all; rm -rf "$work"' EXIT
mkdir -m 700 "$work/key"
export GNUPGHOME="$work/key"
gpg --batch --quiet --passphrase '' --quick-generate-key 'Undora test' ed25519 sign never
gpg --batch --armor --export > {folder}/key.asc
for package in undora plumora; do
    dpkg-deb --raw-extract {cache}/"$package"_*_{debian}.deb "$work/$package"
    sed -i -e 's/^Version: .*/Version: 99.0/' -e 's/plumora ([^)]*)/plumora (= 99.0)/' \
        -e 's/undora (<< [^)]*)/undora (<< 99.0)/' \
        "$work/$package/DEBIAN/control"
done
sed -i 's/VERSION_ID=".*"/VERSION_ID="99.0"/' "$work/undora/DEBIAN/postinst"
echo '# new' >> "$work/plumora/etc/xdg/plumora/foot/foot.ini"
echo '# new' >> "$work/plumora/etc/xdg/plumora/labwc/autostart"
for package in undora plumora; do
    dpkg-deb --root-owner-group -Zxz --build "$work/$package" "$work/${{package}}_99.0_{debian}.deb" >/dev/null
done
sh {tool} {folder}/good "$(gpg --list-keys --with-colons | awk -F: '/^fpr/ {{ print $10; exit }}')" "$work"/*_99.0_{debian}.deb
cp -r {folder}/good {folder}/changed
echo >> {folder}/changed/dists/trixie/InRelease
sed -i 's/^Version: .*/Version: 100.0/' {folder}/changed/dists/trixie/main/binary-{debian}/Packages
rm {folder}/changed/dists/trixie/main/binary-{debian}/Packages.gz"#,
        folder = quote(&folder),
        cache = quote(&paths.cache),
        debian = paths.arch.debian,
        tool = quote(&linux::path(&crate::image::project().join("tools/make-repository.sh"))?),
    ))?;
    Ok(())
}

/// The place where apt finds one of the two repositories.
fn source_of(place: &str) -> String {
    format!(
        "printf 'Types: deb\\nURIs: file:/srv/updates/{place}\\nSuites: trixie\\nComponents: main\\n\
         Signed-By: /usr/share/keyrings/undora-archive-keyring.asc\\n' > /etc/apt/sources.list.d/undora.sources"
    )
}

/// Installs the newer version. What a person has changed must survive.
fn update_keeps_changes(machine: &mut Vm) -> Result<(), String> {
    machine.run(
        "systemctl disable --now undora-files.timer && echo '# mine' >> /etc/xdg/plumora/foot/foot.ini",
    )?;
    // `sed -i` replaces the link by a file of its own.
    machine.run("sed -i '$a# mine' /etc/greetd/config.toml && test ! -L /etc/greetd/config.toml")?;
    machine.run(&source_of("good"))?;
    machine.run("apt-get update --error-on=any")?;
    // The desktop says so with a message that waits for a click, and does not say it twice.
    let list = machine.run("undora updates")?;
    expect(list.contains("undora 99.0") && list.contains("plumora 99.0"), || format!("the updates: {list}"))?;
    machine.run(
        "tell='runuser -u user -- env HOME=/home/user XDG_RUNTIME_DIR=/run/user/1000 \
         DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus undora updates tell'; \
         timeout 5 $tell; test $? = 124 && grep -q 'undora 99.0' /home/user/.cache/undora-updates && timeout 5 $tell",
    )?;
    machine.run("runuser -u user -- env XDG_RUNTIME_DIR=/run/user/1000 systemctl --user is-active undora-updates.timer")?;
    machine.run_for(
        "DEBIAN_FRONTEND=noninteractive apt-get -o Dpkg::Options::=--force-confdef \
         -o Dpkg::Options::=--force-confold -y upgrade",
        DOWNLOAD,
    )?;
    let version = "dpkg-query -W -f '${Version}' undora plumora; . /etc/os-release; echo \" $VERSION_ID\"";
    let now = machine.run(version)?;
    expect(now == "99.099.0 99.0", || format!("after the update it is {now}"))?;
    machine.run("cd /etc/xdg/plumora/foot && grep -q '# mine' foot.ini && ! grep -q '# new' foot.ini")?;
    machine.run("grep -q '# mine' /etc/greetd/config.toml")?;
    machine.run("grep -q '# new' /etc/xdg/plumora/labwc/autostart && test -z \"$(dpkg --audit)\"")?;
    expect(machine.run("systemctl is-enabled undora-files.timer").is_err(), || {
        "the update turned on what the person had turned off".to_string()
    })?;
    // Debian's files wait beside those of Undora, and nobody removes the desktop by accident.
    machine.run("test -s /etc/greetd/config.toml.debian && grep -q '^ID=debian' /etc/os-release.debian")?;
    for package in ["undora", "plumora"] {
        expect(machine.run(&format!("apt-get remove -y {package}")).is_err(), || {
            format!("apt removed {package}")
        })?;
    }
    Ok(())
}

/// Goes back to the restore point of the update, and with it to the old version.
fn go_back_to(machine: &mut Vm, old: &str) -> Result<(), String> {
    let points = machine.run("undora restore-point list")?;
    let point = points
        .lines()
        .find(|line| line.contains("apt-get"))
        .and_then(|line| line.split_whitespace().next())
        .ok_or_else(|| format!("the update made no restore point:\n{points}"))?
        .to_string();
    let desktop = "systemctl is-system-running --wait; until pgrep -x plumora; do sleep 0.2; done";
    machine.reboot()?;
    machine.run(desktop)?;
    machine.run(&format!("undora restore-point restore {point}"))?;
    machine.reboot()?;
    machine.run(desktop)?;
    let now = machine.run("dpkg-query -W -f '${Version}' undora")?;
    expect(now == old, || format!("after going back it is {now} instead of {old}"))?;
    Ok(())
}

/// The programs that Debian keeps apart can be found only after a person has turned them on.
fn non_free(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, true)?;
    machine.run_for("apt-get update", DOWNLOAD)?;
    // `apt-cache show` also succeeds for a name without any version.
    let known = match paths.arch.debian {
        "amd64" => "apt-cache madison unrar | grep -q . && apt-cache madison steam-installer | grep -q .",
        // Steam is only there for Intel processors.
        _ => "apt-cache madison unrar | grep -q .",
    };
    expect(machine.run(known).is_err(), || "they are there from the start".to_string())?;
    machine.run_for("undora non-free on", DOWNLOAD)?;
    machine.run(known)?;
    machine.run_for("apt-get install -y unrar && command -v unrar", DOWNLOAD)?;
    machine.run("undora non-free off && ! test -e /etc/apt/sources.list.d/undora-non-free.sources")?;
    machine.run("undora non-free off")?;
    // Without a network nothing is left half done.
    machine.run("ip link set $(ip -o route get 10.0.2.2 | sed -E 's/.* dev ([^ ]+).*/\\1/') down")?;
    expect(machine.run_for("undora non-free on", DOWNLOAD).is_err(), || {
        "it did not say that it failed".to_string()
    })?;
    machine.run("! test -e /etc/apt/sources.list.d/undora-non-free.sources")?;
    vm.take().unwrap().power_off()
}

/// What a person feels: how long the start takes, and what is left for their programs.
fn speed(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, false)?;
    machine.run("systemctl is-system-running --wait; until pgrep -x plumora; do sleep 0.2; done; sleep 8")?;
    let time = machine.run("systemd-analyze | head -1")?;
    let kilobytes = |machine: &mut Vm, command: &str| -> Result<u64, String> {
        let text = machine.run(command)?;
        text.parse::<u64>().map_err(|_| format!("{command} said: {text}"))
    };
    // What only this program has and Linux cannot take back; pages of files on the disk it can.
    let own = "awk '/^Private_Dirty:/ {print $2}' /proc/$(pgrep -x plumora)/smaps_rollup";
    let desktop = kilobytes(machine, own)?;
    let used = kilobytes(machine, "awk '/^MemTotal/ {t=$2} /^MemAvailable/ {print t-$2}' /proc/meminfo")?;
    let before = machine.run("pgrep -x plumora")?;
    // Views that are closed give back what they took.
    machine.run(
        "for view in menu panel overview settings; do for _ in 1 2; do runuser -u user -- env HOME=/home/user \
         XDG_RUNTIME_DIR=/run/user/$(id -u user) WAYLAND_DISPLAY=wayland-0 plumora $view; sleep 1; done; done; sleep 5",
    )?;
    let later = kilobytes(machine, own)?;
    // One that has started again would look as small as before.
    let after = machine.run("pgrep -x plumora")?;
    expect(before == after, || "the desktop has ended and started again".to_string())?;
    println!(
        "        {time}\n        desktop {} MB, after its views {} MB, everything {} MB",
        desktop / 1024,
        later / 1024,
        used / 1024
    );
    machine
        .run("systemctl is-active systemd-oomd fstrim.timer; swapon --show=NAME --noheadings | grep zram")?;
    // Of these the icons on the desktop are 29 MB: see docs/ROADMAP.md.
    expect(desktop < 120 * 1024, || format!("the desktop takes {} MB", desktop / 1024))?;
    expect(later < 150 * 1024, || format!("the desktop keeps {} MB after its views", later / 1024))?;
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
    let empty = "find /home/user/.cache/plumora/icons -size 0 | wc -l";
    machine.run("until ls /home/user/.cache/plumora/icons/*.png; do sleep 0.2; done; sleep 5; systemctl stop undora-session")?;
    machine.run("truncate -s 0 /home/user/.cache/plumora/icons/*.png")?;
    let before = machine.run(empty)?;
    machine.run("systemctl start undora-session; until pgrep -x plumora; do sleep 0.2; done; sleep 8")?;
    let after = machine.run(empty)?;
    expect(before != "0" && after == "0", || format!("{after} of {before} empty pictures are left"))?;
    vm.take().unwrap().power_off()
}

/// The power goes away in the middle of an installation, the disk is full, and a program takes all memory.
fn accidents(paths: &Paths, vm: &mut Option<Vm>) -> Result<(), String> {
    let machine = start(paths, vm, true)?;
    online(machine)?;
    machine.run_for("apt-get update", DOWNLOAD)?;
    machine.run_for("apt-get install -y --download-only gimp", DOWNLOAD)?;
    machine.run("echo kept > /home/user/letter; sync")?;
    machine.run(
        "(DEBIAN_FRONTEND=noninteractive apt-get install -y gimp > /dev/null 2>&1 &); \
         timeout 50 sh -c 'until dpkg --audit | grep -q .; do sleep 0.1; done'",
    )?;
    machine.lose_power()?;
    machine.run("systemctl is-system-running --wait && test $(cat /home/user/letter) = kept")?;
    machine.run("btrfs device stats --check / > /dev/null && undora restore-point list | grep -w gimp")?;
    // What `undora doctor` tells people to do.
    let advice = machine.run("undora doctor")?;
    expect(advice.contains("dpkg --configure -a"), || format!("the doctor sees nothing: {advice}"))?;
    let repair = "dpkg --configure -a && apt-get --fix-broken install -y && apt-get install -y gimp";
    machine.run_for(&format!("export DEBIAN_FRONTEND=noninteractive; {repair}"), DOWNLOAD)?;
    machine.run("test -z \"$(dpkg --audit)\" && test -x /usr/bin/gimp")?;

    // A full disk: the settings stay whole, and there is a way out.
    let settings = "find /home/user/.config/plumora /etc/passwd /etc/undora -type f -exec md5sum {} + | sort";
    let before = machine.run(settings)?;
    let _ = machine.run_for("cat /dev/zero > /home/user/large; sync", DOWNLOAD);
    let _ = machine.run("undora restore-point create on a full disk");
    let _ = machine.run("systemctl restart undora-session; sleep 8");
    machine.run("pgrep -x plumora")?;
    let after = machine.run(settings)?;
    expect(before == after, || format!("a full disk has changed the settings: {before} and {after}"))?;
    machine.run("rm /home/user/large; sync; undora restore-point create after a full disk")?;

    // Kernels that change, and little room on the EFI partition: the oldest automatic point goes for the new one.
    let changed = "echo x >> /boot/initrd.img-$(uname -r); undora restore-point before-apt";
    machine.run_for(
        &format!("cp /boot/initrd.img-$(uname -r) /root/initrd; ({changed}) && ({changed})"),
        DOWNLOAD,
    )?;
    let oldest = machine.run("undora restore-point list | tail -n 1 | awk '{ print $1 }'")?;
    machine.run_for(
        "free=$(df --output=avail -k /efi | tail -n 1); head -c $((free - 160000))K /dev/zero > /efi/filling; sync",
        DOWNLOAD,
    )?;
    machine.run_for(changed, DOWNLOAD)?;
    expect(machine.run(&format!("undora restore-point list | grep -w '^ *{oldest}'")).is_err(), || {
        "the oldest restore point still fills the EFI partition".to_string()
    })?;
    machine.run("rm /efi/filling; cp /root/initrd /boot/initrd.img-$(uname -r); sync")?;

    // A program that takes all memory ends, and the desktop does not.
    let desktop = machine.run("pgrep -x plumora")?;
    let hungry = "runuser -u user -- env XDG_RUNTIME_DIR=/run/user/$(id -u user) systemd-run --user --quiet --wait \
                  tail /dev/zero";
    expect(machine.run_for(hungry, Duration::from_secs(180)).is_err(), || {
        "it found enough memory".to_string()
    })?;
    let left = machine.run("pgrep -x plumora")?;
    expect(desktop == left, || "the desktop had to go for a hungry program".to_string())?;
    machine.run("systemctl is-system-running --wait")?;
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

/// Takes the main kernel away, as on a computer that has not got it yet, and returns the other one.
/// Debian does not let go of a kernel that runs, so the spare one starts first.
fn only_spare_kernel(machine: &mut Vm, debian: &str) -> Result<String, String> {
    let main = machine.run("uname -r")?;
    let spare = machine.run(&format!("ls /boot/vmlinuz-* | sed 's|.*/vmlinuz-||' | grep -vxF '{main}'"))?;
    machine.run(&format!("bootctl set-oneshot undora-{spare}.conf"))?;
    machine.reboot()?;
    expect_kernel(machine, &spare)?;
    machine.run_for(
        &format!("DEBIAN_FRONTEND=noninteractive apt-get purge -y linux-image-{debian} linux-image-{main}"),
        DOWNLOAD,
    )?;
    machine.reboot()?;
    machine.run("systemctl is-system-running --wait")?;
    machine
        .run("undora restore-point list | awk '{ print $1 }' | xargs -r -n 1 undora restore-point delete")?;
    expect_kernel(machine, &spare)?;
    Ok(spare)
}

/// Installs a kernel of another version and returns that version.
fn install_other_kernel(machine: &mut Vm, debian: &str) -> Result<String, String> {
    online(machine)?;
    machine.run_for("apt-get update", DOWNLOAD)?;
    let package = machine.run(&format!(
        "apt-cache depends linux-image-{debian}=$(apt-cache madison linux-image-{debian} | grep backports | head -1 | cut -d'|' -f2 | tr -d ' ') | sed -n 's/.*Depends: \\(linux-image-\\)/\\1/p' | head -1",
    ))?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_runs_every_check() {
        let workflow = include_str!("../../../.github/workflows/ci.yml");
        let list = workflow.split_once("for check in ").unwrap().1.split_once(';').unwrap().0;
        let list: Vec<_> = list.split_whitespace().filter(|word| *word != "\\").collect();
        assert_eq!(list, CHECKS.map(|(name, _)| name));
        // Each of them alone, though a part of a name is enough.
        for name in list {
            assert_eq!(CHECKS.iter().filter(|(check, _)| check.contains(name)).count(), 1, "{name}");
        }
    }

    #[test]
    fn a_command_goes_whole_through_the_shells() {
        // Without `runuser`, which needs the person.
        let run = |command: &str| linux::script(&command.replace("runuser -u user -- ", ""));
        let said = user("printf '%s ' \"it's\" \"$HOME\" \"$(echo \"a  b\")\"");
        assert_eq!(run(&said).unwrap(), "it's /home/user a  b");
        assert_eq!(run(&user(&user("echo '$HOME' $XDG_RUNTIME_DIR"))).unwrap(), "$HOME /run/user/1000");
        run(&soon(&user("test \"$HOME\" = '/home/user'"))).unwrap();
        run(&soon(&format!("! {}", user("false")))).unwrap();
        assert!(run(&within(1, "false")).is_err());
    }
}
