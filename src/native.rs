//! OS events are consumed on the UI thread. Callbacks only submit timestamped messages.
mod wheel;
use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey, Modifiers},
};
use midir::{MidiInput, MidiInputConnection};
use std::{
    sync::mpsc::{Receiver, sync_channel},
    time::{Duration, Instant},
};
pub use wheel::Wheel;

#[cfg(target_os = "macos")]
pub fn classic_frontmost() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .and_then(|app| app.bundleIdentifier())
        .is_some_and(|id| id.to_string() == "com.adobe.LightroomClassicCC7")
}
#[cfg(windows)]
pub fn classic_frontmost() -> bool {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
        },
        UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
    };
    // SAFETY: all output pointers reference live stack storage. Only a limited
    // query handle is opened and it is closed immediately after the one query.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return false;
        }
        let mut pid = 0;
        if GetWindowThreadProcessId(hwnd, &mut pid) == 0 || pid == 0 {
            return false;
        }
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut data = [0u16; 1024];
        let mut len = data.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, data.as_mut_ptr(), &mut len);
        CloseHandle(handle);
        ok != 0
            && GetForegroundWindow() == hwnd
            && String::from_utf16_lossy(&data[..len as usize])
                .rsplit('\\')
                .next()
                .is_some_and(|name| name.eq_ignore_ascii_case("lightroom.exe"))
    }
}
pub struct Keys {
    manager: GlobalHotKeyManager,
    keys: Vec<HotKey>,
}
impl Keys {
    pub fn start() -> Result<Self, String> {
        let manager = GlobalHotKeyManager::new().map_err(|e| e.to_string())?;
        let mut result = Self {
            manager,
            keys: Vec::new(),
        };
        while GlobalHotKeyEvent::receiver().try_recv().is_ok() {}
        for code in [
            Code::ArrowLeft,
            Code::ArrowRight,
            Code::ArrowUp,
            Code::ArrowDown,
        ] {
            let hot = HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), code);
            result
                .manager
                .register(hot)
                .map_err(|_| "A Control + Alt arrow shortcut is already taken.".to_string())?;
            result.keys.push(hot)
        }
        Ok(result)
    }
    pub fn poll(&self) -> Option<usize> {
        let mut last = None;
        while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
            if event.state() == HotKeyState::Pressed {
                last = self.keys.iter().position(|x| x.id() == event.id());
            }
        }
        last
    }
}
impl Drop for Keys {
    fn drop(&mut self) {
        let _ = self.manager.unregister_all(&self.keys);
    }
}

pub struct Midi {
    _connection: MidiInputConnection<()>,
    rx: Receiver<(Instant, [u8; 3])>,
}
impl Midi {
    pub fn sources() -> Result<Vec<(String, String)>, String> {
        let input = MidiInput::new("Huefletch").map_err(|e| e.to_string())?;
        Ok(input
            .ports()
            .iter()
            .filter_map(|port| input.port_name(port).ok().map(|name| (port.id(), name)))
            .collect())
    }
    pub fn connect(id: &str) -> Result<Self, String> {
        let input = MidiInput::new("Huefletch").map_err(|e| e.to_string())?;
        let port = input
            .ports()
            .into_iter()
            .find(|p| p.id() == id)
            .ok_or("MIDI device disconnected")?;
        let (tx, rx) = sync_channel(32);
        let connection = input
            .connect(
                &port,
                "Huefletch dial",
                move |_, bytes, _| {
                    if let &[status, cc, v] = bytes
                        && status & 0xf0 == 0xb0
                    {
                        let _ = tx.try_send((Instant::now(), [status, cc, v]));
                    }
                },
                (),
            )
            .map_err(|e| e.to_string())?;
        Ok(Self {
            _connection: connection,
            rx,
        })
    }
    pub fn drain(&self) -> Vec<[u8; 3]> {
        self.rx
            .try_iter()
            .filter(|(at, _)| at.elapsed() < Duration::from_millis(150))
            .map(|(_, v)| v)
            .collect()
    }
}
