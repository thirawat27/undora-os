//! The time zones, from their files.

use super::*;

pub fn zones() -> Vec<String> {
    let text = std::fs::read_to_string("/usr/share/zoneinfo/zone1970.tab").unwrap_or_default();
    let mut zones: Vec<String> = text
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split('\t').nth(2))
        .map(str::to_string)
        .collect();
    zones.sort();
    zones
}

pub fn zone() -> String {
    let link = std::fs::read_link("/etc/localtime").unwrap_or_default();
    let text = link.to_string_lossy();
    text.split_once("zoneinfo/").map_or(String::new(), |(_, zone)| zone.to_string())
}

/// How many seconds a zone is away from Greenwich now.
pub fn offset_of(zone: &str) -> Option<i64> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    read_offset(&std::fs::read(Path::new("/usr/share/zoneinfo").join(zone)).ok()?, now as i64)
}

/// From a file as RFC 8536 describes it: the times of all changes, and what is so from then on.
fn read_offset(file: &[u8], now: i64) -> Option<i64> {
    const HEAD: usize = 44;
    let counts = |head: &[u8]| -> Option<[usize; 6]> {
        let head = head.get(..HEAD).filter(|head| head.starts_with(b"TZif"))?;
        Some(std::array::from_fn(|at| {
            u32::from_be_bytes(head[20 + 4 * at..24 + 4 * at].try_into().unwrap_or_default()) as usize
        }))
    };
    // The first part has times of 32 bits, for programs of long ago; the second one has 64.
    let [utc, standard, leaps, times, kinds, letters] = counts(file)?;
    let data = file.get(HEAD + times * 5 + kinds * 6 + letters + leaps * 8 + standard + utc..)?;
    let [.., times, kinds, _] = counts(data)?;
    let data = &data[HEAD..];
    let time = |at: usize| Some(i64::from_be_bytes(data.get(at * 8..at * 8 + 8)?.try_into().ok()?));
    let last = (0..times).rev().find(|at| time(*at).is_some_and(|time| time <= now));
    let kind = last.map_or(Some(0), |at| data.get(times * 8 + at).copied())? as usize;
    let place = times * 9 + 6 * kind.min(kinds.checked_sub(1)?);
    Some(i32::from_be_bytes(data.get(place..place + 4)?.try_into().ok()?).into())
}

/// Whether the clock follows the network.
pub fn is_clock_right() -> bool {
    ask(&["timedatectl", "show", "--property=NTP", "--value"]).is_some_and(|text| text.trim() == "yes")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zone_tells_how_far_away_it_is() {
        let read = |zone: &str, now: i64| {
            read_offset(&std::fs::read(Path::new("/usr/share/zoneinfo").join(zone)).unwrap(), now)
        };
        // In the winter and the summer of 2026.
        let (winter, summer) = (1_767_225_600, 1_782_864_000);
        assert_eq!(read("Asia/Bangkok", winter), Some(7 * 3600));
        assert_eq!([read("Europe/Berlin", winter), read("Europe/Berlin", summer)], [Some(3600), Some(7200)]);
        assert_eq!(read("America/St_Johns", winter), Some(-12_600));
        assert_eq!(read_offset(b"TZif2", 0), None);
    }
}
