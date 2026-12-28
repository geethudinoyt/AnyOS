//! Small native clipboard bridge for the terminal, display and copy buttons.
//!
//! WebView2 asks for a clipboard permission prompt when a page calls the
//! browser Clipboard API. AnyOS is a local desktop app, so it talks to the
//! Windows clipboard directly instead — instant and prompt-free.

#[cfg(target_os = "windows")]
mod win {
    use std::ffi::c_void;
    use std::time::Duration;

    type Handle = *mut c_void;
    const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 0x0002;

    #[link(name = "user32")]
    extern "system" {
        fn OpenClipboard(h: Handle) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(format: u32, mem: Handle) -> Handle;
        fn GetClipboardData(format: u32) -> Handle;
        fn IsClipboardFormatAvailable(format: u32) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> Handle;
        fn GlobalLock(mem: Handle) -> *mut c_void;
        fn GlobalUnlock(mem: Handle) -> i32;
        fn GlobalFree(mem: Handle) -> Handle;
    }

    fn open_with_retry() -> Result<(), String> {
        for _ in 0..25 {
            if unsafe { OpenClipboard(std::ptr::null_mut()) } != 0 {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Err("The Windows clipboard is busy with another program. Try again.".into())
    }

    pub fn write_text(text: &str) -> Result<(), String> {
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = wide.len() * std::mem::size_of::<u16>();
        open_with_retry()?;
        unsafe {
            EmptyClipboard();
            let mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
            if mem.is_null() {
                CloseClipboard();
                return Err("Could not allocate memory for the clipboard.".into());
            }
            let ptr = GlobalLock(mem) as *mut u16;
            if ptr.is_null() {
                GlobalFree(mem);
                CloseClipboard();
                return Err("Could not open the clipboard memory.".into());
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
            GlobalUnlock(mem);
            if SetClipboardData(CF_UNICODETEXT, mem).is_null() {
                GlobalFree(mem);
                CloseClipboard();
                return Err("Windows refused the clipboard text.".into());
            }
            CloseClipboard();
        }
        Ok(())
    }

    pub fn read_text() -> Result<String, String> {
        open_with_retry()?;
        unsafe {
            if IsClipboardFormatAvailable(CF_UNICODETEXT) == 0 {
                CloseClipboard();
                return Ok(String::new());
            }
            let mem = GetClipboardData(CF_UNICODETEXT);
            if mem.is_null() {
                CloseClipboard();
                return Ok(String::new());
            }
            let ptr = GlobalLock(mem) as *const u16;
            if ptr.is_null() {
                CloseClipboard();
                return Ok(String::new());
            }
            let mut len = 0usize;
            while *ptr.add(len) != 0 && len < 10_000_000 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(ptr, len);
            let text = String::from_utf16_lossy(slice);
            GlobalUnlock(mem);
            CloseClipboard();
            Ok(text)
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod win {
    pub fn write_text(_text: &str) -> Result<(), String> {
        Err("Clipboard bridge is only implemented on Windows.".into())
    }
    pub fn read_text() -> Result<String, String> {
        Ok(String::new())
    }
}

/// Copy text to the Windows clipboard (no browser permission prompt).
#[tauri::command]
pub fn clipboard_write_text(text: String) -> Result<(), String> {
    win::write_text(&text)
}

/// Read text from the Windows clipboard.
#[tauri::command]
pub fn clipboard_read_text() -> Result<String, String> {
    win::read_text()
}
