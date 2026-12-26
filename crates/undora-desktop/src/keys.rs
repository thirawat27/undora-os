//! What the keys type, in every layout that the session has.

use std::ffi::c_char;
use std::os::fd::OwnedFd;
use std::os::unix::fs::FileExt;
use xkbcommon_dl::{
    XkbCommon, xkb_context, xkb_context_flags, xkb_keymap, xkb_keymap_compile_flags, xkb_keymap_format,
    xkb_state, xkb_state_component, xkbcommon_option,
};

/// The keymap of the compositor, and which of its keys are held.
pub struct Keys {
    library: &'static XkbCommon,
    context: *mut xkb_context,
    keymap: *mut xkb_keymap,
    state: *mut xkb_state,
    /// The layouts, as people call them.
    names: Vec<String>,
}

impl Keys {
    pub fn read(file: OwnedFd, size: u32) -> Option<Self> {
        let mut text = vec![0; size as usize];
        std::fs::File::from(file).read_exact_at(&mut text, 0).ok()?;
        Self::new(&text)
    }

    fn new(text: &[u8]) -> Option<Self> {
        let library = xkbcommon_option()?;
        let length = text.iter().position(|byte| *byte == 0).unwrap_or(text.len());
        // SAFETY: the library reads `length` bytes of `text` and keeps none of them. Each object
        // is only made from one that is not null, and `drop` gives back what was made.
        unsafe {
            let context = (library.xkb_context_new)(xkb_context_flags::XKB_CONTEXT_NO_FLAGS);
            let mut keys = Self {
                library,
                context,
                keymap: std::ptr::null_mut(),
                state: std::ptr::null_mut(),
                names: names(&text[..length]),
            };
            if context.is_null() {
                return None;
            }
            keys.keymap = (library.xkb_keymap_new_from_buffer)(
                context,
                text.as_ptr().cast(),
                length,
                xkb_keymap_format::XKB_KEYMAP_FORMAT_TEXT_V1,
                xkb_keymap_compile_flags::XKB_KEYMAP_COMPILE_NO_FLAGS,
            );
            if keys.keymap.is_null() {
                return None;
            }
            keys.state = (library.xkb_state_new)(keys.keymap);
            (!keys.state.is_null()).then_some(keys)
        }
    }

    /// Takes over which modifiers are held, and which layout is on.
    pub fn hold(&mut self, held: u32, latched: u32, locked: u32, layout: u32) {
        // SAFETY: `new` returns only with a state.
        unsafe { (self.library.xkb_state_update_mask)(self.state, held, latched, locked, 0, 0, layout) };
    }

    /// The text of a key, from its code in the kernel.
    pub fn text(&self, code: u32) -> Option<String> {
        let mut text = [0_u8; 64];
        // SAFETY: the library writes at most `text.len()` bytes. The codes of X11 start 8 later.
        let length = unsafe {
            let start = text.as_mut_ptr().cast::<c_char>();
            (self.library.xkb_state_key_get_utf8)(self.state, code + 8, start, text.len())
        };
        let text = std::str::from_utf8(text.get(..usize::try_from(length).ok()?)?).ok()?;
        (!text.is_empty() && !text.contains(char::is_control)).then(|| text.to_string())
    }

    /// Whether a key comes again while it is held. Those such as Shift do not.
    pub fn repeats(&self, code: u32) -> bool {
        // SAFETY: `new` returns only with a keymap.
        unsafe { (self.library.xkb_keymap_key_repeats)(self.keymap, code + 8) != 0 }
    }

    /// The name of the layout that is on, if there is more than one.
    pub fn layout(&self) -> Option<String> {
        let on = xkb_state_component::XKB_STATE_LAYOUT_EFFECTIVE;
        // SAFETY: `new` returns only with a state.
        let on = unsafe { (self.library.xkb_state_serialize_layout)(self.state, on) };
        self.names.get(on as usize).filter(|_| self.names.len() > 1).cloned()
    }

    /// The letters of each layout, all in the same order of the keys: first without Shift, then
    /// with it. Keys that type nothing in one of the layouts are left out.
    pub fn layouts(&self) -> Vec<String> {
        let library = self.library;
        // SAFETY: `new` returns only with a keymap, and the calls only read it. The list of symbols
        // belongs to the keymap and has as many entries as the library says.
        let letter = |key: u32, layout: u32, level: u32| unsafe {
            let mut symbols = std::ptr::null();
            let count =
                (library.xkb_keymap_key_get_syms_by_level)(self.keymap, key, layout, level, &mut symbols);
            if count != 1 {
                return None;
            }
            char::from_u32((library.xkb_keysym_to_utf32)(*symbols)).filter(|c| !c.is_control() && *c != ' ')
        };
        // SAFETY: as above.
        let (count, first, last) = unsafe {
            (
                (library.xkb_keymap_num_layouts)(self.keymap),
                (library.xkb_keymap_min_keycode)(self.keymap),
                (library.xkb_keymap_max_keycode)(self.keymap),
            )
        };
        let mut layouts = vec![String::new(); count as usize];
        for key in first..=last {
            for level in 0..2 {
                let letters: Option<Vec<char>> =
                    (0..count).map(|layout| letter(key, layout, level)).collect();
                for (layout, letter) in layouts.iter_mut().zip(letters.into_iter().flatten()) {
                    layout.push(letter);
                }
            }
        }
        layouts
    }
}

/// The library has no function for them. They are lines such as `name[1]="Thai";`.
fn names(keymap: &[u8]) -> Vec<String> {
    let keymap = String::from_utf8_lossy(keymap);
    let lines = keymap.lines().filter_map(|line| line.trim_start().strip_prefix("name["));
    lines.filter_map(|line| Some(line.split('"').nth(1)?.to_string())).collect()
}

impl Drop for Keys {
    fn drop(&mut self) {
        // SAFETY: nothing uses the three objects after this; the library ignores null.
        unsafe {
            (self.library.xkb_state_unref)(self.state);
            (self.library.xkb_keymap_unref)(self.keymap);
            (self.library.xkb_context_unref)(self.context);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Keys;

    const KEYMAP: &[u8] = br#"xkb_keymap {
        xkb_keycodes { <AD01> = 24; <LFSH> = 50; };
        xkb_types { include "basic" };
        xkb_compat { include "basic" };
        xkb_symbols { include "us(basic)+th:2" };
    };"#;

    #[test]
    fn keys_type_what_is_printed_on_them() {
        // Computers without the library or its layouts cannot tell.
        let Some(mut keys) = Keys::new(KEYMAP) else { return eprintln!("no xkbcommon here") };
        let mut typed = |shift: u32, layout: u32| {
            keys.hold(shift, 0, 0, layout);
            keys.text(16).unwrap_or_default()
        };
        assert_eq!([typed(0, 0), typed(1, 0), typed(0, 1)], ["q", "Q", "ๆ"]);
        assert_eq!(keys.text(1), None);
        assert!(keys.repeats(16));
        assert_eq!(keys.layouts(), ["qQ", "ๆ๐"]);
    }

    #[test]
    fn a_broken_keymap_is_no_keymap() {
        assert!(Keys::new(b"nothing").is_none());
    }
}
