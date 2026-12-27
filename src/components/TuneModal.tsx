import { useEffect, useState } from "react";
import { Cpu, HardDrive, Loader2, MemoryStick, RotateCcw, Save, X } from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import type { HostCapacity, RecommendedResources, Vm } from "../types";

/**
 * Per-machine resource editor. RAM and vCPU are stored in the record and used
 * the next time QEMU starts; the virtual disk can only grow and only while the
 * machine is stopped (the guest expands its filesystem on the next boot).
 */
export function TuneModal({ vm, onClose }: { vm: Vm; onClose: () => void }) {
  const toast = useStore((s) => s.toast);
  const refreshVms = useStore((s) => s.refreshVms);
  const [cap, setCap] = useState<HostCapacity | null>(null);
  const [recommended, setRecommended] = useState<RecommendedResources | null>(null);
  const [ramGb, setRamGb] = useState(Math.max(1, Math.round(vm.memory_mb / 1024)));
  const [cpus, setCpus] = useState(vm.cpus);
  const [diskGb, setDiskGb] = useState(vm.disk_gb);
  const [saving, setSaving] = useState(false);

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

  const applyRecommended = () => {
    if (!recommended) return;
    setRamGb(Math.min(maxMemGb, Math.max(1, Math.round(recommended.memory_mb / 1024))));
    setCpus(Math.min(maxCpus, Math.max(1, recommended.cpus)));
    if (!running) setDiskGb(Math.max(vm.disk_gb, recommended.disk_gb));
  };

  const save = async () => {
    setSaving(true);
    try {
      await api.updateVmResources(vm.id, ramGb * 1024, cpus, diskGb);
      await refreshVms();
      if (diskChanged) {
        toast("Disk grown — Linux will expand its filesystem the next time it starts", "success");
      } else if (running && (memChanged || cpuChanged)) {
        toast("Saved — stop and start the machine to apply the new memory and processors", "success");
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
              Memory <span className="range-value">{ramGb} GB</span>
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
              Processors <span className="range-value">{cpus} vCPU</span>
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
              Disk <span className="range-value">{diskGb} GB</span>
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

          {(memChanged || cpuChanged) && running && (
            <div className="settings-note" style={{ color: "var(--amber)", paddingBottom: 0, marginTop: 12 }}>
              This machine is running with {Math.round(vm.memory_mb / 1024)} GB and {vm.cpus} vCPU. Stop it and start
              it again to use the new shape.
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
            disabled={saving || (!memChanged && !cpuChanged && !diskChanged) || (running && diskChanged)}
          >
            {saving ? <Loader2 size={14} className="spin" /> : <Save size={14} />}
            {saving ? "Applying…" : "Save resources"}
          </button>
        </div>
      </div>
    </div>
  );
}
