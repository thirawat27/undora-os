//! The one way to call apt and dpkg where no person sits at a terminal.

use crate::run::output;
use std::ffi::{c_int, c_short};
use std::fs::File;
use std::os::fd::AsRawFd;
use std::time::{Duration, Instant};

/// Nobody could answer a question, and a package that waits for one stays half installed. Files
/// that a person has changed stay as they are. Another program that works with apt gets two minutes.
pub const GET: &str = "env DEBIAN_FRONTEND=noninteractive apt-get -q -y -o DPkg::Lock::Timeout=120 \
                       -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold";
/// An update that needs a new package, as each new kernel is one.
pub const UPGRADE: &str = "--with-new-pkgs upgrade";

/// These two minutes, for what has to wait before it calls apt.
pub const PATIENCE: Duration = Duration::from_secs(120);
/// Whoever changes packages holds this from the first step to the last one.
const LOCK: &str = "/var/lib/dpkg/lock-frontend";

/// Runs `apt-get`. The words of `verb` are divided by spaces.
pub fn get(options: &[&str], verb: &str, packages: &[&str]) -> Result<String, String> {
    let words: Vec<&str> = GET.split(' ').chain(options.iter().copied()).chain(verb.split(' ')).collect();
    let packages = if packages.is_empty() { Vec::new() } else { [&["--"], packages].concat() };
    output(words[0], &[&words[1..], &packages].concat())
}

/// Finishes the packages that were only unpacked.
pub fn configure() -> Result<String, String> {
    let words = ["DEBIAN_FRONTEND=noninteractive", "dpkg", "--force-confdef", "--force-confold"];
    output("env", &[&words[..], &["--configure", "-a"]].concat())
}

/// Whether a package is installed, such as `wine32:i386`.
pub fn has(package: &str) -> bool {
    output("dpkg-query", &["-W", "-f", "${db:Status-Status}", "--", package])
        .is_ok_and(|state| state == "installed")
}

/// Works out what apt would do while nobody changes packages. In the middle of a change apt counts
/// what is half installed as there, and says that nothing would change.
pub fn when_idle<T>(longest: Duration, work: impl Fn() -> T) -> Result<T, String> {
    when_free(LOCK, longest, work)
}

fn when_free<T>(lock: &str, longest: Duration, work: impl Fn() -> T) -> Result<T, String> {
    let start = Instant::now();
    loop {
        if !is_held(lock) {
            let result = work();
            // Somebody may have begun meanwhile.
            if !is_held(lock) {
                return Ok(result);
            }
        }
        if start.elapsed() >= longest {
            return Err("other packages are being changed right now; ask again when that is done".to_string());
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// Whether another program holds a lock of dpkg. Only root can see that.
fn is_held(path: &str) -> bool {
    /// `struct flock` of 64-bit Linux.
    #[repr(C)]
    struct Lock {
        kind: c_short,
        whence: c_short,
        start: i64,
        length: i64,
        process: c_int,
    }
    const GET: c_int = 5; // F_GETLK
    const WRITE: c_short = 1; // F_WRLCK
    const NONE: c_short = 2; // F_UNLCK
    unsafe extern "C" {
        fn fcntl(file: c_int, command: c_int, ...) -> c_int;
    }
    let Ok(file) = File::open(path) else { return false };
    let mut lock = Lock { kind: WRITE, whence: 0, start: 0, length: 0, process: 0 };
    // SAFETY: the file is open and `lock` is valid until the call is over.
    let answer = unsafe { fcntl(file.as_raw_fd(), GET, &raw mut lock) };
    answer == 0 && lock.kind != NONE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_is_asked_about_a_file() {
        let words: Vec<&str> = GET.split(' ').collect();
        assert!(words.iter().all(|word| !word.is_empty()));
        for wanted in ["DEBIAN_FRONTEND=noninteractive", "Dpkg::Options::=--force-confold", "-y"] {
            assert!(words.contains(&wanted), "{wanted}");
        }
        assert!(words.contains(&format!("DPkg::Lock::Timeout={}", PATIENCE.as_secs()).as_str()));
        // apt itself understands them.
        let known = get(&["-s"], UPGRADE, &[]);
        assert!(known.is_ok(), "{known:?}");
    }

    #[test]
    fn nothing_is_worked_out_in_the_middle_of_a_change() {
        let path = std::env::temp_dir().join(format!("undora-lock-{}", std::process::id()));
        std::fs::write(&path, "").unwrap();
        let lock = path.to_str().unwrap();
        let longest = Duration::from_secs(20);
        // As apt takes it. The program says when it has the lock, and ends with its input.
        let hold = "import fcntl, sys; f = open(sys.argv[1], 'w'); fcntl.lockf(f, fcntl.LOCK_EX); \
                    print(flush=True); sys.stdin.read()";
        let mut other = std::process::Command::new("python3")
            .args(["-c", hold, lock])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        std::io::Read::read_exact(other.stdout.as_mut().unwrap(), &mut [0]).unwrap();
        assert!(when_free(lock, Duration::ZERO, || ()).unwrap_err().contains("ask again"));
        let answer = std::thread::scope(|scope| {
            let answer = scope.spawn(|| when_free(lock, longest, || is_held(lock)));
            std::thread::sleep(Duration::from_millis(300));
            assert!(!answer.is_finished());
            drop(other.stdin.take());
            answer.join().unwrap()
        });
        assert_eq!(answer, Ok(false));
        other.wait().unwrap();
        assert_eq!(when_free("/no/such/lock", Duration::ZERO, || 1), Ok(1));
        std::fs::remove_file(path).unwrap();
    }
}
