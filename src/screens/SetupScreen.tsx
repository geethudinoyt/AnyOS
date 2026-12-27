import { useEffect } from "react";
import {
  AlertTriangle,
  Check,
  CheckCircle2,
  Download,
  HardDrive,
  Loader2,
  Play,
  RefreshCw,
  ShieldCheck,
  WifiOff,
} from "lucide-react";
import { useStore } from "../lib/store";
import { api } from "../lib/api";
import { WinControls } from "../components/WinControls";
import type { SetupEvent } from "../types";

function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return "0 MB";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let i = 0;
  while (value >= 1024 && i < units.length - 1) {
    value /= 1024;
    i++;
  }
  return i === 0 ? `${bytes} B` : `${value.toFixed(value >= 100 ? 0 : 1)} ${units[i]}`;
}

function formatSpeed(bytesPerSecond: number): string {
  if (!bytesPerSecond || bytesPerSecond <= 0) return "";
  return `${formatBytes(bytesPerSecond)}/s`;
}

function phaseLabel(ev: SetupEvent | null, bootstrapReady: boolean, error: string | null): string {
  if (error) return "Needs attention";
  if (bootstrapReady) return "Ready";
  if (!ev) return "Starting setup";
  switch (ev.phase) {
    case "checking":
      return "Checking your PC";
    case "downloading":
      return "Downloading";
    case "waiting":
      return "Waiting for the internet";
    case "verifying":
      return "Checking the download";
    case "installing":
      return "Installing";
    case "installed":
      return "Step complete";
    case "ready":
      return "Ready";
    default:
      return "Getting ready";
  }
}

export function SetupScreen() {
  const bootstrap = useStore((s) => s.bootstrap);
  const qemu = useStore((s) => s.qemu);
  const event = useStore((s) => s.setupEvent);
  const running = useStore((s) => s.setupRunning);
  const error = useStore((s) => s.setupError);
  const vmId = useStore((s) => s.setupVmId);
  const runBootstrap = useStore((s) => s.runBootstrap);
  const dismissSetup = useStore((s) => s.dismissSetup);
  const startVm = useStore((s) => s.startVm);
  const toast = useStore((s) => s.toast);
  const busy = useStore((s) => s.busy);

  const ready = Boolean(
    bootstrap?.ready && qemu?.found && qemu?.qemu_img && !error && event?.phase !== "error",
  );
  const visibleError = error ?? (!bootstrap ? "Could not read the setup state. Press Retry to try again." : null);

  // Start automatically. If setup was already running from an earlier window,
  // the backend ignores the duplicate call.
  useEffect(() => {
    if (!ready && !visibleError) void runBootstrap();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    if (!ready && !visibleError && !running) {
      const t = window.setTimeout(() => void runBootstrap(), 800);
      return () => window.clearTimeout(t);
    }
  }, [ready, visibleError, running, runBootstrap]);

  const openLinux = async () => {
    try {
      let id = vmId;
      if (!id) {
        id = await api.createWorkbenchVm();
        await useStore.getState().refreshVms();
      }
      dismissSetup();
      await startVm(id);
    } catch (e) {
      toast(String(e), "error");
    }
  };

  const phase = phaseLabel(event, ready, visibleError);
  const waiting = event?.phase === "waiting" && !visibleError;
  const overallTotal = event?.overall_total ?? bootstrap?.total_download_bytes ?? 0;
  const overallDone = event?.overall_downloaded ?? 0;
  const pct =
    ready
      ? 100
      : event?.phase === "downloading" || event?.phase === "verifying" || event?.phase === "installing"
        ? Math.min(99, overallTotal > 0 ? (overallDone / overallTotal) * 100 : 0)
        : 0;
  const components = bootstrap?.components ?? [];
  const speed = event?.speed_bps ? formatSpeed(event.speed_bps) : "";

  const title = visibleError
    ? "Setup needs a small fix"
    : ready
      ? "Your Linux PC is ready"
      : waiting
        ? event?.title || "Waiting for the internet connection"
        : event?.title || "Getting AnyOS ready";

  const message = visibleError
    ? visibleError
    : ready
      ? "Everything is installed and checked. Open your Linux desktop — no downloads, no terminal, no setup steps."
      : waiting
        ? event?.message || "AnyOS will continue automatically as soon as you are back online."
        : event?.message || "AnyOS is checking your PC and preparing the download.";

  return (
    <div className="setup-screen">
      <div className="setup-topbar" data-tauri-drag-region>
        <div className="brand" data-tauri-drag-region>
          <span className="brand-mark">A</span>
          <span>AnyOS</span>
          <span className="setup-top-tag">Setup</span>
        </div>
        <WinControls />
      </div>

      <div className="setup-body">
        <div className="setup-intro">
          <div className="setup-eyebrow">
            {ready ? <CheckCircle2 size={14} /> : <Download size={14} />}
            {ready ? "ALL SET" : "FIRST-TIME SETUP"}
          </div>
          <h1>
            {ready ? (
              <>
                Your Linux PC is
                <br />
                ready to use.
              </>
            ) : (
              <>
                Getting AnyOS
                <br />
                ready for you.
              </>
            )}
          </h1>
          <p className="setup-lead">
            {ready
              ? "AnyOS downloaded and verified everything for you. Your first Linux machine is waiting."
              : "AnyOS downloads the pieces it needs, checks every byte, and sets up your first Linux desktop. You do not need to install or find anything yourself."}
          </p>

          <div className="setup-points">
            <div className={`setup-point ${ready ? "done" : ""}`}>
              <span className="setup-point-icon">{ready ? <Check size={13} /> : <Download size={13} />}</span>
              <div>
                <b>One automatic download</b>
                <span>If the connection drops, setup waits and resumes on its own.</span>
              </div>
            </div>
            <div className={`setup-point ${ready ? "done" : ""}`}>
              <span className="setup-point-icon"><ShieldCheck size={13} /></span>
              <div>
                <b>Every file verified</b>
                <span>SHA-256 checks catch damaged or tampered downloads before they are used.</span>
              </div>
            </div>
            <div className={`setup-point ${ready ? "done" : ""}`}>
              <span className="setup-point-icon"><HardDrive size={13} /></span>
              <div>
                <b>Nothing installed system-wide</b>
                <span>Everything lives in your AnyOS data folder. No admin prompt, no registry changes.</span>
              </div>
            </div>
          </div>
        </div>

        <div className={`setup-card ${visibleError ? "error" : waiting ? "waiting" : ready ? "ready" : ""}`}>
          <div className="setup-status-row">
            <span className="setup-status-pill">
              {visibleError ? (
                <AlertTriangle size={13} />
              ) : ready ? (
                <CheckCircle2 size={13} />
              ) : waiting ? (
                <WifiOff size={13} />
              ) : (
                <Loader2 size={13} className="spin" />
              )}
              {phase}
            </span>
            {!ready && !visibleError && overallTotal > 0 && (
              <span className="setup-size-total">Total download {formatBytes(overallTotal)}</span>
            )}
            {ready && bootstrap?.version && <span className="setup-size-total">AnyOS {bootstrap.version}</span>}
          </div>

          <div className="setup-main-status" role="status" aria-live="polite">
            <div className="setup-title">
              {title}
              {!ready && !visibleError && !waiting && <span className="setup-dots" aria-hidden="true" />}
            </div>
            <div className="setup-message">{message}</div>
          </div>

          {!ready && !visibleError && (
            <>
              <div
                className="setup-progress"
                role="progressbar"
                aria-label="Setup progress"
                aria-valuemin={0}
                aria-valuemax={100}
                aria-valuenow={Math.round(pct)}
              >
                <div
                  className={`setup-progress-fill ${waiting ? "waiting" : ""}`}
                  style={{ width: `${waiting ? 100 : Math.max(pct, pct > 0 ? 3 : 0)}%` }}
                />
              </div>
              <div className="setup-progress-meta">
                <span>
                  {event?.phase === "downloading" && event.total > 0
                    ? `${formatBytes(event.downloaded)} of ${formatBytes(event.total)}`
                    : waiting
                      ? "Will continue automatically"
                      : overallDone > 0
                        ? `${formatBytes(overallDone)} of ${formatBytes(overallTotal)}`
                        : "Preparing…"}
                </span>
                <span className="setup-speed">
                  {pct > 0 && !waiting ? `${Math.round(pct)}%` : ""}
                  {speed && !waiting ? ` · ${speed}` : ""}
                </span>
              </div>
            </>
          )}

          {ready && (
            <div className="setup-ready-box">
              <div className="setup-ready-ring"><Check size={26} strokeWidth={2.4} /></div>
              <div>
                <b>Workbench is installed</b>
                <span>
                  Debian 13 desktop with a curated toolset, developer tools, documentation and shared folders.
                </span>
              </div>
            </div>
          )}

          <div className="setup-components">
            {components.length === 0 && !visibleError && (
              <div className="setup-component">
                <span className="setup-component-icon"><Loader2 size={13} className="spin" /></span>
                <div className="setup-component-text">
                  <b>Setup information</b>
                  <span>Loading what needs to be installed…</span>
                </div>
              </div>
            )}
            {components.map((c) => {
              const active = event?.component === c.id && !c.installed && !ready;
              const done = c.installed || ready;
              const shownSize = c.size_bytes + (c.extract_bytes || 0);
              return (
                <div key={c.id} className={`setup-component ${done ? "done" : active ? "active" : ""}`}>
                  <span className="setup-component-icon">
                    {done ? (
                      <Check size={13} />
                    ) : active ? (
                      <Loader2 size={13} className="spin" />
                    ) : (
                      <Download size={13} />
                    )}
                  </span>
                  <div className="setup-component-text">
                    <b>{c.name}</b>
                    <span>{c.description || "Required for your first Linux machine"}</span>
                  </div>
                  <span className="setup-component-size">{shownSize > 0 ? formatBytes(shownSize) : ""}</span>
                </div>
              );
            })}
          </div>

          {visibleError && (
            <div className="setup-actions">
              <button className="btn primary" onClick={() => void runBootstrap()} disabled={running}>
                {running ? <Loader2 size={14} className="spin" /> : <RefreshCw size={14} />}
                {running ? "Retrying…" : "Retry setup"}
              </button>
            </div>
          )}

          {waiting && (
            <div className="setup-note">
              <WifiOff size={13} /> Keep AnyOS open or come back later — the download resumes from where it stopped.
            </div>
          )}

          {ready && (
            <div className="setup-actions">
              <button className="btn primary setup-open" onClick={() => void openLinux()} disabled={Boolean(vmId && busy[vmId])}>
                {vmId && busy[vmId] ? <Loader2 size={16} className="spin" /> : <Play size={16} />}
                {vmId && busy[vmId] ? "Starting Linux…" : "Open my Linux PC"}
              </button>
              <button className="btn ghost" onClick={dismissSetup}>
                Go to library
              </button>
            </div>
          )}

          {bootstrap?.data_dir && (
            <div className="setup-foot">
              <span>Stored in</span>
              <code title={bootstrap.data_dir}>{bootstrap.data_dir}</code>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
