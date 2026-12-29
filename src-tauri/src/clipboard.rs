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

// ---------------------------------------------------------------------------
// Local clipboard history with a "never remember secrets" rule (items 70/118)
// ---------------------------------------------------------------------------

use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_ENTRIES: usize = 30;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ClipboardEntry {
    pub text: String,
    /// Unix seconds when it was copied.
    pub at: u64,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct ClipboardItem {
    pub text: String,
    pub age_secs: u64,
}

fn history_path() -> std::path::PathBuf {
    crate::store::data_dir().join("clipboard-history.json")
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn load_history() -> Vec<ClipboardEntry> {
    std::fs::read_to_string(history_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_history(entries: &[ClipboardEntry]) {
    let path = history_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(entries) {
        let _ = std::fs::write(path, json);
    }
}

/// Plain-language rule: does this copied text look like a password, API key,
/// token or private key? Such text is never written to the history file.
pub fn looks_secret(text: &str) -> bool {
    let t = text.trim();
    if t.is_empty() {
        return false;
    }
    let lower = t.to_ascii_lowercase();
    const MARKERS: [&str; 18] = [
        "password",
        "passwd",
        "pwd=",
        "secret",
        "api_key",
        "api-key",
        "apikey",
        "access_token",
        "auth_token",
        "refresh_token",
        "token=",
        "bearer ",
        "-----begin",
        "ghp_",
        "gho_",
        "xoxb-",
        "aws_secret",
        "private key",
    ];
    if MARKERS.iter().any(|m| lower.contains(m)) {
        return true;
    }
    // A single opaque token (no spaces) that mixes character classes and is
    // long enough to be a key rather than an ordinary word, URL or path.
    let compact = !t.chars().any(|c| c.is_whitespace());
    if compact && t.len() >= 24 {
        let lower_c = t.chars().any(|c| c.is_ascii_lowercase());
        let upper_c = t.chars().any(|c| c.is_ascii_uppercase());
        let digit = t.chars().any(|c| c.is_ascii_digit());
        let symbol = t.chars().any(|c| !c.is_ascii_alphanumeric());
        let classes = [lower_c, upper_c, digit, symbol]
            .iter()
            .filter(|b| **b)
            .count();
        let looks_like_location = lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("c:\\")
            || lower.starts_with("\\\\")
            || t.starts_with('/')
            || t.contains(":\\");
        if classes >= 3 && !looks_like_location {
            return true;
        }
        if classes >= 2 && t.len() >= 32 && t.chars().all(|c| c.is_ascii_hexdigit()) {
            return true;
        }
    }
    false
}

fn prune_history(entries: Vec<ClipboardEntry>, minutes: u32, now: u64) -> Vec<ClipboardEntry> {
    if minutes == 0 {
        return entries;
    }
    let max_age = minutes as u64 * 60;
    entries
        .into_iter()
        .filter(|e| now.saturating_sub(e.at) <= max_age)
        .collect()
}

/// Remember a copied text unless it looks like a secret. Returns true when the
/// entry was stored.
fn remember(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.len() > 100_000 || looks_secret(trimmed) {
        return false;
    }
    let minutes = crate::settings::Settings::load().clipboard_clear_minutes;
    let now = now_secs();
    let mut entries = prune_history(load_history(), minutes, now);
    entries.retain(|e| e.text != text);
    entries.insert(
        0,
        ClipboardEntry {
            text: text.to_string(),
            at: now,
        },
    );
    entries.truncate(MAX_ENTRIES);
    save_history(&entries);
    true
}

/// Copy text to the Windows clipboard (no browser permission prompt). Plain
/// text is also remembered in the local, auto-clearing history.
#[tauri::command]
pub fn clipboard_write_text(text: String) -> Result<(), String> {
    win::write_text(&text)?;
    remember(&text);
    Ok(())
}

/// Read text from the Windows clipboard. Plain text is remembered in the
/// local, auto-clearing history; secret-looking text is never stored.
#[tauri::command]
pub fn clipboard_read_text() -> Result<String, String> {
    let text = win::read_text()?;
    if !text.trim().is_empty() {
        remember(&text);
    }
    Ok(text)
}

/// Recent copied text (newest first), already pruned by the clear-after timer.
#[tauri::command]
pub fn clipboard_history() -> Vec<ClipboardItem> {
    let minutes = crate::settings::Settings::load().clipboard_clear_minutes;
    let now = now_secs();
    prune_history(load_history(), minutes, now)
        .into_iter()
        .map(|e| ClipboardItem {
            text: e.text,
            age_secs: now.saturating_sub(e.at),
        })
        .collect()
}

/// Forget every clipboard history entry now.
#[tauri::command]
pub fn clipboard_clear_history() -> Result<(), String> {
    save_history(&[]);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_looking_text_is_recognised() {
        assert!(looks_secret("password=hunter2"));
        assert!(looks_secret("My Password is on the note"));
        let fake_github_token = ["ghp_", "abcdefghijklmnopqrstuvwxyz0123456789"].concat();
        assert!(looks_secret(&fake_github_token));
        assert!(looks_secret("Authorization: Bearer abc.def.ghi"));
        assert!(looks_secret("-----BEGIN OPENSSH PRIVATE KEY-----"));
        assert!(looks_secret(
            "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08"
        ));
        assert!(looks_secret("AbCdEfGhIjKlMnOpQrStUvWx123456"));
        assert!(looks_secret("sk-live-51H8xQ2mNp7rT4vW"));
    }

    #[test]
    fn ordinary_text_is_not_treated_as_a_secret() {
        assert!(!looks_secret(""));
        assert!(!looks_secret("hello world"));
        assert!(!looks_secret("sudo apt update && sudo apt upgrade"));
        assert!(!looks_secret(
            "https://github.com/geethudinoyt/AnyOS/releases/latest"
        ));
        assert!(!looks_secret(
            "C:\\Users\\asus\\AnyOS\\My-Linux-PC\\notes.txt"
        ));
        assert!(!looks_secret("/home/anyos/AnyOS/welcome.md"));
        assert!(!looks_secret(
            "The quick brown fox jumps over the lazy dog 12 times."
        ));
        assert!(!looks_secret("a1b2c3d4")); // short hex is fine
    }

    #[test]
    fn history_prunes_old_entries_and_respects_the_never_timer() {
        let now = 10_000u64;
        let entries = vec![
            ClipboardEntry {
                text: "new".into(),
                at: now - 30,
            },
            ClipboardEntry {
                text: "old".into(),
                at: now - 301,
            },
        ];
        let kept = prune_history(entries.clone(), 5, now);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].text, "new");
        // 0 minutes = keep everything until cleared by hand.
        assert_eq!(prune_history(entries, 0, now).len(), 2);
    }
}
