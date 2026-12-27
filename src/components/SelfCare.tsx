import { useCallback, useEffect, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Download,
  Loader2,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  Wrench,
  XCircle,
} from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import type { DoctorCheck, DoctorReport, UpdateCheck } from "../types";

function formatBytes(bytes: number): string {
  if (!bytes) return "0 MB";
  const units = ["B", "KB", "MB", "GB"];
  let value = bytes;
  let i = 0;
  while (value >= 1024 && i < units.length - 1) {
    value /= 1024;
    i++;
  }
  return `${value.toFixed(value >= 100 || i === 0 ? 0 : 1)} ${units[i]}`;
}

function StatusIcon({ status }: { status: DoctorCheck["status"] }) {
  if (status === "ok") return <CheckCircle2 size={15} />;
  if (status === "warning") return <AlertTriangle size={15} />;
  return <XCircle size={15} />;
}

export function SelfCare() {
  const toast = useStore((s) => s.toast);
  const setupEvent = useStore((s) => s.setupEvent);
  const refreshQemu = useStore((s) => s.refreshQemu);
  const refreshBootstrap = useStore((s) => s.refreshBootstrap);
  const refreshVms = useStore((s) => s.refreshVms);

  const [report, setReport] = useState<DoctorReport | null>(null);
  const [checking, setChecking] = useState(false);
  const [repairing, setRepairing] = useState(false);

  const [update, setUpdate] = useState<UpdateCheck | null>(null);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [installingUpdate, setInstallingUpdate] = useState(false);

  const refreshRuntime = useCallback(async () => {
    await Promise.all([refreshQemu(), refreshBootstrap(), refreshVms()]);
  }, [refreshQemu, refreshBootstrap, refreshVms]);

  const runCheck = useCallback(async () => {
    setChecking(true);
    try {
      setReport(await api.doctorCheck());
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setChecking(false);
    }
  }, [toast]);

  const runUpdateCheck = useCallback(
    async (quiet = false) => {
      setCheckingUpdate(true);
      try {
        const result = await api.bootstrapCheckUpdates();
        setUpdate(result);
        setUpdateError(null);
      } catch (e) {
        setUpdateError(String(e));
        if (!quiet) toast(String(e), "info");
      } finally {
        setCheckingUpdate(false);
      }
    },
    [toast],
  );

  useEffect(() => {
    void runCheck();
    void runUpdateCheck(true);
  }, [runCheck, runUpdateCheck]);

  const repair = async () => {
    setRepairing(true);
    try {
      const fresh = await api.doctorRepair();
      setReport(fresh);
      await refreshRuntime();
      toast(
        fresh.healthy ? "AnyOS repaired itself — everything checks out" : "Repair finished; see the remaining notes",
        fresh.healthy ? "success" : "info",
      );
    } catch (e) {
      toast(String(e), "error");
      await runCheck();
    } finally {
      setRepairing(false);
    }
  };

  const installUpdate = async () => {
    if (!update?.available) return;
    setInstallingUpdate(true);
    try {
      const result = await api.bootstrapInstallUpdate();
      setUpdate(result);
      setUpdateError(null);
      await refreshRuntime();
      await runCheck();
      toast("Content update installed and verified", "success");
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setInstallingUpdate(false);
    }
  };

  const errors = report?.checks.filter((c) => c.status === "error").length ?? 0;
  const warnings = report?.checks.filter((c) => c.status === "warning").length ?? 0;
  const liveLine =
    installingUpdate && setupEvent && setupEvent.phase !== "updated"
      ? `${setupEvent.title}: ${setupEvent.message}`
      : null;

  return (
    <>
      <div className="section-label">
        <ShieldCheck size={13} /> Self-check &amp; improvement
      </div>
      <div className="card care-card">
        <div className="care-head">
          <div className="care-headline">
            <div
              className={`care-score ${report && report.healthy ? "good" : report?.repairable ? "warn" : ""}`}
              role="status"
              aria-label={report ? `Self-check score ${report.score} out of 100` : "Running self-check"}
            >
              {checking && !report ? <Loader2 size={18} className="spin" /> : (report?.score ?? "—")}
              {!(checking && !report) && <span>/100</span>}
            </div>
            <div>
              <div className="care-title">
                {!report
                  ? "Checking AnyOS…"
                  : errors === 0 && warnings === 0
                    ? "Everything checks out"
                    : errors > 0
                      ? `${errors} problem${errors === 1 ? "" : "s"} found`
                      : "Running with notes"}
              </div>
              <div className="care-sub">
                AnyOS checks its own engine, Workbench content, storage and helper tools. What it can
                fix safely, it repairs itself; everything else is explained in plain words.
              </div>
            </div>
            <div className="care-head-actions">
              <button className="btn sm" onClick={() => void runCheck()} disabled={checking || repairing}>
                {checking ? <Loader2 size={13} className="spin" /> : <RefreshCw size={13} />}
                {checking ? "Checking…" : "Run self-check"}
              </button>
              {report?.repairable && (
                <button className="btn sm primary" onClick={() => void repair()} disabled={repairing}>
                  {repairing ? <Loader2 size={13} className="spin" /> : <Wrench size={13} />}
                  {repairing ? "Repairing…" : "Repair automatically"}
                </button>
              )}
            </div>
          </div>
        </div>

        {report && (
          <div className="care-checks">
            {report.checks.map((c) => (
              <div key={c.id} className={`care-check ${c.status}`}>
                <span className="care-check-icon">
                  <StatusIcon status={c.status} />
                </span>
                <div className="care-check-text">
                  <b>{c.title}</b>
                  <span>{c.detail}</span>
                </div>
              </div>
            ))}
          </div>
        )}

        <div className="care-update">
          <div className="care-update-head">
            <div className="care-update-mark">
              <Sparkles size={15} />
            </div>
            <div style={{ flex: 1, minWidth: 0 }}>
              <div className="care-update-title">Engine &amp; Workbench content updates</div>
              <div className="care-update-sub" aria-live="polite">
                {installingUpdate && liveLine
                  ? liveLine
                  : update?.available
                    ? `Content ${update.remote_version} is available (you have ${update.current_version || "an older build"}).`
                    : update
                      ? `You are on the latest content (${update.remote_version}).`
                      : "Checks the published manifest for a newer engine or Workbench image."}
              </div>
            </div>
            <div className="care-update-actions">
              {update?.available ? (
                <button className="btn sm primary" onClick={() => void installUpdate()} disabled={installingUpdate}>
                  {installingUpdate ? <Loader2 size={13} className="spin" /> : <Download size={13} />}
                  {installingUpdate ? "Updating…" : `Install update · ${formatBytes(update.total_download_bytes)}`}
                </button>
              ) : (
                <button
                  className="btn sm"
                  onClick={() => void runUpdateCheck(false)}
                  disabled={checkingUpdate || installingUpdate}
                >
                  {checkingUpdate ? <Loader2 size={13} className="spin" /> : <RefreshCw size={13} />}
                  {checkingUpdate ? "Checking…" : "Check content"}
                </button>
              )}
            </div>
          </div>

          {update?.available && update.components.length > 0 && (
            <div className="care-update-list">
              {update.components.map((c) => (
                <div key={c.id} className="care-update-row">
                  <span className="badge">{c.action}</span>
                  <b>{c.name}</b>
                  <span>
                    {c.current_version} → {c.new_version}
                  </span>
                  <span className="care-update-size">{formatBytes(c.size_bytes)}</span>
                </div>
              ))}
            </div>
          )}

          {updateError && !update?.available && (
            <div className="care-update-note">
              Update check unavailable right now. This is normal before the first published content
              release or while offline. {updateError.length > 180 ? `${updateError.slice(0, 180)}…` : updateError}
            </div>
          )}
          <div className="care-update-note">
            Checks never download anything. Content updates are downloaded only when you press{" "}
            <b>Install update</b>, verified byte-for-byte, and installed while no Linux machine is
            running. Existing machines keep their current Workbench base, so updates never break them.
          </div>
        </div>
      </div>
    </>
  );
}
