//! What protects this computer and what does not, as it is now.

use crate::run::output;
use crate::words::Word;
use crate::{backup, dialog, files, firewall};
use std::fs;
use undora_shared::page::{Mark, Page, Row};

/// Whether each part is in order, and what it is.
fn examine() -> Vec<(bool, Word)> {
    let groups = output("openssl", &["list", "-tls1_3", "-tls-groups"]).unwrap_or_default();
    let either = |fine: bool, yes: Word, no: Word| (fine, if fine { yes } else { no });
    vec![
        either(is_quantum_safe(&groups), Word::QuantumSafe, Word::NotQuantumSafe),
        either(firewall::is_on(), Word::FirewallOn, Word::FirewallOff),
        either(is_disk_locked(), Word::DiskLocked, Word::DiskOpen),
        match backup::has_password() {
            Some(true) => (true, Word::BackupLocked),
            Some(false) => (false, Word::BackupOpen),
            None => (false, Word::NoBackup),
        },
        either(is_start_checked(), Word::StartChecked, Word::StartOpen),
    ]
}

/// Whether the keys of a connection are agreed on in a way that also a quantum computer cannot
/// repeat. OpenSSL prefers this group by itself, where the other side knows it.
fn is_quantum_safe(groups: &str) -> bool {
    groups.split([':', '\n', ' ']).any(|group| group == "X25519MLKEM768")
}

/// Whether the disk below the system needs a password.
fn is_disk_locked() -> bool {
    let source = output("findmnt", &["--noheadings", "--nofsroot", "--output=SOURCE", "/"]);
    let kinds = source.and_then(|disk| output("lsblk", &["-snro", "TYPE", disk.trim()]));
    kinds.is_ok_and(|kinds| kinds.lines().any(|kind| kind == "crypt"))
}

/// Secure Boot. The value follows four bytes of attributes.
fn is_start_checked() -> bool {
    let file = "/sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c";
    fs::read(file).is_ok_and(|bytes| bytes.get(4) == Some(&1))
}

pub fn report() -> String {
    let line = |(fine, word): &(bool, Word)| format!("{} {}", if *fine { "+" } else { "!" }, word.say());
    examine().iter().map(line).collect::<Vec<_>>().join("\n")
}

pub fn window() {
    let title = Word::Security.say();
    loop {
        let parts = examine();
        let Some(answer) = dialog::show(&page(&parts)) else {
            let line =
                |(fine, word): &(bool, Word)| format!("{} {}", if *fine { "✓" } else { "✗" }, word.say());
            return dialog::tell(title, &parts.iter().map(line).collect::<Vec<_>>().join("\n\n"));
        };
        let Some(answer) = answer else { return };
        let result = match answer.rows.first().map(String::as_str) {
            Some("firewall") => {
                dialog::wait_for_admin(title, Word::Working.say(), &["firewall", "on"]).map(|_| ())
            }
            Some("backup") => backup::window().map(|_| ()),
            _ => Ok(()),
        };
        if let Err(error) = result {
            dialog::fail(title, &error);
        }
    }
}

fn page(parts: &[(bool, Word)]) -> Page {
    let row = |(fine, word): &(bool, Word)| {
        let (icon, name, fix) = match word {
            Word::QuantumSafe | Word::NotQuantumSafe => ("network", Word::Connections.say(), ""),
            Word::FirewallOn => ("security", Word::Firewall.say(), ""),
            Word::FirewallOff => ("security", Word::Firewall.say(), "firewall"),
            Word::DiskLocked | Word::DiskOpen => ("disk", Word::DiskLock.say(), ""),
            Word::NoBackup => ("backup", Word::Backup.say(), "backup"),
            Word::BackupLocked | Word::BackupOpen => ("backup", Word::Backup.say(), ""),
            _ => ("computer", "Secure Boot", ""),
        };
        Row {
            id: fix.to_string(),
            icon: icon.to_string(),
            mark: if *fine { Mark::Good } else { Mark::Care },
            name: name.to_string(),
            text: match word {
                Word::DiskOpen => Word::DiskOpenHelp,
                Word::StartOpen => Word::StartHelp,
                word => *word,
            }
            .say()
            .to_string(),
            action: if fix.is_empty() { "" } else { Word::TurnOn.say() }.to_string(),
            ..Row::default()
        }
    };
    let open = parts.iter().filter(|(fine, _)| !fine).count();
    // What can be better comes first.
    let mut rows: Vec<Row> = parts.iter().map(row).collect();
    rows.sort_by_key(|row| row.mark == Mark::Good);
    Page {
        mark: if open == 0 { Mark::Good } else { Mark::Care },
        head: if open == 0 {
            Word::AllWell.say().to_string()
        } else {
            Word::NeedsCare.with(&open.to_string())
        },
        text: Word::CheckedAt.with(&files::clock_now()),
        rows,
        more: vec![("again".to_string(), Word::CheckAgain.say().to_string())],
        ..dialog::page(Word::Security.say(), "")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_can_be_better_has_a_button_where_it_can_help() {
        let page = page(&[(true, Word::DiskLocked), (false, Word::FirewallOff), (false, Word::StartOpen)]);
        let rows: Vec<_> = page.rows.iter().map(|row| (&*row.id, row.mark, !row.action.is_empty())).collect();
        assert_eq!(rows, [("firewall", Mark::Care, true), ("", Mark::Care, false), ("", Mark::Good, false)]);
        assert_eq!((page.mark, page.head), (Mark::Care, Word::NeedsCare.with("2")));
    }

    #[test]
    fn only_the_mixed_group_counts() {
        assert!(is_quantum_safe("secp256r1:x25519:X25519MLKEM768:X448MLKEM1024\n"));
        assert!(!is_quantum_safe("secp256r1:x25519:SecP256r1MLKEM768"));
        assert!(!is_quantum_safe(""));
    }
}
