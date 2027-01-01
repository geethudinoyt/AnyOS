//! One app, one window.
//!
//! Starting AnyOS a second time focuses the running window instead of
//! opening a second WebView2 against the same profile (which crashes).
//! Windows uses a named mutex plus a best-effort focus of the existing
//! `AnyOS` window; other platforms hold an exclusive lock file in the data
//! folder. Being self-contained avoids pulling in a D-Bus stack on Linux that
//! is unrelated to how AnyOS runs.

#[cfg(target_os = "windows")]
mod platform {
    use std::ffi::c_void;
    use std::time::Duration;

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(attrs: *mut c_void, initial_owner: i32, name: *const u16) -> *mut c_void;
        fn GetLastError() -> u32;
        fn CloseHandle(handle: *mut c_void) -> i32;
        fn ReleaseMutex(handle: *mut c_void) -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class_name: *const u16, window_title: *const u16) -> *mut c_void;
        fn ShowWindow(hwnd: *mut c_void, cmd: i32) -> i32;
        fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
        fn IsIconic(hwnd: *mut c_void) -> i32;
    }

    const ERROR_ALREADY_EXISTS: u32 = 183;
    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;
    /// Window title from `tauri.conf.json`.
    const WINDOW_TITLE: &str = "AnyOS";
    const MUTEX_NAME: &str = "dev.anyos.app-sim";

    /// Owns the single-instance mutex for as long as the app is running.
    pub struct InstanceGuard {
        handle: *mut c_void,
    }

    // The raw handle is only used from `Drop`; the OS mutex is thread-owned by
    // the UI thread that created it, so the guard stays on that thread.
    unsafe impl Send for InstanceGuard {}

    impl Drop for InstanceGuard {
        fn drop(&mut self) {
            if !self.handle.is_null() {
                unsafe {
                    ReleaseMutex(self.handle);
                    CloseHandle(self.handle);
                }
                self.handle = std::ptr::null_mut();
            }
        }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// `Ok(Some(guard))` when this process created the mutex, `Ok(None)` when
    /// another instance already owns it.
    pub(super) fn try_acquire_mutex(name: &str) -> Result<Option<InstanceGuard>, String> {
        let name_w = wide(name);
        let handle = unsafe { CreateMutexW(std::ptr::null_mut(), 1, name_w.as_ptr()) };
        if handle.is_null() {
            return Err(format!(
                "Could not create the single-instance lock: {}",
                std::io::Error::last_os_error()
            ));
        }
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe {
                CloseHandle(handle);
            }
            return Ok(None);
        }
        Ok(Some(InstanceGuard { handle }))
    }

    /// Bring the first instance's main window back to the foreground. The
    /// window may still be starting during a fast double-click, so retry for a
    /// few seconds before exiting silently.
    fn focus_running_window() {
        let title = wide(WINDOW_TITLE);
        for _ in 0..60 {
            let hwnd = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
            if !hwnd.is_null() {
                unsafe {
                    if IsIconic(hwnd) != 0 {
                        ShowWindow(hwnd, SW_RESTORE);
                    } else {
                        ShowWindow(hwnd, SW_SHOW);
                    }
                    SetForegroundWindow(hwnd);
                }
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Returns `Some` for the first instance, takes focus and exits for every
    /// later instance, and fails open if the mutex API itself is unavailable.
    pub fn acquire() -> Option<InstanceGuard> {
        match try_acquire_mutex(MUTEX_NAME) {
            Ok(Some(guard)) => Some(guard),
            Ok(None) => {
                focus_running_window();
                std::process::exit(0);
            }
            Err(_) => None,
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn second_acquire_is_rejected_and_released_on_drop() {
            let name = format!("dev.anyos.app-sim-test-{}", std::process::id());
            let first = try_acquire_mutex(&name)
                .expect("create mutex")
                .expect("first instance owns the mutex");
            let second = try_acquire_mutex(&name).expect("open existing mutex");
            assert!(second.is_none(), "second instance must be detected");
            drop(first);
            let third = try_acquire_mutex(&name)
                .expect("reopen mutex")
                .expect("mutex is free after the first guard drops");
            drop(third);
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod platform {
    use std::fs::{File, OpenOptions, TryLockError};

    /// Holds the exclusive single-instance lock file.
    pub struct InstanceGuard {
        _lock: File,
    }

    pub fn acquire() -> Option<InstanceGuard> {
        let dir = crate::store::data_dir();
        if std::fs::create_dir_all(&dir).is_err() {
            return None;
        }
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .open(dir.join("app-single-instance.lock"))
            .ok()?;
        match file.try_lock() {
            Ok(()) => Some(InstanceGuard { _lock: file }),
            Err(TryLockError::WouldBlock) => std::process::exit(0),
            Err(_) => None,
        }
    }
}

pub use platform::acquire;
