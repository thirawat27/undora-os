//! What two programs need: `undora` with the tools of the desktop, and `undora-system` with what works on
//! the whole computer. They run other programs, ask in windows, and speak with the same words.
#![cfg(target_os = "linux")]

pub mod apt;
pub mod command;
pub mod dialog;
pub mod layout;
pub mod people;
pub mod run;
pub mod words;

/// At these `undora send` waits for a phone, and the firewall leaves them open for it.
pub const PORTS: (u16, u16) = (47800, 47809);

/// The size of a file, for a person.
pub fn readable(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "kB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1000.0 && unit + 1 < UNITS.len() {
        size /= 1000.0;
        unit += 1;
    }
    if unit == 0 || size >= 100.0 {
        format!("{size:.0} {}", UNITS[unit])
    } else {
        format!("{size:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_readable() {
        assert_eq!([readable(0), readable(999), readable(1500)], ["0 B", "999 B", "1.5 kB"]);
        assert_eq!([readable(250_000_000), readable(u64::MAX)], ["250 MB", "18446744 TB"]);
    }
}
