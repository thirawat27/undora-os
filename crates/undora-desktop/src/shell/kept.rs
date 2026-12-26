//! The choices of the person, each in a small file.

use super::*;

/// Where the choices of the person are.
fn choices_folder() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("HOME")?).join(".config/undora"))
}

pub fn kept(name: &str) -> Option<String> {
    std::fs::read_to_string(choices_folder()?.join(name)).ok()
}

pub fn keep(name: &str, text: &str) {
    let Some(folder) = choices_folder() else { return };
    if let Err(error) =
        std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(folder.join(name), text))
    {
        eprintln!("the {name} was not kept: {error}");
    }
}
