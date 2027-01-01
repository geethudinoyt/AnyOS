import { useCallback, useEffect, useMemo, useState } from "react";
import { AlertTriangle, HardDrive, Loader2, Trash2, X } from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import { useEscapeKey } from "../lib/useEscape";
import type { CleanupReport, DownloadPreflight } from "../types";

function formatBytes(bytes: number): string {
  if (!bytes) return "0 MB";
  if (bytes >= 1024 ** 3) return `${(bytes / 1024 ** 3).toFixed(2)} GB`;
  if (bytes >= 1024 ** 2) return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${bytes} B`;
}

/**
 * Storage alert shown before a distro download starts (item #107). It lists
 * what is taking space, selects the safe cleanup candidates, and lets the
 * person free them with one click and continue straight into the download.
 */
export function DownloadSpaceModal({
  distroName,
  sizeBytes,
  initial,
  onCancel,
  onProceed,
  onChanged,
}: {
  distroName: string;
  sizeBytes: number;
  initial: DownloadPreflight;
  onCancel: () => void;
  onProceed: () => void;
  onChanged?: () => void;
}) {
  const toast = useStore((s) => s.toast);
  const [preflight, setPreflight] = useState(initial);
  const [cleanup, setCleanup] = useState<CleanupReport | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [scanning, setScanning] = useState(true);
  const [freeing, setFreeing] = useState(false);
  const [lastResult, setLastResult] = useState<string | null>(null);

  const scan = useCallback(async () => {
    setScanning(true);
    try {
      const report = await api.cleanupScan();
      setCleanup(report);
      setSelected(new Set(report.items.map((item) => item.id)));
    } catch (e) {
      toast(String(e), "error");
      setCleanup(null);
    } finally {
      setScanning(false);
    }
  }, [toast]);

  useEffect(() => {
    void scan();
  }, [scan]);

  useEscapeKey(onCancel, !freeing);

  const selectedBytes = useMemo(() => {
    if (!cleanup) return 0;
    return cleanup.items
      .filter((item) => selected.has(item.id))
      .reduce((sum, item) => sum + item.bytes, 0);
  }, [cleanup, selected]);

  const toggle = (id: string) => {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const freeAndContinue = async () => {
    if (!cleanup || selected.size === 0) return;
    setFreeing(true);
    try {
      const result = await api.cleanupDelete([...selected]);
      const fresh = await api.downloadPreflight(sizeBytes);
      setPreflight(fresh);
      onChanged?.();
      if (result.errors.length > 0) {
        toast(result.errors[0], "error");
      }
      if (fresh.enough) {
        toast(`Freed ${formatBytes(result.freed_bytes)} - enough room for ${distroName}`, "success");
        onProceed();
        return;
      }
      setLastResult(
        `Freed ${formatBytes(result.freed_bytes)}, but ${distroName} still needs about ` +
          `${formatBytes(Math.max(0, fresh.required_bytes - fresh.free_bytes))} more. ` +
          "Choose more items below or free space on this drive.",
      );
      await scan();
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setFreeing(false);
    }
  };

  const pctFree = Math.min(
    100,
    preflight.required_bytes > 0 ? (preflight.free_bytes / preflight.required_bytes) * 100 : 100,
  );

  return (
    <div
      className="overlay"
      style={{ zIndex: 870 }}
      onMouseDown={(e) => e.target === e.currentTarget && !freeing && onCancel()}
    >
      <div
        className="modal fade-in"
        role="dialog"
        aria-modal="true"
        aria-label="Not enough disk space"
        style={{ maxWidth: 660 }}
      >
        <div className="modal-head">
          <div style={{ display: "flex", alignItems: "flex-start", justifyContent: "space-between", gap: 12 }}>
            <div style={{ display: "flex", gap: 12, alignItems: "flex-start" }}>
              <div
                style={{
                  width: 38,
                  height: 38,
                  borderRadius: 11,
                  display: "grid",
                  placeItems: "center",
                  background: "rgba(251, 191, 36, 0.14)",
                  color: "var(--amber)",
                  flex: "none",
                }}
              >
                <AlertTriangle size={18} />
              </div>
              <div>
                <div className="coach-kicker">Storage check</div>
                <div className="modal-title">Not enough free space for {distroName}</div>
                <div className="modal-sub">
                  Nothing has been downloaded yet. Free up a little room and the download can start.
                </div>
              </div>
            </div>
            <button
              type="button"
              className="btn sm ghost"
              onClick={onCancel}
              disabled={freeing}
              aria-label="Close storage alert"
            >
              <X size={14} />
            </button>
          </div>
        </div>

        <div className="modal-body">
          <div
            style={{
              border: "1px solid var(--border)",
              background: "var(--surface)",
              borderRadius: 11,
              padding: "12px 14px",
            }}
          >
            <div style={{ fontSize: 13, color: "var(--text)", lineHeight: 1.5 }}>{preflight.message}</div>
            <div className="progress" style={{ marginTop: 10 }} aria-label="Free space versus needed space">
              <div style={{ width: `${pctFree}%` }} />
            </div>
            <div
              style={{
                display: "flex",
                justifyContent: "space-between",
                gap: 10,
                flexWrap: "wrap",
                fontSize: 11.5,
                color: "var(--text-3)",
                marginTop: 6,
              }}
            >
              <span>Free now: {formatBytes(preflight.free_bytes)}</span>
              <span>Needed: {formatBytes(preflight.required_bytes)} (download + 1 GB kept free)</span>
            </div>
            {preflight.simulated && (
              <div style={{ fontSize: 11, color: "var(--amber)", marginTop: 6 }}>
                Test mode: free space is simulated for this debug build.
              </div>
            )}
          </div>

          {lastResult && (
            <div role="status" style={{ marginTop: 10, fontSize: 12.5, color: "var(--amber)", lineHeight: 1.5 }}>
              {lastResult}
            </div>
          )}

          <div style={{ marginTop: 16 }}>
            <div style={{ display: "flex", alignItems: "center", gap: 8, marginBottom: 8 }}>
              <HardDrive size={14} />
              <b style={{ fontSize: 13 }}>One-click cleanup</b>
              {scanning && <Loader2 size={13} className="spin" />}
              <span style={{ marginLeft: "auto", fontSize: 12, color: "var(--text-3)" }}>
                Selected: {formatBytes(selectedBytes)}
              </span>
            </div>

            {!scanning && cleanup && cleanup.items.length === 0 && (
              <div className="care-update-note" style={{ paddingBottom: 0 }}>
                Nothing can be freed automatically right now. Free some space on this drive (for
                example in Windows Disk Cleanup or by moving files to another drive) and try again.
              </div>
            )}

            {cleanup && cleanup.items.length > 0 && (
              <div className="cleanup-list" style={{ maxHeight: 230, overflow: "auto" }}>
                {cleanup.items.map((item) => (
                  <label className="cleanup-row" key={item.id}>
                    <input
                      type="checkbox"
                      checked={selected.has(item.id)}
                      onChange={() => toggle(item.id)}
                      disabled={freeing}
                      aria-label={`Clean up ${item.label}`}
                    />
                    <span className="cleanup-copy">
                      <b>{item.label}</b>
                      <span>{item.detail}</span>
                    </span>
                    <span className="cleanup-size">{formatBytes(item.bytes)}</span>
                  </label>
                ))}
              </div>
            )}
          </div>

          <div className="care-update-note" style={{ marginTop: 12, paddingBottom: 0 }}>
            Only items listed here are removed, and only after you press the button below. Images
            used by a machine or the Workbench base are never offered.
          </div>
        </div>

        <div className="modal-foot">
          <button type="button" className="btn ghost" onClick={onCancel} disabled={freeing}>
            Cancel
          </button>
          <button
            type="button"
            className="btn primary"
            onClick={() => void freeAndContinue()}
            disabled={freeing || scanning || selected.size === 0}
          >
            {freeing ? <Loader2 size={14} className="spin" /> : <Trash2 size={14} />}
            {freeing
              ? "Freeing space…"
              : selected.size === 0
                ? "Select items to free"
                : `Free ${formatBytes(selectedBytes)} & continue`}
          </button>
        </div>
      </div>
    </div>
  );
}
