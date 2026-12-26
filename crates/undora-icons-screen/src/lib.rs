//! Loaded into `xfdesktop` with `LD_PRELOAD`, so that it shows icons on the wallpaper of
//! `undora-desktop` instead of black.
//!
//! libxfce4windowing 4.20.2 forgets on which screens a workspace is when labwc tells it so before
//! it knows the screens, which is always. Then `xfdesktop` waits for its background and paints
//! black. labwc has one group of workspaces, and that is on every screen: this answers so. The
//! background is an empty picture, and here its window becomes as clear as that.

use std::ffi::{c_char, c_int, c_uint, c_void};
use std::sync::Once;

type Object = *mut c_void;

unsafe extern "C" {
    fn xfw_screen_get_default() -> Object;
    fn xfw_screen_get_monitors(screen: Object) -> Object;
    fn g_object_unref(object: Object);
    fn gdk_screen_get_default() -> Object;
    fn gtk_css_provider_new() -> Object;
    fn gtk_css_provider_load_from_data(
        provider: Object,
        data: *const c_char,
        length: isize,
        error: Object,
    ) -> c_int;
    fn gtk_style_context_add_provider_for_screen(screen: Object, provider: Object, priority: c_uint);
    fn unsetenv(name: *const c_char) -> c_int;
}

/// Runs before `xfdesktop` itself. The programs that it starts must not load this library: they
/// lack the functions above, and would end at once.
extern "C" fn keep_to_xfdesktop() {
    // SAFETY: no other thread exists yet, and the name ends with a zero.
    unsafe { unsetenv(c"LD_PRELOAD".as_ptr()) };
}

// SAFETY: the loader calls what this section lists, once, with arguments that may be ignored.
#[used]
#[unsafe(link_section = ".init_array")]
static BEFORE_XFDESKTOP: extern "C" fn() = keep_to_xfdesktop;

/// The windows of the desktop itself; its questions and menus keep their background.
const CLEAR: &std::ffi::CStr =
    c"window.background:not(.csd):not(.dialog):not(.popup) { background: none; background-color: transparent; }";
/// `GTK_STYLE_PROVIDER_PRIORITY_APPLICATION`: over the theme, under the file of the person.
const PRIORITY: c_uint = 600;

/// Takes the place of the function of the library. The list belongs to the screen, as there.
#[unsafe(no_mangle)]
pub extern "C" fn xfw_workspace_group_get_monitors(_group: Object) -> Object {
    static STYLE: Once = Once::new();
    // SAFETY: `xfdesktop` calls this from the only thread that uses GTK, after it has opened the
    // screen, and holds both screens itself for as long as it runs. The text ends with a zero,
    // which is what the length -1 means, and an error may be ignored with a null pointer.
    unsafe {
        STYLE.call_once(|| {
            let provider = gtk_css_provider_new();
            gtk_css_provider_load_from_data(provider, CLEAR.as_ptr(), -1, std::ptr::null_mut());
            gtk_style_context_add_provider_for_screen(gdk_screen_get_default(), provider, PRIORITY);
            g_object_unref(provider);
        });
        let screen = xfw_screen_get_default();
        let monitors = xfw_screen_get_monitors(screen);
        g_object_unref(screen);
        monitors
    }
}
