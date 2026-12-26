//! The one way to call apt and dpkg where no person sits at a terminal.

use crate::run::output;

/// Nobody could answer a question, and a package that waits for one stays half installed. Files
/// that a person has changed stay as they are. Another program that works with apt gets two minutes.
pub const GET: &str = "env DEBIAN_FRONTEND=noninteractive apt-get -q -y -o DPkg::Lock::Timeout=120 \
                       -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold";
/// An update that needs a new package, as each new kernel is one.
pub const UPGRADE: &str = "--with-new-pkgs upgrade";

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
        // apt itself understands them.
        let known = get(&["-s"], UPGRADE, &[]);
        assert!(known.is_ok(), "{known:?}");
    }
}
