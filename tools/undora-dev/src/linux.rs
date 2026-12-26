//! Runs Linux programs: directly on Linux, through WSL on Windows.

use std::path::Path;
use std::process::{Command, Stdio};

/// A command that runs `program` on the Linux side.
pub fn command(program: &str) -> Command {
    if cfg!(windows) {
        let mut command = Command::new("wsl.exe");
        // Without this, wsl.exe reports its own errors in UTF-16.
        command.env("WSL_UTF8", "1");
        if let Ok(distro) = std::env::var("UNDORA_WSL_DISTRO") {
            command.args(["-d", &distro]);
        }
        command.args(["-u", "root", "--exec", program]);
        command
    } else {
        Command::new(program)
    }
}

/// Runs a shell script on the Linux side and returns what it printed.
pub fn script(text: &str) -> Result<String, String> {
    let output = command("sh")
        .args(["-c", text])
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("cannot start a Linux shell: {error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if output.status.success() {
        Ok(stdout)
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(format!("{}\n{}", stdout, stderr.trim()).trim().to_string())
    }
}

/// Runs a program of this computer on the Linux side; cargo uses this to run tests.
pub fn execute(program: &str, arguments: &[&str]) -> Result<(), String> {
    let status = command(&path(Path::new(program))?).args(arguments).status();
    match status {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("{program}: {status}")),
        Err(error) => Err(format!("{program}: {error}")),
    }
}

/// The path by which the Linux side sees a path of this computer.
pub fn path(path: &Path) -> Result<String, String> {
    let text = path.to_str().ok_or("the project path is not valid Unicode")?;
    if cfg!(windows) { wsl_path(text) } else { Ok(text.to_string()) }
}

fn wsl_path(text: &str) -> Result<String, String> {
    let text = text.strip_prefix(r"\\?\").unwrap_or(text);
    let mut chars = text.chars();
    match (chars.next(), chars.next(), chars.next()) {
        (Some(drive), Some(':'), Some('\\' | '/')) if drive.is_ascii_alphabetic() => {
            let rest = text[3..].replace('\\', "/");
            Ok(format!("/mnt/{}/{rest}", drive.to_ascii_lowercase()))
        }
        _ => Err(format!("{text} is not on a Windows drive that WSL can see")),
    }
}

/// Quotes a text as one word for `sh`.
pub fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_paths_become_wsl_paths() {
        assert_eq!(wsl_path(r"D:\os kernels\x").unwrap(), "/mnt/d/os kernels/x");
        assert_eq!(wsl_path(r"\\?\C:\a").unwrap(), "/mnt/c/a");
        assert_eq!(wsl_path("e:/a/b").unwrap(), "/mnt/e/a/b");
        assert!(wsl_path(r"\\server\share").is_err());
        assert!(wsl_path("").is_err());
        assert!(wsl_path("ก:\\a").is_err());
    }

    #[test]
    fn quoting_survives_quotes() {
        assert_eq!(quote("a b"), "'a b'");
        assert_eq!(quote("it's"), r"'it'\''s'");
    }
}
