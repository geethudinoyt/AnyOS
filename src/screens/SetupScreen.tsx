import { useEffect, useRef, useState } from "react";
import {
  AlertTriangle,
  Check,
  CheckCircle2,
  Download,
  HardDrive,
  Loader2,
  RefreshCw,
  ShieldCheck,
  WifiOff,
} from "lucide-react";
import { useStore } from "../lib/store";
import { WinControls } from "../components/WinControls";
import { DidYouKnow } from "../components/DidYouKnow";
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

function phaseLabel(ev: SetupEvent | null, ready: boolean, error: string | null): string {
  if (error) return "Needs attention";
  if (ready) return "Ready";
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

/**
 * First-run setup is deliberately tiny: install the portable engine, verify
 * it, then open the Library. Choosing (and downloading) a Linux happens in
 * the Library, so nothing large is fetched before the person picks it.
 */
export function SetupScreen() {
  const bootstrap = useStore((s) => s.bootstrap);
  const qemu = useStore((s) => s.qemu);
  const event = useStore((s) => s.setupEvent);
  const running = useStore((s) => s.setupRunning);
  const error = useStore((s) => s.setupError);
  const runEngineSetup = useStore((s) => s.runEngineSetup);
  const installWorkbench = useStore((s) => s.installWorkbench);
  const dismissSetup = useStore((s) => s.dismissSetup);
  const [enteringLibrary, setEnteringLibrary] = useState(false);
  const started = useRef(false);

  const engineReady = Boolean(qemu?.found && qemu?.qemu_img);
  const compatible =
    typeof bootstrap?.engine_installed === "boolean" && typeof bootstrap?.workbench_installed === "boolean";
  const ready = Boolean(bootstrap?.ready && engineReady && !error);
  const needsWorkbench = Boolean(
    bootstrap?.engine_installed &&
      bootstrap.setup_mode === "workbench" &&
      !bootstrap.workbench_installed,
  );
  const manifestError = !bootstrap?.engine_installed && bootstrap?.message ? bootstrap.message : null;
  const engineNotDetected =
    !engineReady && bootstrap?.engine_installed && bootstrap?.ready
      ? "The engine files are installed but could not be detected. Press Retry, or restart AnyOS."
      : null;
  const visibleError =
    error ??
    manifestError ??
    engineNotDetected ??
    (!bootstrap
      ? "Could not read the setup state. Press Retry to try again."
      : null) ??
    (!compatible && bootstrap && !ready
      ? "The setup state is from an older backend. Restart AnyOS and try again."
      : null);
  const workbenchFlow = needsWorkbench || bootstrap?.setup_mode === "workbench";

  const begin = async () => {
    const st = useStore.getState();
    if (st.setupRunning) return;
    const current = st.bootstrap;
    if (!current) {
      await st.refreshBootstrap();
      return;
    }
    if (current.ready) {
      await Promise.all([st.refreshQemu(), st.refreshBootstrap()]);
      return;
    }
    try {
      if (!current.engine_installed) {
        await st.runEngineSetup();
      } else if (current.setup_mode === "workbench" && !current.workbench_installed) {
        await st.installWorkbench();
      } else {
        const fresh = await st.refreshBootstrap();
        if (fresh && !fresh.ready) {
          useStore.setState({
            setupError:
              fresh.message ??
              "Setup could not tell what is missing. Press Retry, or restart AnyOS if this keeps happening.",
          });
        }
      }
    } catch {
      /* setupError already explains the problem and offers Retry */
    }
  };

  // Start automatically once the backend state is known. No Workbench or
  // distro download starts here; only the small engine is installed.
  useEffect(() => {
    if (ready || visibleError || !bootstrap || started.current) return;
    started.current = true;
    void begin();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [bootstrap, ready, visibleError]);

  // When setup finishes, go straight to the Library where the Linux picker
  // lives. A short ready flash makes the hand-off feel intentional.
  useEffect(() => {
    if (!ready) {
      setEnteringLibrary(false);
      return;
    }
    setEnteringLibrary(true);
    const timer = window.setTimeout(() => dismissSetup(), 900);
    return () => window.clearTimeout(timer);
  }, [ready, dismissSetup]);

  const waiting = event?.phase === "waiting" && !visibleError;
  const overallTotal = event?.overall_total ?? bootstrap?.total_download_bytes ?? 0;
  const overallDone = event?.overall_downloaded ?? 0;
  const pct = ready
    ? 100
    : event?.phase === "downloading" || event?.phase === "verifying" || event?.phase === "installing"
      ? Math.min(99, overallTotal > 0 ? (overallDone / overallTotal) * 100 : 0)
      : 0;
  const components = (bootstrap?.components ?? []).filter(
    (c) => c.id !== "workbench" || workbenchFlow || (c.installed && bootstrap?.setup_mode === "workbench"),
  );
  const speed = event?.speed_bps ? formatSpeed(event.speed_bps) : "";
  const phase = phaseLabel(event, ready, visibleError);

  const title = visibleError
    ? "Setup needs a small fix"
    : ready
      ? "Your Library is ready"
      : waiting
        ? event?.title || "Waiting for the internet connection"
        : event?.title || "Getting AnyOS ready";

  const message = visibleError
    ? visibleError
    : ready
      ? "The AnyOS engine is installed and verified. Opening your Library - choose the Linux you want there, and only that download will run."
      : waiting
        ? event?.message || "AnyOS will continue automatically as soon as you are back online."
        : event?.message ||
          "AnyOS is checking your PC and installing only the small engine. Nothing large is downloaded until you choose a Linux in the Library.";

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
                Opening your
                <br />
                Library.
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
              ? "Your engine is ready. Next stop is the Library, where you pick the Linux you want to run."
              : "AnyOS installs only its small engine first. Then the Library opens so you can choose the Linux you want - nothing big is downloaded until you pick one."}
          </p>

          <div className="setup-points">
            <div className={`setup-point ${ready ? "done" : ""}`}>
              <span className="setup-point-icon">{ready ? <Check size={13} /> : <Download size={13} />}</span>
              <div>
                <b>Only the small engine now</b>
                <span>About 84 MB. Distros and Workbench wait in the Library and download only if you choose them.</span>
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
              {!ready && !waiting && !visibleError && <span className="setup-dots" aria-hidden="true" />}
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
                        : "Preparing..."}
                </span>
                <span className="setup-speed">
                  {pct > 0 && !waiting ? `${Math.round(pct)}%` : ""}
                  {speed && !waiting ? `  ${speed}` : ""}
                </span>
              </div>
            </>
          )}

          {(ready || (!ready && !visibleError)) && (
            <div style={{ marginTop: 14 }}>
              <DidYouKnow seed={ready ? 9 : Math.round(pct) + 2} />
            </div>
          )}

          {ready && (
            <div className="setup-ready-box">
              <div className="setup-ready-ring"><Check size={26} strokeWidth={2.4} /></div>
              <div>
                <b>AnyOS Engine is ready</b>
                <span>
                  {enteringLibrary
                    ? "Opening the Library. You will choose your Linux there."
                    : "The engine is installed and verified."}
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
                  <span>Loading what needs to be installed...</span>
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
                    <span>{c.description || "Required for AnyOS"}</span>
                  </div>
                  <span className="setup-component-size">{shownSize > 0 ? formatBytes(shownSize) : ""}</span>
                </div>
              );
            })}
          </div>

          {visibleError && (
            <div className="setup-actions">
              <button className="btn primary" onClick={() => void begin()} disabled={running}>
                {running ? <Loader2 size={14} className="spin" /> : <RefreshCw size={14} />}
                {running ? "Retrying..." : "Retry setup"}
              </button>
            </div>
          )}

          {waiting && (
            <div className="setup-note">
              <WifiOff size={13} /> Keep AnyOS open or come back later - the download resumes from where it stopped.
            </div>
          )}

          {ready && (
            <div className="setup-actions">
              <button className="btn primary setup-open" onClick={dismissSetup}>
                Open Library now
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
