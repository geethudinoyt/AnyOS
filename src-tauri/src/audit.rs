//! Local activity and update history.
//!
//! Every entry stays on this PC in `<data>/audit.log` (one JSON object per
//! line). Nothing is sent anywhere. Settings shows the latest entries, and the
//! learning milestones use the same log as evidence of what has been tried.

use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AuditEntry {
    pub time: String,
    pub event: String,
    pub detail: String,
}

pub fn audit_path() -> PathBuf {
    crate::store::data_dir().join("audit.log")
}

/// Append one event. Best effort: history must never break the action itself.
pub fn record(event: &str, detail: &str) {
    let entry = AuditEntry {
        time: chrono::Utc::now().to_rfc3339(),
        event: event.to_string(),
        detail: detail.to_string(),
    };
    let Ok(line) = serde_json::to_string(&entry) else {
        return;
    };
    let path = audit_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = writeln!(file, "{line}");
    }
}

/// Read the most recent entries, newest first.
pub fn recent(limit: usize) -> Vec<AuditEntry> {
    let Ok(raw) = std::fs::read_to_string(audit_path()) else {
        return Vec::new();
    };
    let mut entries: Vec<AuditEntry> = raw
        .lines()
        .filter_map(|line| serde_json::from_str::<AuditEntry>(line).ok())
        .collect();
    entries.reverse();
    entries.truncate(limit.clamp(1, 1000));
    entries
}

#[tauri::command]
pub fn list_audit(limit: Option<usize>) -> Vec<AuditEntry> {
    recent(limit.unwrap_or(100))
}

#[tauri::command]
pub fn clear_audit() -> Result<(), String> {
    let path = audit_path();
    if path.exists() {
        std::fs::write(&path, b"").map_err(|e| e.to_string())?;
    }
    record("audit.clear", "Cleared the local activity history");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audit_entries_are_single_line_json() {
        let entry = AuditEntry {
            time: "2026-12-28T00:00:00Z".into(),
            event: "pack.install".into(),
            detail: "Installed Data & AI (Lite)".into(),
        };
        let line = serde_json::to_string(&entry).unwrap();
        assert!(!line.contains('\n'));
        let back: AuditEntry = serde_json::from_str(&line).unwrap();
        assert_eq!(back.event, "pack.install");
        assert_eq!(back.detail, "Installed Data & AI (Lite)");
    }
}
