//! The command line of `undora`, which for a person is one command, also where two programs do its work.

use std::ffi::OsString;
use std::process::ExitCode;

/// The commands of both programs. A person sees them as one list, whichever of the two prints it.
pub const USAGE: &str = "\
Usage: undora <command>

  restore-point create [reason]   keeps the system as it is now
  restore-point list              shows what you can go back to
  restore-point restore <number>  goes back, with the next start
  restore-point delete <number>
  state export <folder> [file...] writes the programs, the settings and these dotfiles down
  state diff <folder>             shows what this computer lacks
  state apply <folder> [--yes]    makes this computer the same
  ai on | off                     lets an AI ask for changes, or stops that (off at first)
  ai serve                        the connection for an AI: the Model Context Protocol
  ai requests                     shows what the AI asks for
  ai approve <number>             does what was asked
  ai deny <number>
  ai level [ask | helper | automatic] [hours]
                                  how much an AI may do by itself, for 8 hours or as long as you say
  ai stop                         takes all of that back at once
  files list                      the earlier versions of /home
  files restore <file> <time>     puts a version beside the present file
  files on | off                  keeps a version every hour, or no new ones
  backup use <folder>             backs up your files to that disk; asks for a password
  backup now | list | off
  backup restore <id> [name]      brings a backup, or a part of it, into a new folder
  from-windows                    copies files from a Windows on this computer
  password                        changes your own password
  guest on | off                  lets anyone in without a password; nothing they save stays
  try <package>                   runs a program in a copy of the system, before you install it
  contain [--net] [--folder <path>] <program> [argument...]
                                  runs a program that does not see your files, and no network
  diary                           what has changed, when, by whom, and the way back
  doctor                          says what is wrong with this computer, and what helps
  security                        what protects this computer, and what does not
  people                          lists who uses this computer; --window adds and removes somebody
  people add | add-administrator <name> <full name>
                                  makes an account; the password is the first line of the input
  people remove <name>            takes an account away; the files stay
  auto-login on <name> | off      lets somebody in without a password after the start
  button lid | power <action>     what the lid and the power button do: suspend, lock, poweroff, ignore
  language                        lists all languages of Debian
  language use <name>             speaks one after the next login
  language add <name>             builds one, with the words of the programs, such as: he_IL.UTF-8
  firewall [on | off]             shows the firewall, or turns it on or off
  firewall open | close <port>    lets the network reach a port, such as 22/tcp, or stops that
  send <file...>                  shows a QR code with which a phone loads the file, once
  copy-text                       copies the text in a part of the screen
  copy-text <picture>             prints the text in a picture
  picture [all]                   a picture of a part of the screen, or of everything
  color                           copies the color of a point on the screen
  draw                            opens a picture of a part of the screen, to draw on it
  record                          records a part of the screen; the second time ends it
  flathub on | off                shows the programs of Flathub in the store
  non-free on | off               lets apt install what Debian keeps apart, such as Steam
  fix-layout <text>               repairs text that was typed with the wrong keyboard layout";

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

/// The answer to what neither of them knows.
pub fn unknown() -> Result<String, String> {
    Err(format!("unknown command\n{USAGE}"))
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
