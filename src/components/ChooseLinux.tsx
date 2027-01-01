import { useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  Check,
  Cpu,
  Download,
  GraduationCap,
  Loader2,
  RefreshCw,
  ShieldCheck,
} from "lucide-react";
import { useStore } from "../lib/store";
import { api } from "../lib/api";
import { navigate } from "../lib/router";
import { DistroOrb } from "./DistroOrb";
import { HardwareCheckModal } from "./HardwareCheckModal";
import type { Distro, HostCapacity } from "../types";

type Preset = "light" | "balanced" | "performance";
type Picked = { kind: "workbench" } | { kind: "distro"; distro: Distro };
type Stage = "engine" | "image" | "creating";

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

function resourceSummary(ramMb: number, cpus: number, diskGb: number): string {
  return `${Math.round(ramMb / 1024)} GB / ${cpus} vCPU / ${diskGb} GB`;
}

/**
 * The Library's first-run chooser. The setup screen no longer asks for a
 * distro: it installs only the small engine and opens the Library, where this
 * card lets the person pick AnyOS Workbench or any catalog distro. Only the
 * chosen download runs; machine-size preferences apply to the new VM.
 */
export function ChooseLinux({ onBrowse }: { onBrowse: () => void }) {
  const catalog = useStore((s) => s.catalog);
  const bootstrap = useStore((s) => s.bootstrap);
  const downloads = useStore((s) => s.downloads);
  const setupEvent = useStore((s) => s.setupEvent);
  const setupRunning = useStore((s) => s.setupRunning);
  const setupError = useStore((s) => s.setupError);
  const prepare = useStore((s) => s.prepare);
  const runEngineSetup = useStore((s) => s.runEngineSetup);
  const installWorkbench = useStore((s) => s.installWorkbench);
  const afterSetupReady = useStore((s) => s.afterSetupReady);
  const refreshVms = useStore((s) => s.refreshVms);
  const toast = useStore((s) => s.toast);

  const [picked, setPicked] = useState<Picked | null>(null);
  const [preset, setPreset] = useState<Preset>("balanced");
  const [cap, setCap] = useState<HostCapacity | null>(null);
  const [cached, setCached] = useState<Record<string, number>>({});
  const [busy, setBusy] = useState<"workbench" | "distro" | null>(null);
  const [stage, setStage] = useState<Stage | null>(null);
  const [localError, setLocalError] = useState<string | null>(null);
  const [hwOpen, setHwOpen] = useState(false);
  // Guards against a second click landing before React re-renders `busy`.
  const startingRef = useRef(false);

  useEffect(() => {
    api.hostCapacity().then(setCap).catch(() => {});
    api
      .cachedImages()
      .then((list) =>
        setCached(Object.fromEntries(list.map((item) => [item.filename, item.size_bytes]))),
      )
      .catch(() => {});
    if (localStorage.getItem("anyos.hwcheck.seen") !== "1") setHwOpen(true);
  }, []);

  const closeHardwareCheck = () => {
    localStorage.setItem("anyos.hwcheck.seen", "1");
    setHwOpen(false);
  };

  const choices = useMemo(() => {
    const featured = catalog.filter((d) => d.featured);
    const rest = catalog.filter((d) => !d.featured);
    return [...featured, ...rest];
  }, [catalog]);

  const components = bootstrap?.components ?? [];
  const engineComponent = components.find((c) => c.id === "engine");
  const workbenchComponent = components.find((c) => c.id === "workbench");
  const engineOk = Boolean(bootstrap?.engine_installed);
  const engineBytes = engineOk ? 0 : engineComponent?.size_bytes || 88_000_000;
  const workbenchBytes = workbenchComponent?.size_bytes || 1_977_318_912;
  const pickedDistro = picked?.kind === "distro" ? picked.distro : null;
  const download = pickedDistro ? downloads[pickedDistro.filename] : undefined;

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

  const pickedCached = pickedDistro ? cached[pickedDistro.filename] != null : false;
  const estimateBytes =
    picked?.kind === "workbench"
      ? engineBytes + workbenchBytes
      : pickedDistro
        ? engineBytes + (pickedCached ? 0 : distroSize(pickedDistro))
        : 0;

  const select = (next: Picked) => {
    if (busy) return;
    setPicked(next);
    setLocalError(null);
    useStore.setState({ setupError: null });
  };

  const start = async () => {
    if (!picked || busy || startingRef.current) return;
    startingRef.current = true;
    setLocalError(null);
    // Clear any previous setup event so the Workbench progress panel never
    // shows the stale "Engine is ready" event from first-run setup.
    useStore.setState({ setupError: null, setupEvent: null });

    if (picked.kind === "workbench") {
      setBusy("workbench");
      setStage(null);
      try {
        await installWorkbench();
        toast("AnyOS Workbench is ready in your Library. Press Start to boot it.", "success");
        setPicked(null);
      } catch (e) {
        setLocalError(String(e));
      } finally {
        startingRef.current = false;
        setBusy(null);
      }
      return;
    }

    const d = picked.distro;
    setBusy("distro");
    setStage("engine");
    try {
      if (!useStore.getState().bootstrap?.engine_installed) {
        await runEngineSetup();
      }
      setStage("image");
      const imagePath = await prepare(d);
      setStage("creating");
      const res = resources(d);
      const isCloud = d.kind === "cloud";
      const label = `${d.name} ${d.version}`;
      await api.saveSetupChoice("distro", d.id, label);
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
      await afterSetupReady(vm.id);
      await refreshVms();
      toast(`${label} is ready. Press Start to boot it.`, "success");
      setPicked(null);
    } catch (e) {
      setLocalError(String(e));
    } finally {
      startingRef.current = false;
      setBusy(null);
      setStage(null);
    }
  };

  // Progress: Workbench uses the setup pipeline events; a distro uses the
  // image download events (plus brief engine/creating stages).
  const wbEvent = setupEvent;
  let active = false;
  let title = "";
  let detail = "";
  let pct = 0;
  let metaLeft = "";
  let metaRight = "";
  if (busy === "workbench") {
    active = true;
    const total = wbEvent?.overall_total || bootstrap?.total_download_bytes || workbenchBytes + engineBytes;
    const done = wbEvent?.overall_downloaded || 0;
    pct = total > 0 ? Math.min(99, (done / total) * 100) : 0;
    title = wbEvent?.title || "Downloading AnyOS Workbench...";
    detail = wbEvent?.message || "The full desktop is downloaded once, verified, and reused for every Workbench machine.";
    metaLeft = wbEvent?.phase === "downloading" && wbEvent.total > 0
      ? `${formatBytes(wbEvent.downloaded)} of ${formatBytes(wbEvent.total)}`
      : done > 0
        ? `${formatBytes(done)} of ${formatBytes(total)}`
        : "Preparing...";
    metaRight = [pct > 0 ? `${Math.round(pct)}%` : "", wbEvent?.speed_bps ? formatSpeed(wbEvent.speed_bps) : ""]
      .filter(Boolean)
      .join("  ");
  } else if (busy === "distro" && pickedDistro) {
    active = true;
    if (stage === "image") {
      const total = download?.total || distroSize(pickedDistro);
      const done = download?.downloaded || 0;
      pct = total > 0 ? Math.min(99, (done / total) * 100) : 0;
      title = `Downloading ${pickedDistro.name} ${pickedDistro.version}...`;
      detail = "Only the distribution you chose is downloaded. Its published checksum is verified before it is used.";
      metaLeft = download && download.total > 0
        ? `${formatBytes(download.downloaded)} of ${formatBytes(download.total)}`
        : "Connecting to the download mirror...";
      metaRight = pct > 0 ? `${Math.round(pct)}%` : "";
    } else if (stage === "creating") {
      pct = 99;
      title = "Creating your Linux machine...";
      detail = "The image is verified. AnyOS is making a copy-on-write disk and a first-boot account for it.";
      metaLeft = "Almost ready...";
    } else {
      title = "Preparing the AnyOS engine...";
      detail = "Installing the small engine first.";
      metaLeft = "Preparing...";
    }
  }

  const error = localError ?? (busy === null && picked?.kind === "workbench" ? setupError : null);
  const locked = busy !== null || setupRunning;

  return (
    <div className="choose-linux fade-in">
      <div className="choose-head">
        <div>
          <div className="choose-eyebrow">FIRST MACHINE</div>
          <h2>Choose the Linux you want</h2>
          <p>
            Pick AnyOS Workbench for a complete ready-made desktop, or a smaller distro that downloads only what it
            needs. Nothing is downloaded until you choose it, and Workbench stays optional.
          </p>
        </div>
        <div className="choose-points">
          <button
            type="button"
            className="btn sm"
            style={{ alignSelf: "flex-start" }}
            onClick={() => setHwOpen(true)}
          >
            <Cpu size={14} /> Check this PC
          </button>
          <span><ShieldCheck size={14} /> Every image checked by SHA-256 / SHA-512</span>
          <span><Check size={14} /> One download, kept on this PC for later machines</span>
        </div>
      </div>

      <div className="linux-grid" role="radiogroup" aria-label="Choose your Linux distribution">
        <button
          type="button"
          role="radio"
          aria-checked={picked?.kind === "workbench"}
          className={`linux-card workbench ${picked?.kind === "workbench" ? "active" : ""}`}
          disabled={locked}
          onClick={() => select({ kind: "workbench" })}
        >
          <span className="linux-card-top">
            <DistroOrb name="AnyOS Workbench" accent="#6f9cf5" size={34} />
            <span className="linux-card-badge">Ready desktop</span>
          </span>
          <span className="linux-card-name">AnyOS Workbench</span>
          <span className="linux-card-sub">Debian 13 + Xfce - developer tools, office, docs and shared folders included.</span>
          <span className="linux-card-foot">
            <b>{formatBytes(workbenchBytes)}</b>
            <span>{bootstrap?.workbench_installed ? "Already installed" : "Full desktop"}</span>
          </span>
        </button>

        {choices.map((d) => {
          const selected = picked?.kind === "distro" && pickedDistro?.id === d.id;
          const isCached = cached[d.filename] != null;
          return (
            <button
              key={d.id}
              type="button"
              role="radio"
              aria-checked={selected}
              className={`linux-card ${selected ? "active" : ""}`}
              disabled={locked}
              onClick={() => select({ kind: "distro", distro: d })}
            >
              <span className="linux-card-top">
                <DistroOrb name={d.name} accent={d.accent} distroId={d.id} size={34} />
                <span className={`linux-card-badge ${d.verified ? "verified" : ""}`}>
                  {d.verified ? "Verified" : "Custom"}
                </span>
              </span>
              <span className="linux-card-name">
                {d.name} <i>{d.version}</i>
              </span>
              <span className="linux-card-sub">
                {d.desktop === "Server (terminal)" ? "Terminal first" : d.desktop} - {d.family}
                {d.kind === "cloud" ? " cloud image" : " installer ISO"}
              </span>
              <span className="linux-card-foot">
                <b>{formatBytes(distroSize(d))}</b>
                <span>
                  {isCached
                    ? "On this PC - reuse without downloading"
                    : d.kind === "cloud"
                      ? "Lightweight download"
                      : "Live desktop"}
                </span>
              </span>
            </button>
          );
        })}
      </div>

      {!picked && (
        <div className="linux-hint">
          Select a Linux above to see the download size and machine options. You can also{" "}
          <button type="button" className="link-btn" onClick={onBrowse}>
            browse full distro details
          </button>{" "}
          or{" "}
          <button type="button" className="link-btn" onClick={() => navigate({ name: "learn" })}>
            learn what Linux is
          </button>
          .
        </div>
      )}

      {picked && (
        <div className="linux-config">
          {picked.kind === "distro" && pickedDistro && (
            <>
              <div className="linux-config-row">
                <span className="linux-config-label">Machine size</span>
                <div className="linux-presets" role="group" aria-label="Machine size">
                  {(["light", "balanced", "performance"] as Preset[]).map((p) => (
                    <button
                      key={p}
                      type="button"
                      className={`linux-preset ${preset === p ? "active" : ""}`}
                      disabled={locked}
                      onClick={() => setPreset(p)}
                    >
                      {p === "light" ? "Light" : p === "balanced" ? "Balanced" : "Performance"}
                    </button>
                  ))}
                </div>
                <span className="linux-config-value">
                  {(() => {
                    const r = resources(pickedDistro);
                    return resourceSummary(r.ram, r.cpus, r.disk);
                  })()}
                </span>
              </div>
              <div className="linux-config-note">
                {pickedCached
                  ? `${pickedDistro.name} ${pickedDistro.version} is already on this PC. No download is needed - AnyOS verifies the cached image and creates another machine from it.`
                  : engineOk
                    ? `${pickedDistro.name} ${pickedDistro.version}: about ${formatBytes(distroSize(pickedDistro))} to download.`
                    : `AnyOS Engine (${formatBytes(engineComponent?.size_bytes || 88_000_000)}) + ${pickedDistro.name} ${pickedDistro.version} (${formatBytes(distroSize(pickedDistro))}) = about ${formatBytes(estimateBytes)} total.`}
              </div>
            </>
          )}
          {picked.kind === "workbench" && (
            <div className="linux-config-note" style={{ marginTop: 0 }}>
              {bootstrap?.workbench_installed
                ? "Workbench is already installed. AnyOS will just create a new Workbench machine."
                : engineOk
                  ? `AnyOS Workbench adds about ${formatBytes(workbenchBytes)}. It is the full ready-to-use desktop and is reused by later Workbench machines.`
                  : `AnyOS Engine (${formatBytes(engineComponent?.size_bytes || 88_000_000)}) + Workbench (${formatBytes(workbenchBytes)}) = about ${formatBytes(estimateBytes)} total.`}
            </div>
          )}

          {error && (
            <div className="linux-error" role="alert">
              <AlertTriangle size={15} />
              <span>{error}</span>
            </div>
          )}

          {active && (
            <div className="linux-progress" role="status" aria-live="polite">
              <div className="linux-progress-head">
                <b>{title}</b>
                <span>{metaRight}</span>
              </div>
              <div
                className="setup-progress"
                role="progressbar"
                aria-label="Download progress"
                aria-valuemin={0}
                aria-valuemax={100}
                aria-valuenow={Math.round(pct)}
              >
                <div className="setup-progress-fill" style={{ width: `${Math.max(pct, pct > 0 ? 3 : 0)}%` }} />
              </div>
              <div className="linux-progress-meta">
                <span>{metaLeft}</span>
                <span>{detail}</span>
              </div>
            </div>
          )}

          <div className="linux-config-actions">
            <button
              type="button"
              className="btn primary linux-go"
              onClick={() => void start()}
              disabled={locked}
            >
              {busy ? (
                <Loader2 size={16} className="spin" />
              ) : error ? (
                <RefreshCw size={16} />
              ) : (
                <Download size={16} />
              )}
              {busy
                ? stage === "image"
                  ? `Downloading ${picked.kind === "distro" ? pickedDistro?.name : "Workbench"}...`
                  : stage === "creating"
                    ? "Creating your machine..."
                    : "Working..."
                : error
                  ? "Try again"
                  : picked.kind === "workbench"
                    ? bootstrap?.workbench_installed
                      ? "Create Workbench machine"
                      : "Download Workbench & create"
                    : `Download & create ${pickedDistro?.name}`}
            </button>
            <button
              type="button"
              className="btn ghost"
              onClick={onBrowse}
              disabled={locked}
            >
              <GraduationCap size={15} /> See all distros
            </button>
            <span className="linux-config-footnote">
              {picked.kind === "workbench"
                ? "Creates “My Linux PC” with your default machine size."
                : "Creates a new machine with the size above. You can start it from the Library when it is ready."}
            </span>
          </div>
        </div>
      )}
      {hwOpen && <HardwareCheckModal onClose={closeHardwareCheck} />}
    </div>
  );
}
