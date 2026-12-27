//! What the accounts of people are made of, for those who manage them and for each person.

use crate::run::filter;
use std::io::BufRead;
use std::ops::Range;

/// The pictures of people, each with the name for the login.
pub const PICTURES: &str = "/var/lib/AccountsService/icons";
/// The numbers of people. The guest has the first one after them.
pub const NUMBERS: Range<u32> = 1000..60_000;

/// The first line of the input: everybody can read the words of a command.
pub fn read_password() -> Result<String, String> {
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line).map_err(|error| error.to_string())?;
    match line.strip_suffix('\n').unwrap_or(&line) {
        "" => Err("there is no password in the first line of the input".to_string()),
        password => Ok(password.to_string()),
    }
}

pub fn set_password(name: &str, password: &str) -> Result<(), String> {
    filter("chpasswd", &[], format!("{name}:{password}\n").as_bytes()).map(|_| ())
}
