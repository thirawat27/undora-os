//! Loaded into `xfdesktop` with `LD_PRELOAD`, so that it shows icons on the wallpaper of
//! `undora-desktop` instead of black.
//!
//! libxfce4windowing 4.20.2 forgets on which screens a workspace is when labwc tells it so before
//! it knows the screens, which is always. Then `xfdesktop` waits for its background and paints
//! black. labwc has one group of workspaces, and that is on every screen: this answers so. The
//! background is an empty picture, and here its window becomes as clear as that.
//!
//! The same version crashes when labwc reads its settings again: it uses the group of a workspace
//! that has none at that moment. So it does not hear of workspaces at all, and takes the single one
//! that it has for compositors without them. Nothing on the desktop depends on the workspace.

use std::ffi::{CStr, c_char, c_int, c_uint, c_void};
use std::sync::{Once, OnceLock};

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
    fn dlsym(handle: Object, name: *const c_char) -> Object;
    fn wl_proxy_get_class(proxy: Object) -> *const c_char;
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
const CLEAR: &CStr =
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

/// What labwc calls the workspaces.
const WORKSPACES: &CStr = c"ext_workspace_manager_v1";
/// `RTLD_NEXT`: the function that this library has taken the place of.
const NEXT: Object = -1isize as Object;

type AddListener = unsafe extern "C" fn(Object, *const c_void, Object) -> c_int;

/// `wl_registry_listener`: what a program does when it hears of an interface, and of its end.
#[repr(C)]
struct Listener {
    global: unsafe extern "C" fn(Object, Object, u32, *const c_char, u32),
    global_remove: unsafe extern "C" fn(Object, Object, u32),
}

/// What the program itself has asked for.
struct Asked {
    listener: *const Listener,
    data: Object,
}

static WITHOUT_WORKSPACES: Listener = Listener { global: tell, global_remove: tell_end };

/// Takes the place of the function of libwayland, for the list of interfaces only.
///
/// # Safety
///
/// As for the one of libwayland.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_proxy_add_listener(
    proxy: Object,
    listener: *const c_void,
    data: Object,
) -> c_int {
    static REAL: OnceLock<AddListener> = OnceLock::new();
    let real = REAL.get_or_init(|| {
        // SAFETY: libwayland is loaded, or nobody could have a proxy, and has a function of this type.
        unsafe { std::mem::transmute::<Object, AddListener>(dlsym(NEXT, c"wl_proxy_add_listener".as_ptr())) }
    });
    // SAFETY: the caller gives a living proxy, whose class is a text that ends with a zero.
    if unsafe { CStr::from_ptr(wl_proxy_get_class(proxy)) } != c"wl_registry" {
        // SAFETY: these are the arguments of the caller.
        return unsafe { real(proxy, listener, data) };
    }
    // It lives as long as the program: there are only a few lists, each for the whole time.
    let asked = Box::into_raw(Box::new(Asked { listener: listener.cast(), data }));
    // SAFETY: the listener is static, and its functions get what they expect as their data.
    unsafe { real(proxy, (&raw const WITHOUT_WORKSPACES).cast(), asked.cast()) }
}

unsafe extern "C" fn tell(
    asked: Object,
    registry: Object,
    name: u32,
    interface: *const c_char,
    version: u32,
) {
    // SAFETY: the data is what `wl_proxy_add_listener` has given, the listener in it is that of the
    // program, and the name of the interface ends with a zero.
    unsafe {
        let asked = &*asked.cast::<Asked>();
        if CStr::from_ptr(interface) != WORKSPACES {
            ((*asked.listener).global)(asked.data, registry, name, interface, version);
        }
    }
}

unsafe extern "C" fn tell_end(asked: Object, registry: Object, name: u32) {
    // SAFETY: as above.
    unsafe {
        let asked = &*asked.cast::<Asked>();
        ((*asked.listener).global_remove)(asked.data, registry, name);
    }
}
