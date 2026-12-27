//! What everybody may change of themselves: the password and the picture. The rights for it come through
//! `pkexec`, which asks for the password.

use crate::dialog;
use crate::run::{filter, need_root, output, who_asks, with_rights};
use crate::words::Word;
use std::io::Read;
use std::path::Path;
use undora_shared::people::{NUMBERS, PICTURES, read_password, set_password};

/// No picture of a face is larger than this.
const MOST: u64 = 2 << 20;

/// Who asks through `pkexec`. This cannot be the guest, whose account has no password for others.
fn own_name() -> Result<String, String> {
    need_root()?;
    let number = who_asks().filter(|number| NUMBERS.contains(number));
    let number = number.ok_or("this is only for a person who asks for it with pkexec")?;
    output("id", &["-un", &number.to_string()])
}

/// Takes the password of the one who asks from the input. Nobody else can be named, so the system
/// can allow it to everybody who knows their present one.
pub fn set_own_password() -> Result<String, String> {
    let name = own_name()?;
    set_password(&name, &read_password()?)?;
    Ok(format!("{name} has a new password"))
}

/// Takes the picture of the one who asks from the input.
pub fn set_face() -> Result<String, String> {
    let name = own_name()?;
    let mut picture = Vec::new();
    std::io::stdin().take(MOST + 1).read_to_end(&mut picture).map_err(|error| error.to_string())?;
    if picture.len() as u64 > MOST || !picture.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("this is not a small PNG picture".to_string());
    }
    std::fs::create_dir_all(PICTURES).map_err(|error| format!("{PICTURES}: {error}"))?;
    let file = Path::new(PICTURES).join(&name);
    std::fs::write(&file, picture).map_err(|error| format!("{}: {error}", file.display()))?;
    Ok(format!("{name} has a new picture"))
}

/// Lets the person choose a picture, and makes it as large as the login needs it.
pub fn face_window() -> Result<String, String> {
    let title = Word::MyPicture.say();
    let Some(file) = dialog::picture_file(title) else { return Ok(String::new()) };
    let bytes = std::fs::read(&file).map_err(|error| format!("{file}: {error}"))?;
    let kind = match &bytes[..] {
        [0x89, b'P', b'N', b'G', ..] => "png",
        [0xFF, 0xD8, ..] => "jpeg",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "webp",
        _ => return Err(format!("{file}: PNG, JPEG, WebP")),
    };
    let encoded = filter("base64", &["--wrap=0"], &bytes)?;
    let drawing = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"256\" height=\"256\"><image width=\"256\" \
         height=\"256\" preserveAspectRatio=\"xMidYMid slice\" href=\"data:image/{kind};base64,{}\"/></svg>",
        String::from_utf8_lossy(&encoded)
    );
    let picture = filter("rsvg-convert", &["--unlimited"], drawing.as_bytes())
        .map_err(|error| format!("{file}: {error}"))?;
    with_rights(&["set-own", "face"], &picture)?;
    Ok(String::new())
}
