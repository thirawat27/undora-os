//! The choices of the person, each in a small file.

use super::*;

/// Where the choices of the person are.
fn choices_folder() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("HOME")?).join(".config/undora"))
}

pub fn kept(name: &str) -> Option<String> {
    std::fs::read_to_string(choices_folder()?.join(name)).ok()
}

/// Like `keep`, in one step: whoever reads the file finds what was there or what is new, and never a half.
pub fn keep_whole(name: &str, text: &str) {
    let Some(folder) = choices_folder() else { return };
    let new = folder.join(format!(".{name}.new"));
    let written = std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&new, text));
    if let Err(error) = written.and_then(|()| std::fs::rename(&new, folder.join(name))) {
        eprintln!("the {name} was not kept: {error}");
    }
}

pub fn keep(name: &str, text: &str) {
    let Some(folder) = choices_folder() else { return };
    if let Err(error) =
        std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(folder.join(name), text))
    {
        eprintln!("the {name} was not kept: {error}");
    }
}
