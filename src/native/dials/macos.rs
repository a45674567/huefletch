//! Quartz tap scoped to Classic's process. Taps are sent back only to that PID.
use super::{Event, Tap, dispatch};
use core_foundation_sys::{
    base::{CFGetTypeID, CFRelease, CFTypeID, CFTypeRef},
    mach_port::{CFMachPortCreateRunLoopSource, CFMachPortInvalidate, CFMachPortRef},
    runloop::{
        CFRunLoopAddSource, CFRunLoopGetMain, CFRunLoopRemoveSource, CFRunLoopSourceRef,
        kCFRunLoopCommonModes,
    },
    string::{
        CFStringCreateWithCString, CFStringGetCString, CFStringGetTypeID, CFStringRef,
        kCFStringEncodingUTF8,
    },
};
pub use huefletch::migrate::mac_position as position;
use std::{
    ffi::{CStr, c_void},
    ptr::{null, null_mut},
};

type Quartz = *mut c_void;
type Callback = unsafe extern "C" fn(*mut c_void, u32, Quartz, *mut c_void) -> Quartz;
#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventTapCreateForPid(
        pid: i32,
        placement: u32,
        options: u32,
        mask: u64,
        callback: Callback,
        user: *mut c_void,
    ) -> CFMachPortRef;
    fn CGEventTapEnable(port: CFMachPortRef, enable: bool);
    fn CGEventTapIsEnabled(port: CFMachPortRef) -> bool;
    fn CGEventGetFlags(e: Quartz) -> u64;
    fn CGEventGetIntegerValueField(e: Quartz, field: u32) -> i64;
    fn CGEventSetIntegerValueField(e: Quartz, field: u32, value: i64);
    fn CGEventCreateKeyboardEvent(src: Quartz, code: u16, down: bool) -> Quartz;
    fn CGEventSetFlags(e: Quartz, flags: u64);
    fn CGEventPostToPid(pid: i32, e: Quartz);
    fn CGEventSourceKeyState(state: i32, key: u16) -> bool;
}
#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef;
    fn AXUIElementSetMessagingTimeout(e: CFTypeRef, timeout: f32) -> i32;
    fn AXUIElementCopyAttributeValue(e: CFTypeRef, name: CFStringRef, out: *mut CFTypeRef) -> i32;
    fn AXUIElementGetTypeID() -> CFTypeID;
}

pub fn classic() -> Option<usize> {
    let app = objc2_app_kit::NSWorkspace::sharedWorkspace().frontmostApplication()?;
    if app.bundleIdentifier()?.to_string() != "com.adobe.LightroomClassicCC7" {
        return None;
    }
    usize::try_from(app.processIdentifier())
        .ok()
        .filter(|v| *v != 0)
}
pub fn front(owner: usize) -> bool {
    classic() == Some(owner)
}
pub fn released(code: u16, _: std::time::Duration) -> bool {
    // SAFETY: read the hardware state of the assigned dial alone.
    unsafe { !CGEventSourceKeyState(1, code) }
}
pub fn permission() -> Result<(), String> {
    // SAFETY: synchronous permission query without a prompt.
    if unsafe { AXIsProcessTrusted() } {
        Ok(())
    } else {
        Err("Allow Huefletch Rust under Privacy & Security → Accessibility, then try again.".into())
    }
}

struct Owned(CFTypeRef);
impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: each Owned wraps one non-null Create or Copy result.
        unsafe { CFRelease(self.0) }
    }
}
impl Owned {
    fn attribute(&self, name: &CStr) -> Option<Self> {
        // SAFETY: verify all types and set a short AX timeout on each object.
        unsafe {
            if CFGetTypeID(self.0) != AXUIElementGetTypeID()
                || AXUIElementSetMessagingTimeout(self.0, 0.025) != 0
            {
                return None;
            }
            let key = CFStringCreateWithCString(null(), name.as_ptr(), kCFStringEncodingUTF8);
            if key.is_null() {
                return None;
            }
            let mut value = null();
            let status = AXUIElementCopyAttributeValue(self.0, key, &mut value);
            CFRelease(key.cast());
            if status != 0 || value.is_null() {
                return None;
            }
            Some(Owned(value))
        }
    }
    fn text(&self) -> Option<String> {
        // SAFETY: role names are short CFStrings. Conversion includes the NUL.
        unsafe {
            if CFGetTypeID(self.0) != CFStringGetTypeID() {
                return None;
            }
            let mut buf = [0i8; 96];
            if CFStringGetCString(
                self.0.cast(),
                buf.as_mut_ptr(),
                buf.len() as isize,
                kCFStringEncodingUTF8,
            ) == 0
            {
                return None;
            }
            Some(CStr::from_ptr(buf.as_ptr()).to_str().ok()?.to_owned())
        }
    }
}
fn role(pid: i32) -> Option<String> {
    // SAFETY: Classic's verified, positive PID. No text contents are requested.
    let ptr = unsafe { AXUIElementCreateApplication(pid) };
    if ptr.is_null() {
        return None;
    }
    let app = Owned(ptr);
    let window = app.attribute(c"AXFocusedWindow")?;
    if window.attribute(c"AXSubrole")?.text()? != "AXStandardWindow" {
        return None;
    }
    app.attribute(c"AXFocusedUIElement")?
        .attribute(c"AXRole")?
        .text()
}
pub fn allowed(owner: usize) -> bool {
    matches!(
        role(owner as i32).as_deref(),
        Some(
            "AXWindow"
                | "AXGroup"
                | "AXImage"
                | "AXScrollArea"
                | "AXSplitGroup"
                | "AXTable"
                | "AXList"
                | "AXOutline"
                | "AXLayoutArea"
                | "AXSlider"
                | "AXButton"
                | "AXRadioButton"
                | "AXCheckBox"
                | "AXGrid"
                | "AXCell"
        )
    )
}
const DOWN: u32 = 10;
const UP: u32 = 11;
const SCROLL: u32 = 22;
const SHIFT: u64 = 1 << 17;
const RESERVED: u64 = (1 << 18) | (1 << 19) | (1 << 20);
const MARKER: i64 = 0x4846444c;
pub fn replay(owner: usize, tap: Tap) {
    if (position(tap.code).is_none()
        && !super::play::special(tap.code).is_some_and(|name| name != "Escape"))
        || !front(owner)
    {
        return;
    }
    let _ = post_pair(owner, tap);
}
fn post_pair(owner: usize, tap: Tap) -> bool {
    // SAFETY: allocate both events before sending either. Each is posted to
    // the verified Lightroom PID, marked to prevent recursion, then released.
    unsafe {
        let pair = [true, false].map(|down| CGEventCreateKeyboardEvent(null_mut(), tap.code, down));
        let ready = pair.iter().all(|p| !p.is_null());
        for e in pair {
            if e.is_null() {
                continue;
            }
            if ready {
                CGEventSetFlags(e, if tap.shift { SHIFT } else { 0 });
                CGEventSetIntegerValueField(e, 42, MARKER);
                CGEventPostToPid(owner as i32, e)
            }
            CFRelease(e.cast())
        }
        ready
    }
}
unsafe extern "C" fn route(_: *mut c_void, kind: u32, e: Quartz, _: *mut c_void) -> Quartz {
    if e.is_null() {
        return e;
    }
    // SAFETY: Quartz lends the event only until this callback returns.
    let consume = std::panic::catch_unwind(|| unsafe {
        let field = |n| CGEventGetIntegerValueField(e, n);
        if field(42) == MARKER {
            return false;
        }
        let flags = CGEventGetFlags(e);
        if flags & RESERVED != 0 || !matches!(kind, DOWN | UP | SCROLL) {
            return dispatch(Event::Cancel);
        }
        let shift = flags & SHIFT != 0;
        if kind == SCROLL {
            let continuous = field(88) != 0;
            let mut amount = field(if continuous { 96 } else { 11 });
            if shift && amount == 0 {
                amount = field(if continuous { 97 } else { 12 })
            }
            return dispatch(Event::Scroll {
                amount: amount as f32,
                continuous,
                shift,
                momentum: field(123) != 0,
            });
        }
        let Ok(code) = u16::try_from(field(9)) else {
            return false;
        };
        let down = kind == DOWN;
        if matches!(code, 123 | 124) {
            dispatch(Event::Arrow {
                down,
                right: code == 124,
                shift,
            })
        } else {
            dispatch(Event::Key {
                code,
                shift,
                down,
                repeat: field(8) != 0,
            })
        }
    })
    .unwrap_or(false);
    if consume { null_mut() } else { e }
}

pub struct Hook {
    port: CFMachPortRef,
    source: CFRunLoopSourceRef,
}
impl Hook {
    pub fn new(owner: usize) -> Result<Self, String> {
        // Clicks cancel a pending hold before a new selection or text focus.
        let mask = (1u64 << DOWN) | (1 << UP) | (1 << SCROLL) | (1 << 1) | (1 << 3) | (1 << 25);
        // SAFETY: attach this owned process-specific source on the main thread.
        unsafe {
            let port = CGEventTapCreateForPid(owner as i32, 0, 0, mask, route, null_mut());
            if port.is_null() {
                return Err(
                    "Cannot attach held keys to Classic. Check Accessibility and Input Monitoring."
                        .into(),
                );
            }
            let source = CFMachPortCreateRunLoopSource(null(), port, 0);
            if source.is_null() {
                CFMachPortInvalidate(port);
                CFRelease(port.cast());
                return Err("Cannot attach Classic input source.".into());
            }
            CFRunLoopAddSource(CFRunLoopGetMain(), source, kCFRunLoopCommonModes);
            CGEventTapEnable(port, true);
            Ok(Self { port, source })
        }
    }
    pub fn enabled(&self) -> bool {
        // SAFETY: this port stays owned until Drop.
        unsafe { CGEventTapIsEnabled(self.port) }
    }
}
impl Drop for Hook {
    fn drop(&mut self) {
        // SAFETY: same run loop and source as installation. No callback context.
        unsafe {
            CGEventTapEnable(self.port, false);
            CFRunLoopRemoveSource(CFRunLoopGetMain(), self.source, kCFRunLoopCommonModes);
            CFMachPortInvalidate(self.port);
            CFRelease(self.source.cast());
            CFRelease(self.port.cast());
        }
    }
}

use super::culling::{Choice, large_enough};
use core_foundation_sys::{
    array::{CFArrayGetCount, CFArrayGetTypeID, CFArrayGetValueAtIndex},
    base::{CFEqual, CFRetain},
    string::CFStringGetLength,
};
#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn TISCopyCurrentKeyboardInputSource() -> CFTypeRef;
    fn TISGetInputSourceProperty(source: CFTypeRef, key: CFStringRef) -> CFTypeRef;
    static kTISPropertyInputSourceID: CFStringRef;
}
#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXValueGetTypeID() -> CFTypeID;
    fn AXValueGetType(value: CFTypeRef) -> i32;
    fn AXValueGetValue(value: CFTypeRef, kind: i32, out: *mut c_void) -> bool;
}
fn us_layout() -> bool {
    // SAFETY: retain the borrowed property while the input source is alive.
    unsafe {
        let source = TISCopyCurrentKeyboardInputSource();
        if source.is_null() {
            return false;
        }
        let source = Owned(source);
        let id = TISGetInputSourceProperty(source.0, kTISPropertyInputSourceID);
        !id.is_null()
            && matches!(
                Owned(CFRetain(id)).text().as_deref(),
                Some("com.apple.keylayout.US" | "com.apple.keylayout.ABC")
            )
    }
}
impl Owned {
    fn size(&self) -> Option<(f64, f64)> {
        let size = self.attribute(c"AXSize")?;
        // SAFETY: kAXValueCGSizeType is 2. CGSize on 64-bit Darwin is two doubles.
        unsafe {
            let mut pair = [0f64; 2];
            (CFGetTypeID(size.0) == AXValueGetTypeID()
                && AXValueGetType(size.0) == 2
                && AXValueGetValue(size.0, 2, pair.as_mut_ptr().cast()))
            .then_some((pair[0], pair[1]))
        }
    }
    fn titled(&self) -> Option<bool> {
        let title = self.attribute(c"AXTitle")?;
        // SAFETY: check only length. No window text leaves the API.
        unsafe {
            (CFGetTypeID(title.0) == CFStringGetTypeID())
                .then(|| CFStringGetLength(title.0.cast()) > 0)
        }
    }
}
pub struct ImportTarget(Owned);
pub fn import_target(owner: usize) -> Option<ImportTarget> {
    if !front(owner) || !us_layout() {
        return None;
    }
    // SAFETY: Create/Copy results are scoped to this check, except the
    // retained focus window used to compare identity before sending input.
    unsafe {
        let raw = AXUIElementCreateApplication(owner as i32);
        if raw.is_null() {
            return None;
        }
        let app = Owned(raw);
        let window = app.attribute(c"AXFocusedWindow")?;
        if window.attribute(c"AXRole")?.text()? != "AXWindow"
            || window.titled()?
            || !matches!(
                window.attribute(c"AXSubrole")?.text()?.as_str(),
                "AXStandardWindow" | "AXDialog"
            )
        {
            return None;
        }
        let focus = app.attribute(c"AXFocusedUIElement")?;
        if !matches!(
            focus.attribute(c"AXRole")?.text()?.as_str(),
            "AXWindow"
                | "AXGroup"
                | "AXImage"
                | "AXScrollArea"
                | "AXTable"
                | "AXList"
                | "AXGrid"
                | "AXCell"
                | "AXLayoutArea"
        ) {
            return None;
        }
        let windows = app.attribute(c"AXWindows")?;
        if CFGetTypeID(windows.0) != CFArrayGetTypeID() {
            return None;
        }
        let count = CFArrayGetCount(windows.0.cast());
        if !(2..=12).contains(&count) {
            return None;
        }
        let mut largest = (0., 0.);
        for i in 0..count {
            let ptr = CFArrayGetValueAtIndex(windows.0.cast(), i);
            if ptr.is_null() || CFEqual(ptr, window.0) != 0 {
                continue;
            }
            let candidate = Owned(CFRetain(ptr));
            if candidate.attribute(c"AXRole")?.text()? != "AXWindow"
                || candidate.titled() != Some(true)
            {
                continue;
            }
            if !matches!(
                candidate.attribute(c"AXSubrole")?.text()?.as_str(),
                "AXStandardWindow" | "AXDialog"
            ) {
                continue;
            }
            let size = candidate.size()?;
            if size.0 * size.1 > largest.0 * largest.1 {
                largest = size;
            }
        }
        (large_enough(window.size()?, largest) && front(owner)).then_some(ImportTarget(window))
    }
}
pub fn same_import(owner: usize, target: &ImportTarget) -> bool {
    // SAFETY: both AX references are retained through comparison.
    import_target(owner).is_some_and(|new| unsafe { CFEqual(new.0.0, target.0.0) != 0 })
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
    let code = match choice {
        Choice::Include => 35,
        Choice::Exclude => 7,
        Choice::Toggle => 50,
        Choice::Next => 124,
    };
    post_pair(owner, Tap { code, shift: false })
}
