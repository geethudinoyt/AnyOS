import { useCallback, useEffect, useState } from "react";
import {
  Archive,
  Camera,
  FolderOpen,
  History,
  Loader2,
  RefreshCw,
} from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import type { MaintenanceStatus, Settings as AppSettings } from "../types";

function fmtBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  let v = bytes;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v.toFixed(v >= 100 || i === 0 ? 0 : 1)} ${units[i]}`;
}

function fmtWhen(value: string | null): string {
  if (!value) return "never";
  const d = new Date(value);
  return Number.isNaN(d.getTime()) ? value : d.toLocaleString();
}

/**
 * Scheduled restore points (#54), scheduled project/config backups (#138)
 * and automatic guest screenshot export (#68). The minute fields are part of
 * the main Settings form, so Save changes keeps them; the status card and
 * "Run now" buttons talk to the scheduler directly.
 */
export function ScheduleCard({
  form,
  set,
}: {
  form: AppSettings;
  set: <K extends keyof AppSettings>(key: K, value: AppSettings[K]) => void;
}) {
  const toast = useStore((s) => s.toast);
  const [status, setStatus] = useState<MaintenanceStatus | null>(null);
  const [shotsDir, setShotsDir] = useState("");
  const [busy, setBusy] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      const [s, dir] = await Promise.all([api.maintenanceStatus(), api.screenshotsFolder()]);
      setStatus(s);
      setShotsDir(dir);
    } catch {
      /* app still starting */
    }
  }, []);

  useEffect(() => {
    void load();
    const timer = window.setInterval(() => void load(), 10000);
    return () => window.clearInterval(timer);
  }, [load]);

  const snapshotNow = async () => {
    if (busy) return;
    setBusy("snapshot");
    try {
      const msg = await api.runScheduledSnapshotNow();
      toast(msg, "success");
      await load();
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const backupNow = async () => {
    if (busy) return;
    setBusy("backup");
    try {
      const out = await api.runScheduledBackupNow();
      toast(`${out.message} Saved in ${out.path}`, "success");
      await load();
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const openFolder = async (path: string) => {
    if (!path) return;
    try {
      await api.openTarget(path);
    } catch (e) {
      toast(String(e), "error");
    }
  };

  const num = (raw: string, fallback: number) => {
    const n = Number(raw);
    return Number.isFinite(n) ? Math.max(0, Math.round(n)) : fallback;
  };

  return (
    <div className="card settings-card" data-schedule-card>
      <div className="settings-row">
        <div className="settings-label">
          <div className="k">
            <History size={13} style={{ verticalAlign: -2, marginRight: 5 }} />
            Automatic restore points
          </div>
          <div className="s">
            Saves a restore point labelled <code>scheduled</code> on every stopped machine every N
            minutes. Running machines are skipped (restore points are disk snapshots taken while
            stopped) and are caught up after they stop. 0 turns this off. Use 1 to try it now.
          </div>
        </div>
        <div className="settings-control" style={{ gap: 8 }}>
          <input
            className="input"
            type="number"
            min={0}
            max={10080}
            style={{ width: 96 }}
            aria-label="Automatic restore points every N minutes"
            value={form.snapshot_schedule_minutes}
            onChange={(e) => set("snapshot_schedule_minutes", num(e.target.value, 0))}
          />
          <span style={{ fontSize: 12, color: "var(--text-3)" }}>minutes</span>
          <button className="btn sm" onClick={() => void snapshotNow()} disabled={!!busy}>
            {busy === "snapshot" ? <Loader2 size={12} className="spin" /> : <History size={12} />}
            Run now
          </button>
        </div>
      </div>
      <div className="settings-row">
        <div className="settings-label">
          <div className="k">
            <Archive size={13} style={{ verticalAlign: -2, marginRight: 5 }} />
            Scheduled project &amp; config backups
          </div>
          <div className="s">
            Every N minutes, writes a zip with the sanitized machine configuration and shared-folder
            project files into <code>AnyOS\Backups\scheduled</code> (no passwords, tokens or keys;
            heavy folders such as <code>.git</code>, <code>node_modules</code> and <code>target</code>{" "}
            are skipped). 0 turns this off.
          </div>
        </div>
        <div className="settings-control" style={{ gap: 8, flexWrap: "wrap" }}>
          <input
            className="input"
            type="number"
            min={0}
            max={10080}
            style={{ width: 96 }}
            aria-label="Scheduled project and config backups every N minutes"
            value={form.backup_schedule_minutes}
            onChange={(e) => set("backup_schedule_minutes", num(e.target.value, 0))}
          />
          <span style={{ fontSize: 12, color: "var(--text-3)" }}>minutes, keep</span>
          <input
            className="input"
            type="number"
            min={1}
            max={100}
            style={{ width: 70 }}
            aria-label="Number of scheduled backups to keep"
            value={form.backup_keep}
            onChange={(e) => set("backup_keep", Math.max(1, num(e.target.value, 5)))}
          />
          <button className="btn sm" onClick={() => void backupNow()} disabled={!!busy}>
            {busy === "backup" ? <Loader2 size={12} className="spin" /> : <Archive size={12} />}
            Back up now
          </button>
        </div>
      </div>
      <div className="settings-row">
        <div className="settings-label">
          <div className="k">
            <Camera size={13} style={{ verticalAlign: -2, marginRight: 5 }} />
            Auto-export guest screenshots
          </div>
          <div className="s">
            New screenshots saved in Linux <code>~/Pictures</code> are copied to{" "}
            <code>~/AnyOS/Screenshots</code> and then into Windows <code>Pictures\AnyOS</code>{" "}
            automatically.
          </div>
        </div>
        <div className="settings-control" style={{ gap: 8 }}>
          <button className="btn sm" onClick={() => void openFolder(shotsDir)} disabled={!shotsDir}>
            <FolderOpen size={12} /> Open folder
          </button>
          <input
            className="settings-check"
            type="checkbox"
            aria-label="Auto-export guest screenshots to Pictures AnyOS"
            checked={form.screenshots_auto_export}
            onChange={(e) => set("screenshots_auto_export", e.target.checked)}
          />
        </div>
      </div>
      <div className="settings-note" style={{ paddingTop: 0, display: "grid", gap: 4 }}>
        <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <b>Scheduler status</b>
          <button className="btn sm ghost" onClick={() => void load()} aria-label="Refresh scheduler status">
            <RefreshCw size={12} />
          </button>
        </div>
        <div>
          Restore points: {fmtWhen(status?.last_snapshot_at ?? null)} -{" "}
          {status?.last_snapshot_note || "no scheduled run yet"}
        </div>
        <div>
          Backups: {fmtWhen(status?.last_backup_at ?? null)} -{" "}
          {status?.last_backup_note || "no scheduled run yet"}
        </div>
        <div>
          {status?.scheduled_backup_count ?? 0} scheduled backup
          {(status?.scheduled_backup_count ?? 0) === 1 ? "" : "s"} (
          {fmtBytes(status?.scheduled_backup_bytes ?? 0)}) in{" "}
          <code>{status?.backup_dir || "AnyOS\\Backups\\scheduled"}</code>
        </div>
        <div>
          Screenshots folder: <code>{shotsDir || "Pictures\\AnyOS"}</code>
        </div>
      </div>
    </div>
  );
}
