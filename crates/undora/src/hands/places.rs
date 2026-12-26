//! The files that an AI may name.

use super::*;

/// Something that is there, by its whole path and without detours.
pub(super) fn there(path: &str) -> Result<PathBuf, String> {
    if !path.starts_with('/') || path.chars().any(char::is_control) {
        return Err(format!("{} is not a whole path", plain(path, 80)));
    }
    std::fs::canonicalize(path).map_err(|error| format!("{}: {error}", plain(path, 200)))
}

/// A path in the home folder: of something that is there, or of something that can be made.
pub fn own(path: &str, exists: bool) -> Result<PathBuf, String> {
    let place = place_of(path)?;
    match (exists, place.symlink_metadata().is_ok()) {
        (true, false) => Err(format!("{} is not there", place.display())),
        (false, true) => Err(format!("{} is there already", place.display())),
        _ => Ok(place),
    }
}

/// A path in the home folder that an AI may use, whether or not something is there.
pub fn place_of(path: &str) -> Result<PathBuf, String> {
    let home = there(&std::env::var("HOME").unwrap_or_default())?;
    let (folder, name) = (Path::new(path).parent(), Path::new(path).file_name());
    let (Some(folder), Some(name)) = (folder, name) else { return Err("the path has no name".to_string()) };
    // The last part itself is not followed: a link is moved, not what it leads to.
    let place = there(&folder.to_string_lossy())?.join(name);
    in_home(&home, &place)?;
    if place.to_string_lossy().chars().any(char::is_control) {
        return Err("this name is not possible".to_string());
    }
    Ok(place)
}

/// Hidden files hold keys and what starts by itself: they are not for an AI.
fn in_home(home: &Path, place: &Path) -> Result<(), String> {
    let rest =
        place.strip_prefix(home).map_err(|_| "only files in the home folder can be used".to_string())?;
    if rest.iter().any(|part| part.to_string_lossy().starts_with('.')) {
        return Err("hidden files cannot be used".to_string());
    }
    if rest.as_os_str().is_empty() { Err("this is the home folder itself".to_string()) } else { Ok(()) }
}

/// The end of a long path says more than its beginning.
pub fn shown(path: &Path) -> String {
    let text = plain(&path.to_string_lossy(), 4096);
    let home = std::env::var("HOME").unwrap_or_default();
    let text =
        text.strip_prefix(&home).filter(|_| !home.is_empty()).map_or(text.clone(), |rest| format!("~{rest}"));
    let length = text.chars().count();
    if length <= 120 { text } else { format!("…{}", text.chars().skip(length - 119).collect::<String>()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_visible_files_of_the_person_are_for_an_ai() {
        let home = Path::new("/home/mali");
        let is_ok = |place: &str| in_home(home, Path::new(place)).is_ok();
        assert!(is_ok("/home/mali/Documents/a.txt") && is_ok("/home/mali/a.b"));
        for place in ["/home/mali", "/home/malin/a", "/etc/passwd", "/home/mali/.ssh/id", "/home/mali/a/.b"] {
            assert!(!is_ok(place), "{place}");
        }
        assert!(there("a/b").is_err() && there("/a\nb").is_err());
        assert!(shown(Path::new(&format!("/{}/end.txt", "a".repeat(300)))).ends_with("/end.txt"));
    }
}
