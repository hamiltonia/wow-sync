//! The only unsafe code in the shell: window visibility and the single-instance guard.

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;

    #[link(name = "user32")]
    extern "system" {
        fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
        fn SetForegroundWindow(hwnd: isize) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(attr: *const c_void, owner: i32, name: *const u16) -> isize;
        fn CreateEventW(attr: *const c_void, manual: i32, init: i32, name: *const u16) -> isize;
        fn SetEvent(h: isize) -> i32;
        fn WaitForSingleObject(h: isize, ms: u32) -> u32;
        fn GetLastError() -> u32;
        fn AttachConsole(pid: u32) -> i32;
        fn GetStdHandle(which: u32) -> isize;
    }

    /// Writes `text` where a person started the program from: a redirected stream when there
    /// is one, otherwise the parent's console (this build has no console of its own).
    pub fn console_print(text: &str, error: bool) {
        use std::io::Write;
        const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
        // SAFETY: plain Win32 calls with no pointers.
        let handle = unsafe {
            AttachConsole(ATTACH_PARENT_PROCESS);
            GetStdHandle(if error { 0xFFFF_FFF4 } else { 0xFFFF_FFF5 })
        };
        if handle != 0 && handle != -1 {
            if error {
                let _ = std::io::stderr().write_all(text.as_bytes());
            } else {
                let _ = std::io::stdout().write_all(text.as_bytes());
            }
        } else if let Ok(mut f) = std::fs::OpenOptions::new().write(true).open("CONOUT$") {
            let _ = f.write_all(text.as_bytes());
        }
    }

    const SW_HIDE: i32 = 0;
    const SW_RESTORE: i32 = 9;
    const ERROR_ALREADY_EXISTS: u32 = 183;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn set_visible(hwnd: isize, show: bool) {
        // SAFETY: plain Win32 calls on a window handle owned by this process.
        unsafe {
            if show {
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            } else {
                ShowWindow(hwnd, SW_HIDE);
            }
        }
    }

    /// Some(show-event) for the first instance; a later instance signals the first and gets None.
    pub fn single_instance(key: &str) -> Option<isize> {
        // SAFETY: the handles are kept for the process lifetime (never closed).
        unsafe {
            CreateMutexW(
                std::ptr::null(),
                1,
                wide(&format!("Local\\WowSyncSlice{key}")).as_ptr(),
            );
            let existed = GetLastError() == ERROR_ALREADY_EXISTS;
            let ev = CreateEventW(
                std::ptr::null(),
                0,
                0,
                wide(&format!("Local\\WowSyncSliceShow{key}")).as_ptr(),
            );
            if existed {
                SetEvent(ev);
                None
            } else {
                Some(ev)
            }
        }
    }

    pub fn show_requested(ev: isize) -> bool {
        // SAFETY: `ev` is the event handle returned by `single_instance`.
        unsafe { WaitForSingleObject(ev, 0) == 0 }
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(key: isize, sub: *const u16, opts: u32, sam: u32, out: *mut isize) -> i32;
        fn RegSetValueExW(
            key: isize,
            name: *const u16,
            reserved: u32,
            ty: u32,
            data: *const u8,
            len: u32,
        ) -> i32;
        fn RegQueryValueExW(
            key: isize,
            name: *const u16,
            reserved: *mut u32,
            ty: *mut u32,
            data: *mut u8,
            len: *mut u32,
        ) -> i32;
        fn RegDeleteValueW(key: isize, name: *const u16) -> i32;
        fn RegCloseKey(key: isize) -> i32;
    }

    const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
    const KEY_QUERY_VALUE: u32 = 0x1;
    const KEY_SET_VALUE: u32 = 0x2;
    const REG_SZ: u32 = 1;
    const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const RUN_VALUE: &str = "WoW Sync";

    fn with_run_key<T>(sam: u32, f: impl FnOnce(isize) -> T) -> Option<T> {
        let mut key: isize = 0;
        // SAFETY: `key` is a valid out pointer; the key is closed before returning.
        unsafe {
            if RegOpenKeyExW(HKEY_CURRENT_USER, wide(RUN_KEY).as_ptr(), 0, sam, &mut key) != 0 {
                return None;
            }
            let r = f(key);
            RegCloseKey(key);
            Some(r)
        }
    }

    /// Whether this user's Run key starts WoW Sync at sign-in.
    pub fn autostart_enabled() -> bool {
        with_run_key(KEY_QUERY_VALUE, |key| {
            let (mut ty, mut len) = (0u32, 0u32);
            // SAFETY: a size-only query; all pointers are valid for the call.
            unsafe {
                RegQueryValueExW(
                    key,
                    wide(RUN_VALUE).as_ptr(),
                    std::ptr::null_mut(),
                    &mut ty,
                    std::ptr::null_mut(),
                    &mut len,
                ) == 0
                    && ty == REG_SZ
            }
        })
        .unwrap_or(false)
    }

    /// Adds or removes this user's Run value. Returns whether the change was made.
    pub fn set_autostart(on: bool, command: &str) -> bool {
        with_run_key(KEY_SET_VALUE, |key| {
            // SAFETY: the buffers outlive the calls and the byte length is of the wide buffer.
            unsafe {
                if on {
                    let v = wide(command);
                    RegSetValueExW(
                        key,
                        wide(RUN_VALUE).as_ptr(),
                        0,
                        REG_SZ,
                        v.as_ptr() as *const u8,
                        (v.len() * 2) as u32,
                    ) == 0
                } else {
                    let r = RegDeleteValueW(key, wide(RUN_VALUE).as_ptr());
                    r == 0 || r == 2
                }
            }
        })
        .unwrap_or(false)
    }
}

#[cfg(not(windows))]
mod imp {
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::sync::atomic::{AtomicBool, Ordering};

    static SHOW: AtomicBool = AtomicBool::new(false);

    /// Hide and show are carried out by the tray loop, which has the application handle.
    pub fn set_visible(_hwnd: isize, show: bool) {
        super::request_visibility(show);
    }

    /// The first launch listens on a per-instance socket; a later launch connects to it, which
    /// asks the first to show its window, and gets `None` so it exits.
    pub fn single_instance(key: &str) -> Option<isize> {
        let path = crate::platform::show_socket_path(&std::env::temp_dir(), key);
        if UnixStream::connect(&path).is_ok() {
            return None;
        }
        let _ = std::fs::remove_file(&path);
        if let Ok(listener) = UnixListener::bind(&path) {
            std::thread::spawn(move || {
                for conn in listener.incoming() {
                    if conn.is_ok() {
                        SHOW.store(true, Ordering::SeqCst);
                    }
                }
            });
        }
        Some(0)
    }
    pub fn show_requested(_ev: isize) -> bool {
        SHOW.swap(false, Ordering::SeqCst)
    }
    pub fn autostart_enabled() -> bool {
        false
    }
    pub fn set_autostart(_on: bool, _command: &str) -> bool {
        false
    }
    pub fn console_print(text: &str, error: bool) {
        if error {
            eprint!("{text}");
        } else {
            print!("{text}");
        }
    }
}

use std::sync::atomic::{AtomicU8, Ordering};

static VISIBILITY: AtomicU8 = AtomicU8::new(0);

/// Records that the window should be hidden (`false`) or shown (`true`) by the tray loop.
#[cfg_attr(windows, allow(dead_code))]
pub fn request_visibility(show: bool) {
    VISIBILITY.store(if show { 2 } else { 1 }, Ordering::SeqCst);
}

/// The last request, once: `Some(true)` show, `Some(false)` hide.
pub fn take_visibility_request() -> Option<bool> {
    match VISIBILITY.swap(0, Ordering::SeqCst) {
        1 => Some(false),
        2 => Some(true),
        _ => None,
    }
}

pub use imp::{
    autostart_enabled, console_print, set_autostart, set_visible, show_requested, single_instance,
};

/// Opens a folder in the system file manager. Returns false when it is not a folder or the
/// file manager could not be started. The path is passed as one argument, never to a shell.
pub fn open_folder(path: &std::path::Path) -> bool {
    if !path.is_dir() {
        return false;
    }
    #[cfg(windows)]
    let opener = "explorer.exe";
    #[cfg(target_os = "macos")]
    let opener = "open";
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let opener = "xdg-open";
    std::process::Command::new(opener).arg(path).spawn().is_ok()
}

/// Opens the folder that holds `path` with the file selected where the system supports it.
/// The path is passed as one argument, never to a shell.
pub fn reveal_file(path: &std::path::Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg(format!("/select,{}", path.display()))
            .spawn()
            .is_ok()
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg("-R")
            .arg(path)
            .spawn()
            .is_ok()
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        path.parent().is_some_and(open_folder)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_folder_is_not_opened() {
        assert!(!open_folder(std::path::Path::new(
            "Z:\\wow-sync\\no\\such\\folder"
        )));
    }

    #[test]
    fn a_visibility_request_is_taken_once_and_the_latest_wins() {
        assert_eq!(take_visibility_request(), None);
        request_visibility(false);
        request_visibility(true);
        assert_eq!(take_visibility_request(), Some(true));
        assert_eq!(take_visibility_request(), None);
    }
}
