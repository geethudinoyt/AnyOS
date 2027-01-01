//! App update checks and installs with a Stable / Beta channel choice.
//!
//! * Stable uses the signed `latest.json` published with the latest stable
//!   GitHub release (the same manifest Tauri's updater uses).
//! * Beta looks for the newest GitHub prerelease that ships a `latest.json`
//!   manifest and checks that. When no prerelease is published, Beta falls
//!   back to Stable and says so in the result.
//!
//! Every manifest and installer is verified by the production updater public
//! key configured in tauri.conf.json; nothing unsigned can be installed.
//! Checking only fetches small JSON manifests. Payloads are downloaded only
//! when the person presses Install or turns on automatic installs.

use crate::settings::Settings;
use serde::Serialize;
use std::time::Duration;
use tauri::ipc::Channel;
use tauri_plugin_updater::{Update, UpdaterExt};
use url::Url;

const STABLE_ENDPOINT: &str =
    "https://github.com/geethudinoyt/AnyOS/releases/latest/download/latest.json";
const RELEASES_API: &str = "https://api.github.com/repos/geethudinoyt/AnyOS/releases?per_page=15";

#[derive(Serialize, Clone, Debug)]
pub struct AppUpdateInfo {
    pub available: bool,
    pub current_version: String,
    pub version: Option<String>,
    pub notes: Option<String>,
    pub date: Option<String>,
    /// What the person asked for: "stable" or "beta".
    pub channel: String,
    /// What was actually checked: "stable" or "beta".
    pub used_channel: String,
    pub note: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct AppUpdateEvent {
    pub stage: String,
    pub downloaded: u64,
    pub total: Option<u64>,
    pub message: Option<String>,
}

pub fn normalize_channel(requested: Option<&str>, settings: &Settings) -> String {
    match requested
        .unwrap_or(settings.update_channel.as_str())
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "beta" => "beta".into(),
        _ => "stable".into(),
    }
}

/// A prerelease's `latest.json` URL, when one has been published.
fn prerelease_manifest(releases: &[serde_json::Value]) -> Option<String> {
    for rel in releases {
        if rel.get("prerelease").and_then(|v| v.as_bool()) != Some(true) {
            continue;
        }
        if rel.get("draft").and_then(|v| v.as_bool()) == Some(true) {
            continue;
        }
        let manifest = rel
            .get("assets")
            .and_then(|a| a.as_array())
            .and_then(|assets| {
                assets.iter().find_map(|asset| {
                    let name = asset.get("name").and_then(|n| n.as_str())?;
                    if name != "latest.json" {
                        return None;
                    }
                    asset
                        .get("browser_download_url")
                        .and_then(|u| u.as_str())
                        .map(str::to_string)
                })
            });
        if manifest.is_some() {
            return manifest;
        }
    }
    None
}

async fn beta_manifest_url() -> Option<String> {
    let client = reqwest::Client::builder()
        .user_agent("AnyOS-Updater")
        .timeout(Duration::from_secs(12))
        .build()
        .ok()?;
    let releases: Vec<serde_json::Value> = client
        .get(RELEASES_API)
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .await
        .ok()?;
    prerelease_manifest(&releases)
}

struct ChannelPlan {
    endpoints: Vec<String>,
    used_channel: String,
    note: Option<String>,
}

async fn plan_channel(requested: &str) -> ChannelPlan {
    if requested == "beta" {
        if let Some(beta) = beta_manifest_url().await {
            return ChannelPlan {
                endpoints: vec![beta, STABLE_ENDPOINT.to_string()],
                used_channel: "beta".into(),
                note: None,
            };
        }
        return ChannelPlan {
            endpoints: vec![STABLE_ENDPOINT.to_string()],
            used_channel: "stable".into(),
            note: Some(
                "No beta build is published right now, so the Stable channel is checked instead."
                    .into(),
            ),
        };
    }
    ChannelPlan {
        endpoints: vec![STABLE_ENDPOINT.to_string()],
        used_channel: "stable".into(),
        note: None,
    }
}

async fn find_update(
    app: &tauri::AppHandle,
    requested: &str,
) -> Result<(Option<Update>, ChannelPlan), String> {
    let plan = plan_channel(requested).await;
    let mut urls = Vec::new();
    for raw in &plan.endpoints {
        let url: Url = raw
            .parse()
            .map_err(|e| format!("Invalid update address: {e}"))?;
        urls.push(url);
    }
    let updater = app
        .updater_builder()
        .endpoints(urls)
        .map_err(|e| e.to_string())?
        .build()
        .map_err(|e| e.to_string())?;
    let found = updater
        .check()
        .await
        .map_err(|e| format!("Could not reach the update server: {e}"))?;
    Ok((found, plan))
}

/// Check the selected channel without downloading anything.
#[tauri::command]
pub async fn check_app_update(
    app: tauri::AppHandle,
    channel: Option<String>,
) -> Result<AppUpdateInfo, String> {
    let settings = Settings::load();
    let requested = normalize_channel(channel.as_deref(), &settings);
    let current = app.package_info().version.to_string();
    let (found, plan) = find_update(&app, &requested).await?;
    Ok(match found {
        Some(update) => AppUpdateInfo {
            available: true,
            current_version: current,
            version: Some(update.version.clone()),
            notes: update.body.clone(),
            date: update.date.map(|d| d.to_string()),
            channel: requested,
            used_channel: plan.used_channel,
            note: plan.note,
        },
        None => AppUpdateInfo {
            available: false,
            current_version: current,
            version: None,
            notes: None,
            date: None,
            channel: requested,
            used_channel: plan.used_channel,
            note: plan.note,
        },
    })
}

/// Download and install the update for the selected channel. Streams progress
/// over `on_event`. On Windows the updater installer closes and relaunches the
/// app when the install completes.
#[tauri::command]
pub async fn install_app_update(
    app: tauri::AppHandle,
    channel: Option<String>,
    on_event: Channel<AppUpdateEvent>,
) -> Result<(), String> {
    let settings = Settings::load();
    let requested = normalize_channel(channel.as_deref(), &settings);
    let progress = |stage: &str, downloaded: u64, total: Option<u64>, message: Option<String>| {
        let _ = on_event.send(AppUpdateEvent {
            stage: stage.to_string(),
            downloaded,
            total,
            message,
        });
    };
    progress("checking", 0, None, None);
    let (found, plan) = find_update(&app, &requested).await?;
    let Some(update) = found else {
        let message = plan
            .note
            .clone()
            .unwrap_or_else(|| "You are already on the latest version.".into());
        return Err(message);
    };
    let version = update.version.clone();
    let notes = update.body.clone().unwrap_or_default();
    let channel_used = plan.used_channel.clone();
    let downloaded = std::sync::atomic::AtomicU64::new(0);
    progress(
        "downloading",
        0,
        None,
        Some(format!("Downloading AnyOS {version}...")),
    );
    let result = update
        .download_and_install(
            |chunk_len, total| {
                let now = downloaded
                    .fetch_add(chunk_len as u64, std::sync::atomic::Ordering::Relaxed)
                    + chunk_len as u64;
                progress("downloading", now, total, None);
            },
            || {
                progress(
                    "installing",
                    downloaded.load(std::sync::atomic::Ordering::Relaxed),
                    None,
                    Some("Verified. Installing the update...".into()),
                );
            },
        )
        .await;
    let total_downloaded = downloaded.load(std::sync::atomic::Ordering::Relaxed);
    match result {
        Ok(()) => {
            crate::audit::record(
                "update.install",
                &format!("Installed AnyOS {version} from the {requested} channel"),
            );
            append_update_history(UpdateHistoryEntry {
                version: version.clone(),
                date: crate::clock::utc_rfc3339(),
                kind: "app".into(),
                channel: channel_used,
                signed: true,
                notes,
            });
            progress(
                "installed",
                total_downloaded,
                None,
                Some(format!("AnyOS {version} installed.")),
            );
            Ok(())
        }
        Err(e) => {
            let message = format!("The update could not be installed: {e}");
            progress("error", total_downloaded, None, Some(message.clone()));
            Err(message)
        }
    }
}

/// One installed app or content update, kept in `update-history.json`.
#[derive(Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct UpdateHistoryEntry {
    pub version: String,
    pub date: String,
    /// "app" or "content".
    pub kind: String,
    pub channel: String,
    /// True when the updater's signature was verified before installing.
    pub signed: bool,
    /// Changelog / release notes text saved with the update.
    pub notes: String,
}

fn history_path() -> std::path::PathBuf {
    crate::store::data_dir().join("update-history.json")
}

fn load_history_from(path: &std::path::Path) -> Vec<UpdateHistoryEntry> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<Vec<UpdateHistoryEntry>>(&raw).ok())
        .unwrap_or_default()
}

fn append_history_to(path: &std::path::Path, entry: UpdateHistoryEntry) {
    let mut entries = load_history_from(path);
    // Keep history newest-first and bounded.
    entries
        .retain(|e| !(e.version == entry.version && e.kind == entry.kind && e.date == entry.date));
    entries.insert(0, entry);
    entries.truncate(50);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(raw) = serde_json::to_string_pretty(&entries) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, raw).is_ok() {
            let _ = std::fs::rename(&tmp, path);
        }
    }
}

pub fn load_update_history() -> Vec<UpdateHistoryEntry> {
    load_history_from(&history_path())
}

pub fn append_update_history(entry: UpdateHistoryEntry) {
    append_history_to(&history_path(), entry);
}

/// Return this PC's installed update history for Settings → Release notes.
#[tauri::command]
pub fn update_history() -> Vec<UpdateHistoryEntry> {
    load_update_history()
}

/// Details about the updater's signing key, shown in Settings so a person can
/// see exactly which key has to sign an update before AnyOS accepts it.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct UpdateSigningInfo {
    pub key_id: String,
    pub comment: String,
    pub algorithm: String,
    pub public_key: String,
}

pub fn signing_info_from_config(raw: &str) -> UpdateSigningInfo {
    use base64::Engine as _;
    let config: serde_json::Value = serde_json::from_str(raw).unwrap_or_default();
    let public_key = config
        .pointer("/plugins/updater/pubkey")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(public_key.trim())
        .ok()
        .map(|b| String::from_utf8_lossy(&b).to_string())
        .unwrap_or_default();
    let comment = decoded.lines().next().unwrap_or("").trim().to_string();
    let key_id = comment
        .split("key:")
        .nth(1)
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let key_line = decoded.lines().nth(1).unwrap_or("").trim();
    let algorithm = if key_line.starts_with("RW") {
        "Minisign Ed25519".to_string()
    } else if key_line.is_empty() {
        "Not configured".to_string()
    } else {
        "Minisign".to_string()
    };
    UpdateSigningInfo {
        key_id,
        comment,
        algorithm,
        public_key,
    }
}

/// Return the updater's public-key identity for the Settings security panel.
#[tauri::command]
pub fn update_signing_info() -> UpdateSigningInfo {
    signing_info_from_config(include_str!("../tauri.conf.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(prerelease: bool, draft: bool, asset: Option<&str>) -> serde_json::Value {
        let assets = asset
            .map(|url| {
                vec![serde_json::json!({ "name": "latest.json", "browser_download_url": url })]
            })
            .unwrap_or_default();
        serde_json::json!({ "prerelease": prerelease, "draft": draft, "assets": assets })
    }

    #[test]
    fn channel_defaults_to_settings_and_accepts_explicit_override() {
        let settings = Settings::default();
        assert_eq!(normalize_channel(None, &settings), "stable");
        assert_eq!(normalize_channel(Some("BETA"), &settings), "beta");
        assert_eq!(normalize_channel(Some("nightly"), &settings), "stable");
        let mut beta = settings.clone();
        beta.update_channel = "beta".into();
        assert_eq!(normalize_channel(None, &beta), "beta");
        assert_eq!(normalize_channel(Some("stable"), &beta), "stable");
    }

    #[test]
    fn prerelease_manifest_only_picks_beta_releases_with_a_manifest() {
        let releases = vec![
            release(
                false,
                false,
                Some("https://example.test/stable/latest.json"),
            ),
            release(true, true, Some("https://example.test/draft/latest.json")),
            release(true, false, None),
            release(true, false, Some("https://example.test/beta/latest.json")),
            release(true, false, Some("https://example.test/older/latest.json")),
        ];
        assert_eq!(
            prerelease_manifest(&releases).as_deref(),
            Some("https://example.test/beta/latest.json")
        );
        let stable_only = vec![release(
            false,
            false,
            Some("https://example.test/stable/latest.json"),
        )];
        assert_eq!(prerelease_manifest(&stable_only), None);
    }

    #[test]
    fn update_history_appends_newest_first_and_deduplicates() {
        let dir =
            std::env::temp_dir().join(format!("anyos-update-history-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("update-history.json");
        append_history_to(
            &path,
            UpdateHistoryEntry {
                version: "9.9.9".into(),
                date: "2027-01-01T00:00:00Z".into(),
                kind: "app".into(),
                channel: "stable".into(),
                signed: true,
                notes: "First test entry".into(),
            },
        );
        append_history_to(
            &path,
            UpdateHistoryEntry {
                version: "9.9.10".into(),
                date: "2027-01-02T00:00:00Z".into(),
                kind: "app".into(),
                channel: "beta".into(),
                signed: true,
                notes: "Second test entry".into(),
            },
        );
        let history = load_history_from(&path);
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].version, "9.9.10");
        assert!(history[0].signed);
        assert_eq!(history[1].version, "9.9.9");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn signing_info_reads_the_production_key_id() {
        let info = signing_info_from_config(include_str!("../tauri.conf.json"));
        assert_eq!(info.key_id, "AD8CB2CB55CC8F1D");
        assert!(info.algorithm.contains("Minisign"));
        assert!(info.comment.contains("minisign public key"));
        assert!(!info.public_key.is_empty());
        // Missing config degrades to an explicit "not configured" state.
        let empty = signing_info_from_config("{}");
        assert_eq!(empty.key_id, "");
        assert_eq!(empty.algorithm, "Not configured");
    }
}
