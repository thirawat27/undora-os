//! The firewall: nobody in the network reaches a program on this computer, unless its port is open.
//!
//! The rules are a table of their own, so those of other programs, such as virtual machines, stay
//! as they are. What this computer asks for itself always gets its answer.

use crate::run::{filter, is_root, need_root, output, replace};

/// The ports that the person has opened, one in a line, such as `22/tcp`.
const PORTS: &str = "/etc/undora/open-ports";
const SERVICE: &str = "undora-firewall.service";

/// Another program can take the rules away while the service still counts as active. Only root may
/// read them, so for others the service has to do.
pub fn is_on() -> bool {
    let has_rules =
        || output("nft", &["list", "chain", "inet", "undora", "input"]).is_ok_and(|it| protects(&it));
    output("systemctl", &["is-active", SERVICE]).is_ok() && (!is_root() || has_rules())
}

fn protects(chain: &str) -> bool {
    chain.contains("policy drop")
}

/// `on` and `off` stay after a new start of the computer.
pub fn turn(on: bool) -> Result<String, String> {
    need_root()?;
    output("systemctl", &[if on { "enable" } else { "disable" }, "--now", SERVICE])?;
    // For an active service that is no step at all, even if its rules are gone.
    if on {
        start()?
    } else {
        stop()?
    };
    Ok(report())
}

pub fn report() -> String {
    if !is_on() {
        return "the firewall is off: the network can reach every program that waits for it".to_string();
    }
    let open = open_ports();
    match open.is_empty() {
        true => "the firewall is on, and you have opened no port".to_string(),
        false => format!("the firewall is on; open: {}", open.join(" ")),
    }
}

/// Opens or closes a port, such as `22`, `22/tcp` or `5000-5010/udp`.
pub fn change(port: &str, open: bool) -> Result<String, String> {
    need_root()?;
    let port = parse(port).ok_or_else(|| format!("{port}: a port looks like 22/tcp or 5000-5010/udp"))?;
    let (ports, still) = with(open_ports(), port, open)?;
    replace(PORTS, &ports.iter().map(|port| format!("{port}\n")).collect::<String>())?;
    if is_on() {
        start()?;
    }
    Ok(still.map_or(report(), |still| format!("{}\n{still}", report())))
}

/// The list of open ports after a change, and what is still open of one that was closed. If nothing of it can
/// be closed, that is an error and not a success.
fn with(mut ports: Vec<String>, port: String, open: bool) -> Result<(Vec<String>, Option<String>), String> {
    let was_there = ports.contains(&port);
    ports.retain(|known| *known != port);
    if open {
        ports.push(port);
        return Ok((ports, None));
    }
    let (from, to) = undora_shared::PORTS;
    let own = ["1714-1764/tcp", "1714-1764/udp", &format!("{from}-{to}/tcp")].map(str::to_string);
    let other = ports.iter().find(|known| share(known, &port));
    let other = other.map(|other| format!("{port} is still open where {other} is; close that one too"));
    let still = other.or_else(|| {
        let own = own.iter().find(|known| share(known, &port))?;
        Some(format!("{own} is always open, for KDE Connect or a file for a phone"))
    });
    match still {
        Some(still) if !was_there => Err(still),
        still => Ok((ports, still)),
    }
}

/// Whether two entries such as `22/tcp` and `20-25/tcp` have a port in common.
fn share(one: &str, other: &str) -> bool {
    let read = |text: &str| {
        let (ports, way) = text.split_once('/')?;
        let (first, last) = ports.split_once('-').unwrap_or((ports, ports));
        Some((first.parse::<u16>().ok()?, last.parse::<u16>().ok()?, way.to_string()))
    };
    let both = read(one).zip(read(other));
    both.is_some_and(|(one, other)| one.2 == other.2 && one.0 <= other.1 && other.0 <= one.1)
}

/// Puts the rules into the kernel, all of them or none.
pub fn start() -> Result<String, String> {
    load(&rules(&open_ports()))
}

pub fn stop() -> Result<String, String> {
    load(WITHOUT)
}

fn load(rules: &str) -> Result<String, String> {
    filter("nft", &["-f", "-"], rules.as_bytes()).map(|_| String::new())
}

/// The first line makes the table, so that the second one is no error if there was none.
const WITHOUT: &str = "table inet undora\ndelete table inet undora\n";

/// A line that makes no sense opens nothing.
fn open_ports() -> Vec<String> {
    std::fs::read_to_string(PORTS).unwrap_or_default().lines().filter_map(parse).collect()
}

pub fn parse(text: &str) -> Option<String> {
    let (ports, way) = text.trim().split_once('/').unwrap_or((text.trim(), "tcp"));
    let (first, last) = ports.split_once('-').unwrap_or((ports, ports));
    let (first, last): (u16, u16) = (first.parse().ok()?, last.parse().ok()?);
    if first == 0 || first > last || !matches!(way, "tcp" | "udp") {
        return None;
    }
    Some(if first == last { format!("{first}/{way}") } else { format!("{first}-{last}/{way}") })
}

fn rules(open: &[String]) -> String {
    let (from, to) = undora_shared::PORTS;
    let mut own = String::new();
    for port in open {
        if let Some((ports, way)) = port.split_once('/') {
            own += &format!("        {way} dport {ports} accept\n");
        }
    }
    format!(
        "{WITHOUT}table inet undora {{
    chain input {{
        type filter hook input priority filter; policy drop;
        iif lo accept
        ct state established,related accept
        ct state invalid drop
        # Without these, other computers and the network itself cannot say that something is wrong.
        meta l4proto {{ icmp, ipv6-icmp }} accept
        # An address of the network, which comes from a computer that was not asked by its address.
        udp sport 67 udp dport 68 accept
        ip6 saddr fe80::/10 udp dport 546 accept
        # Avahi finds printers and other devices.
        ip daddr 224.0.0.251 udp dport 5353 accept
        ip6 daddr ff02::fb udp dport 5353 accept
        # KDE Connect, which only waits here after a person has turned it on.
        tcp dport 1714-1764 accept
        udp dport 1714-1764 accept
        # This computer gives its connection to others: they ask it for an address and for names. Nothing
        # answers otherwise, and only NetworkManager uses these addresses.
        udp sport 68 udp dport 67 accept
        ip daddr 10.42.0.0/16 meta l4proto {{ tcp, udp }} th dport 53 accept
        # Virtual machines and containers ask this computer for names. An accept in their own table does not
        # help them against this policy.
        iifname {{ \"virbr*\", \"podman*\" }} meta l4proto {{ tcp, udp }} th dport 53 accept
        # A file for a phone, while its window is there.
        tcp dport {from}-{to} accept
{own}    }}
}}
"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_port_is_a_number_and_a_way() {
        assert_eq!(parse("22").as_deref(), Some("22/tcp"));
        assert_eq!(parse(" 53/udp ").as_deref(), Some("53/udp"));
        assert_eq!(parse("5000-5010/udp").as_deref(), Some("5000-5010/udp"));
        assert_eq!(parse("80-80/tcp").as_deref(), Some("80/tcp"));
        let wrong =
            ["", "0", "70000", "9-3/tcp", "22/icmp", "22 accept; policy accept", "ssh", "22/tcp accept"];
        for text in wrong {
            assert_eq!(parse(text), None, "{text}");
        }
    }

    #[test]
    fn a_port_that_stays_open_is_not_closed() {
        let open = || vec!["22/tcp".to_string(), "5000-5010/tcp".to_string()];
        let close = |port: &str| with(open(), port.to_string(), false).map(|(left, _)| left);
        assert_eq!(close("22/tcp").unwrap(), ["5000-5010/tcp"]);
        assert_eq!(close("5000-5010/tcp").unwrap(), ["22/tcp"]);
        assert!(close("5005/tcp").unwrap_err().contains("5000-5010/tcp"));
        assert!(close("1716/udp").is_err() && close("20-30/tcp").is_err());
        assert_eq!([close("5005/udp"), close("80/tcp")], [Ok(open()), Ok(open())]);
        assert_eq!(with(open(), "22/tcp".to_string(), true).unwrap().0, ["5000-5010/tcp", "22/tcp"]);
        // What was opened can always be closed, also if something else holds a part of it.
        let two = || vec!["20-25/tcp".to_string(), "22-30/tcp".to_string(), "1700-1800/tcp".to_string()];
        let (left, still) = with(two(), "20-25/tcp".to_string(), false).unwrap();
        assert!(left == two()[1..] && still.unwrap().contains("22-30/tcp"));
        let (left, still) = with(two(), "1700-1800/tcp".to_string(), false).unwrap();
        assert!(left == two()[..2] && still.unwrap().contains("1714-1764/tcp"));
    }

    #[test]
    fn the_rules_drop_what_nobody_has_opened() {
        let rules = rules(&["22/tcp".to_string(), "5000-5010/udp".to_string()]);
        assert!(protects(&rules) && !protects(WITHOUT));
        assert!(rules.starts_with("table inet undora\ndelete table inet undora\ntable inet undora {\n"));
        assert!(rules.contains("        tcp dport 22 accept\n        udp dport 5000-5010 accept\n    }\n"));
        assert_eq!(rules.matches('{').count(), rules.matches('}').count());
    }
}
