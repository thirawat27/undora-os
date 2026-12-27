//! The command line of `undora`, which for a person is one command, also where two programs do its work.

use std::ffi::OsString;
use std::process::ExitCode;

/// Does what the words behind the name of this program ask for, and ends as programs do.
pub fn run(command: impl FnOnce(&[&str]) -> Result<String, String>) -> ExitCode {
    let result = texts(std::env::args_os().skip(1)).and_then(|arguments| {
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        command(&arguments)
    });
    match result {
        Ok(text) => {
            if !text.is_empty() {
                println!("{text}");
            }
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("undora: {message}");
            ExitCode::FAILURE
        }
    }
}

/// The answer to what neither of them knows, with the lines of all commands.
pub fn unknown(commands: &str) -> Result<String, String> {
    Err(format!("unknown command\nUsage: undora <command>\n\n{commands}"))
}

/// The arguments as texts. The name of a file can be other bytes, such as one from an old disk.
fn texts(arguments: impl Iterator<Item = OsString>) -> Result<Vec<String>, String> {
    let text = |argument: OsString| {
        argument.into_string().map_err(|argument| {
            format!("{}: this name is not valid Unicode; rename it first", argument.display())
        })
    };
    arguments.map(text).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_is_no_text_is_an_error() {
        use std::os::unix::ffi::OsStringExt;
        let argument = |bytes: &[u8]| std::ffi::OsString::from_vec(bytes.to_vec());
        assert_eq!(texts([argument(b"send"), argument("ก".as_bytes())].into_iter()).unwrap(), ["send", "ก"]);
        assert!(texts([argument(b"a\xff.txt")].into_iter()).unwrap_err().contains("not valid Unicode"));
    }
}
