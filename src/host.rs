//! Native installer preflight. Never invoke a process-listing executable.
use std::io;

pub fn closed() -> io::Result<()> {
    if running()? {
        Err(io::Error::other(
            "Quit Lightroom Classic before installing the plug-in",
        ))
    } else {
        Ok(())
    }
}

#[cfg(target_os = "macos")]
fn running() -> io::Result<bool> {
    let apps = objc2_app_kit::NSWorkspace::sharedWorkspace().runningApplications();
    Ok((0..apps.count()).any(|i| {
        let app = apps.objectAtIndex(i);
        app.bundleIdentifier()
            .is_some_and(|id| id.to_string().starts_with("com.adobe.LightroomClassic"))
            || app
                .localizedName()
                .is_some_and(|n| n.to_string().contains("Lightroom Classic"))
    }))
}

#[cfg(windows)]
fn running() -> io::Result<bool> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, ERROR_NO_MORE_FILES, INVALID_HANDLE_VALUE},
        System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        },
    };
    // SAFETY: the snapshot is owned until CloseHandle. Both calls receive
    // a correctly sized stack entry. No other process handles are opened.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut ok = Process32FirstW(snapshot, &mut entry);
        let result = loop {
            if ok == 0 {
                let error = io::Error::last_os_error();
                break if error.raw_os_error() == Some(ERROR_NO_MORE_FILES as i32) {
                    Ok(false)
                } else {
                    Err(error)
                };
            }
            let end = entry
                .szExeFile
                .iter()
                .position(|c| *c == 0)
                .unwrap_or(entry.szExeFile.len());
            if String::from_utf16_lossy(&entry.szExeFile[..end])
                .eq_ignore_ascii_case("lightroom.exe")
            {
                break Ok(true);
            }
            ok = Process32NextW(snapshot, &mut entry)
        };
        CloseHandle(snapshot);
        result
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn running() -> io::Result<bool> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Install on the Lightroom host",
    ))
}
