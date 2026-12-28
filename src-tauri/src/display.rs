//! Guest display helpers.
//!
//! Auto-fit changes the Linux desktop's XRandR mode so the guest desktop
//! matches the size of the AnyOS window (no letterboxing, no soft blur).
//! It is deliberately best-effort: guests without XRandR, without an X
//! session, or whose video driver refuses new modes keep their existing
//! resolution and the command reports that it was not supported.

use crate::{store, vm};
use serde::Serialize;

#[derive(Serialize, Clone, Debug)]
pub struct FitResult {
    pub applied: bool,
    pub supported: bool,
    pub width: u32,
    pub height: u32,
    pub message: String,
}

/// Clamp a requested desktop size to a mode llvmpipe can paint smoothly,
/// preserving the window's aspect ratio, rounded down to multiples of 8.
pub fn fit_mode(width: u32, height: u32) -> (u32, u32) {
    fit_mode_with_cap(width, height, 2560 * 1440)
}

/// Like `fit_mode`, but the pixel cap depends on the machine's performance
/// mode: Low keeps the software-rendered desktop at 1280x800 or less, while
/// Balanced and High allow up to 2560x1440.
pub fn fit_mode_for(perf_mode: &str, width: u32, height: u32) -> (u32, u32) {
    if store::normalized_perf_mode(perf_mode) == "low" {
        fit_mode_with_cap(width, height, 1280 * 800)
    } else {
        fit_mode(width, height)
    }
}

fn fit_mode_with_cap(width: u32, height: u32, max_pixels: u64) -> (u32, u32) {
    let mut w = width.clamp(800, 3840) as u64;
    let mut h = height.clamp(600, 2160) as u64;
    if w * h > max_pixels {
        let scale = (max_pixels as f64 / (w * h) as f64).sqrt();
        w = ((w as f64 * scale) as u64).max(800);
        h = ((h as f64 * scale) as u64).max(600);
    }
    let w = ((w / 8) * 8).max(640) as u32;
    let h = ((h / 8) * 8).max(480) as u32;
    (w, h)
}

/// Build a safe 60 Hz XRandR modeline without depending on `cvt` being
/// installed. Xorg's modesetting driver accepts these timings for virtual
/// displays; the clock is derived from the totals so the refresh stays ~60 Hz.
pub fn cvt_modeline(w: u32, h: u32) -> String {
    let hfront = (((w as f64) * 0.06).round() as u32).max(8);
    let hsync = (((w as f64) * 0.10).round() as u32).max(32);
    let hback = (((w as f64) * 0.14).round() as u32).max(16);
    let htotal = w + hfront + hsync + hback;
    let vfront = 1;
    let vsync = 3;
    let vback = (((h as f64) * 0.024).round() as u32).max(6);
    let vtotal = h + vfront + vsync + vback;
    let clock = (htotal as f64) * (vtotal as f64) * 60.0 / 1_000_000.0;
    format!(
        "{:.2} {} {} {} {} {} {} {} {} -hsync +vsync",
        clock,
        w,
        w + hfront,
        w + hfront + hsync,
        htotal,
        h,
        h + vfront,
        h + vfront + vsync,
        vtotal
    )
}

/// Shell script run in the guest. Takes the desired WxH as `$1 $2` and a
/// fallback modeline body as `$3`.
const FIT_SCRIPT: &str = r#"set -u
W="$1"
H="$2"
TARGET="${W}x${H}"

# Find the desktop's DISPLAY/XAUTHORITY from a running session process; the
# SSH session itself has neither.
for pid in $(pgrep -u "$(id -un)" -f 'xfce4-session|xfwm4|gnome-shell|gnome-session|plasmashell|mate-panel|lxsession|openbox' 2>/dev/null || true); do
  [ -r "/proc/$pid/environ" ] || continue
  envs=$(tr '\0' '\n' < "/proc/$pid/environ" 2>/dev/null)
  d=$(printf '%s\n' "$envs" | sed -n 's/^DISPLAY=//p' | head -n 1)
  a=$(printf '%s\n' "$envs" | sed -n 's/^XAUTHORITY=//p' | head -n 1)
  if [ -n "${d:-}" ] && [ -z "${FOUND_DISPLAY:-}" ]; then FOUND_DISPLAY="$d"; fi
  if [ -n "${a:-}" ] && [ -z "${FOUND_AUTH:-}" ]; then FOUND_AUTH="$a"; fi
done
if [ -n "${FOUND_DISPLAY:-}" ]; then export DISPLAY="$FOUND_DISPLAY"; else export DISPLAY="${DISPLAY:-:0}"; fi
if [ -n "${FOUND_AUTH:-}" ]; then export XAUTHORITY="$FOUND_AUTH"; fi

if ! command -v xrandr >/dev/null 2>&1; then
  echo "ANYOS_FIT_UNSUPPORTED xrandr is not installed"
  exit 0
fi
QUERY=$(xrandr --query 2>/dev/null) || {
  echo "ANYOS_FIT_UNSUPPORTED no X display is reachable"
  exit 0
}

OUT=$(printf '%s\n' "$QUERY" | awk '/ connected/ {print $1; exit}')
if [ -z "$OUT" ]; then
  echo "ANYOS_FIT_UNSUPPORTED no connected display output"
  exit 0
fi

current_geometry() {
  xrandr --query 2>/dev/null | awk -v o="$OUT" '
    $1 == o && $2 == "connected" {
      for (i = 1; i <= NF; i++) {
        if ($i ~ /^[0-9]+x[0-9]+\+[0-9]+\+[0-9]+$/) { print $i; exit }
      }
    }'
}

GEOM=$(current_geometry)
CUR=${GEOM%%+*}
if [ "$CUR" = "$TARGET" ]; then
  echo "ANYOS_FIT_SAME $TARGET"
  exit 0
fi

# Prefer an existing mode with the exact target name. Otherwise synthesize one
# with cvt and try to register it on the output.
MODE_NAME=$(xrandr --query 2>/dev/null | awk -v o="$OUT" '
  /^[^ ]/ { inout = ($1 == o && $2 == "connected") }
  inout && $1 ~ /^[0-9]+x[0-9]+/ {
    name = $1
    if (name == target) { print name; exit }
  }' target="$TARGET")
if [ -z "$MODE_NAME" ]; then
  NAME="${W}x${H}_60.00"
  BODY="$3"
  if command -v cvt >/dev/null 2>&1; then
    LINE=$(cvt "$W" "$H" 60 2>/dev/null | sed -n 's/^Modeline "\([^"]*\)"[[:space:]]*\(.*\)$/\1|\2/p' | head -n 1)
    if [ -n "$LINE" ]; then
      NAME=${LINE%%|*}
      BODY=${LINE#*|}
    fi
  fi
  # shellcheck disable=SC2086
  xrandr --newmode "$NAME" $BODY >/dev/null 2>&1 || true
  xrandr --addmode "$OUT" "$NAME" >/dev/null 2>&1 || true
  if xrandr --query 2>/dev/null | awk -v o="$OUT" -v n="$NAME" '
    /^[^ ]/ { inout = ($1 == o && $2 == "connected") }
    inout && $1 == n { found = 1 }
    END { exit(found ? 0 : 1) }'; then
    MODE_NAME="$NAME"
  fi
fi

if [ -z "$MODE_NAME" ]; then
  echo "ANYOS_FIT_UNSUPPORTED this display driver will not add mode $TARGET"
  exit 0
fi

if ! xrandr --output "$OUT" --mode "$MODE_NAME" >/dev/null 2>&1; then
  echo "ANYOS_FIT_UNSUPPORTED the display driver refused mode $TARGET"
  exit 0
fi
sleep 0.2

GEOM=$(current_geometry)
CUR=${GEOM%%+*}
if [ "$CUR" = "$TARGET" ]; then
  echo "ANYOS_FIT_OK $TARGET"
else
  echo "ANYOS_FIT_FAILED requested $TARGET, driver kept ${CUR:-unknown}"
fi
"#;

fn run_fit(ssh_port: u16, user: &str, width: u32, height: u32, perf_mode: &str) -> FitResult {
    let (w, h) = fit_mode_for(perf_mode, width, height);
    let script = format!(
        "set -- {w} {h} '{modeline}'\n{script}",
        w = w,
        h = h,
        modeline = cvt_modeline(w, h),
        script = FIT_SCRIPT
    );
    let mut result: Option<FitResult> = None;
    let mut last_error: Option<String> = None;
    let finished = vm::ssh_script(ssh_port, user, &script, |line| {
        if let Some(target) = line.strip_prefix("ANYOS_FIT_OK ") {
            let target = target.trim();
            result = Some(FitResult {
                applied: true,
                supported: true,
                width: w,
                height: h,
                message: format!("Desktop fitted to {target}"),
            });
        } else if let Some(target) = line.strip_prefix("ANYOS_FIT_SAME ") {
            let target = target.trim();
            result = Some(FitResult {
                applied: false,
                supported: true,
                width: w,
                height: h,
                message: format!("Desktop already {target}"),
            });
        } else if let Some(reason) = line.strip_prefix("ANYOS_FIT_UNSUPPORTED ") {
            result = Some(FitResult {
                applied: false,
                supported: false,
                width: w,
                height: h,
                message: reason.trim().to_string(),
            });
        } else if let Some(reason) = line.strip_prefix("ANYOS_FIT_FAILED ") {
            result = Some(FitResult {
                applied: false,
                supported: false,
                width: w,
                height: h,
                message: reason.trim().to_string(),
            });
        } else if !line.trim().is_empty() {
            last_error = Some(line.trim().to_string());
        }
    });
    if let Some(r) = result {
        return r;
    }
    FitResult {
        applied: false,
        supported: false,
        width: w,
        height: h,
        message: last_error.unwrap_or_else(|| {
            if finished {
                "The desktop did not answer the resize request.".into()
            } else {
                "The machine did not answer the resize request.".into()
            }
        }),
    }
}

/// Fit the guest desktop's resolution to the requested size (CSS pixels of the
/// display area). Never fails the UI: unsupported guests get a plain report.
#[tauri::command]
pub async fn fit_guest_display(id: String, width: u32, height: u32) -> Result<FitResult, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !vm::record_alive(&rec) || !vm::ssh_ready(rec.ssh_port) {
        return Ok(FitResult {
            applied: false,
            supported: false,
            width,
            height,
            message: "The machine is not ready yet".into(),
        });
    }
    let port = rec.ssh_port;
    let user = rec.user();
    let perf_mode = store::normalized_perf_mode(&rec.perf_mode).to_string();
    tauri::async_runtime::spawn_blocking(move || run_fit(port, &user, width, height, &perf_mode))
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_mode_keeps_shape_and_caps_pixels() {
        assert_eq!(fit_mode(1280, 800), (1280, 800));
        assert_eq!(fit_mode(1203, 797), (1200, 792));
        assert_eq!(fit_mode(400, 300), (800, 600));
        let (w, h) = fit_mode(3840, 2160);
        assert!(w * h <= 2560 * 1440);
        assert!((w as f64 / h as f64 - 16.0 / 9.0).abs() < 0.02);
    }

    #[test]
    fn low_performance_mode_caps_the_desktop_at_1280x800() {
        let (w, h) = fit_mode_for("low", 1920, 1080);
        // Same pixel budget as 1280x800 but the window's 16:9 shape is kept.
        assert!(w * h <= 1280 * 800, "{w}x{h}");
        assert!(w <= 1360 && h <= 800, "{w}x{h}");
        assert!((w as f64 / h as f64 - 16.0 / 9.0).abs() < 0.05);
        assert_eq!(fit_mode_for("low", 1024, 640), (1024, 640));
        assert_eq!(fit_mode_for("balanced", 1700, 1000), fit_mode(1700, 1000));
        assert_eq!(fit_mode_for("high", 1920, 1080), (1920, 1080));
    }

    #[test]
    fn fit_script_targets_requested_mode_safely() {
        assert!(FIT_SCRIPT.contains("xrandr --newmode"));
        assert!(FIT_SCRIPT.contains("xrandr --addmode"));
        assert!(FIT_SCRIPT.contains("xrandr --output \"$OUT\" --mode \"$MODE_NAME\""));
        assert!(FIT_SCRIPT.contains("ANYOS_FIT_OK"));
        let modeline = cvt_modeline(1200, 800);
        assert!(modeline.ends_with("-hsync +vsync"));
        assert!(modeline.contains(" 1200 "));
        assert_eq!(modeline.split_whitespace().count(), 11);
        let script = format!("set -- {} {} '{}'\n{}", 1200, 800, modeline, FIT_SCRIPT);
        assert!(script.starts_with("set -- 1200 800 '"));
        assert!(FIT_SCRIPT.contains("\"$3\""));
    }
}
