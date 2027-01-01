import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  AlertTriangle,
  CheckCircle2,
  Download,
  Loader2,
  RefreshCw,
  RotateCcw,
  ShieldCheck,
  Sparkles,
  Wrench,
  X,
  XCircle,
} from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import { SelfTestPanel } from "./SelfTestPanel";
import type { DoctorCheck, DoctorReport, RollbackInfo, SetupEvent, UpdateCheck } from "../types";

/** Recompute the summary fields after one check row was re-run or fixed. */
function summarize(checks: DoctorCheck[], ranAt: string): DoctorReport {
  const ok = checks.filter((c) => c.status === "ok").length;
  return {
    ran_at: ranAt,
    score: checks.length ? Math.round((ok / checks.length) * 100) : 0,
    healthy: checks.every((c) => c.status !== "error"),
    repairable: checks.some((c) => c.repairable && c.status !== "ok"),
    checks,
  };
}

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
  const refreshQemu = useStore((s) => s.refreshQemu);
  const refreshBootstrap = useStore((s) => s.refreshBootstrap);
  const refreshVms = useStore((s) => s.refreshVms);
  const vms = useStore((s) => s.vms);

  const [report, setReport] = useState<DoctorReport | null>(null);
  const [checking, setChecking] = useState(false);
  const [repairing, setRepairing] = useState(false);
  const [fixingId, setFixingId] = useState<string | null>(null);
  const [rerunningId, setRerunningId] = useState<string | null>(null);
  const [selectedVm, setSelectedVm] = useState<string>("");

  const [update, setUpdate] = useState<UpdateCheck | null>(null);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [installingUpdate, setInstallingUpdate] = useState(false);
  const [rollbackInfo, setRollbackInfo] = useState<RollbackInfo | null>(null);
  const [showProgress, setShowProgress] = useState(false);
  const [progressEvent, setProgressEvent] = useState<SetupEvent | null>(null);
  const [rollingBack, setRollingBack] = useState(false);
  const [confirmRollback, setConfirmRollback] = useState(false);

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

  const refreshRollbackInfo = useCallback(async () => {
    try {
      setRollbackInfo(await api.bootstrapRollbackInfo());
    } catch {
      setRollbackInfo(null);
    }
  }, []);

  useEffect(() => {
    void runCheck();
    void runUpdateCheck(true);
    void refreshRollbackInfo();
  }, [runCheck, runUpdateCheck, refreshRollbackInfo]);

  // Setup/content-update events are also kept in the global store, but the
  // progress dialog needs an event that starts fresh with this dialog so an
  // old "updated" message from an earlier setup never flashes up.
  useEffect(() => {
    if (!showProgress) return;
    let alive = true;
    let unlisten: (() => void) | null = null;
    listen<SetupEvent>("anyos://setup", (e) => {
      if (alive) setProgressEvent(e.payload);
    }).then((fn) => {
      if (alive) unlisten = fn;
      else fn();
    });
    return () => {
      alive = false;
      if (unlisten) unlisten();
    };
  }, [showProgress]);

  // Pick a sensible machine for the self-test once the machine list is known.
  useEffect(() => {
    setSelectedVm((prev) => {
      if (prev && vms.some((v) => v.id === prev)) return prev;
      return (
        (vms.find((v) => v.source_kind === "workbench" && !v.builder) ??
          vms.find((v) => !v.builder) ??
          vms[0])?.id ?? ""
      );
    });
  }, [vms]);

  const replaceCheck = (fresh: DoctorCheck) => {
    setReport((prev) =>
      prev
        ? summarize(
            prev.checks.map((c) => (c.id === fresh.id ? fresh : c)),
            prev.ran_at,
          )
        : prev,
    );
  };

  // Re-run one check (item 98) without rescanning everything else.
  const rerunOne = async (id: string) => {
    setRerunningId(id);
    try {
      replaceCheck(await api.doctorCheckOne(id));
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setRerunningId(null);
    }
  };

  // Fix one check (items 98/105) through its safe, audit-logged repair path.
  const fixOne = async (id: string) => {
    setFixingId(id);
    try {
      const fresh = await api.doctorFix(id);
      replaceCheck(fresh);
      toast(
        fresh.status === "ok" ? `Fixed: ${fresh.title}` : `${fresh.title}: ${fresh.detail}`,
        fresh.status === "ok" ? "success" : "info",
      );
      await refreshRuntime();
    } catch (e) {
      toast(String(e), "error");
      await runCheck();
    } finally {
      setFixingId(null);
    }
  };

  const testVm = vms.find((v) => v.id === selectedVm) ?? null;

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
    setProgressEvent(null);
    setShowProgress(true);
    try {
      const result = await api.bootstrapInstallUpdate();
      setUpdate(result);
      setUpdateError(null);
      await refreshRuntime();
      await runCheck();
      await refreshRollbackInfo();
      toast("Content update installed and verified", "success");
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setInstallingUpdate(false);
      setShowProgress(false);
    }
  };

  const rollbackContent = async () => {
    setConfirmRollback(false);
    setRollingBack(true);
    setProgressEvent(null);
    setShowProgress(true);
    try {
      const result = await api.bootstrapRollbackContent();
      setUpdate(null);
      setUpdateError(null);
      await refreshRuntime();
      await runCheck();
      await refreshRollbackInfo();
      await runUpdateCheck(true);
      toast(result.message, "success");
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setRollingBack(false);
      setShowProgress(false);
    }
  };

  const errors = report?.checks.filter((c) => c.status === "error").length ?? 0;
  const warnings = report?.checks.filter((c) => c.status === "warning").length ?? 0;
  const setupPhase = progressEvent?.phase;
  const progressPct = progressEvent
    ? setupPhase === "installed" || setupPhase === "updated"
      ? 100
      : progressEvent.overall_total > 0
        ? Math.min(100, (progressEvent.overall_downloaded / progressEvent.overall_total) * 100)
        : setupPhase === "downloading" && progressEvent.total > 0
          ? Math.min(100, (progressEvent.downloaded / progressEvent.total) * 100)
          : 0
    : rollingBack
      ? 50
      : 0;
  const rollbackParts = rollbackInfo
    ? [
        rollbackInfo.engine_available
          ? `Engine${rollbackInfo.engine_version ? ` ${rollbackInfo.engine_version}` : ""}`
          : null,
        rollbackInfo.workbench_available
          ? `Workbench${rollbackInfo.workbench_version ? ` ${rollbackInfo.workbench_version}` : ""}`
          : null,
      ].filter(Boolean)
    : [];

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
                <div className="care-check-actions">
                  {c.repairable && c.status !== "ok" && (
                    <button
                      className="btn sm"
                      onClick={() => void fixOne(c.id)}
                      disabled={fixingId !== null || rerunningId !== null}
                      title={`Fix ${c.title}`}
                      aria-label={`Fix ${c.title}`}
                    >
                      {fixingId === c.id ? (
                        <Loader2 size={12} className="spin" />
                      ) : (
                        <Wrench size={12} />
                      )}
                      {fixingId === c.id ? "Fixing…" : "Fix"}
                    </button>
                  )}
                  <button
                    className="btn sm ghost"
                    onClick={() => void rerunOne(c.id)}
                    disabled={fixingId !== null || rerunningId !== null}
                    title={`Re-run ${c.title}`}
                    aria-label={`Re-run ${c.title}`}
                  >
                    {rerunningId === c.id ? (
                      <Loader2 size={12} className="spin" />
                    ) : (
                      <RefreshCw size={12} />
                    )}
                  </button>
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
                {rollingBack
                  ? "Rolling back to the previous content..."
                  : installingUpdate
                    ? "Updating Engine & Workbench..."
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

          {rollbackInfo?.available && !installingUpdate && !rollingBack && (
            <div className="care-update-list" aria-label="Previous content available">
              <div className="care-update-row">
                <span className="badge">previous</span>
                <b>Roll back last content update</b>
                <span>{rollbackParts.join(" + ")}</span>
                <button
                  type="button"
                  className="btn sm"
                  onClick={() => setConfirmRollback(true)}
                  disabled={installingUpdate || rollingBack}
                  aria-label="Roll back last content update"
                >
                  <RotateCcw size={12} /> Roll back
                </button>
              </div>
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

      <div className="card care-selftest-card">
        <div className="care-selftest-head">
          <div>
            <div className="care-update-title">End-to-end self-test &amp; repairs</div>
            <div className="care-update-sub">
              Tests the engine, Workbench, shares, network and agent together, and repairs one
              component at a time when something is wrong.
            </div>
          </div>
          {vms.length > 1 && (
            <select
              className="input section-select"
              aria-label="Machine to test"
              value={selectedVm}
              onChange={(e) => setSelectedVm(e.target.value)}
            >
              {vms.filter((v) => !v.builder).map((v) => (
                <option key={v.id} value={v.id}>
                  {v.name}
                  {v.running ? " (running)" : " (stopped)"}
                </option>
              ))}
            </select>
          )}
        </div>
        {testVm ? (
          <SelfTestPanel
            key={testVm.id}
            vmId={testVm.id}
            vmName={testVm.name}
            running={testVm.running}
            onChanged={() => void refreshRuntime()}
          />
        ) : (
          <div className="care-update-note">
            No machine exists yet — finish setup or create one, then run the self-test here.
          </div>
        )}
      </div>

      {confirmRollback && rollbackInfo?.available && (
        <div
          className="overlay"
          style={{ zIndex: 880 }}
          onMouseDown={(e) => e.target === e.currentTarget && setConfirmRollback(false)}
        >
          <div
            className="modal fade-in"
            role="dialog"
            aria-modal="true"
            aria-label="Confirm content rollback"
            style={{ maxWidth: 540 }}
          >
            <div className="modal-head">
              <div style={{ display: "flex", alignItems: "flex-start", justifyContent: "space-between", gap: 12 }}>
                <div>
                  <div className="coach-kicker">Content rollback</div>
                  <div className="modal-title">Roll back the last content update?</div>
                </div>
                <button
                  type="button"
                  className="btn sm ghost"
                  onClick={() => setConfirmRollback(false)}
                  aria-label="Close rollback confirmation"
                >
                  <X size={14} />
                </button>
              </div>
            </div>
            <div className="modal-body" style={{ fontSize: 13, color: "var(--text-2)", lineHeight: 1.55 }}>
              <p style={{ marginTop: 0 }}>
                AnyOS will put the previous Engine and Workbench files back:
              </p>
              <ul style={{ margin: "8px 0 12px 18px", padding: 0 }}>
                <li>
                  <b>Engine:</b>{" "}
                  {rollbackInfo.engine_available
                    ? rollbackInfo.engine_version || "previous version"
                    : "not part of the last update"}
                </li>
                <li>
                  <b>Workbench:</b>{" "}
                  {rollbackInfo.workbench_available
                    ? rollbackInfo.workbench_version || "previous version"
                    : "not part of the last update"}
                </li>
              </ul>
              <p>
                New machines will use the older Workbench base again. Existing machines keep their
                own disk and backing image. Newer Workbench image files stay on disk so nothing
                that already references them is deleted.
              </p>
              <p style={{ color: "var(--amber)", marginBottom: 0 }}>
                Stop every Linux machine first. After rolling back, the update can be installed
                again from this page.
              </p>
            </div>
            <div className="modal-foot">
              <button type="button" className="btn ghost" onClick={() => setConfirmRollback(false)}>
                Cancel
              </button>
              <button type="button" className="btn danger" onClick={() => void rollbackContent()}>
                <RotateCcw size={14} /> Roll back now
              </button>
            </div>
          </div>
        </div>
      )}

      {showProgress && (
        <div className="overlay" style={{ zIndex: 900 }}>
          <div
            className="modal fade-in"
            role="dialog"
            aria-modal="true"
            aria-label="Content update progress"
            style={{ maxWidth: 560 }}
          >
            <div className="modal-head">
              <div>
                <div className="coach-kicker">{rollingBack ? "Content rollback" : "Content update"}</div>
                <div className="modal-title">
                  {rollingBack ? "Rolling back previous content" : "Updating Engine & Workbench"}
                </div>
              </div>
            </div>
            <div className="modal-body">
              <div style={{ display: "flex", gap: 10, alignItems: "center", marginBottom: 10 }}>
                <Loader2 size={16} className="spin" />
                <b>
                  {progressEvent?.title ||
                    (rollingBack ? "Restoring the previous content..." : "Starting the content update...")}
                </b>
              </div>
              <div style={{ fontSize: 12.5, color: "var(--text-2)", minHeight: 36, lineHeight: 1.5 }}>
                {progressEvent?.message ||
                  (rollingBack
                    ? "Putting the previous Engine and Workbench files back in place."
                    : "The update will download, verify and install without touching your disks.")}
              </div>
              <div
                className="progress"
                role="progressbar"
                aria-label="Content update progress"
                aria-valuemin={0}
                aria-valuemax={100}
                aria-valuenow={Math.round(progressPct)}
                style={{ marginTop: 14 }}
              >
                <div style={{ width: `${progressPct}%` }} />
              </div>
              <div
                style={{
                  display: "flex",
                  justifyContent: "space-between",
                  fontSize: 11.5,
                  color: "var(--text-3)",
                  marginTop: 6,
                }}
              >
                <span>
                  {progressEvent && progressEvent.overall_total > 0
                    ? `${formatBytes(progressEvent.overall_downloaded)} of ${formatBytes(progressEvent.overall_total)}`
                    : rollingBack
                      ? "Restoring files..."
                      : "Preparing..."}
                </span>
                <span>
                  {progressEvent?.speed_bps ? `${formatBytes(progressEvent.speed_bps)}/s · ` : ""}
                  {Math.round(progressPct)}%
                </span>
              </div>
              <div className="care-update-note" style={{ marginTop: 14, paddingBottom: 0 }}>
                Keep AnyOS open and all Linux machines stopped until this finishes. You can roll
                back the update afterwards from this page.
              </div>
            </div>
          </div>
        </div>
      )}
    </>
  );
}
