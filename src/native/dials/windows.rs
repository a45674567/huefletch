//! Install only while the linked Lightroom window is in front. Reject
//! injected events and re-check the foreground window in both callbacks.
use super::{Event, Tap, dispatch};
pub use huefletch::migrate::windows_position as position;
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::HWND,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, MAPVK_VSC_TO_VK, MapVirtualKeyW, VK_CONTROL, VK_LEFT, VK_LSHIFT,
            VK_LWIN, VK_MENU, VK_RIGHT, VK_RSHIFT, VK_RWIN, VK_SHIFT,
        },
        WindowsAndMessaging::*,
    },
};

pub fn permission() -> Result<(), String> {
    worker()
        .map(|_| ())
        .ok_or_else(|| "Could not start the text focus check.".into())
}
pub fn classic() -> Option<usize> {
    // SAFETY: borrow the current top-level window for these synchronous checks.
    let owner = unsafe { GetForegroundWindow() } as usize;
    (owner != 0 && super::super::classic_frontmost() && front(owner)).then_some(owner)
}
pub fn front(owner: usize) -> bool {
    // SAFETY: window handles are never dereferenced in Rust.
    unsafe { GetForegroundWindow() as usize == owner }
}
fn held(vk: u32) -> bool {
    // SAFETY: read only the high bit for a modifier or the assigned key.
    unsafe { GetAsyncKeyState(vk as i32) < 0 }
}
fn vk(code: u16) -> u32 {
    // SAFETY: map a physical position in the current keyboard layout.
    unsafe { MapVirtualKeyW(u32::from(code), MAPVK_VSC_TO_VK) }
}
// A consumed low-level press can be absent from GetAsyncKeyState.
// Real key-up, window changes and clicks cancel immediately. Bound the
// lifetime of a lost key-up by waiting for the next hardware repeat.
pub fn released(_: u16, since_press: std::time::Duration) -> bool {
    since_press > super::REPEAT_LIMIT
}
fn class(hwnd: HWND) -> Option<String> {
    let mut data = [0u16; 128];
    // SAFETY: stack buffer size is expressed in UTF-16 units.
    let len = unsafe { GetClassNameW(hwnd, data.as_mut_ptr(), data.len() as i32) };
    if len <= 0 || len >= 127 {
        return None;
    }
    Some(String::from_utf16_lossy(&data[..len as usize]).to_ascii_lowercase())
}
fn canvas(owner: usize) -> Option<HWND> {
    focused(owner, false)
}
fn focused(owner: usize, import: bool) -> Option<HWND> {
    let window = owner as HWND;
    let mut gui = GUITHREADINFO {
        cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: snapshot the foreground thread and reject dialogs, menus, text
    // controls, caret owners and mouse capture. Never read window text.
    unsafe {
        if !front(owner)
            || GetGUIThreadInfo(0, &mut gui) == 0
            || gui.hwndActive != window
            || gui.hwndFocus.is_null()
            || !gui.hwndCaret.is_null()
            || gui.flags != 0
            || !gui.hwndCapture.is_null()
            || GetWindow(window, GW_OWNER).is_null() == import
            || GetAncestor(gui.hwndFocus, GA_ROOT) != window
        {
            return None;
        }
    }
    let name = class(gui.hwndFocus)?;
    if class(window)? == "#32770"
        || [
            "edit",
            "combo",
            "text",
            "ime",
            "search",
            "input",
            "document",
            "internet explorer",
            "chrome_render",
        ]
        .iter()
        .any(|s| name.contains(s))
    {
        return None;
    }
    Some(gui.hwndFocus)
}
// UI Automation may block inside the target. A single worker owns its COM
// apartment. No requests queue behind a slow query and late replies expire.
type Probe = std::sync::mpsc::SyncSender<(u32, std::sync::mpsc::SyncSender<bool>)>;
fn worker() -> Option<&'static Probe> {
    use windows::Win32::{
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize,
        },
        UI::Accessibility::{
            CUIAutomation, IUIAutomation, UIA_ComboBoxControlTypeId, UIA_DocumentControlTypeId,
            UIA_EditControlTypeId,
        },
    };
    static PROBE: std::sync::OnceLock<Option<Probe>> = std::sync::OnceLock::new();
    PROBE
        .get_or_init(|| {
            let (tx, rx) =
                std::sync::mpsc::sync_channel::<(u32, std::sync::mpsc::SyncSender<bool>)>(0);
            std::thread::Builder::new()
                .name("Classic focus".into())
                .spawn(move || {
                    // SAFETY: all COM creation, use and release occurs in this MTA.
                    unsafe {
                        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
                            return;
                        }
                        if let Ok(client) = CoCreateInstance::<_, IUIAutomation>(
                            &CUIAutomation,
                            None,
                            CLSCTX_INPROC_SERVER,
                        ) {
                            for (pid, reply) in rx {
                                let canvas = client.GetFocusedElement().ok().is_some_and(|el| {
                                    el.CurrentProcessId().ok() == Some(pid as i32)
                                        && el.CurrentIsPassword().is_ok_and(|v| !v.as_bool())
                                        && el.CurrentControlType().is_ok_and(|t| {
                                            ![
                                                UIA_EditControlTypeId,
                                                UIA_ComboBoxControlTypeId,
                                                UIA_DocumentControlTypeId,
                                            ]
                                            .contains(&t)
                                        })
                                });
                                let _ = reply.try_send(canvas);
                            }
                        }
                        CoUninitialize()
                    }
                })
                .ok()?;
            Some(tx)
        })
        .as_ref()
}
pub fn allowed(owner: usize) -> bool {
    safe_focus(owner, false)
}
fn safe_focus(owner: usize, import: bool) -> bool {
    let Some(focus) = focused(owner, import) else {
        return false;
    };
    let Some(probe) = worker() else { return false };
    let mut pid = 0;
    // SAFETY: the process ID output points to local storage.
    unsafe {
        GetWindowThreadProcessId(owner as HWND, &mut pid);
    }
    let (reply, rx) = std::sync::mpsc::sync_channel(1);
    pid != 0
        && probe.try_send((pid, reply)).is_ok()
        && rx.recv_timeout(std::time::Duration::from_millis(25)) == Ok(true)
        && focused(owner, import) == Some(focus)
}
pub fn replay(owner: usize, tap: Tap) {
    if (position(tap.code).is_none()
        && !super::play::special(tap.code).is_some_and(|name| name != "Escape"))
        || held(VK_SHIFT.into()) != tap.shift
    {
        return;
    }
    let Some(target) = canvas(owner) else { return };
    let key = vk(tap.code);
    if key == 0 || !front(owner) {
        return;
    }
    // SAFETY: send a single assigned tap to this verified window only. Posted
    // messages do not enter the low-level hook or change global key state.
    unsafe {
        let params = 1 | ((tap.code as isize) << 16);
        if PostMessageW(target, WM_KEYDOWN, key as usize, params) != 0 {
            PostMessageW(target, WM_KEYUP, key as usize, params | 0xc0000000);
        }
    }
}
fn reserved() -> bool {
    [VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN]
        .iter()
        .any(|v| held(u32::from(*v)))
}
unsafe extern "system" fn keyboard(code: i32, msg: usize, data: isize) -> isize {
    // SAFETY: Windows lends the structure for HC_ACTION only.
    if code == 0
        && data != 0
        && std::panic::catch_unwind(|| unsafe {
            if !super::current() {
                return false;
            }
            let k = &*(data as *const KBDLLHOOKSTRUCT);
            if k.flags & (LLKHF_INJECTED | LLKHF_LOWER_IL_INJECTED) != 0 {
                return false;
            }
            if k.flags & LLKHF_ALTDOWN != 0
                || reserved()
                || matches!(msg as u32, WM_SYSKEYDOWN | WM_SYSKEYUP)
            {
                return dispatch(Event::Cancel);
            }
            let key = k.vkCode as u16;
            if matches!(key, VK_LSHIFT | VK_RSHIFT | VK_SHIFT) {
                return false;
            }
            let shift = held(VK_SHIFT.into());
            let down = msg as u32 == WM_KEYDOWN;
            if k.flags & LLKHF_EXTENDED != 0 && matches!(key, VK_LEFT | VK_RIGHT) {
                return dispatch(Event::Arrow {
                    right: key == VK_RIGHT,
                    down,
                    shift,
                });
            }
            if k.flags & LLKHF_EXTENDED != 0 || k.scanCode > 127 {
                return dispatch(Event::Cancel);
            }
            dispatch(Event::Key {
                code: k.scanCode as u16,
                down,
                shift,
                repeat: down && held(k.vkCode),
            })
        })
        .unwrap_or(false)
    {
        return 1;
    }
    // SAFETY: pass the untouched event down the hook chain.
    unsafe { CallNextHookEx(null_mut(), code, msg, data) }
}
unsafe extern "system" fn mouse(code: i32, msg: usize, data: isize) -> isize {
    // SAFETY: Windows lends the wheel record during HC_ACTION only.
    if code == 0
        && data != 0
        && matches!(
            msg as u32,
            WM_MOUSEWHEEL | WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN
        )
        && std::panic::catch_unwind(|| unsafe {
            if !super::current() {
                return false;
            }
            let m = &*(data as *const MSLLHOOKSTRUCT);
            if m.flags & 3 != 0 {
                return false;
            }
            if msg as u32 != WM_MOUSEWHEEL || reserved() {
                return dispatch(Event::Cancel);
            }
            dispatch(Event::Scroll {
                amount: f32::from((m.mouseData >> 16) as i16) / 120.,
                continuous: false,
                shift: held(VK_SHIFT.into()),
                momentum: false,
            })
        })
        .unwrap_or(false)
    {
        return 1;
    }
    // SAFETY: preserve non-dial input.
    unsafe { CallNextHookEx(null_mut(), code, msg, data) }
}
pub struct Hook(HHOOK, HHOOK);
impl Hook {
    pub fn new(owner: usize) -> Result<Self, String> {
        if !front(owner) {
            return Err("Lightroom lost focus. Enable held keys again.".into());
        }
        // SAFETY: static functions, no external context. Installation and teardown
        // run on the UI message-pump thread. Roll back a partial registration.
        unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            let keys = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), module, 0);
            if keys.is_null() {
                return Err(format!(
                    "Keyboard unavailable. {}",
                    std::io::Error::last_os_error()
                ));
            }
            let wheel = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), module, 0);
            if wheel.is_null() {
                let error = std::io::Error::last_os_error();
                UnhookWindowsHookEx(keys);
                return Err(format!("Wheel unavailable. {error}"));
            }
            Ok(Self(keys, wheel))
        }
    }
    pub fn enabled(&self) -> bool {
        !self.0.is_null() && !self.1.is_null()
    }
}
impl Drop for Hook {
    fn drop(&mut self) {
        // SAFETY: unregister both owned hooks on the installing thread.
        unsafe {
            UnhookWindowsHookEx(self.1);
            UnhookWindowsHookEx(self.0);
        }
    }
}

use super::culling::{Choice, large_enough};
#[derive(PartialEq)]
pub struct ImportTarget {
    catalog: HWND,
    grid: HWND,
    pid: u32,
}
pub fn import_target(owner: usize) -> Option<ImportTarget> {
    use windows_sys::Win32::{
        Foundation::RECT,
        UI::Input::KeyboardAndMouse::{GetKeyboardLayout, VkKeyScanExW},
    };
    if classic() != Some(owner) || reserved() || held(VK_SHIFT.into()) {
        return None;
    }
    let window = owner as HWND;
    // SAFETY: the two borrowed windows must belong to this foreground Classic
    // process. Restrict output to a known keyboard layout and a verified grid.
    unsafe {
        let catalog = GetWindow(window, GW_OWNER);
        if catalog.is_null() || class(catalog)? != "agwinmainframe" {
            return None;
        }
        let style = GetWindowLongW(window, GWL_STYLE) as u32;
        if style & WS_POPUP == 0 || style & WS_CAPTION != 0 {
            return None;
        }
        let (mut pid, mut other) = (0, 0);
        let thread = GetWindowThreadProcessId(window, &mut pid);
        if thread == 0
            || pid == 0
            || GetWindowThreadProcessId(catalog, &mut other) == 0
            || pid != other
        {
            return None;
        }
        let layout = GetKeyboardLayout(thread);
        if layout.is_null()
            || (layout as usize & 0xffff) != 0x409
            || [(b'p', 0x50), (b'x', 0x58), (96, 0xc0)]
                .iter()
                .any(|(c, key)| VkKeyScanExW(*c as u16, layout) != *key)
        {
            return None;
        }
        let size = |h| {
            let mut r = RECT::default();
            (GetWindowRect(h, &mut r) != 0).then(|| {
                (
                    f64::from(r.right) - f64::from(r.left),
                    f64::from(r.bottom) - f64::from(r.top),
                )
            })
        };
        if !large_enough(size(window)?, size(catalog)?) {
            return None;
        }
        let grid = focused(owner, true)?;
        if !safe_focus(owner, true) || focused(owner, true) != Some(grid) {
            return None;
        }
        Some(ImportTarget { catalog, grid, pid })
    }
}
pub fn same_import(owner: usize, target: &ImportTarget) -> bool {
    import_target(owner).as_ref() == Some(target)
}
pub fn send_import(
    owner: usize,
    target: &ImportTarget,
    choice: Choice,
    at: std::time::Instant,
) -> bool {
    if !same_import(owner, target) || at.elapsed() > super::TTL || !front(owner) {
        return false;
    }
    let (key, code): (usize, isize) = match choice {
        Choice::Include => (0x50, 25),
        Choice::Exclude => (0x58, 45),
        Choice::Toggle => (0xc0, 41),
        Choice::Next => (0x27, 0x14d),
    };
    let params = 1 | (code << 16);
    // SAFETY: address only the previously verified, still-focused HWND.
    unsafe {
        PostMessageW(target.grid, WM_KEYDOWN, key, params) != 0
            && PostMessageW(target.grid, WM_KEYUP, key, params | 0xc0000000) != 0
    }
}
