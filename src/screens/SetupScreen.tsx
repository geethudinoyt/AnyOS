import { useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  Check,
  CheckCircle2,
  Download,
  HardDrive,
  Loader2,
  MonitorSmartphone,
  Play,
  RefreshCw,
  ShieldCheck,
  WifiOff,
} from "lucide-react";
import { useStore } from "../lib/store";
import { api } from "../lib/api";
import { WinControls } from "../components/WinControls";
import { DistroOrb } from "../components/DistroOrb";
import type { Distro, HostCapacity, SetupEvent } from "../types";

type Preset = "light" | "balanced" | "performance";
type Stage = "idle" | "engine" | "image" | "creating";
type Picked = { kind: "workbench" } | { kind: "distro"; distro: Distro };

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

function distroSize(d: Distro): number {
  return Math.max(0, d.size_mb) * 1024 * 1024;
}

function phaseLabel(
  ev: SetupEvent | null,
  bootstrapReady: boolean,
  chosenStage: Stage,
  error: string | null,
  picker: boolean,
): string {
  if (error) return "Needs attention";
  if (bootstrapReady) return "Ready";
  if (picker) return "Choose your Linux";
  if (chosenStage === "image") return "Downloading your Linux";
  if (chosenStage === "creating") return "Creating your machine";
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
      return "Engine ready";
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
  const catalog = useStore((s) => s.catalog);
  const downloads = useStore((s) => s.downloads);
  const vms = useStore((s) => s.vms);
  const runBootstrap = useStore((s) => s.runBootstrap);
  const dismissSetup = useStore((s) => s.dismissSetup);
  const startVm = useStore((s) => s.startVm);
  const toast = useStore((s) => s.toast);
  const busy = useStore((s) => s.busy);

  const [picked, setPicked] = useState<Picked | null>(null);
  const [stage, setStage] = useState<Stage>("idle");
  const [localError, setLocalError] = useState<string | null>(null);
  const [preset, setPreset] = useState<Preset>("balanced");
  const [cap, setCap] = useState<HostCapacity | null>(null);
  const choicesRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    api.hostCapacity().then(setCap).catch(() => {});
  }, []);

  const choices = useMemo(() => {
    const featured = catalog.filter((d) => d.featured);
    const rest = catalog.filter((d) => !d.featured);
    return [...featured, ...rest];
  }, [catalog]);

  const components = bootstrap?.components ?? [];
  const engineComponent = components.find((c) => c.id === "engine");
  const workbenchComponent = components.find((c) => c.id === "workbench");
  const engineOk = Boolean(bootstrap?.engine_installed);
  const pickedDistro = picked?.kind === "distro" ? picked.distro : null;
  const download = pickedDistro ? downloads[pickedDistro.filename] : undefined;

  const bootstrapReady = Boolean(
    bootstrap?.ready && qemu?.found && qemu?.qemu_img && !error && !localError,
  );
  const setupMessage =
    !bootstrap?.ready && bootstrap?.message && bootstrap.setup_mode === "choose"
      ? bootstrap.message
      : null;
  const visibleError =
    error ?? localError ?? setupMessage ?? (!bootstrap ? "Could not read the setup state. Press Retry to try again." : null);
  const ready = bootstrapReady;
  const isDistro = pickedDistro !== null || bootstrap?.setup_mode === "distro";
  const distroLabel = pickedDistro
    ? `${pickedDistro.name} ${pickedDistro.version}`
    : bootstrap?.selected_distro_name ?? "Your Linux";

  // Machine-size preferences for a catalog distro. They never start a download
  // of their own; they only decide the RAM, vCPU and disk of the new machine.
  const resources = useMemo(() => {
    const hostCpus = Math.max(1, cap?.cpus || navigator.hardwareConcurrency || 8);
    const hostMem = cap?.memory_mb || 8192;
    const ceiling = Math.max(1024, Math.floor((hostMem * 0.6) / 512) * 512);
    return (d: Distro) => {
      const core = Math.max(2, hostCpus - 2);
      const lightRam = Math.min(ceiling, Math.max(2048, d.memory_mb));
      const balancedRam = Math.min(ceiling, Math.max(4096, d.memory_mb));
      const perfRam = Math.min(ceiling, Math.max(8192, d.memory_mb));
      if (preset === "light") {
        return {
          ram: lightRam,
          cpus: Math.min(2, hostCpus),
          disk: Math.min(128, Math.max(8, d.disk_gb)),
        };
      }
      if (preset === "performance") {
        return {
          ram: perfRam,
          cpus: Math.min(core, 8),
          disk: Math.min(128, Math.max(64, d.disk_gb)),
        };
      }
      return {
        ram: balancedRam,
        cpus: Math.min(core, 4),
        disk: Math.min(128, Math.max(40, d.disk_gb)),
      };
    };
  }, [cap, preset]);

  const engineBytes = engineOk ? 0 : engineComponent?.size_bytes || 88_000_000;
  const estimateBytes =
    picked?.kind === "workbench"
      ? engineBytes + (workbenchComponent?.size_bytes || 1_977_318_912)
      : pickedDistro
        ? engineBytes + distroSize(pickedDistro)
        : engineBytes;

  // No forced download here: the first run waits for the person to choose a
  // Linux. If Workbench was already being set up, the backend event listener
  // and the explicit picker action drive everything.
  const retry = async () => {
    setLocalError(null);
    useStore.setState({ setupError: null });
    if (picked) {
      await startPicked();
      return;
    }
    await useStore.getState().refreshBootstrap();
  };

  const openLinux = async () => {
    try {
      let id = vmId;
      if (!id) {
        id =
          vms.find((v) =>
            bootstrap?.setup_mode === "distro"
              ? v.source_kind !== "workbench"
              : v.source_kind === "workbench" && !v.builder,
          )?.id ?? null;
      }
      if (!id) {
        if (bootstrap?.setup_mode === "distro") {
          toast("No machine was found for your chosen distro. Open the Library to create or start one.", "error");
          return;
        }
        id = await api.createWorkbenchVm();
        await useStore.getState().refreshVms();
      }
      dismissSetup();
      await startVm(id);
    } catch (e) {
      toast(String(e), "error");
    }
  };

  const startPicked = async () => {
    if (!picked) return;
    setLocalError(null);
    useStore.setState({ setupError: null });

    if (picked.kind === "workbench") {
      setStage("engine");
      await runBootstrap();
      setStage("idle");
      return;
    }

    const d = picked.distro;
    setStage("engine");
    try {
      // Step 1: only the small engine, never the 1.8 GB Workbench image.
      if (!useStore.getState().bootstrap?.engine_installed) {
        await useStore.getState().runEngineSetup();
      }
      // Step 2: the chosen distro image, verified by its published hash.
      setStage("image");
      const imagePath = await useStore.getState().prepare(d);
      // Step 3: a small overlay machine with the chosen size preferences.
      setStage("creating");
      const res = resources(d);
      const isCloud = d.kind === "cloud";
      const label = `${d.name} ${d.version}`;
      const vm = await api.createVm({
        name: label,
        distro_id: d.id,
        distro_name: label,
        memory_mb: res.ram,
        cpus: res.cpus,
        disk_gb: res.disk,
        source_kind: d.kind,
        iso_path: isCloud ? null : imagePath,
        cloud_image: isCloud ? imagePath : null,
        profile: null,
      });
      await api.saveSetupChoice("distro", d.id, label);
      await useStore.getState().afterSetupReady(vm.id);
      setStage("idle");
    } catch (e) {
      setLocalError(String(e));
      setStage("idle");
    }
  };

  const activeStage = stage === "engine" || stage === "image" || stage === "creating" ? stage : "idle";
  const showPicker = !ready && !visibleError && activeStage === "idle";
  const isWorking = activeStage !== "idle";

  // When the list gets compact to make room for the size preferences, keep
  // the selected distro visible without scrolling the whole page.
  useEffect(() => {
    if (!showPicker) return;
    const box = choicesRef.current;
    const el = box?.querySelector<HTMLElement>('[aria-checked="true"]');
    if (!box || !el) return;
    const b = box.getBoundingClientRect();
    const r = el.getBoundingClientRect();
    if (r.top < b.top) box.scrollTop -= b.top - r.top;
    else if (r.bottom > b.bottom) box.scrollTop += r.bottom - b.bottom;
  }, [picked, showPicker]);

  // Progress for whichever path is running. Workbench uses the backend setup
  // events; a chosen distro uses the image-download event stream.
  let pct = 0;
  let detailLeft = "Preparing...";
  let detailRight = "";
  let overallTotal = 0;
  let overallDone = 0;
  let speed = "";
  let waiting = false;

  if (ready) {
    pct = 100;
  } else if (pickedDistro) {
    if (activeStage === "image") {
      const d = download;
      overallTotal = d?.total || distroSize(pickedDistro);
      overallDone = d?.downloaded || 0;
      pct = overallTotal > 0 ? Math.min(99, (overallDone / overallTotal) * 100) : 0;
      detailLeft =
        d && d.total > 0
          ? `${formatBytes(d.downloaded)} of ${formatBytes(d.total)}`
          : "Connecting to the download mirror...";
    } else if (activeStage === "creating") {
      overallTotal = distroSize(pickedDistro);
      overallDone = overallTotal;
      pct = 99;
      detailLeft = "Making the virtual disk and first-boot setup...";
    } else if (activeStage === "engine" && event) {
      overallTotal = event.total || engineComponent?.size_bytes || 0;
      overallDone = event.downloaded || 0;
      pct = overallTotal > 0 ? Math.min(99, (overallDone / overallTotal) * 100) : 0;
      detailLeft =
        event.total > 0 ? `${formatBytes(event.downloaded)} of ${formatBytes(event.total)}` : "Preparing...";
      speed = event.speed_bps ? formatSpeed(event.speed_bps) : "";
    } else {
      overallTotal = estimateBytes;
    }
  } else {
    overallTotal = event?.overall_total ?? bootstrap?.total_download_bytes ?? estimateBytes;
    overallDone = event?.overall_downloaded ?? 0;
    pct =
      event?.phase === "downloading" || event?.phase === "verifying" || event?.phase === "installing"
        ? Math.min(99, overallTotal > 0 ? (overallDone / overallTotal) * 100 : 0)
        : 0;
    waiting = event?.phase === "waiting" && !visibleError;
    detailLeft =
      event?.phase === "downloading" && event.total > 0
        ? `${formatBytes(event.downloaded)} of ${formatBytes(event.total)}`
        : waiting
          ? "Will continue automatically"
          : overallDone > 0
            ? `${formatBytes(overallDone)} of ${formatBytes(overallTotal)}`
            : "Preparing...";
    speed = event?.speed_bps ? formatSpeed(event.speed_bps) : "";
  }
  if (!ready && !waiting && speed) detailRight += `${Math.round(pct)}%  ${speed}`;
  else if (!ready && !waiting && pct > 0) detailRight += `${Math.round(pct)}%`;

  const phase = phaseLabel(event, ready, activeStage, visibleError, showPicker);

  const title = visibleError
    ? "Setup needs a small fix"
    : ready
      ? "Your Linux PC is ready"
      : activeStage === "image" && pickedDistro
        ? `Downloading ${pickedDistro.name} ${pickedDistro.version}...`
        : activeStage === "creating"
          ? "Creating your Linux machine..."
          : activeStage === "engine" && picked?.kind === "workbench"
            ? "Getting AnyOS ready for you..."
            : activeStage === "engine"
              ? "Installing the AnyOS engine..."
              : waiting
                ? event?.title || "Waiting for the internet connection"
                : "Choose the Linux you want";

  const message = visibleError
    ? visibleError
    : ready
      ? bootstrap?.setup_mode === "distro"
        ? "Your chosen Linux is installed and verified. Open it now - or add more distros later from the Library."
        : "Everything is installed and checked. Open your Linux desktop - no downloads, no terminal, no setup steps."
      : activeStage === "image" && pickedDistro
        ? "AnyOS is downloading only the distribution you chose. Every byte is checked before it is used."
        : activeStage === "creating"
          ? "Your image is ready. AnyOS is creating a copy-on-write disk and first-boot account for it."
          : activeStage === "engine" && picked?.kind === "distro"
            ? "First the small AnyOS engine, then only the Linux you picked."
            : waiting
              ? event?.message || "AnyOS will continue automatically as soon as you are back online."
              : event?.message || (activeStage === "engine"
                ? "AnyOS is checking your PC and preparing the download."
                : "Pick any distribution below. AnyOS downloads only the small engine and the Linux you choose - nothing else.");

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
            ) : showPicker ? (
              <>
                Choose the Linux
                <br />
                you want.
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
              ? "AnyOS downloaded and verified exactly what your Linux needs. Your first machine is waiting."
              : showPicker
                ? "Pick the distribution you want. AnyOS downloads only the small engine and the Linux you choose - no forced 1.8 GB Workbench download and no terminal required."
                : "AnyOS downloads only what your choice needs, checks every byte, and prepares your first Linux machine."}
          </p>

          <div className="setup-points">
            <div className={`setup-point ${ready ? "done" : ""}`}>
              <span className="setup-point-icon">{ready ? <Check size={13} /> : <Download size={13} />}</span>
              <div>
                <b>{showPicker ? "You choose the Linux" : "Only what you need"}</b>
                <span>
                  {showPicker
                    ? "Small cloud images start around 159 MB. Workbench stays optional."
                    : "Downloads resume on their own if the connection drops."}
                </span>
              </div>
            </div>
            <div className={`setup-point ${ready ? "done" : ""}`}>
              <span className="setup-point-icon"><ShieldCheck size={13} /></span>
              <div>
                <b>Every file verified</b>
                <span>SHA-256 / SHA-512 checks catch damaged or tampered downloads before they are used.</span>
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
              ) : isWorking ? (
                <Loader2 size={13} className="spin" />
              ) : (
                <MonitorSmartphone size={13} />
              )}
              {phase}
            </span>
            {showPicker && (
              <span className="setup-size-total">{choices.length + 1} options</span>
            )}
            {!showPicker && !ready && !visibleError && overallTotal > 0 && (
              <span className="setup-size-total">Total download {formatBytes(overallTotal)}</span>
            )}
            {ready && bootstrap?.version && <span className="setup-size-total">AnyOS {bootstrap.version}</span>}
          </div>

          <div className="setup-main-status" role="status" aria-live="polite">
            <div className="setup-title">
              {title}
              {isWorking && !waiting && !visibleError && <span className="setup-dots" aria-hidden="true" />}
            </div>
            <div className="setup-message">{message}</div>
          </div>

          {showPicker && (
            <>
              <div
                ref={choicesRef}
                className={`setup-choices ${picked?.kind === "distro" ? "compact" : ""}`}
                role="radiogroup"
                aria-label="Choose your Linux distribution"
              >
                <button
                  type="button"
                  role="radio"
                  aria-checked={picked?.kind === "workbench"}
                  className={`setup-choice ${picked?.kind === "workbench" ? "active" : ""}`}
                  onClick={() => {
                    setPicked({ kind: "workbench" });
                    setLocalError(null);
                    useStore.setState({ setupError: null });
                  }}
                >
                  <DistroOrb name="AnyOS Workbench" accent="#6f9cf5" size={30} />
                  <span className="setup-choice-text">
                    <b>AnyOS Workbench</b>
                    <span>Full Xfce desktop - dev tools, office and docs included</span>
                  </span>
                  <span className="setup-choice-meta">
                    {formatBytes(workbenchComponent?.size_bytes || 1_977_318_912)}
                    <em>Ready desktop</em>
                  </span>
                </button>
                {choices.map((d) => (
                  <button
                    key={d.id}
                    type="button"
                    role="radio"
                    aria-checked={picked?.kind === "distro" && pickedDistro?.id === d.id}
                    className={`setup-choice ${picked?.kind === "distro" && pickedDistro?.id === d.id ? "active" : ""}`}
                    onClick={() => {
                      setPicked({ kind: "distro", distro: d });
                      setLocalError(null);
                      useStore.setState({ setupError: null });
                    }}
                  >
                    <DistroOrb name={d.name} accent={d.accent} distroId={d.id} size={30} />
                    <span className="setup-choice-text">
                      <b>
                        {d.name} <i>{d.version}</i>
                      </b>
                      <span>
                        {d.desktop === "Server (terminal)" ? "Terminal first" : d.desktop} - {d.family}
                      </span>
                    </span>
                    <span className="setup-choice-meta">
                      {formatBytes(distroSize(d))}
                      <em>{d.verified ? "Verified" : "Custom"}</em>
                    </span>
                  </button>
                ))}
              </div>

              {picked?.kind === "distro" && (
                <div className="setup-prefs">
                  <div className="setup-pref-row">
                    <span className="setup-pref-label">Size</span>
                    <div className="setup-presets" role="group" aria-label="Machine size">
                      {(["light", "balanced", "performance"] as Preset[]).map((p) => (
                        <button
                          key={p}
                          type="button"
                          className={`setup-preset ${preset === p ? "active" : ""}`}
                          onClick={() => setPreset(p)}
                        >
                          {p === "light" ? "Light" : p === "balanced" ? "Balanced" : "Performance"}
                        </button>
                      ))}
                    </div>
                    <span className="setup-pref-value">
                      {(() => {
                        const r = resources(picked.distro);
                        return `${Math.round(r.ram / 1024)} GB / ${r.cpus} vCPU / ${r.disk} GB`;
                      })()}
                    </span>
                  </div>
                  <div className="setup-estimate">
                    {engineOk
                      ? `${pickedDistro?.name} ${pickedDistro?.version}: about ${formatBytes(distroSize(picked.distro))} to download.`
                      : `AnyOS Engine (${formatBytes(engineComponent?.size_bytes || 88_000_000)}) + ${pickedDistro?.name} ${pickedDistro?.version} (${formatBytes(distroSize(picked.distro))}) = about ${formatBytes(estimateBytes)} total.`}
                  </div>
                </div>
              )}

              {picked?.kind === "workbench" && (
                <div className="setup-estimate" style={{ marginTop: 0 }}>
                  {engineOk
                    ? `Workbench adds about ${formatBytes(workbenchComponent?.size_bytes || 1_977_318_912)}. It is the full ready-to-use desktop.`
                    : `AnyOS Engine (${formatBytes(engineComponent?.size_bytes || 88_000_000)}) + Workbench (${formatBytes(workbenchComponent?.size_bytes || 1_977_318_912)}) = about ${formatBytes(estimateBytes)} total.`}
                </div>
              )}

              <div className="setup-actions">
                <button className="btn primary setup-open" onClick={() => void startPicked()} disabled={!picked || running}>
                  {running ? <Loader2 size={16} className="spin" /> : <Download size={16} />}
                  {!picked
                    ? "Select a Linux to continue"
                    : picked.kind === "workbench"
                      ? "Download Workbench & continue"
                      : `Download ${pickedDistro?.name} & continue`}
                </button>
              </div>
            </>
          )}

          {isWorking && !visibleError && !ready && (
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
                <span>{detailLeft}</span>
                <span className="setup-speed">{waiting ? "" : detailRight}</span>
              </div>
            </>
          )}

          {ready && (
            <div className="setup-ready-box">
              <div className="setup-ready-ring"><Check size={26} strokeWidth={2.4} /></div>
              <div>
                <b>{bootstrap?.setup_mode === "distro" ? `${distroLabel} is installed` : "Workbench is installed"}</b>
                <span>
                  {bootstrap?.setup_mode === "distro"
                    ? "Your chosen Linux image passed its integrity check and its virtual machine is ready."
                    : "Debian 13 desktop with a curated toolset, developer tools, documentation and shared folders."}
                </span>
              </div>
            </div>
          )}

          {(isWorking || ready) && (
            <div className="setup-components">
              {isDistro ? (
                <>
                  <div className={`setup-component ${engineOk ? "done" : activeStage === "engine" ? "active" : ""}`}>
                    <span className="setup-component-icon">
                      {engineOk ? <Check size={13} /> : activeStage === "engine" ? <Loader2 size={13} className="spin" /> : <Download size={13} />}
                    </span>
                    <div className="setup-component-text">
                      <b>AnyOS Engine</b>
                      <span>Portable QEMU runtime for running Linux machines safely on Windows.</span>
                    </div>
                    <span className="setup-component-size">
                      {formatBytes(engineComponent?.size_bytes || 88_000_000)}
                    </span>
                  </div>
                  <div
                    className={`setup-component ${
                      ready ? "done" : activeStage === "image" || activeStage === "creating" ? "active" : ""
                    }`}
                  >
                    <span className="setup-component-icon">
                      {ready ? (
                        <Check size={13} />
                      ) : activeStage === "image" || activeStage === "creating" ? (
                        <Loader2 size={13} className="spin" />
                      ) : (
                        <Download size={13} />
                      )}
                    </span>
                    <div className="setup-component-text">
                      <b>{distroLabel}</b>
                      <span>
                        {pickedDistro
                          ? pickedDistro.kind === "cloud"
                            ? "Cloud image - terminal first, ready in seconds"
                            : "Installer ISO - boots a live desktop"
                          : "Your chosen Linux image."}
                      </span>
                    </div>
                    <span className="setup-component-size">
                      {pickedDistro
                        ? formatBytes(distroSize(pickedDistro))
                        : bootstrap?.setup_mode === "distro"
                          ? "Installed"
                          : ""}
                    </span>
                  </div>
                </>
              ) : (
                components.map((c) => {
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
                })
              )}
            </div>
          )}

          {visibleError && (
            <div className="setup-actions">
              <button className="btn primary" onClick={() => void retry()} disabled={running}>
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
              <button
                className="btn primary setup-open"
                onClick={() => void openLinux()}
                disabled={Boolean(vmId && busy[vmId])}
              >
                {vmId && busy[vmId] ? <Loader2 size={16} className="spin" /> : <Play size={16} />}
                {vmId && busy[vmId] ? "Starting Linux..." : "Open my Linux PC"}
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
