//! What the keys type, in every layout that the session has.

use std::ffi::{CStr, c_char};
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

/// The codes of X11 start so much later than those of the kernel.
const LATER: u32 = 8;

impl Keys {
    pub fn read(file: OwnedFd, size: u32) -> Option<Self> {
        let mut text = vec![0; size as usize];
        std::fs::File::from(file).read_exact_at(&mut text, 0).ok()?;
        Self::new(&text)
    }

    fn new(text: &[u8]) -> Option<Self> {
        let length = text.iter().position(|byte| *byte == 0).unwrap_or(text.len());
        Self::made(|library, context| {
            // SAFETY: the library reads `length` bytes of `text` and keeps none of them.
            unsafe {
                (library.xkb_keymap_new_from_buffer)(
                    context,
                    text.as_ptr().cast(),
                    length,
                    xkb_keymap_format::XKB_KEYMAP_FORMAT_TEXT_V1,
                    xkb_keymap_compile_flags::XKB_KEYMAP_COMPILE_NO_FLAGS,
                )
            }
        })
    }

    /// The keymap that the session was started with, for a computer without a keyboard.
    pub fn of_session() -> Option<Self> {
        Self::made(|library, context| {
            let flags = xkb_keymap_compile_flags::XKB_KEYMAP_COMPILE_NO_FLAGS;
            // SAFETY: without names the library takes those of the environment, `XKB_DEFAULT_LAYOUT`
            // and the like, as labwc does.
            unsafe { (library.xkb_keymap_new_from_names)(context, std::ptr::null(), flags) }
        })
    }

    fn made(keymap: impl FnOnce(&XkbCommon, *mut xkb_context) -> *mut xkb_keymap) -> Option<Self> {
        let library = xkbcommon_option()?;
        // SAFETY: each object is only made from one that is not null, and `drop` gives back what was
        // made.
        unsafe {
            let context = (library.xkb_context_new)(xkb_context_flags::XKB_CONTEXT_NO_FLAGS);
            let mut keys = Self {
                library,
                context,
                keymap: std::ptr::null_mut(),
                state: std::ptr::null_mut(),
                names: Vec::new(),
            };
            if context.is_null() {
                return None;
            }
            keys.keymap = keymap(library, context);
            if keys.keymap.is_null() {
                return None;
            }
            keys.state = (library.xkb_state_new)(keys.keymap);
            if keys.state.is_null() {
                return None;
            }
            // As the library writes it: a text that was given may only include the layouts.
            keys.names = names(&keys.keymap()?);
            Some(keys)
        }
    }

    /// The keymap as text, for the keyboard on the screen. A zero ends it.
    pub fn keymap(&self) -> Option<Vec<u8>> {
        unsafe extern "C" {
            fn free(memory: *mut std::ffi::c_void);
        }
        let format = xkb_keymap_format::XKB_KEYMAP_FORMAT_TEXT_V1;
        // SAFETY: `new` returns only with a keymap. The text ends with a zero and belongs to whoever has
        // asked for it.
        unsafe {
            let text = (self.library.xkb_keymap_get_as_string)(self.keymap, format);
            if text.is_null() {
                return None;
            }
            let copy = CStr::from_ptr(text).to_bytes_with_nul().to_vec();
            free(text.cast_mut().cast());
            Some(copy)
        }
    }

    /// Whether it is that of a real keyboard. A tool that types brings one with only its own letters.
    pub fn is_whole(&self) -> bool {
        const SPACE: (u32, u32) = (57, 0x20);
        const ENTER: (u32, u32) = (28, 0xFF0D);
        [SPACE, ENTER].iter().all(|(code, symbol)| self.symbol(code + LATER, 0, 0) == Some(*symbol))
    }

    /// Takes over which modifiers are held, and which layout is on.
    pub fn hold(&mut self, held: u32, latched: u32, locked: u32, layout: u32) {
        // SAFETY: `new` returns only with a state.
        unsafe { (self.library.xkb_state_update_mask)(self.state, held, latched, locked, 0, 0, layout) };
    }

    /// The text of a key, from its code in the kernel.
    pub fn text(&self, code: u32) -> Option<String> {
        let mut text = [0_u8; 64];
        // SAFETY: the library writes at most `text.len()` bytes.
        let length = unsafe {
            let start = text.as_mut_ptr().cast::<c_char>();
            (self.library.xkb_state_key_get_utf8)(self.state, code + LATER, start, text.len())
        };
        let text = std::str::from_utf8(text.get(..usize::try_from(length).ok()?)?).ok()?;
        (!text.is_empty() && !text.contains(char::is_control)).then(|| text.to_string())
    }

    /// Whether a key comes again while it is held. Those such as Shift do not.
    pub fn repeats(&self, code: u32) -> bool {
        // SAFETY: `new` returns only with a keymap.
        unsafe { (self.library.xkb_keymap_key_repeats)(self.keymap, code + LATER) != 0 }
    }

    /// The name of the layout that is on, if there is more than one.
    pub fn layout(&self) -> Option<String> {
        let on = xkb_state_component::XKB_STATE_LAYOUT_EFFECTIVE;
        // SAFETY: `new` returns only with a state.
        let on = unsafe { (self.library.xkb_state_serialize_layout)(self.state, on) };
        self.names.get(on as usize).filter(|_| self.names.len() > 1).cloned()
    }

    /// The names of all layouts, in their order.
    pub fn names(&self) -> Vec<String> {
        // SAFETY: `new` returns only with a keymap.
        let count = unsafe { (self.library.xkb_keymap_num_layouts)(self.keymap) };
        (0..count as usize).map(|index| self.names.get(index).cloned().unwrap_or_default()).collect()
    }

    /// The only symbol of a key in a layout, by its code in X11. The level says with which modifiers.
    fn symbol(&self, key: u32, layout: u32, level: u32) -> Option<u32> {
        let mut symbols = std::ptr::null();
        // SAFETY: `new` returns only with a keymap, and the call only reads it. The list of symbols
        // belongs to the keymap and has as many entries as the library says.
        unsafe {
            let ask = &self.library.xkb_keymap_key_get_syms_by_level;
            (ask(self.keymap, key, layout, level, &mut symbols) == 1).then(|| *symbols)
        }
    }

    /// The letter of a key, as above.
    fn letter(&self, key: u32, layout: u32, level: u32) -> Option<char> {
        // SAFETY: it takes a number and gives back one.
        let letter = unsafe { (self.library.xkb_keysym_to_utf32)(self.symbol(key, layout, level)?) };
        char::from_u32(letter).filter(|c| !c.is_control() && *c != ' ')
    }

    /// What is printed on a key, by its code in the kernel: what it types in a layout with nothing (0),
    /// Shift (1), AltGr (2) or both (3).
    pub fn sign(&self, code: u32, layout: u32, level: u32) -> Option<String> {
        let key = code + LATER;
        // SAFETY: `new` returns only with a keymap.
        let levels = unsafe { (self.library.xkb_keymap_num_levels_for_key)(self.keymap, key, layout) };
        // A key that knows nothing of a modifier types the same with it.
        let level = [level, level & 1, 0].into_iter().find(|level| *level < levels)?;
        let sign = dead(self.symbol(key, layout, level)?).or_else(|| self.letter(key, layout, level))?;
        Some(if is_mark(sign) { format!("\u{25CC}{sign}") } else { sign.to_string() })
    }

    /// The letters of each layout, all in the same order of the keys: first without Shift, then
    /// with it. Keys that type nothing in one of the layouts are left out.
    pub fn layouts(&self) -> Vec<String> {
        let library = self.library;
        // SAFETY: `new` returns only with a keymap, and the calls only read it.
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
                    (0..count).map(|layout| self.letter(key, layout, level)).collect();
                for (layout, letter) in layouts.iter_mut().zip(letters.into_iter().flatten()) {
                    layout.push(letter);
                }
            }
        }
        layouts
    }
}

/// The accent of a dead key, which waits for the letter below it. The symbols stand one after the other.
fn dead(symbol: u32) -> Option<char> {
    const FIRST: u32 = 0xFE50;
    #[rustfmt::skip]
    const ACCENTS: [char; 32] = [
        '`', '´', '^', '~', '¯', '˘', '˙', '¨', '˚', '˝', 'ˇ', '¸', '˛', '\u{37A}', '゛', '゜',
        '\u{323}', '\u{309}', '\u{31B}', '\u{335}', '\u{313}', '\u{314}', '\u{30F}', '\u{325}',
        '\u{331}', '\u{32D}', '\u{330}', '\u{32E}', '\u{324}', '\u{311}', '\u{326}', '¤',
    ];
    ACCENTS.get(symbol.checked_sub(FIRST)? as usize).copied()
}

/// Whether a letter stands on, below or around another one, such as the tones of Thai. Alone nobody could
/// read it.
fn is_mark(letter: char) -> bool {
    let code = letter as u32;
    match code {
        // Latin, Hebrew, Arabic with Syriac and Thaana.
        0x300..=0x36F | 0x591..=0x5BD | 0x5BF | 0x5C1..=0x5C7 => code != 0x5C3 && code != 0x5C6,
        0x610..=0x61A | 0x64B..=0x65F | 0x670 | 0x730..=0x74A | 0x7A6..=0x7B0 => true,
        // The scripts of India share one order, in blocks of 128.
        0x900..=0xD7F => {
            matches!(code % 0x80, 0..=3 | 0x3C | 0x3E..=0x4D | 0x51..=0x57 | 0x62 | 0x63)
                && !matches!(code, 0x980 | 0xD54..=0xD56)
        }
        0xD81..=0xD83 | 0xDCA..=0xDDF | 0xDF2 | 0xDF3 => true,
        // Thai and Lao.
        0xE31 | 0xE34..=0xE3A | 0xE47..=0xE4E | 0xEB1 | 0xEB4..=0xEBC | 0xEC8..=0xECE => true,
        // Tibetan, Burmese and Khmer.
        0xF18 | 0xF19 | 0xF35 | 0xF37 | 0xF39 | 0xF71..=0xF84 | 0xF90..=0xFBC => true,
        0x102B..=0x103E | 0x1056..=0x1059 | 0x17B4..=0x17D3 | 0x17DD => true,
        _ => false,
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
    use super::*;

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

    #[test]
    fn the_keyboard_on_the_screen_shows_what_the_real_one_types() {
        const WHOLE: &[u8] = br#"xkb_keymap {
            xkb_keycodes { include "evdev+aliases(qwerty)" };
            xkb_types { include "complete" };
            xkb_compat { include "complete" };
            xkb_symbols { include "pc+us+th:2+de:3+inet(evdev)" };
        };"#;
        let Some(mut keys) = Keys::new(WHOLE) else { return eprintln!("no xkbcommon here") };
        let sign = |keys: &Keys, code, layout, level| keys.sign(code, layout, level).unwrap_or_default();
        // Q, and H with a tone and a vowel sign in Thai.
        let levels = |keys: &Keys, code, layout| [0, 1].map(|level| sign(keys, code, layout, level));
        assert_eq!([levels(&keys, 16, 0), levels(&keys, 35, 0)], [["q", "Q"], ["h", "H"]]);
        assert_eq!([levels(&keys, 16, 1), levels(&keys, 35, 1)], [["ๆ", "๐"], ["◌้", "◌็"]]);
        // The keys for accents of a German keyboard.
        assert_eq!([sign(&keys, 13, 2, 0), sign(&keys, 13, 2, 1), sign(&keys, 41, 2, 0)], ["´", "`", "^"]);
        // What is shown is what the modifiers give that are told with the key.
        for (level, held) in [(0, 0), (1, 1), (2, 1 << 7), (3, 1 | 1 << 7)] {
            for layout in 0..3 {
                keys.hold(held, 0, 0, layout);
                for code in (2..=13).chain(16..=27).chain(30..=40).chain(44..=53) {
                    if let Some(typed) = keys.text(code) {
                        let shown = sign(&keys, code, layout, level);
                        assert_eq!(shown.trim_start_matches('◌'), typed, "{code} {layout} {level}");
                    }
                }
            }
        }
        // The text of the keymap gives the same one again.
        let again = Keys::new(&keys.keymap().unwrap()).unwrap();
        assert_eq!((again.names(), again.layouts()), (keys.names(), keys.layouts()));
        assert_eq!(keys.names().len(), 3);
        assert!(keys.is_whole());
        // One with a few letters only is that of a tool which types them.
        assert!(!Keys::new(KEYMAP).unwrap().is_whole());
    }

    #[test]
    fn accents_and_marks_can_be_read() {
        assert_eq!([0xFE50, 0xFE51, 0xFE52, 0xFE53, 0xFE57].map(dead), ['`', '´', '^', '~', '¨'].map(Some));
        assert_eq!([dead(0x61), dead(0xFE70)], [None, None]);
        for mark in ['ั', 'ิ', 'ู', '็', '่', '์', '\u{301}', '\u{64E}', '\u{93F}', '\u{94D}', '\u{9BF}']
        {
            assert!(is_mark(mark), "{mark:?}");
        }
        for letter in ['a', 'ก', 'ะ', 'า', 'ำ', 'เ', 'ๆ', '๐', '฿', '´', 'ا', 'क', 'ॐ', 'ক', 'ৎ']
        {
            assert!(!is_mark(letter), "{letter:?}");
        }
    }
}
