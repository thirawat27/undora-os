//! What has been in the trash for long.

use super::*;

/// How many days something stays in the trash when the person wants it to go by itself.
const DAYS_IN_TRASH: i64 = 30;

pub fn is_old_trash_deleted() -> bool {
    kept("old-trash").is_some_and(|text| text.trim() == "delete")
}

/// Deletes what has been in the trash for long, if the person wants that.
pub fn delete_old_trash() {
    let Some(trash) = home(".local/share/Trash").filter(|_| is_old_trash_deleted()) else { return };
    let today = crate::shell::Now::read().number();
    std::thread::spawn(move || clean_trash(&trash, today));
}

fn clean_trash(trash: &Path, today: i64) {
    for note in std::fs::read_dir(trash.join("info")).into_iter().flatten().flatten() {
        let note = note.path();
        if note.extension().is_none_or(|kind| kind != "trashinfo") {
            continue;
        }
        let Some(name) = note.file_stem() else { continue };
        let text = std::fs::read_to_string(&note).unwrap_or_default();
        // Without a day nobody knows how long it is there, so it stays.
        if !deleted_on(&text).is_some_and(|day| today - day >= DAYS_IN_TRASH) {
            continue;
        }
        let file = trash.join("files").join(name);
        let gone = match std::fs::symlink_metadata(&file) {
            Ok(what) if what.is_dir() => std::fs::remove_dir_all(&file),
            Ok(_) => std::fs::remove_file(&file),
            Err(_) => Ok(()),
        };
        if let Err(error) = gone.and_then(|()| std::fs::remove_file(&note)) {
            eprintln!("{}: {error}", file.display());
        }
    }
}

/// The day in a note such as `DeletionDate=2026-12-06T10:20:30`.
fn deleted_on(note: &str) -> Option<i64> {
    let line = note.lines().find_map(|line| line.strip_prefix("DeletionDate="))?;
    let mut parts = line.split('T').next()?.split('-');
    let (year, month, day) =
        (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    ((1..=12).contains(&month) && (1..=31).contains(&day)).then(|| crate::dates::days(year, month, day))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_old_leaves_the_trash() {
        let trash = std::env::temp_dir().join(format!("undora-trash-{}", std::process::id()));
        let note = |name: &str, text: &str| std::fs::write(trash.join("info").join(name), text).unwrap();
        std::fs::create_dir_all(trash.join("files/old/inside")).unwrap();
        std::fs::create_dir_all(trash.join("info")).unwrap();
        for name in ["new.txt", "unknown"] {
            std::fs::write(trash.join("files").join(name), "x").unwrap();
        }
        note("old.trashinfo", "[Trash Info]\nPath=/home/a/old\nDeletionDate=2026-11-06T10:20:30\n");
        note("new.txt.trashinfo", "[Trash Info]\nPath=/home/a/new.txt\nDeletionDate=2026-11-07T10:20:30\n");
        note("unknown.trashinfo", "[Trash Info]\nPath=/home/a/unknown\n");
        clean_trash(&trash, crate::dates::days(2026, 12, 6));
        let names = |folder: &str| {
            let files = std::fs::read_dir(trash.join(folder)).unwrap().flatten();
            let mut names: Vec<String> = files.map(|file| file.file_name().into_string().unwrap()).collect();
            names.sort();
            names
        };
        let left = (names("files"), names("info"));
        std::fs::remove_dir_all(&trash).unwrap();
        assert_eq!(left.0, ["new.txt", "unknown"]);
        assert_eq!(left.1, ["new.txt.trashinfo", "unknown.trashinfo"]);
        assert_eq!(deleted_on("DeletionDate=2026-13-01T00:00:00"), None);
    }
}
