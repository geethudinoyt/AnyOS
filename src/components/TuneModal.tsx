import { useEffect, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { useEscapeKey } from "../lib/useEscape";
import { TermHelp } from "./TermHelp";
import {
  Cpu,
  Gauge,
  HardDrive,
  Loader2,
  MemoryStick,
  Monitor,
  Network,
  RefreshCcw,
  RotateCcw,
  Save,
  Usb,
  WifiOff,
  X,
} from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import type { HostCapacity, RecommendedResources, Vm } from "../types";

const PERF_MODES: { id: "low" | "balanced" | "high"; name: string; desc: string }[] = [
  {
    id: "low",
    name: "Low — lightest",
    desc: "Caps the fitted desktop at 1280×800, keeps guest compositing off and uses a smaller CPU/RAM preset (2 vCPU, up to 4 GB). Best on battery or a busy PC.",
  },
  {
    id: "balanced",
    name: "Balanced",
    desc: "Software-safe VNC display, guest compositing off and the host-recommended CPU/RAM. The default for everyday browsing, office and coding.",
  },
  {
    id: "high",
    name: "High",
    desc: "Tries Hardware 3D when Display & 3D is Auto (falls back to VNC), turns guest compositing on, and raises CPU/RAM (up to 8 vCPU and 12 GB). For CAD, compilers and software rendering.",
  },
];

/**
 * Per-machine resource editor. RAM and vCPU are stored in the record and used
 * the next time QEMU starts; the virtual disk can only grow and only while the
 * machine is stopped (the guest expands its filesystem on the next boot).
 * The performance mode picks a graphics/resource preset for the machine.
 */
export function TuneModal({ vm, onClose }: { vm: Vm; onClose: () => void }) {
  const toast = useStore((s) => s.toast);
  const refreshVms = useStore((s) => s.refreshVms);
  const [cap, setCap] = useState<HostCapacity | null>(null);
  const [recommended, setRecommended] = useState<RecommendedResources | null>(null);
  const [ramGb, setRamGb] = useState(Math.max(1, Math.round(vm.memory_mb / 1024)));
  const [cpus, setCpus] = useState(vm.cpus);
  const [diskGb, setDiskGb] = useState(vm.disk_gb);
  const [gpuMode, setGpuMode] = useState(vm.gpu_mode || "auto");
  const initialPerf = (vm.perf_mode === "low" || vm.perf_mode === "high" ? vm.perf_mode : "balanced") as
    | "low"
    | "balanced"
    | "high";
  const [perfMode, setPerfMode] = useState<"low" | "balanced" | "high">(initialPerf);
  const [networkModel, setNetworkModel] = useState(
    vm.network_model === "e1000e" ? "e1000e" : "virtio",
  );
  const [usbEnabled, setUsbEnabled] = useState(vm.usb_enabled !== false);
  const [offline, setOffline] = useState(Boolean(vm.offline));
  const [ephemeral, setEphemeral] = useState(Boolean(vm.ephemeral));
  const [confirmReset, setConfirmReset] = useState(false);
  const [resetting, setResetting] = useState(false);
  const [saving, setSaving] = useState(false);
  useEscapeKey(onClose, !saving);

  useEffect(() => {
    Promise.all([
      api.hostCapacity().catch(() => null),
      api.recommendedResources().catch(() => null),
    ]).then(([c, r]) => {
      if (c) setCap(c);
      if (r) setRecommended(r);
    });
  }, []);

  const maxMemGb = cap ? Math.max(1, Math.floor((cap.memory_mb - 1024) / 1024)) : 8;
  const maxCpus = cap ? Math.max(1, cap.cpus - 1) : 8;
  const maxDiskGb = Math.max(256, vm.disk_gb);
  const running = vm.running;
  const memChanged = ramGb * 1024 !== vm.memory_mb;
  const cpuChanged = cpus !== vm.cpus;
  const diskChanged = diskGb > vm.disk_gb;
  const gpuChanged = gpuMode !== (vm.gpu_mode || "auto");
  const perfChanged = perfMode !== initialPerf;
  const offlineChanged = offline !== Boolean(vm.offline);
  const ephemeralChanged = ephemeral !== Boolean(vm.ephemeral);
  const initialNetwork = vm.network_model === "e1000e" ? "e1000e" : "virtio";
  const networkChanged = networkModel !== initialNetwork;
  const usbChanged = usbEnabled !== (vm.usb_enabled !== false);
  const hardwareChanged = networkChanged || usbChanged;

  const resetNow = async () => {
    setResetting(true);
    try {
      const msg = await api.resetVmNow(vm.id);
      toast(msg, "success");
      await refreshVms();
      setConfirmReset(false);
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setResetting(false);
    }
  };

  const applyRecommended = () => {
    if (!recommended) return;
    setRamGb(Math.min(maxMemGb, Math.max(1, Math.round(recommended.memory_mb / 1024))));
    setCpus(Math.min(maxCpus, Math.max(1, recommended.cpus)));
    if (!running) setDiskGb(Math.max(vm.disk_gb, recommended.disk_gb));
  };

  // Choosing a performance mode fills in the CPU/RAM preset that fits this PC
  // for that mode; the sliders stay editable afterwards.
  const choosePerfMode = async (mode: "low" | "balanced" | "high") => {
    setPerfMode(mode);
    try {
      const preset = await api.perfPreset(mode);
      setRamGb(Math.min(maxMemGb, Math.max(1, Math.round(preset.memory_mb / 1024))));
      setCpus(Math.min(maxCpus, Math.max(1, preset.cpus)));
    } catch {
      /* keep the current sliders if the preset cannot be read */
    }
  };

  const save = async () => {
    setSaving(true);
    try {
      const riskyChange =
        !running &&
        (memChanged ||
          cpuChanged ||
          diskChanged ||
          gpuChanged ||
          perfChanged ||
          hardwareChanged);
      if (riskyChange) {
        const wantRestorePoint = await ask(
          "Save a restore point before applying these changes?\n\n" +
            "A restore point is a quick disk snapshot you can return to from Backups if " +
            "something goes wrong. It is kept on this machine's disk.",
          { title: "Save a restore point first?", kind: "info" },
        );
        if (wantRestorePoint) {
          try {
            await api.createRestorePoint(vm.id, "before changes");
            toast("Restore point saved - applying the changes now", "success");
          } catch (e) {
            const proceed = await ask(
              `Could not save a restore point: ${String(e)}\n\nApply the changes anyway?`,
              { title: "Restore point failed", kind: "warning" },
            );
            if (!proceed) {
              setSaving(false);
              return;
            }
          }
        }
      }
      await api.updateVmResources(
        vm.id,
        ramGb * 1024,
        cpus,
        diskGb,
        perfMode,
        networkChanged ? networkModel : null,
        usbChanged ? usbEnabled : null,
      );
      if (gpuChanged) await api.setVmGpuMode(vm.id, gpuMode);
      if (offlineChanged) await api.setVmOffline(vm.id, offline);
      if (ephemeralChanged) await api.setVmEphemeral(vm.id, ephemeral);
      await refreshVms();
      const modeName = PERF_MODES.find((m) => m.id === perfMode)?.name.split(" ")[0] ?? perfMode;
      if (diskChanged) {
        toast("Disk grown — Linux will expand its filesystem the next time it starts", "success");
      } else if (offlineChanged && running) {
        toast(
          offline
            ? "Offline practice mode is on — internet and LAN access inside Linux is blocked now"
            : "Offline practice mode is off — Linux can reach the network again",
          "success",
        );
      } else if (offlineChanged || ephemeralChanged) {
        toast(
          offlineChanged && !running
            ? "Saved — offline practice mode applies the next time the machine starts"
            : ephemeralChanged && ephemeral
              ? "Ephemeral machine saved — it resets to a clean disk every time it shuts down"
              : "Machine settings updated",
          "success",
        );
      } else if (running && (memChanged || cpuChanged || gpuChanged || perfChanged || hardwareChanged)) {
        toast("Saved — stop and start the machine to apply the new settings", "success");
      } else if (hardwareChanged && !ephemeralChanged && !offlineChanged) {
        toast("Network and USB hardware saved - it applies the next time the machine starts", "success");
      } else if (perfChanged) {
        toast(
          `Performance mode set to ${modeName} — display, compositing and resources apply the next time the machine starts`,
          "success",
        );
      } else if (gpuChanged) {
        toast("Display mode saved — it applies the next time the machine starts", "success");
      } else {
        toast("Machine resources updated", "success");
      }
      onClose();
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="overlay" onMouseDown={(e) => e.target === e.currentTarget && !saving && onClose()}>
      <div className="modal fade-in" role="dialog" aria-modal="true" aria-label={`Tune ${vm.name}`} style={{ maxWidth: 520 }}>
        <div className="modal-head">
          <div style={{ display: "flex", alignItems: "flex-start", justifyContent: "space-between", gap: 12 }}>
            <div>
              <div className="modal-title">Tune {vm.name}</div>
              <div className="modal-sub">
                {running
                  ? "Running now — memory and processor changes apply after a stop and start."
                  : "Changes are checked against this PC so Windows keeps enough room to run."}
              </div>
            </div>
            <button className="btn sm ghost" onClick={onClose} aria-label="Close tune panel" disabled={saving}>
              <X size={14} />
            </button>
          </div>
        </div>

        <div className="modal-body">
          {recommended && (
            <div
              style={{
                display: "flex",
                alignItems: "center",
                gap: 10,
                padding: "10px 12px",
                borderRadius: 10,
                border: "1px solid var(--border)",
                background: "var(--surface)",
                fontSize: 12,
                color: "var(--text-2)",
              }}
            >
              <span style={{ flex: 1 }}>
                Recommended for this PC:{" "}
                <b style={{ color: "var(--text)" }}>
                  {Math.round(recommended.memory_mb / 1024)} GB RAM · {recommended.cpus} vCPU
                </b>
                {cap && ` (this PC has ${Math.round(cap.memory_mb / 1024)} GB RAM · ${cap.cpus} threads)`}
              </span>
              <button className="btn sm" onClick={applyRecommended} type="button">
                <RotateCcw size={12} /> Use recommended
              </button>
            </div>
          )}

          <div className="field" style={{ marginTop: 18 }}>
            <label htmlFor="tune-ram">
              <MemoryStick size={13} style={{ verticalAlign: -2, marginRight: 5 }} />
              Memory <TermHelp id="memory" label="Memory" /> <span className="range-value">{ramGb} GB</span>
            </label>
            <input
              id="tune-ram"
              className="range"
              type="range"
              min={1}
              max={maxMemGb}
              step={1}
              value={Math.min(ramGb, maxMemGb)}
              onChange={(e) => setRamGb(Number(e.target.value))}
              disabled={saving}
            />
            <div style={{ fontSize: 11.5, color: "var(--text-3)" }}>
              1–{maxMemGb} GB. More memory helps browsers, compilers and CAD; Windows keeps at least 1 GB free.
            </div>
          </div>

          <div className="field" style={{ marginTop: 14 }}>
            <label htmlFor="tune-cpus">
              <Cpu size={13} style={{ verticalAlign: -2, marginRight: 5 }} />
              Processors <TermHelp id="vcpu" label="Processors" /> <span className="range-value">{cpus} vCPU</span>
            </label>
            <input
              id="tune-cpus"
              className="range"
              type="range"
              min={1}
              max={maxCpus}
              step={1}
              value={Math.min(cpus, maxCpus)}
              onChange={(e) => setCpus(Number(e.target.value))}
              disabled={saving}
            />
            <div style={{ fontSize: 11.5, color: "var(--text-3)" }}>
              1–{maxCpus} vCPU. More cores speed up builds and software rendering.
            </div>
          </div>

          <div className="field" style={{ marginTop: 14 }}>
            <label htmlFor="tune-disk">
              <HardDrive size={13} style={{ verticalAlign: -2, marginRight: 5 }} />
              Disk <TermHelp id="virtual-disk" label="Disk" /> <span className="range-value">{diskGb} GB</span>
            </label>
            <input
              id="tune-disk"
              className="range"
              type="range"
              min={vm.disk_gb}
              max={Math.min(512, maxDiskGb)}
              step={4}
              value={Math.max(vm.disk_gb, Math.min(diskGb, Math.min(512, maxDiskGb)))}
              onChange={(e) => setDiskGb(Number(e.target.value))}
              disabled={saving || running}
            />
            <div style={{ fontSize: 11.5, color: "var(--text-3)" }}>
              {running
                ? "Stop the machine to grow its disk. Disks grow but never shrink."
                : "The virtual disk grows on demand; Linux expands its partition and filesystem on the next start."}
            </div>
          </div>

          <div className="field" style={{ marginTop: 18 }}>
            <label>
              <Network size={13} style={{ verticalAlign: -2, marginRight: 5 }} />
              Network adapter
              {vm.mac_address ? (
                <span className="range-value" title="Hardware address (MAC)">
                  {vm.mac_address}
                </span>
              ) : null}
            </label>
            <div className="gpu-mode-grid" role="radiogroup" aria-label="Network adapter">
              {[
                {
                  id: "virtio",
                  name: "Virtio (recommended)",
                  desc: "Fast paravirtual network card. Best for Linux and other guests with virtio drivers (the default).",
                },
                {
                  id: "e1000e",
                  name: "Intel e1000e (compatibility)",
                  desc: "Emulates a common Intel network card for guests that do not have virtio drivers or cannot reach the network with Virtio.",
                },
              ].map((opt) => (
                <button
                  key={opt.id}
                  type="button"
                  role="radio"
                  aria-checked={networkModel === opt.id}
                  className={`gpu-mode-option ${networkModel === opt.id ? "active" : ""}`}
                  onClick={() => setNetworkModel(opt.id)}
                  disabled={saving}
                >
                  <b>{opt.name}</b>
                  <span>{opt.desc}</span>
                </button>
              ))}
            </div>
            <div style={{ fontSize: 11.5, color: "var(--text-3)", marginTop: 6 }}>
              The adapter model applies the next time the machine starts. Its hardware address
              stays the same, so Linux network settings keep working.
            </div>
          </div>

          <div className="field" style={{ marginTop: 14 }}>
            <label>
              <Usb size={13} style={{ verticalAlign: -2, marginRight: 5 }} />
              USB controller
            </label>
            <label className="check-line">
              <input
                type="checkbox"
                aria-label="USB controller"
                checked={usbEnabled}
                onChange={(e) => setUsbEnabled(e.target.checked)}
                disabled={saving}
              />
              <span>
                <b>USB 3 controller (xHCI) and tablet</b> — the tablet gives the desktop display an
                accurate pointer. Turn it off for guests that should have no USB hardware. Applies
                the next time the machine starts.
              </span>
            </label>
          </div>

          <div className="field" style={{ marginTop: 18 }}>
            <label>
              <Gauge size={13} style={{ verticalAlign: -2, marginRight: 5 }} />
              Performance mode <TermHelp id="performance-mode" label="Performance mode" />
            </label>
            <div className="gpu-mode-grid" role="radiogroup" aria-label="Performance mode">
              {PERF_MODES.map((opt) => (
                <button
                  key={opt.id}
                  type="button"
                  role="radio"
                  aria-checked={perfMode === opt.id}
                  className={`gpu-mode-option ${perfMode === opt.id ? "active" : ""}`}
                  onClick={() => void choosePerfMode(opt.id)}
                  disabled={saving}
                >
                  <b>{opt.name}</b>
                  <span>{opt.desc}</span>
                </button>
              ))}
            </div>
            <div style={{ fontSize: 11.5, color: "var(--text-3)", marginTop: 6 }}>
              Choosing a mode fills in the CPU/RAM preset for this PC; you can still fine-tune the
              sliders above. All changes apply after a stop and start.
            </div>
          </div>

          <div className="field" style={{ marginTop: 18 }}>
            <label>
              <Monitor size={13} style={{ verticalAlign: -2, marginRight: 5 }} />
              Display &amp; 3D <TermHelp id="hardware-3d" label="Display and 3D" />
            </label>
            <div className="gpu-mode-grid" role="radiogroup" aria-label="Display mode">
              {[
                {
                  id: "auto",
                  name: "Auto (follows Performance mode)",
                  desc: "Software display (VNC) for Low and Balanced; tries Hardware 3D when Performance mode is High, with automatic VNC fallback.",
                },
                {
                  id: "native",
                  name: "Hardware 3D",
                  desc: "Native GL window with virgl for faster 3D. Input works inside the desktop; falls back to VNC if it cannot start.",
                },
                {
                  id: "vnc",
                  name: "Compatible (VNC only)",
                  desc: "Always use the software display (VNC).",
                },
              ].map((opt) => (
                <button
                  key={opt.id}
                  type="button"
                  role="radio"
                  aria-checked={gpuMode === opt.id}
                  className={`gpu-mode-option ${gpuMode === opt.id ? "active" : ""}`}
                  onClick={() => setGpuMode(opt.id)}
                  disabled={saving}
                >
                  <b>{opt.name}</b>
                  <span>{opt.desc}</span>
                </button>
              ))}
            </div>
            <div style={{ fontSize: 11.5, color: "var(--text-3)", marginTop: 6 }}>
              {running
                ? `Running now with ${vm.use_gl ? "Hardware 3D" : "the software display (VNC)"}. Stop and start the machine to apply a change.`
                : "Auto keeps the reliable software display as the default. Hardware 3D is an opt-in preview: it renders the Linux desktop with virgl and falls back to VNC when this PC cannot start it."}
            </div>
            {vm.gpu_fallback && vm.gpu_note && (
              <div className="settings-note" style={{ color: "var(--amber)", paddingBottom: 0, marginTop: 8 }}>
                Hardware 3D could not start on the last attempt, so the machine used the software display.
                Details: {vm.gpu_note.length > 220 ? `${vm.gpu_note.slice(0, 220)}…` : vm.gpu_note}
              </div>
            )}
          </div>

          <div className="field" style={{ marginTop: 18 }}>
            <label>
              <WifiOff size={13} style={{ verticalAlign: -2, marginRight: 5 }} />
              Practice &amp; privacy
            </label>
            <label className="check-line">
              <input
                type="checkbox"
                checked={offline}
                onChange={(e) => setOffline(e.target.checked)}
                disabled={saving || (running && Boolean(vm.safe_mode))}
              />
              <span>
                <b>Offline practice machine</b>
                <TermHelp id="offline" label="Offline practice machine" /> — the network kill switch blocks internet and LAN
                access from inside Linux while the terminal, agent and AnyOS tools keep working.
                Applies immediately on a running machine and on every start.
              </span>
            </label>
            <label className="check-line">
              <input
                type="checkbox"
                checked={ephemeral}
                onChange={(e) => setEphemeral(e.target.checked)}
                disabled={saving}
              />
              <span>
                <b>Ephemeral machine</b>
                <TermHelp id="ephemeral" label="Ephemeral machine" /> — its disk resets to a clean copy of the base image every
                time it shuts down, like a fresh practice PC. Files in the shared folder are kept.
              </span>
            </label>
            {ephemeral && (
              <div className="tune-reset-row">
                {confirmReset ? (
                  <>
                    <span className="confirm-q">
                      Reset {vm.name} to a clean disk now? Everything inside Linux except the
                      shared folder will be erased.
                    </span>
                    <button className="btn sm ghost" onClick={() => setConfirmReset(false)} disabled={resetting}>
                      Cancel
                    </button>
                    <button className="btn sm danger" onClick={() => void resetNow()} disabled={running || resetting}>
                      {resetting ? <Loader2 size={12} className="spin" /> : <RotateCcw size={12} />}
                      {resetting ? "Resetting…" : "Reset now"}
                    </button>
                  </>
                ) : (
                  <>
                    <span>
                      {running
                        ? "Stop the machine to reset its disk now."
                        : "You can also reset the disk right now instead of waiting for shutdown."}
                    </span>
                    <button
                      className="btn sm"
                      onClick={() => setConfirmReset(true)}
                      disabled={running || saving}
                    >
                      <RefreshCcw size={12} /> Reset disk now
                    </button>
                  </>
                )}
              </div>
            )}
          </div>

          {(memChanged || cpuChanged || gpuChanged || perfChanged || hardwareChanged || (offlineChanged && !running)) && running && (
            <div className="settings-note" style={{ color: "var(--amber)", paddingBottom: 0, marginTop: 12 }}>
              This machine is still using its current resources and display mode. Stop it and start
              it again to apply the changes.
            </div>
          )}
        </div>

        <div className="modal-foot">
          <button className="btn ghost" onClick={onClose} disabled={saving}>
            Cancel
          </button>
          <button
            className="btn primary"
            onClick={save}
            disabled={
              saving ||
              (!memChanged &&
                !cpuChanged &&
                !diskChanged &&
                !gpuChanged &&
                !perfChanged &&
                !offlineChanged &&
                !ephemeralChanged &&
                !hardwareChanged) ||
              (running && diskChanged)
            }
          >
            {saving ? <Loader2 size={14} className="spin" /> : <Save size={14} />}
            {saving ? "Applying…" : "Save changes"}
          </button>
        </div>
      </div>
    </div>
  );
}
