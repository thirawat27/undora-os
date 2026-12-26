//! What protects this computer and what does not, as it is now.

use crate::run::output;
use crate::words::Word;
use crate::{backup, dialog, firewall};
use std::fs;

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
    let line = |(fine, word): &(bool, Word)| format!("{} {}", if *fine { "✓" } else { "✗" }, word.say());
    dialog::tell(Word::Security.say(), &examine().iter().map(line).collect::<Vec<_>>().join("\n\n"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_mixed_group_counts() {
        assert!(is_quantum_safe("secp256r1:x25519:X25519MLKEM768:X448MLKEM1024\n"));
        assert!(!is_quantum_safe("secp256r1:x25519:SecP256r1MLKEM768"));
        assert!(!is_quantum_safe(""));
    }
}
