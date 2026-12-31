//! Power awareness, quiet mode, the host-load guard and guest audio controls.
//!
//! A small background watcher (started at app launch) makes running machines
//! behave well on a laptop:
//!   * automatic idle suspend (item 82) - when the AnyOS window has not been
//!     in the foreground for a while, running machines are paused with the
//!     reason "idle" and resumed the moment AnyOS is back in front;
//!   * battery-aware pause (item 83) - optionally pause while Windows runs on
//!     battery power and resume when the charger is connected;
//!   * quiet mode (item 95) - run engines at below-normal priority, also
//!     automatically while Windows Battery Saver is on;
//!   * host-load guard (item 93) - when other Windows apps push whole-PC CPU
//!     usage above 85% for several samples, lower machine priority and restore
//!     it once things calm down.
//!
//! Automatic pauses are recorded on the machine (`suspend_reason`) so only
//! those are resumed automatically; a pause the person chose stays paused.
//! The guest audio commands (item 48) drive PulseAudio over the existing SSH
//! channel and are used by the volume/mute popover in the desktop toolbar.

use crate::{qemu, store, vm};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use tauri::Emitter;

// ---------------------------------------------------------------------------
// Power source
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct PowerStatus {
    pub on_ac: bool,
    pub has_battery: bool,
    pub percent: Option<u8>,
    pub charging: bool,
    /// Windows Battery Saver is on.
    pub saver: bool,
    /// "ac", "battery" or "unknown".
    pub source: String,
}

impl PowerStatus {
    pub fn should_pause_for_battery(&self, pause_on_battery: bool) -> bool {
        pause_on_battery && self.has_battery && !self.on_ac
    }
}

fn unknown_power() -> PowerStatus {
    PowerStatus {
        on_ac: true,
        has_battery: false,
        percent: None,
        charging: false,
        saver: false,
        source: "unknown".into(),
    }
}

#[cfg(target_os = "windows")]
fn read_platform_power() -> PowerStatus {
    #[repr(C)]
    #[derive(Default)]
    struct SystemPowerStatus {
        ac_line_status: u8,
        battery_flag: u8,
        battery_life_percent: u8,
        system_status_flag: u8,
        battery_life_time: u32,
        battery_full_life_time: u32,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemPowerStatus(status: *mut SystemPowerStatus) -> i32;
    }
    let mut raw = SystemPowerStatus::default();
    let ok = unsafe { GetSystemPowerStatus(&mut raw) };
    if ok == 0 {
        return unknown_power();
    }
    let flag = raw.battery_flag;
    // 128 = no system battery, 255 = unknown.
    let has_battery = flag != 128 && flag != 255;
    let on_ac = raw.ac_line_status != 0; // 0 = offline; 1 = online; 255 = unknown (treated as AC)
    let percent = (raw.battery_life_percent <= 100).then_some(raw.battery_life_percent);
    PowerStatus {
        on_ac: on_ac || !has_battery,
        has_battery,
        percent,
        charging: flag & 8 != 0,
        saver: raw.system_status_flag & 1 != 0,
        source: if has_battery && !on_ac {
            "battery".into()
        } else if has_battery {
            "ac".into()
        } else {
            "unknown".into()
        },
    }
}

#[cfg(not(target_os = "windows"))]
fn read_platform_power() -> PowerStatus {
    unknown_power()
}

/// Fake power reading for debug builds: `battery`, `battery-low`, `saver` or
/// `ac`. Returns None for unknown values or when no override is set.
fn fake_power(which: &str) -> Option<PowerStatus> {
    match which.trim().to_ascii_lowercase().as_str() {
        "battery" => Some(PowerStatus {
            on_ac: false,
            has_battery: true,
            percent: Some(35),
            charging: false,
            saver: false,
            source: "battery".into(),
        }),
        "battery-low" => Some(PowerStatus {
            on_ac: false,
            has_battery: true,
            percent: Some(12),
            charging: false,
            saver: true,
            source: "battery".into(),
        }),
        "saver" => Some(PowerStatus {
            on_ac: true,
            has_battery: true,
            percent: Some(80),
            charging: true,
            saver: true,
            source: "ac".into(),
        }),
        "ac" => Some(PowerStatus {
            on_ac: true,
            has_battery: true,
            percent: Some(100),
            charging: false,
            saver: false,
            source: "ac".into(),
        }),
        _ => None,
    }
}

/// Current power source. Debug builds honour `ANYOS_FAKE_POWER` and a
/// `fake-power.txt` file in the AnyOS data folder (`battery`, `battery-low`,
/// `saver`, `ac`) so battery behaviour can be verified on a desk PC or a
/// plugged-in laptop; release builds ignore both and read Windows directly.
pub fn read_power_status() -> PowerStatus {
    if cfg!(debug_assertions) {
        if let Ok(fake) = std::env::var("ANYOS_FAKE_POWER") {
            if let Some(status) = fake_power(&fake) {
                return status;
            }
        }
        if let Ok(fake) = std::fs::read_to_string(store::data_dir().join("fake-power.txt")) {
            if let Some(status) = fake_power(&fake) {
                return status;
            }
        }
    }
    read_platform_power()
}

/// True while Windows Battery Saver is on, used to start engines quietly.
pub fn battery_saver_active() -> bool {
    read_power_status().saver
}

/// Current power source, for the Settings "Power & performance" card.
#[tauri::command]
pub fn power_status() -> PowerStatus {
    read_power_status()
}

// ---------------------------------------------------------------------------
// Decision helpers (pure, unit-tested)
// ---------------------------------------------------------------------------

/// Why a running, unpaused machine should be paused automatically right now.
/// Battery pause takes priority; idle pause needs the person to be away.
pub fn auto_pause_reason(
    auto_suspend_idle: bool,
    idle_minutes: u32,
    keep_running_while_away: bool,
    pause_on_battery: bool,
    power: &PowerStatus,
    present: bool,
    away_secs: u64,
) -> Option<&'static str> {
    if power.should_pause_for_battery(pause_on_battery) {
        return Some("battery");
    }
    if !present
        && auto_suspend_idle
        && !keep_running_while_away
        && away_secs >= u64::from(idle_minutes.max(1)) * 60
    {
        return Some("idle");
    }
    None
}

/// Should an automatic pause with this reason be undone now?
pub fn should_auto_resume(
    reason: &str,
    auto_suspend_idle: bool,
    keep_running_while_away: bool,
    pause_on_battery: bool,
    power: &PowerStatus,
    present: bool,
) -> bool {
    match reason {
        "idle" => present || !auto_suspend_idle || keep_running_while_away,
        "battery" => power.on_ac || !pause_on_battery || !power.has_battery,
        _ => false,
    }
}

/// Priority an engine process should have: below normal while quiet mode is
/// on or the host-load guard has tripped, above normal otherwise.
pub fn desired_priority(quiet_active: bool, lowered_for_load: bool) -> qemu::PriorityClass {
    if quiet_active || lowered_for_load {
        qemu::PriorityClass::BelowNormal
    } else {
        qemu::PriorityClass::AboveNormal
    }
}

/// Sample counter for the host-load guard with hysteresis: five consecutive
/// busy samples (about 12 s at the watcher cadence) lower machine priority;
/// five calm samples restore it.
#[derive(Default, Debug)]
pub struct LoadTracker {
    pub high_samples: u32,
    pub calm_samples: u32,
    pub lowered: bool,
}

impl LoadTracker {
    /// Feed one whole-PC CPU sample; returns Some(true) when priority should
    /// be lowered now, Some(false) when it should be restored, None otherwise.
    pub fn sample(
        &mut self,
        cpu_percent: f32,
        guard_enabled: bool,
        quiet_active: bool,
    ) -> Option<bool> {
        if !guard_enabled || quiet_active {
            self.high_samples = 0;
            self.calm_samples = 0;
            if self.lowered {
                self.lowered = false;
                return Some(false);
            }
            return None;
        }
        if cpu_percent >= 85.0 {
            self.high_samples = self.high_samples.saturating_add(1);
            self.calm_samples = 0;
        } else if cpu_percent < 65.0 {
            self.calm_samples = self.calm_samples.saturating_add(1);
            self.high_samples = 0;
        }
        if !self.lowered && self.high_samples >= 5 {
            self.lowered = true;
            return Some(true);
        }
        if self.lowered && self.calm_samples >= 5 {
            self.lowered = false;
            return Some(false);
        }
        None
    }
}

// ---------------------------------------------------------------------------
// Background watcher
// ---------------------------------------------------------------------------

#[derive(Default)]
struct WatchState {
    away_since: Option<Instant>,
    load: LoadTracker,
    last_power: Option<PowerStatus>,
}

static WATCHER: OnceLock<Mutex<WatchState>> = OnceLock::new();

#[derive(Serialize, Clone, Debug)]
struct PowerEvent {
    /// "idle-paused", "idle-resumed", "battery-paused", "battery-resumed"
    kind: String,
    message: String,
    vm: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
struct HostLoadEvent {
    cpu_percent: f32,
    /// "lowered" | "restored"
    state: String,
    message: String,
}

fn emit_power_event(app: &tauri::AppHandle, kind: &str, vm_name: Option<&str>, message: String) {
    let _ = app.emit(
        "anyos://power-event",
        PowerEvent {
            kind: kind.into(),
            message,
            vm: vm_name.map(str::to_string),
        },
    );
}

/// Start the power watcher. It runs for the life of the app and does nothing
/// expensive: one Win32 power query, a window-focus check, a CPU sample and a
/// handful of file reads every 2.5 seconds.
pub fn spawn_watcher(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(2500));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            let app_for_tick = app.clone();
            let result = tauri::async_runtime::spawn_blocking(move || tick(&app_for_tick)).await;
            if result.is_err() {
                // A panic in one tick must not kill the watcher forever.
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        }
    });
}

fn tick(app: &tauri::AppHandle) {
    let settings = crate::settings::Settings::load();
    let power = read_power_status();
    let present = qemu::foreground_is_self();
    let lock = WATCHER.get_or_init(|| Mutex::new(WatchState::default()));
    let Ok(mut state) = lock.lock() else {
        return;
    };

    // Emit the power source when it changes (the UI also polls on demand).
    if state.last_power.as_ref() != Some(&power) {
        let _ = app.emit("anyos://power", power.clone());
        state.last_power = Some(power.clone());
    }

    // 1. Away tracking (None while the person is using AnyOS).
    let now = Instant::now();
    if present {
        state.away_since = None;
    } else if state.away_since.is_none() {
        state.away_since = Some(now);
    }
    let away_secs = state
        .away_since
        .map(|t| now.saturating_duration_since(t).as_secs())
        .unwrap_or(0);
    let pause_reason = auto_pause_reason(
        settings.auto_suspend_idle,
        settings.idle_suspend_minutes,
        settings.keep_running_while_away,
        settings.pause_on_battery,
        &power,
        present,
        away_secs,
    );

    // 2. Auto pause / resume machines. The headless build worker belongs to
    // anyos-build and must keep running while an agent job is active.
    for rec in store::list() {
        if rec.builder {
            continue;
        }
        let alive = vm::record_alive(&rec);
        if !alive {
            if rec.suspend_reason.is_some() {
                if let Ok(mut cleared) = store::load(&rec.id) {
                    cleared.suspended = false;
                    cleared.suspend_reason = None;
                    let _ = store::save(&cleared);
                }
            }
            continue;
        }
        if !rec.suspended {
            if let Some(reason) = pause_reason {
                if vm::suspend_with_reason(&rec, reason) {
                    let (kind, message) = if reason == "battery" {
                        (
                            "battery-paused",
                            format!("Paused {} — this PC is running on battery power", rec.name),
                        )
                    } else {
                        (
                            "idle-paused",
                            format!(
                                "Paused {} while you were away — it resumes when you come back to AnyOS",
                                rec.name
                            ),
                        )
                    };
                    emit_power_event(app, kind, Some(&rec.name), message);
                }
            }
        } else if let Some(reason) = rec.suspend_reason.clone() {
            if should_auto_resume(
                &reason,
                settings.auto_suspend_idle,
                settings.keep_running_while_away,
                settings.pause_on_battery,
                &power,
                present,
            ) && vm::resume_auto_suspended(&rec)
            {
                let (kind, message) = if reason == "battery" {
                    (
                        "battery-resumed",
                        format!("Charger connected — {} is running again", rec.name),
                    )
                } else {
                    ("idle-resumed", format!("{} resumed", rec.name))
                };
                emit_power_event(app, kind, Some(&rec.name), message);
            }
        }
    }

    // 3. Priority: quiet mode, Windows Battery Saver and the host-load guard.
    let quiet_active = settings.quiet_mode || power.saver;
    let cpu = crate::insight::host_cpu_percent();
    let transition = state
        .load
        .sample(cpu, settings.host_load_guard, quiet_active);
    match transition {
        Some(true) => {
            emit_power_event(
                app,
                "host-load-high",
                None,
                format!(
                    "Windows is busy ({cpu:.0}% CPU) — Linux machines were lowered in priority so Windows stays responsive"
                ),
            );
            let _ = app.emit(
                "anyos://host-load",
                HostLoadEvent {
                    cpu_percent: cpu,
                    state: "lowered".into(),
                    message: "Host load guard lowered Linux machine priority".into(),
                },
            );
        }
        Some(false) if settings.host_load_guard && !quiet_active => {
            emit_power_event(
                app,
                "host-load-ok",
                None,
                "Windows load is back to normal — Linux machine priority restored".into(),
            );
            let _ = app.emit(
                "anyos://host-load",
                HostLoadEvent {
                    cpu_percent: cpu,
                    state: "restored".into(),
                    message: "Host load guard restored Linux machine priority".into(),
                },
            );
        }
        _ => {}
    }
    let desired = desired_priority(quiet_active, state.load.lowered);
    for rec in store::list() {
        if !vm::record_alive(&rec) || rec.pid == 0 {
            continue;
        }
        if qemu::process_priority(rec.pid) != Some(desired) {
            qemu::set_process_priority(rec.pid, desired);
        }
    }
}

// ---------------------------------------------------------------------------
// Guest compositing for the High performance mode
// ---------------------------------------------------------------------------

/// Ask the Xfce window manager inside the running guest to switch desktop
/// compositing on (High performance mode) or off (Low/Balanced). Best effort:
/// guests without Xfce or xfconf-query simply report unsupported and keep
/// their own settings.
pub fn apply_guest_perf(ssh_port: u16, user: &str, compositing: bool) {
    let value = if compositing { "true" } else { "false" };
    let script = format!(
        r#"set +e
D=""
A=""
B=""
for pid in $(pgrep -u "$(id -un)" -f 'xfce4-session|xfwm4|xfdesktop|gnome-shell|gnome-session|plasmashell|mate-panel' 2>/dev/null || true); do
  [ -r "/proc/$pid/environ" ] || continue
  envs=$(tr '\0' '\n' < "/proc/$pid/environ" 2>/dev/null)
  d=$(printf '%s\n' "$envs" | sed -n 's/^DISPLAY=//p' | head -n 1)
  a=$(printf '%s\n' "$envs" | sed -n 's/^XAUTHORITY=//p' | head -n 1)
  b=$(printf '%s\n' "$envs" | sed -n 's/^DBUS_SESSION_BUS_ADDRESS=//p' | head -n 1)
  [ -n "${{d:-}}" ] && [ -z "$D" ] && D="$d"
  [ -n "${{a:-}}" ] && [ -z "$A" ] && A="$a"
  [ -n "${{b:-}}" ] && [ -z "$B" ] && B="$b"
done
[ -n "$D" ] && export DISPLAY="$D"
[ -n "$A" ] && export XAUTHORITY="$A"
# Xfce sessions started by LightDM use a per-session bus under /tmp, not
# /run/user/<uid>/bus, so take the address from the session itself.
if [ -n "$B" ]; then
  export DBUS_SESSION_BUS_ADDRESS="$B"
elif [ -S "/run/user/$(id -u)/bus" ]; then
  export DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$(id -u)/bus"
fi
if ! command -v xfconf-query >/dev/null 2>&1; then
  echo "ANYOS_PERF_UNSUPPORTED no xfconf-query"
  exit 0
fi
if ! xfconf-query -c xfwm4 -p /general/use_compositing -s {value} >/dev/null 2>&1; then
  echo "ANYOS_PERF_WAIT"
  exit 0
fi
VAL=$(xfconf-query -c xfwm4 -p /general/use_compositing 2>/dev/null | head -n 1)
echo "ANYOS_PERF_OK $VAL"
"#
    );
    for _ in 0..25 {
        let mut done = false;
        let finished = vm::ssh_script(ssh_port, user, &script, |line| {
            if line.contains("ANYOS_PERF_OK") || line.contains("ANYOS_PERF_UNSUPPORTED") {
                done = true;
            }
        });
        if finished && done {
            return;
        }
        std::thread::sleep(Duration::from_secs(3));
    }
}

// ---------------------------------------------------------------------------
// Guest audio volume and mute (item 48)
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct GuestAudio {
    pub available: bool,
    pub volume: u8,
    pub muted: bool,
    pub message: Option<String>,
}

fn audio_script(actions: &str) -> String {
    format!(
        r#"set +e
export XDG_RUNTIME_DIR="/run/user/$(id -u)"
if [ ! -d "$XDG_RUNTIME_DIR" ] || [ ! -S "$XDG_RUNTIME_DIR/pulse/native" ]; then
  if [ -S "/run/user/$(id -u)/pulse/native" ]; then export XDG_RUNTIME_DIR="/run/user/$(id -u)"; fi
fi
if ! command -v pactl >/dev/null 2>&1 || ! pactl info >/dev/null 2>&1; then
  echo "ANYOS_AUDIO_UNAVAILABLE"
  exit 0
fi
SINK=$(pactl get-default-sink 2>/dev/null)
[ -n "$SINK" ] || SINK="@DEFAULT_SINK@"
{actions}
echo "ANYOS_AUDIO_VOL $(pactl get-sink-volume "$SINK" 2>/dev/null | head -n 1)"
echo "ANYOS_AUDIO_MUTE $(pactl get-sink-mute "$SINK" 2>/dev/null)"
echo "ANYOS_AUDIO_DONE"
"#
    )
}

fn parse_volume_percent(line: &str) -> Option<u8> {
    let bytes = line.as_bytes();
    for (i, b) in bytes.iter().enumerate() {
        if *b == b'%' {
            let mut start = i;
            while start > 0 && bytes[start - 1].is_ascii_digit() {
                start -= 1;
            }
            if start < i {
                if let Ok(v) = line[start..i].parse::<u8>() {
                    return Some(v.min(100));
                }
            }
        }
    }
    None
}

/// Turn the output of one `guest_audio` SSH run into a GuestAudio result.
pub fn parse_audio_output(output: &str) -> GuestAudio {
    if output.contains("ANYOS_AUDIO_UNAVAILABLE") {
        return GuestAudio {
            available: false,
            volume: 0,
            muted: false,
            message: Some(
                "Audio controls need PulseAudio inside Linux — AnyOS Workbench includes it.".into(),
            ),
        };
    }
    let vol_line = output
        .lines()
        .find_map(|l| l.strip_prefix("ANYOS_AUDIO_VOL"))
        .unwrap_or("");
    let mute_line = output
        .lines()
        .find_map(|l| l.strip_prefix("ANYOS_AUDIO_MUTE"))
        .unwrap_or("");
    let volume = parse_volume_percent(vol_line);
    let muted = mute_line.to_ascii_lowercase().contains("yes");
    match volume {
        Some(volume) => GuestAudio {
            available: true,
            volume,
            muted,
            message: None,
        },
        None if output.contains("ANYOS_AUDIO_DONE") => GuestAudio {
            available: false,
            volume: 0,
            muted: false,
            message: Some("PulseAudio did not report a default output sink.".into()),
        },
        None => GuestAudio {
            available: false,
            volume: 0,
            muted: false,
            message: Some("The machine did not answer the sound request.".into()),
        },
    }
}

fn run_audio(id: &str, actions: &str) -> GuestAudio {
    let Ok(rec) = store::load(id) else {
        return GuestAudio {
            available: false,
            volume: 0,
            muted: false,
            message: Some("That machine no longer exists.".into()),
        };
    };
    if !vm::record_alive(&rec) || !vm::ssh_ready(rec.ssh_port) {
        return GuestAudio {
            available: false,
            volume: 0,
            muted: false,
            message: Some("Start the machine to control its sound.".into()),
        };
    }
    let script = audio_script(actions);
    let mut output = String::new();
    vm::ssh_script(rec.ssh_port, &rec.user(), &script, |line| {
        output.push_str(line);
        output.push('\n');
    });
    parse_audio_output(&output)
}

/// Current volume (0-100) and mute state of the guest's default output sink.
#[tauri::command]
pub async fn guest_audio_status(id: String) -> Result<GuestAudio, String> {
    tauri::async_runtime::spawn_blocking(move || run_audio(&id, ""))
        .await
        .map_err(|e| e.to_string())
}

/// Set the guest's volume and/or mute state and return the new state.
#[tauri::command]
pub async fn set_guest_audio(
    id: String,
    volume: Option<u8>,
    muted: Option<bool>,
) -> Result<GuestAudio, String> {
    let mut actions = String::new();
    if let Some(volume) = volume {
        let volume = volume.min(100);
        actions.push_str(&format!(
            "pactl set-sink-volume \"$SINK\" {volume}% >/dev/null 2>&1\n"
        ));
    }
    if let Some(muted) = muted {
        actions.push_str(&format!(
            "pactl set-sink-mute \"$SINK\" {} >/dev/null 2>&1\n",
            if muted { 1 } else { 0 }
        ));
    }
    tauri::async_runtime::spawn_blocking(move || run_audio(&id, &actions))
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn power(on_ac: bool, has_battery: bool, saver: bool) -> PowerStatus {
        PowerStatus {
            on_ac,
            has_battery,
            percent: Some(50),
            charging: false,
            saver,
            source: if has_battery && !on_ac {
                "battery".into()
            } else {
                "ac".into()
            },
        }
    }

    #[test]
    fn idle_pause_waits_for_the_threshold_and_the_configured_flags() {
        let ac = power(true, true, false);
        // Away only 30 s with a 1-minute threshold: not yet.
        assert_eq!(
            auto_pause_reason(true, 1, false, false, &ac, false, 30),
            None
        );
        assert_eq!(
            auto_pause_reason(true, 1, false, false, &ac, false, 60),
            Some("idle")
        );
        // Present, disabled, or "keep running while away" all prevent it.
        assert_eq!(
            auto_pause_reason(true, 1, false, false, &ac, true, 600),
            None
        );
        assert_eq!(
            auto_pause_reason(false, 1, false, false, &ac, false, 600),
            None
        );
        assert_eq!(
            auto_pause_reason(true, 1, true, false, &ac, false, 600),
            None
        );
    }

    #[test]
    fn battery_pause_wins_and_needs_both_battery_and_the_toggle() {
        let ac = power(true, true, false);
        let battery = power(false, true, false);
        assert_eq!(
            auto_pause_reason(true, 10, true, true, &battery, true, 0),
            Some("battery")
        );
        // Toggle off -> never pauses for battery.
        assert_eq!(
            auto_pause_reason(true, 10, true, false, &battery, true, 0),
            None
        );
        // A desktop with no battery never pauses for battery even on "unknown" AC.
        let desktop = power(true, false, false);
        assert_eq!(
            auto_pause_reason(true, 10, true, true, &desktop, true, 0),
            None
        );

        assert!(should_auto_resume(
            "battery",
            true,
            false,
            true,
            &power(true, true, false),
            false
        ));
        assert!(!should_auto_resume(
            "battery", true, false, true, &battery, false
        ));
        // Turning the battery toggle off releases a machine paused for battery,
        // even while Windows is still on battery.
        assert!(should_auto_resume(
            "battery", true, false, false, &battery, false
        ));
        assert!(should_auto_resume("idle", true, false, false, &ac, true));
        assert!(!should_auto_resume("idle", true, false, false, &ac, false));
        assert!(!should_auto_resume("manual", true, false, false, &ac, true));
    }

    #[test]
    fn load_tracker_needs_five_busy_samples_and_five_calm_to_restore() {
        let mut t = LoadTracker::default();
        for _ in 0..4 {
            assert_eq!(t.sample(95.0, true, false), None);
        }
        assert_eq!(t.sample(95.0, true, false), Some(true));
        assert!(t.lowered);
        assert_eq!(t.sample(90.0, true, false), None);
        for _ in 0..4 {
            assert_eq!(t.sample(20.0, true, false), None);
        }
        assert_eq!(t.sample(20.0, true, false), Some(false));
        assert!(!t.lowered);
    }

    #[test]
    fn quiet_mode_or_disabled_guard_never_lowers_for_load() {
        let mut t = LoadTracker::default();
        for _ in 0..8 {
            assert_eq!(t.sample(99.0, false, false), None);
        }
        assert!(!t.lowered);
        // When quiet mode takes over, a load-lowered state is cleared.
        let mut t = LoadTracker::default();
        for _ in 0..5 {
            t.sample(99.0, true, false);
        }
        assert!(t.lowered);
        assert_eq!(t.sample(99.0, true, true), Some(false));
        assert!(!t.lowered);
        // Priority mapping.
        assert_eq!(
            desired_priority(true, false),
            qemu::PriorityClass::BelowNormal
        );
        assert_eq!(
            desired_priority(false, true),
            qemu::PriorityClass::BelowNormal
        );
        assert_eq!(
            desired_priority(false, false),
            qemu::PriorityClass::AboveNormal
        );
    }

    #[test]
    fn audio_output_parsing_handles_live_pactl_lines() {
        let live = "ANYOS_AUDIO_VOL Volume: front-left: 49152 /  75% / -7.50 dB,   front-right: 49152 /  75% / -7.50 dB\nANYOS_AUDIO_MUTE Mute: no\nANYOS_AUDIO_DONE\n";
        let a = parse_audio_output(live);
        assert!(a.available);
        assert_eq!(a.volume, 75);
        assert!(!a.muted);
        let muted = "ANYOS_AUDIO_VOL Volume: mono: 16384 /  25% / -36.12 dB\nANYOS_AUDIO_MUTE Mute: yes\nANYOS_AUDIO_DONE\n";
        let a = parse_audio_output(muted);
        assert_eq!((a.volume, a.muted), (25, true));
        let none = "ANYOS_AUDIO_UNAVAILABLE\n";
        assert!(!parse_audio_output(none).available);
        assert!(!parse_audio_output("").available);
        assert_eq!(
            parse_volume_percent("Volume: front-left: 65536 / 100% / 0.0 dB"),
            Some(100)
        );
        assert_eq!(parse_volume_percent("no percent here"), None);
    }
}
