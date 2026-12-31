//! Utility: programs that run as administrator are above this one, and Windows shows us none of their keys. The app this
//! comes with may run as administrator, too. While such a program is in front, a small process of it hands over the keys
//! that belong to our shortcuts, and brings forward what we may not. The two programs share nothing but the messages described here and in
//! the app's `crates/core-widgets/src/keys.rs`. Without the app everything is as Windows has it.
//!
//! A key comes in two steps. First the app asks what we make of it, and we only remember that. If the answer was there in
//! time it says so, and we act; otherwise the key went to Windows, and we forget it. So never do both answer one press.
//!
//! Any program of the user can send these messages. So they do no more than a key press does, and are only heard while
//! such a program really is in front. Who can send them could just as well press the keys.
use crate::keys;
use crate::util::{data_dir, hwnd, id};
use crate::wins;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering::Relaxed};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
// 32 bits wide on a 32-bit Windows, and these are not.
#[cfg(test)]
use crate::util::long::GetWindowLongPtrW;
use crate::util::long::SetWindowLongPtrW;

const CLASS: PCWSTR = w!("SmoothShellKeys");
/// The windows of the app for our requests: of the process that sees the keys, and of the one that starts it.
const HELPER: PCWSTR = w!("UtilityWidgetKeys");
const KEEPER: PCWSTR = w!("UtilityWidgetKeysStart");
/// The app answers at once, or it hangs.
const PATIENCE: u32 = 200;

static WINDOW: AtomicIsize = AtomicIsize::new(0);
static KEY: AtomicU32 = AtomicU32::new(0);
static TAKEN: AtomicU32 = AtomicU32::new(0);

/// The modifiers as they were before the key.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(crate) struct Mods {
    pub win: bool,
    pub alt: bool,
    pub shift: bool,
    pub ctrl: bool,
}
/// A key somebody else has seen for us.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Passed {
    pub vk: u16,
    pub down: bool,
    /// It is held down and repeats.
    pub again: bool,
    pub injected: bool,
    pub mods: Mods,
    pub time: u32,
    /// By which it is confirmed.
    pub number: u32,
}
impl Passed {
    fn read(w: usize, l: isize) -> Passed {
        let on = |bit: u32| w >> bit & 1 != 0;
        let mods = Mods { win: on(11), alt: on(12), shift: on(13), ctrl: on(14) };
        Passed { vk: (w & 0xff) as u16, down: on(8), again: on(9), injected: on(10), mods, time: l as u64 as u32, number: (l as u64 >> 32) as u32 }
    }
}
/// What the app does with the key then.
pub(crate) fn answer(swallow: bool, mask: bool) -> isize {
    1 | (swallow as isize) << 1 | (mask as isize) << 2
}
/// Which keys are ours, as a number the app reads at our window.
pub(crate) fn bits(win: bool, alt_tab: bool, volume: bool, clips: bool, switching: bool) -> isize {
    [win, alt_tab, volume, clips, switching].iter().enumerate().fold(0, |b, (i, on)| b | (*on as isize) << i)
}

/// Is a program in front that we get no keys from?
fn covered() -> bool {
    above_us(wins::foreground())
}
/// Does this window belong to a program that runs as administrator?
pub(crate) fn above_us(h: isize) -> bool {
    let p = wins::pid(hwnd(h));
    p != 0 && p != std::process::id() && wins::elevated(p)
}
/// Is somebody there to help us with those?
pub(crate) fn helped() -> bool {
    window(HELPER).is_some()
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == KEY.load(Relaxed) && m != 0 {
        return LRESULT(if covered() { keys::handed(&Passed::read(w.0, l.0)) } else { 0 });
    }
    if m == TAKEN.load(Relaxed) && m != 0 {
        keys::taken(w.0 as u32);
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(h, m, w, l) }
}

/// Be there for the app. Belongs to the thread of the keys, so that nothing else keeps an answer waiting.
pub(crate) fn listen() {
    unsafe {
        let Ok(hi) = GetModuleHandleW(None) else { return };
        KEY.store(RegisterWindowMessageW(w!("SmoothShellKey")), Relaxed);
        TAKEN.store(RegisterWindowMessageW(w!("SmoothShellKeyTaken")), Relaxed);
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: CLASS, ..Default::default() });
        let title: HSTRING = data_dir().as_os_str().into();
        if let Ok(h) = CreateWindowExW(Default::default(), CLASS, &title, Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(hi.into()), None) {
            WINDOW.store(id(h), Relaxed);
        }
    }
}
pub(crate) fn leave() {
    let h = WINDOW.swap(0, Relaxed);
    if h != 0 {
        unsafe {
            let _ = DestroyWindow(hwnd(h));
        }
        look_again();
    }
}
/// Say which keys are ours. The app has to do something about it unless it is only the switcher that opened or closed.
pub(crate) fn say(bits: isize) {
    const SWITCHING: isize = 1 << 4;
    let h = WINDOW.load(Relaxed);
    if h != 0 {
        let was = unsafe { SetWindowLongPtrW(hwnd(h), GWLP_USERDATA, bits) };
        if (was ^ bits) & !SWITCHING != 0 {
            look_again();
        }
    }
}

fn window(class: PCWSTR) -> Option<HWND> {
    unsafe { FindWindowExW(Some(HWND_MESSAGE), None, class, None) }.ok()
}
fn ask() -> u32 {
    unsafe { RegisterWindowMessageW(w!("UtilityWidgetKeysAsk")) }
}
/// The app may have to begin or stop watching the keys.
fn look_again() {
    for h in [HELPER, KEEPER].into_iter().filter_map(window) {
        unsafe {
            let _ = PostMessageW(Some(h), ask(), WPARAM(0), LPARAM(0));
        }
    }
}
/// Bring a window to the front, and back if it is minimised and its program above us. Windows does not let us do that
/// over a program that runs as administrator, and the app does it only right after one of our shortcuts. `false`: it is up to us.
pub fn forward(h: HWND) -> bool {
    let Some(to) = window(HELPER).filter(|_| covered()) else { return false };
    let mut done = 0;
    unsafe {
        SendMessageTimeoutW(to, ask(), WPARAM(h.0 as usize), LPARAM(0), SMTO_ABORTIFHUNG, PATIENCE, Some(&mut done));
    }
    done == 1
}

#[cfg(test)]
mod tests {
    use super::*;
    // The same numbers as in the tests of the app, crates/core-widgets/src/keys.rs and keys/filter.rs.
    // On 32 bits the second number is cut off. The app sends none there.
    #[cfg(target_pointer_width = "64")]
    #[test]
    fn a_key_from_two_numbers() {
        let p = Passed::read(0x3109, 0x7_8000_0001);
        assert_eq!(p, Passed { vk: 9, down: true, again: false, injected: false, mods: Mods { alt: true, shift: true, ..Default::default() }, time: 0x8000_0001, number: 7 });
        let p = Passed::read(0x7FFE, -1);
        assert_eq!(p, Passed { vk: 0xFE, down: true, again: true, injected: true, mods: Mods { win: true, alt: true, shift: true, ctrl: true }, time: u32::MAX, number: u32::MAX });
        assert_eq!(Passed::read(0x0109, 0).mods, Mods::default());
    }
    #[test]
    fn what_the_app_hears() {
        assert_eq!([answer(false, false), answer(true, false), answer(false, true)], [1, 3, 5]);
        assert_eq!(bits(true, true, true, true, false), 15);
        assert_eq!(bits(true, true, true, true, true), 31);
        assert_eq!((bits(false, true, false, false, false), bits(false, false, false, false, true)), (2, 16));
    }
    #[link(name = "user32")]
    extern "system" {
        fn CreateDesktopW(name: PCWSTR, device: *const u16, mode: *const u8, flags: u32, access: u32, security: *const u8) -> isize;
        fn SetThreadDesktop(d: isize) -> BOOL;
        fn CloseDesktop(d: isize) -> BOOL;
    }
    /// The window as the app finds it. There is no hook, and no window is in front on a desktop that is never shown.
    #[test]
    #[ignore = "makes a desktop that is never shown"]
    fn the_app_finds_us_and_a_forged_key_does_nothing() {
        std::thread::spawn(|| unsafe {
            let desk = CreateDesktopW(w!("SmoothAboveTest"), std::ptr::null(), std::ptr::null(), 0, 0x1000_0000, std::ptr::null());
            assert!(desk != 0 && SetThreadDesktop(desk).as_bool(), "never on the desktop of the user");
            assert!(!forward(hwnd(1)), "without the app it is up to us");
            listen();
            say(bits(true, true, false, false, true));
            let title: HSTRING = data_dir().as_os_str().into();
            let h = FindWindowExW(Some(HWND_MESSAGE), None, w!("SmoothShellKeys"), &title).unwrap();
            assert_eq!((id(h), GetWindowLongPtrW(h, GWLP_USERDATA)), (WINDOW.load(Relaxed), 19));
            assert_eq!(SendMessageW(h, KEY.load(Relaxed), Some(WPARAM(0x1109)), Some(LPARAM(1 << 32))).0, 0, "no program that runs as administrator is in front");
            assert_eq!(SendMessageW(h, TAKEN.load(Relaxed), Some(WPARAM(1)), None).0, 0);
            leave();
            assert!(FindWindowExW(Some(HWND_MESSAGE), None, w!("SmoothShellKeys"), &title).is_err());
            desk
        })
        .join()
        .map(|desk| unsafe { CloseDesktop(desk) })
        .unwrap()
        .unwrap();
    }
}
