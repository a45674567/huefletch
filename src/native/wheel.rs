//! Explicit modifier + vertical wheel input. Native callbacks run on the
//! window thread. They retain no key events, app objects or raw event pointers.
#[cfg(not(test))]
use super::classic_frontmost;
#[cfg(test)]
thread_local! {static FRONT:std::cell::Cell<bool>=const{std::cell::Cell::new(true)};}
#[cfg(test)]
fn classic_frontmost() -> bool {
    FRONT.get()
}
use huefletch::{
    controls::Profile,
    gestures::{self, Bindings, Engine, Input, Intent},
};
use std::{
    cell::RefCell,
    collections::VecDeque,
    time::{Duration, Instant},
};

const TTL: Duration = Duration::from_millis(150);
struct Sample {
    at: Instant,
    amount: f32,
    continuous: bool,
    shift: bool,
}
struct Queue {
    heartbeat: Instant,
    samples: VecDeque<Sample>,
}
thread_local! {static QUEUE:RefCell<Option<Queue>>=const {RefCell::new(None)};}

fn offer(amount: f32, continuous: bool, shift: bool, momentum: bool) -> bool {
    if !amount.is_finite() || (!momentum && amount == 0.) || !classic_frontmost() {
        return false;
    }
    QUEUE
        .try_with(|cell| {
            let Ok(mut lock) = cell.try_borrow_mut() else {
                return false;
            };
            let Some(q) = lock.as_mut() else { return false };
            if q.heartbeat.elapsed() > TTL || q.samples.len() >= 32 {
                return false;
            }
            if !momentum {
                q.samples.push_back(Sample {
                    at: Instant::now(),
                    amount,
                    continuous,
                    shift,
                });
            }
            true
        })
        .unwrap_or(false)
}

pub struct Wheel {
    _hook: Option<os::Hook>,
    engine: Engine,
    started: Instant,
    target: String,
    last: Option<Instant>,
}
impl Wheel {
    pub fn start() -> Result<Self, String> {
        Ok(Self::with_hook(Some(os::Hook::new()?)))
    }
    fn with_hook(hook: Option<os::Hook>) -> Self {
        QUEUE.with(|cell| {
            *cell.borrow_mut() = Some(Queue {
                heartbeat: Instant::now(),
                samples: VecDeque::with_capacity(32),
            })
        });
        Self {
            _hook: hook,
            engine: Engine::default(),
            target: String::new(),
            last: None,
            started: Instant::now(),
        }
    }
    pub fn poll(&mut self, target: &str, profile: &Profile) -> Option<f64> {
        let now = Instant::now();
        let samples = QUEUE.with(|cell| {
            let mut lock = cell.borrow_mut();
            let q = lock.as_mut()?;
            if q.heartbeat.elapsed() > TTL {
                q.samples.clear()
            }
            q.heartbeat = now;
            (!q.samples.is_empty()).then(|| q.samples.drain(..).collect::<Vec<_>>())
        });
        if self.target != target
            || self
                .last
                .is_some_and(|t| t.elapsed() > Duration::from_millis(450))
        {
            self.engine.cancel();
            self.last = None;
            if self.target != target {
                self.target = target.to_owned();
                return None;
            }
        }
        let samples = samples?;
        if target.is_empty() || !classic_frontmost() {
            self.engine.cancel();
            return None;
        }
        let mut bindings = Bindings::editor(profile, &[target.to_owned()]);
        bindings.paired = false;
        // The wheel addresses the selected control, even without a dial key.
        let id = format!("develop/{target}");
        bindings.slots.get_mut(&id)?.dial = Some("Wheel".to_owned());
        let mut total = 0.;
        for event in samples {
            if event.at.elapsed() > TTL {
                continue;
            }
            let at = event
                .at
                .saturating_duration_since(self.started)
                .as_secs_f64();
            self.last = Some(event.at);
            if self.engine.active().is_none() {
                self.engine.handle(
                    &bindings,
                    gestures::Context::Develop,
                    Input::Down("Wheel".into(), false),
                    at,
                    || false,
                );
            }
            let outcome = self.engine.handle(
                &bindings,
                gestures::Context::Develop,
                Input::Wheel {
                    amount: event.amount,
                    continuous: event.continuous,
                    shift: event.shift,
                    momentum: false,
                },
                at,
                || false,
            );
            for intent in outcome.intents {
                if let Intent::Adjust(control, delta) = intent
                    && control == id
                {
                    total += delta
                }
            }
        }
        let [small, large] = profile.increments(huefletch::controls::param(target)?);
        let limit = 10. * small.max(large);
        (total != 0.).then_some(total.clamp(-limit, limit))
    }
}
impl Drop for Wheel {
    fn drop(&mut self) {
        let _ = QUEUE.try_with(|cell| *cell.borrow_mut() = None);
    }
}

#[cfg(target_os = "macos")]
mod os {
    use core_foundation_sys::{
        base::CFRelease,
        mach_port::{CFMachPortCreateRunLoopSource, CFMachPortInvalidate, CFMachPortRef},
        runloop::{
            CFRunLoopAddSource, CFRunLoopGetMain, CFRunLoopRemoveSource, CFRunLoopSourceRef,
            kCFRunLoopCommonModes,
        },
    };
    use std::{
        ffi::c_void,
        ptr::{null, null_mut},
    };
    type Event = *mut c_void;
    type Callback = unsafe extern "C" fn(*mut c_void, u32, Event, *mut c_void) -> Event;
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventTapCreate(
            location: u32,
            placement: u32,
            options: u32,
            mask: u64,
            callback: Callback,
            data: *mut c_void,
        ) -> CFMachPortRef;
        fn CGEventGetFlags(event: Event) -> u64;
        fn CGEventGetIntegerValueField(event: Event, field: u32) -> i64;
        fn CGEventTapEnable(port: CFMachPortRef, enable: bool);
    }
    const SCROLL: u32 = 22;
    const CONTROL: u64 = 1 << 18;
    const OPTION: u64 = 1 << 19;
    const SHIFT: u64 = 1 << 17;
    const COMMAND: u64 = 1 << 20;
    unsafe extern "C" fn callback(
        _proxy: *mut c_void,
        kind: u32,
        event: Event,
        _data: *mut c_void,
    ) -> Event {
        if kind != SCROLL || event.is_null() {
            return event;
        }
        // SAFETY: Quartz lends this non-null scroll event only during the callback.
        let consume = std::panic::catch_unwind(|| unsafe {
            let flags = CGEventGetFlags(event);
            if flags & (CONTROL | OPTION | COMMAND) != (CONTROL | OPTION) {
                return false;
            }
            let continuous = CGEventGetIntegerValueField(event, 88) != 0;
            let amount =
                CGEventGetIntegerValueField(event, if continuous { 96 } else { 11 }) as f32;
            super::offer(
                amount,
                continuous,
                flags & SHIFT != 0,
                CGEventGetIntegerValueField(event, 123) != 0,
            )
        })
        .unwrap_or(false);
        if consume { null_mut() } else { event }
    }
    pub struct Hook {
        port: CFMachPortRef,
        source: CFRunLoopSourceRef,
    }
    impl Hook {
        pub fn new() -> Result<Self, String> {
            // SAFETY: owned port and source stay on the eframe main thread.
            // Session-level tap subscribes solely to vertical/horizontal scroll events.
            unsafe {
                let port = CGEventTapCreate(1, 0, 0, 1u64 << SCROLL, callback, null_mut());
                if port.is_null() {
                    return Err("Scroll control unavailable. Check Accessibility permission for Huefletch Rust.".into());
                }
                let source = CFMachPortCreateRunLoopSource(null(), port, 0);
                if source.is_null() {
                    CFMachPortInvalidate(port);
                    CFRelease(port.cast());
                    return Err("Could not attach scroll control.".into());
                }
                CFRunLoopAddSource(CFRunLoopGetMain(), source, kCFRunLoopCommonModes);
                CGEventTapEnable(port, true);
                Ok(Self { port, source })
            }
        }
    }
    impl Drop for Hook {
        fn drop(&mut self) {
            // SAFETY: unregister on the creating thread before releasing either reference.
            unsafe {
                CGEventTapEnable(self.port, false);
                CFRunLoopRemoveSource(CFRunLoopGetMain(), self.source, kCFRunLoopCommonModes);
                CFMachPortInvalidate(self.port);
                CFRelease(self.source.cast());
                CFRelease(self.port.cast());
            }
        }
    }
}

#[cfg(windows)]
mod os {
    use std::ptr::null_mut;
    use windows_sys::Win32::{
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Input::KeyboardAndMouse::{
                GetAsyncKeyState, VK_CONTROL, VK_LMENU, VK_LWIN, VK_RMENU, VK_RWIN, VK_SHIFT,
            },
            WindowsAndMessaging::{
                CallNextHookEx, HHOOK, MSLLHOOKSTRUCT, SetWindowsHookExW, UnhookWindowsHookEx,
                WH_MOUSE_LL, WM_MOUSEWHEEL,
            },
        },
    };
    pub struct Hook(HHOOK);
    unsafe extern "system" fn callback(code: i32, message: usize, data: isize) -> isize {
        // SAFETY: for HC_ACTION and WM_MOUSEWHEEL the hook receives a borrowed
        // MSLLHOOKSTRUCT. Ignore all other events and synthetic wheel messages.
        if code == 0
            && message == WM_MOUSEWHEEL as usize
            && data != 0
            && std::panic::catch_unwind(|| unsafe {
                let mouse = &*(data as *const MSLLHOOKSTRUCT);
                if mouse.flags & 3 != 0 {
                    return false;
                }
                let held = |key: u16| GetAsyncKeyState(i32::from(key)) < 0;
                // Right Alt can represent AltGr. Never steal its gestures.
                if !held(VK_CONTROL)
                    || !held(VK_LMENU)
                    || held(VK_RMENU)
                    || held(VK_LWIN)
                    || held(VK_RWIN)
                {
                    return false;
                }
                let amount = f32::from((mouse.mouseData >> 16) as i16) / 120.;
                super::offer(amount, false, held(VK_SHIFT), false)
            })
            .unwrap_or(false)
        {
            return 1;
        }
        // SAFETY: forward the original, unmodified parameters.
        unsafe { CallNextHookEx(null_mut(), code, message, data) }
    }
    impl Hook {
        pub fn new() -> Result<Self, String> {
            // SAFETY: the callback is static and this UI thread runs a message loop.
            let hook = unsafe {
                SetWindowsHookExW(
                    WH_MOUSE_LL,
                    Some(callback),
                    GetModuleHandleW(std::ptr::null()),
                    0,
                )
            };
            if hook.is_null() {
                Err(format!(
                    "Scroll control unavailable. {}",
                    std::io::Error::last_os_error()
                ))
            } else {
                Ok(Self(hook))
            }
        }
    }
    impl Drop for Hook {
        fn drop(&mut self) {
            // SAFETY: the handle was installed by this instance on the UI thread.
            unsafe {
                UnhookWindowsHookEx(self.0);
            }
        }
    }
}

#[cfg(all(test, not(any(windows, target_os = "macos"))))]
mod os {
    pub struct Hook;
    impl Hook {
        pub fn new() -> Result<Self, String> {
            Err("Native capture unavailable on Linux".to_owned())
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wheel_focus_and_staleness() {
        #[cfg(not(any(windows, target_os = "macos")))]
        assert!(Wheel::start().is_err());
        let profile = Profile::default();
        let mut wheel = Wheel::with_hook(None);
        assert_eq!(wheel.poll("Exposure", &profile), None);
        FRONT.set(false);
        assert!(!offer(1., false, false, false));
        FRONT.set(true);
        assert!(offer(1., false, false, false));
        assert_eq!(wheel.poll("Exposure", &profile), Some(0.05));
        assert!(offer(1., false, true, false));
        FRONT.set(false);
        assert_eq!(wheel.poll("Exposure", &profile), None);
        FRONT.set(true);
        assert!(offer(1., false, true, false));
        assert_eq!(wheel.poll("Exposure", &profile), Some(0.33));
        assert!(offer(1., false, false, false));
        assert_eq!(wheel.poll("Contrast", &profile), None);
        assert!(offer(100., true, false, true));
        assert_eq!(wheel.poll("Contrast", &profile), None);
        assert!(offer(6., true, false, false));
        assert_eq!(wheel.poll("Contrast", &profile), None);
        assert!(offer(6., true, false, false));
        assert_eq!(wheel.poll("Contrast", &profile), Some(1.));
        QUEUE.with(|c| {
            c.borrow_mut().as_mut().unwrap().heartbeat = Instant::now() - Duration::from_secs(1)
        });
        assert!(!offer(1., false, false, false));
        drop(wheel);
        assert!(!offer(1., false, false, false));
    }
}
