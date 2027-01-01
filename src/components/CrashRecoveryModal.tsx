import { useEffect, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Copy,
  FileText,
  HardDrive,
  Loader2,
  RefreshCw,
  X,
} from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import { useEscapeKey } from "../lib/useEscape";
import type { CrashReport, Vm } from "../types";

/**
 * Crash recovery (item #100). When the emulator process of a machine exits
 * without a normal stop, its record still carries the old pid. AnyOS keeps the
 * disk in place, shows this report, and offers one-click restart + display
 * reopen together with the emulator and console logs.
 */
export function CrashRecoveryModal({
  vm,
  onClose,
}: {
  vm: Vm;
  onClose: () => void;
}) {
  const toast = useStore((s) => s.toast);
  const refreshVms = useStore((s) => s.refreshVms);
  const startVm = useStore((s) => s.startVm);
  const [report, setReport] = useState<CrashReport | null>(null);
  const [loading, setLoading] = useState(true);
  const [showLogs, setShowLogs] = useState(false);
  const [restarting, setRestarting] = useState(false);
  const [dismissing, setDismissing] = useState(false);
  const [copied, setCopied] = useState(false);
  // Escape dismisses the crash report through the same audited path as the
  // Dismiss button (a report is never hidden without clearing the stale pid).
  useEscapeKey(() => void dismiss(), !restarting && !dismissing);

  useEffect(() => {
    let alive = true;
    setLoading(true);
    api
      .crashReport(vm.id)
      .then((r) => {
        if (alive) setReport(r);
      })
      .catch((e) => {
        if (alive) toast(`Could not read the crash logs: ${e}`, "error");
      })
      .finally(() => {
        if (alive) setLoading(false);
      });
    return () => {
      alive = false;
    };
  }, [vm.id, toast]);

  const restart = async () => {
    setRestarting(true);
    await startVm(vm.id);
    const fresh = useStore.getState().vms.find((v) => v.id === vm.id);
    if (fresh?.running) {
      toast(`${vm.name} is running again - the display has been reopened`, "success");
      onClose();
    } else {
      setRestarting(false);
    }
  };

  const dismiss = async () => {
    setDismissing(true);
    try {
      await api.dismissCrash(vm.id);
      await refreshVms();
      onClose();
    } catch (e) {
      toast(String(e), "error");
      setDismissing(false);
    }
  };

  const copyLogs = async () => {
    if (!report) return;
    const text = [
      `AnyOS crash report: ${report.name} (${report.distro_name})`,
      report.summary,
      "",
      `Emulator log (${report.start_log_path}):`,
      report.start_log_tail || "(empty)",
      "",
      `Console log (${report.console_log_path}):`,
      report.console_log_tail || "(empty)",
    ].join("\n");
    try {
      await api.clipboardWriteText(text);
      setCopied(true);
      setTimeout(() => setCopied(false), 2500);
    } catch (e) {
      toast(String(e), "error");
    }
  };

  const busy = restarting || dismissing;

  return (
    <div
      className="overlay"
      style={{ zIndex: 950 }}
      onMouseDown={(e) => e.target === e.currentTarget && !busy && void dismiss()}
    >
      <div
        className="modal fade-in"
        role="dialog"
        aria-modal="true"
        aria-label="Crash recovery"
        style={{ maxWidth: 680 }}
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
                <div className="coach-kicker">Crash recovery</div>
                <div className="modal-title">{vm.name} stopped unexpectedly</div>
                <div className="modal-sub">
                  AnyOS kept the machine and its disk. Restart it, read the logs, or dismiss this report.
                </div>
              </div>
            </div>
            <button
              type="button"
              className="btn sm ghost"
              onClick={() => void dismiss()}
              disabled={busy}
              aria-label="Close crash report"
              title="Dismiss crash report"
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
              fontSize: 12.5,
              lineHeight: 1.55,
              color: "var(--text-2)",
            }}
          >
            {loading ? (
              <span style={{ display: "inline-flex", alignItems: "center", gap: 8 }}>
                <Loader2 size={13} className="spin" /> Reading the emulator logs…
              </span>
            ) : (
              report?.summary || "The emulator process exited without a normal stop."
            )}
          </div>

          {report && (
            <div style={{ display: "flex", gap: 8, flexWrap: "wrap", marginTop: 12 }}>
              <span className={`status-pill ${report.disk_present ? "running" : ""}`}>
                {report.disk_present ? <CheckCircle2 size={12} /> : <AlertTriangle size={12} />}
                {report.disk_present ? "Disk intact" : "Disk file missing"}
              </span>
              <span className="status-pill">
                <HardDrive size={12} /> Emulator PID {report.emulator_pid || "unknown"} exited
              </span>
              <span className="status-pill">Linux machine kept</span>
            </div>
          )}

          <div style={{ display: "flex", gap: 8, flexWrap: "wrap", marginTop: 16 }}>
            <button
              type="button"
              className="btn primary"
              onClick={() => void restart()}
              disabled={busy || loading}
            >
              {restarting ? <Loader2 size={14} className="spin" /> : <RefreshCw size={14} />}
              {restarting ? "Restarting & reopening display…" : "Restart & reopen display"}
            </button>
            <button
              type="button"
              className="btn"
              onClick={() => setShowLogs((v) => !v)}
              aria-expanded={showLogs}
              disabled={busy}
            >
              <FileText size={14} /> {showLogs ? "Hide logs" : "Show logs"}
            </button>
            <button
              type="button"
              className="btn ghost"
              onClick={() => void dismiss()}
              disabled={busy}
            >
              {dismissing ? <Loader2 size={14} className="spin" /> : <X size={14} />}
              Dismiss
            </button>
          </div>

          {showLogs && (
            <div style={{ marginTop: 16 }} aria-label="Crash logs">
              {loading && !report ? (
                <div className="care-update-note">
                  <Loader2 size={13} className="spin" /> Loading logs…
                </div>
              ) : (
                <>
                  <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                    <b style={{ fontSize: 12.5 }}>Emulator errors and console</b>
                    <button type="button" className="btn sm ghost" onClick={() => void copyLogs()}>
                      {copied ? <CheckCircle2 size={12} /> : <Copy size={12} />}
                      {copied ? "Copied" : "Copy logs"}
                    </button>
                  </div>
                  <div style={{ fontSize: 11, color: "var(--text-3)", marginTop: 2, wordBreak: "break-all" }}>
                    {report?.start_log_path}
                  </div>
                  <pre
                    aria-label="Emulator log"
                    style={{
                      margin: "6px 0 12px",
                      padding: 10,
                      borderRadius: 9,
                      border: "1px solid var(--border)",
                      background: "var(--bg)",
                      color: "var(--text-2)",
                      fontSize: 11,
                      lineHeight: 1.45,
                      maxHeight: 150,
                      overflow: "auto",
                      whiteSpace: "pre-wrap",
                    }}
                  >
                    {report?.start_log_tail || "(the emulator log is empty)"}
                  </pre>
                  <div style={{ fontSize: 11, color: "var(--text-3)", wordBreak: "break-all" }}>
                    {report?.console_log_path}
                  </div>
                  <pre
                    aria-label="Console log"
                    style={{
                      margin: "6px 0 0",
                      padding: 10,
                      borderRadius: 9,
                      border: "1px solid var(--border)",
                      background: "var(--bg)",
                      color: "var(--text-2)",
                      fontSize: 11,
                      lineHeight: 1.45,
                      maxHeight: 140,
                      overflow: "auto",
                      whiteSpace: "pre-wrap",
                    }}
                  >
                    {report?.console_log_tail || "(the console log is empty)"}
                  </pre>
                </>
              )}
            </div>
          )}

          <div className="care-update-note" style={{ marginTop: 14, paddingBottom: 0 }}>
            Restarting boots the same disk again and opens the desktop automatically. If it keeps
            stopping, copy the logs into a problem report from Settings.
          </div>
        </div>
      </div>
    </div>
  );
}
