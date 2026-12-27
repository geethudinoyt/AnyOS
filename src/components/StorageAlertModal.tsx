import { useEffect, useState } from "react";
import { AlertTriangle, HardDrive, Loader2, Plus, X } from "lucide-react";
import { useStore } from "../lib/store";

function fmtGb(gb: number): string {
  if (!Number.isFinite(gb) || gb <= 0) return "0 GB";
  if (gb >= 100) return `${gb.toFixed(0)} GB`;
  return `${gb.toFixed(gb < 10 ? 1 : 0)} GB`;
}

/**
 * Persistent low-storage notification for a running machine. The background
 * watcher emits it with the current task name and the extension it recommends;
 * the person approves the extension (or snoozes the alert) right here.
 */
export function StorageAlertModal() {
  const alert = useStore((s) => s.storageAlerts[0]);
  const extendStorage = useStore((s) => s.extendStorage);
  const snooze = useStore((s) => s.snoozeStorageAlert);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    setBusy(false);
  }, [alert?.vm_id, alert?.extra_gb]);

  if (!alert) return null;

  const totalGb = alert.total_mb / 1024;
  const freeGb = alert.free_mb / 1024;
  const hostFreeGb = alert.host_free_mb / 1024;
  const hostNeedGb = alert.host_free_needed_mb / 1024;
  const taskGb = alert.task_disk_mb != null ? alert.task_disk_mb / 1024 : null;
  const canExtend = alert.extra_gb > 0 && alert.host_can_extend;

  const approve = async () => {
    if (busy || !canExtend) return;
    setBusy(true);
    const result = await extendStorage(alert.vm_id, alert.extra_gb);
    if (!result) setBusy(false);
  };

  const notNow = () => {
    if (busy) return;
    void snooze(alert.vm_id, 15);
  };

  return (
    <div
      className="overlay"
      style={{ zIndex: 700 }}
      onMouseDown={(e) => e.target === e.currentTarget && notNow()}
    >
      <div
        className="modal fade-in"
        role="dialog"
        aria-modal="true"
        aria-labelledby="storage-alert-title"
        aria-describedby="storage-alert-desc"
        style={{ maxWidth: 570, borderColor: alert.critical ? "rgba(248,113,113,0.45)" : "rgba(251,191,36,0.4)" }}
      >
        <div className="modal-head">
          <div style={{ display: "flex", alignItems: "flex-start", gap: 13 }}>
            <div
              style={{
                width: 42,
                height: 42,
                borderRadius: 12,
                flex: "none",
                display: "grid",
                placeItems: "center",
                color: alert.critical ? "var(--red)" : "var(--amber)",
                background: alert.critical ? "rgba(248,113,113,0.12)" : "rgba(251,191,36,0.12)",
                border: `1px solid ${alert.critical ? "rgba(248,113,113,0.3)" : "rgba(251,191,36,0.28)"}`,
              }}
            >
              <AlertTriangle size={20} />
            </div>
            <div style={{ flex: 1, minWidth: 0 }}>
              <div className="modal-title" id="storage-alert-title">
                {alert.critical
                  ? `${alert.vm_name} is almost out of storage`
                  : `${alert.vm_name} is running low on storage`}
              </div>
              <div className="modal-sub" id="storage-alert-desc">
                {alert.task_label ? (
                  <>
                    <b style={{ color: "var(--text)" }}>&ldquo;{alert.task_label}&rdquo;</b> needs
                    more room
                    {taskGb != null ? ` (about ${fmtGb(taskGb)} inside Linux)` : ""}.
                  </>
                ) : (
                  <>
                    A running task or download in this machine needs more room.
                  </>
                )}{" "}
                Only <b style={{ color: "var(--text)" }}>{fmtGb(freeGb)}</b> is free inside Linux.
              </div>
            </div>
            <button
              className="btn sm ghost"
              onClick={notNow}
              aria-label="Dismiss storage alert for now"
              disabled={busy}
            >
              <X size={14} />
            </button>
          </div>
        </div>

        <div className="modal-body">
          <div
            style={{
              display: "grid",
              gridTemplateColumns: "1fr 1fr",
              gap: 10,
              padding: 12,
              borderRadius: 12,
              border: "1px solid var(--border)",
              background: "var(--surface)",
            }}
          >
            <div>
              <div style={{ fontSize: 11, color: "var(--text-3)", marginBottom: 3 }}>Free inside Linux</div>
              <div style={{ fontSize: 13.5, fontWeight: 600 }}>
                {fmtGb(freeGb)} <span style={{ color: "var(--text-3)", fontWeight: 400 }}>of {fmtGb(totalGb)}</span>
              </div>
            </div>
            <div>
              <div style={{ fontSize: 11, color: "var(--text-3)", marginBottom: 3 }}>Free on this PC</div>
              <div style={{ fontSize: 13.5, fontWeight: 600 }}>
                {fmtGb(hostFreeGb)} <span style={{ color: "var(--text-3)", fontWeight: 400 }}>on the machine drive</span>
              </div>
            </div>
            <div>
              <div style={{ fontSize: 11, color: "var(--text-3)", marginBottom: 3 }}>Disk now</div>
              <div style={{ fontSize: 13.5, fontWeight: 600 }}>{alert.disk_gb} GB</div>
            </div>
            <div>
              <div style={{ fontSize: 11, color: "var(--text-3)", marginBottom: 3 }}>Suggested extension</div>
              <div style={{ fontSize: 13.5, fontWeight: 600 }}>
                {alert.extra_gb > 0
                  ? `+${alert.extra_gb} GB → ${alert.new_disk_gb} GB`
                  : "Maximum size reached"}
              </div>
            </div>
          </div>

          <div style={{ marginTop: 14, fontSize: 12.5, lineHeight: 1.6, color: "var(--text-2)" }}>
            {alert.extra_gb === 0 ? (
              <>
                This machine has reached the 512 GB virtual disk limit. Free up space inside Linux
                (for example, remove large downloads or caches) and try again.
              </>
            ) : alert.host_can_extend ? (
              <>
                Extend the virtual disk by <b style={{ color: "var(--text)" }}>{alert.extra_gb} GB</b>{" "}
                (from {alert.disk_gb} GB to {alert.new_disk_gb} GB)? Linux grows its partition and
                filesystem while running, so this task can continue without a reboot. About{" "}
                {fmtGb(alert.extra_gb)} of free space is kept on this PC as headroom.
              </>
            ) : (
              <>
                <b style={{ color: "var(--amber)" }}>Not enough space on this PC right now.</b> The
                drive holding Linux machines has {fmtGb(hostFreeGb)} free, but extending by{" "}
                {alert.extra_gb} GB needs about {fmtGb(hostNeedGb)} free (4 GB is kept free for
                Windows). Free up space on this PC, then approve the extension or use Tune on the
                machine card.
              </>
            )}
          </div>

          <div className="settings-note" style={{ paddingBottom: 0, marginTop: 10 }}>
            Keep working and AnyOS will ask again in 15 minutes if you choose Not now. You can
            also change storage any time with the Tune button on the machine card, or turn on
            automatic extension in Settings.
          </div>
        </div>

        <div className="modal-foot">
          <button className="btn ghost" onClick={notNow} disabled={busy}>
            Not now
          </button>
          {canExtend && (
            <button className="btn primary" onClick={() => void approve()} disabled={busy} autoFocus>
              {busy ? <Loader2 size={14} className="spin" /> : <Plus size={14} />}
              {busy ? "Extending storage…" : `Extend by ${alert.extra_gb} GB`}
              {!busy && <HardDrive size={13} style={{ opacity: 0.7 }} />}
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
