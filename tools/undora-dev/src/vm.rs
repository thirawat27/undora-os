//! A virtual machine that is controlled through its serial port.

use crate::image::Paths;
use crate::linux::{self, quote};
use std::io::{Read, Write};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

/// Until the login of a machine that starts; the limit in the design is 120 seconds.
const BOOT_LIMIT: Duration = Duration::from_secs(120);
/// A machine that everything else failed to stop ends by itself after this many seconds.
const HARD_LIMIT: u32 = 1800;
/// How much longer everything may take in a machine without KVM.
const EMULATED: u32 = 10;
const PROMPT: &str = "root@undora:~#";

pub struct Vm {
    child: Child,
    input: ChildStdin,
    output: Receiver<Vec<u8>>,
    /// What came from the serial port, of which the last letter may not be complete.
    bytes: Vec<u8>,
    /// The text of it that has not been used yet.
    pending: String,
    /// Everything that came from the serial port, for the report of a failure.
    pub log: String,
    directory: String,
    name: String,
    commands: u32,
    /// What every limit is multiplied by.
    patience: u32,
}

impl Vm {
    /// Switches a machine on, with a throwaway copy of the image; `log_in` comes next.
    pub fn start(paths: &Paths, network: bool) -> Result<Vm, String> {
        Self::start_on(paths, network, false)
    }

    /// The same on a machine with Secure Boot, which knows the keys of Microsoft as most computers do.
    pub fn start_checked(paths: &Paths) -> Result<Vm, String> {
        Self::start_on(paths, false, true)
    }

    fn start_on(paths: &Paths, network: bool, checked: bool) -> Result<Vm, String> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("undora-test-{}-{number}", std::process::id());
        let directory = format!("{}/{name}", paths.cache);
        let network = if network { "user,model=virtio-net-pci" } else { "none" };
        let arch = paths.arch;
        let patience = if arch.is_native() { 1 } else { EMULATED };
        let script = format!(
            "set -e; mkdir -p {dir} {packages}/lists {packages}/archives; cd {dir}
qemu-img create -q -f qcow2 -b {image} -F raw disk.qcow2
cp {memory} vars.fd
exec timeout -k 5 {limit} qemu-system-{processor} {machine} -name {name} -nic {network} \
-drive if=pflash,format=raw,file=vars.fd -drive if=virtio,format=qcow2,file=disk.qcow2 \
-virtfs local,path={packages},mount_tag=packages,security_model=none \
-display none -monitor none -serial stdio",
            packages = quote(&format!("{}/test-packages", paths.cache)),
            dir = quote(&directory),
            image = quote(&paths.image),
            memory = if checked { arch.firmware.checked_memory } else { arch.firmware.memory },
            limit = HARD_LIMIT * patience,
            processor = arch.name,
            machine = arch.machine(checked),
        );
        let mut child = linux::command("sh")
            .args(["-c", &script])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|error| format!("cannot start QEMU: {error}"))?;
        let input = child.stdin.take().unwrap();
        let mut stdout = child.stdout.take().unwrap();
        let (sender, output) = channel();
        std::thread::spawn(move || {
            let mut buffer = [0; 4096];
            while let Ok(count @ 1..) = stdout.read(&mut buffer) {
                if sender.send(buffer[..count].to_vec()).is_err() {
                    break;
                }
            }
        });
        Ok(Vm {
            child,
            input,
            output,
            bytes: Vec::new(),
            pending: String::new(),
            log: String::new(),
            directory,
            name,
            commands: 0,
            patience,
        })
    }

    /// Waits until the machine has started, and takes over its console.
    pub fn log_in(&mut self) -> Result<(), String> {
        self.log_in_within(BOOT_LIMIT)
    }

    fn log_in_within(&mut self, limit: Duration) -> Result<(), String> {
        self.wait_for(PROMPT, limit).map_err(|error| format!("no login: {error}"))?;
        // A plain shell without echo, so that only the output of commands comes back.
        self.send("exec env TERM=dumb PS1= PS2= sh")?;
        // The messages of the kernel stay in the journal, not between the output.
        self.send("stty -echo cols 500; dmesg -n 3")?;
        self.run("true").map(|_| ())
    }

    /// Runs a command as root and returns its output; fails if the command fails.
    pub fn run(&mut self, command: &str) -> Result<String, String> {
        self.run_for(command, Duration::from_secs(60))
    }

    pub fn run_for(&mut self, command: &str, limit: Duration) -> Result<String, String> {
        self.commands += 1;
        let number = self.commands;
        // The number is an argument of printf: the echo of this line never looks like a marker.
        self.send(&format!(
            "printf '\\n<<%s>>\\n' {number}; ( {command} ) 2>&1; printf '\\n<<%s=%s>>\\n' {number} $?"
        ))?;
        self.wait_for(&format!("\n<<{number}>>"), limit).map_err(|e| format!("`{command}`: {e}"))?;
        let mut output = self
            .wait_for(&format!("\n<<{number}="), limit)
            .map_err(|error| format!("`{command}`: {error}"))?;
        let status = self.wait_for(">>", limit)?;
        output = output.replace('\r', "").trim().to_string();
        if status == "0" { Ok(output) } else { Err(format!("`{command}` ended with {status}: {output}")) }
    }

    /// Gives apt what earlier tests have downloaded. It still checks every file as if it were new.
    pub fn load_packages(&mut self) -> Result<(), String> {
        self.run(
            "mkdir -p /run/packages && modprobe 9pnet_virtio && \
             mount -t 9p -o trans=virtio,version=9p2000.L,msize=262144 packages /run/packages && \
             cp -r /run/packages/lists/. /var/lib/apt/lists/ && \
             cp -r /run/packages/archives/. /var/cache/apt/archives/ && umount /run/packages",
        )
        .map(|_| ())
    }

    /// Keeps what apt has downloaded for the next test. Files appear complete or not at all.
    pub fn save_packages(&mut self) -> Result<(), String> {
        self.run(
            "mkdir -p /run/packages && modprobe 9pnet_virtio && \
             mount -t 9p -o trans=virtio,version=9p2000.L,msize=262144 packages /run/packages && \
             for file in /var/cache/apt/archives/*.deb /var/lib/apt/lists/*Packages /var/lib/apt/lists/*InRelease; do \
             case $file in *.deb) to=archives;; *) to=lists;; esac; name=${file##*/}; \
             if [ -f \"$file\" ] && ! cmp -s \"$file\" \"/run/packages/$to/$name\"; then \
             cp \"$file\" \"/run/packages/$to/.$$.$name\" && mv \"/run/packages/$to/.$$.$name\" \"/run/packages/$to/$name\"; \
             fi; done; umount /run/packages",
        )
        .map(|_| ())
    }

    pub fn reboot(&mut self) -> Result<(), String> {
        self.reboot_for(BOOT_LIMIT)
    }

    /// The same for a system that fails some times first.
    pub fn reboot_for(&mut self, limit: Duration) -> Result<(), String> {
        self.pending.clear();
        self.send("systemctl reboot")?;
        self.log_in_within(limit)
    }

    /// Ends the first program of the system; the machine has to come back by itself.
    pub fn crash(&mut self) -> Result<(), String> {
        self.pending.clear();
        self.send("kill -SEGV 1")?;
        self.log_in_within(BOOT_LIMIT)
    }

    /// The power goes away and comes back: nothing that waits for the disk is written.
    pub fn lose_power(&mut self) -> Result<(), String> {
        self.pending.clear();
        self.send("echo b > /proc/sysrq-trigger")?;
        self.log_in_within(BOOT_LIMIT)
    }

    /// Shuts the machine down properly and waits until QEMU has ended.
    pub fn power_off(mut self) -> Result<(), String> {
        self.send("systemctl poweroff")?;
        let end = Instant::now() + Duration::from_secs(60) * self.patience;
        while Instant::now() < end {
            if self.child.try_wait().map_err(|error| error.to_string())?.is_some() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Err("the machine did not power off within 60 seconds".to_string())
    }

    fn send(&mut self, line: &str) -> Result<(), String> {
        self.input
            .write_all(format!("{line}\n").as_bytes())
            .and_then(|()| self.input.flush())
            .map_err(|error| format!("the machine is gone: {error}"))
    }

    /// Waits for a text and returns what came before it.
    fn wait_for(&mut self, text: &str, limit: Duration) -> Result<String, String> {
        let limit = limit * self.patience;
        let end = Instant::now() + limit;
        loop {
            if let Some(before) = take_until(&mut self.pending, text) {
                return Ok(before);
            }
            match self.output.recv_timeout(end.saturating_duration_since(Instant::now())) {
                Ok(bytes) => {
                    // A letter can end in the next part.
                    self.bytes.extend(bytes);
                    let end = match std::str::from_utf8(&self.bytes) {
                        Err(error) if error.error_len().is_none() => error.valid_up_to(),
                        _ => self.bytes.len(),
                    };
                    let whole: Vec<u8> = self.bytes.drain(..end).collect();
                    let part = String::from_utf8_lossy(&whole).replace('\r', "");
                    self.pending += &part;
                    self.log += &part;
                }
                Err(RecvTimeoutError::Timeout) => {
                    return Err(format!("nothing after {} seconds", limit.as_secs()));
                }
                Err(RecvTimeoutError::Disconnected) => return Err("QEMU has ended".to_string()),
            }
        }
    }
}

impl Drop for Vm {
    fn drop(&mut self) {
        // Killing wsl.exe would leave QEMU running, so the Linux side ends it by its name.
        let _ = linux::script(&format!(
            "pkill -KILL -f -- '-name {}[ ]' || true; rm -rf {}",
            self.name,
            quote(&self.directory)
        ));
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Boots the image for a person, in this terminal. Changes are thrown away.
pub fn run(paths: &Paths) -> Result<(), String> {
    println!("Starting Undora. Changes are lost when it ends. To stop at once: Ctrl+A, then X.");
    let script = format!(
        "set -e; dir=$(mktemp -d {}/run-XXXXXX); trap 'rm -rf \"$dir\"' EXIT
cp {} \"$dir/vars.fd\"
TMPDIR=\"$dir\" qemu-system-{} {} -nic user,model=virtio-net-pci \
-drive if=pflash,format=raw,file=\"$dir/vars.fd\" \
-drive if=virtio,format=raw,snapshot=on,file={} -display none -serial mon:stdio",
        quote(&paths.cache),
        paths.arch.firmware.memory,
        paths.arch.name,
        paths.arch.machine(false),
        quote(&paths.image),
    );
    let status = linux::command("sh")
        .args(["-c", &script])
        .status()
        .map_err(|error| format!("cannot start QEMU: {error}"))?;
    if status.success() { Ok(()) } else { Err("QEMU failed; its messages are above".to_string()) }
}

fn take_until(pending: &mut String, text: &str) -> Option<String> {
    let start = pending.find(text)?;
    let before = pending[..start].to_string();
    pending.drain(..start + text.len());
    Some(before)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_taken_once_and_the_rest_stays() {
        let mut pending = "one<<1>>two".to_string();
        assert_eq!(take_until(&mut pending, "<<2>>"), None);
        assert_eq!(take_until(&mut pending, "<<1>>").as_deref(), Some("one"));
        assert_eq!(pending, "two");
    }
}
