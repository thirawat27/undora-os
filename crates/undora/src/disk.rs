//! Disks that are mounted for a while: for a backup, or to read a Windows.

use crate::run::output;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// A disk in its place. One that was put there for this work goes away again with this value.
pub struct Place {
    pub path: PathBuf,
    device: Option<String>,
}

impl Place {
    /// Of a disk that is already there, and stays.
    pub fn there(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into(), device: None }
    }

    pub fn mount(device: &str, options: &[&str]) -> Result<Self, String> {
        output("udisksctl", &[&["mount"], options, &["--block-device", device]].concat())?;
        let mut place = Self { path: PathBuf::new(), device: Some(device.to_string()) };
        place.path = target(device)?.ok_or_else(|| format!("{device} is not there"))?;
        Ok(place)
    }

    /// The same disk, for a folder of it.
    pub fn join(mut self, folder: &Path) -> Self {
        self.path.push(folder);
        self
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        if let Some(device) = &self.device
            && let Err(error) =
                output("udisksctl", &["unmount", "--no-user-interaction", "--block-device", device])
        {
            eprintln!("undora: {error}");
        }
    }
}

/// Where a device is, which can also be `UUID=` with its number.
pub fn target(device: &str) -> Result<Option<PathBuf>, String> {
    // It fails when the device is nowhere.
    let Ok(text) = output("findmnt", &["--json", "--output", "TARGET", "--source", device]) else {
        return Ok(None);
    };
    Ok(field(&text, "target")?.map(PathBuf::from))
}

/// A value of the first line of findmnt. Its other formats write `\x20` for a space, and the letters
/// of most languages in the same way.
pub fn field(text: &str, name: &str) -> Result<Option<String>, String> {
    let all: Value = serde_json::from_str(text).map_err(|error| format!("findmnt: {error}"))?;
    Ok(all["filesystems"][0][name].as_str().map(str::to_string))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_has_its_real_name() {
        let text = r#"{"filesystems": [{"target":"/media/mali/งาน \"A\" B"}, {"target":"/other"}]}"#;
        assert_eq!(field(text, "target"), Ok(Some("/media/mali/งาน \"A\" B".to_string())));
        assert_eq!(field(r#"{"filesystems": [{"uuid":null}]}"#, "uuid"), Ok(None));
        assert_eq!(target("/dev/no-such-disk"), Ok(None));
    }
}
