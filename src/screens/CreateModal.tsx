import { useState } from "react";
import { Loader2, Rocket, TerminalSquare, MonitorSmartphone } from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import { DistroOrb } from "../components/DistroOrb";
import type { Distro } from "../types";

export function CreateModal({
  distro,
  imagePath,
  onClose,
}: {
  distro: Distro;
  imagePath: string;
  onClose: () => void;
}) {
  const settings = useStore((s) => s.settings);
  const [name, setName] = useState(`${distro.name} ${distro.version}`);
  const [ram, setRam] = useState(settings?.default_memory_mb ?? distro.memory_mb);
  const [cpus, setCpus] = useState(
    settings?.default_cpus ??
      Math.max(2, Math.min(4, Math.floor((navigator.hardwareConcurrency || 8) / 2))),
  );
  const [disk, setDisk] = useState(settings?.default_disk_gb ?? distro.disk_gb);
  const [creating, setCreating] = useState(false);

  const toast = useStore((s) => s.toast);
  const refreshVms = useStore((s) => s.refreshVms);
  const startVm = useStore((s) => s.startVm);

  const isCloud = distro.kind === "cloud";

  const create = async () => {
    setCreating(true);
    try {
      const vm = await api.createVm({
        name: name.trim() || distro.name,
        distro_id: distro.id,
        distro_name: `${distro.name} ${distro.version}`,
        memory_mb: ram,
        cpus,
        disk_gb: disk,
        source_kind: distro.kind,
        iso_path: isCloud ? null : imagePath,
        cloud_image: isCloud ? imagePath : null,
      });
      await refreshVms();
      onClose();
      await startVm(vm.id);
    } catch (e) {
      toast(String(e), "error");
      setCreating(false);
    }
  };

  return (
    <div className="overlay" onMouseDown={(e) => e.target === e.currentTarget && !creating && onClose()}>
      <div className="modal fade-in">
        <div className="modal-head">
          <div style={{ display: "flex", alignItems: "center", gap: 14 }}>
            <DistroOrb name={distro.name} accent={distro.accent} distroId={distro.id} size={46} />
            <div>
              <div className="modal-title">New virtual machine</div>
              <div className="modal-sub">
                {distro.name} {distro.version} · {distro.desktop}
              </div>
            </div>
          </div>
        </div>

        <div className="modal-body">
          <div className="field">
            <label>Name</label>
            <input className="input" value={name} onChange={(e) => setName(e.target.value)} />
          </div>

          <div className="row2">
            <div className="field">
              <label>
                Memory <span className="range-value">{ram / 1024} GB</span>
              </label>
              <input
                className="range"
                type="range"
                min={1024}
                max={16384}
                step={1024}
                value={ram}
                onChange={(e) => setRam(Number(e.target.value))}
              />
            </div>
            <div className="field">
              <label>
                Processors <span className="range-value">{cpus} vCPU</span>
              </label>
              <input
                className="range"
                type="range"
                min={1}
                max={Math.max(2, navigator.hardwareConcurrency || 8)}
                step={1}
                value={cpus}
                onChange={(e) => setCpus(Number(e.target.value))}
              />
            </div>
          </div>

          <div className="field">
            <label>
              Disk <span className="range-value">{disk} GB</span>
            </label>
            <input
              className="range"
              type="range"
              min={8}
              max={128}
              step={4}
              value={disk}
              onChange={(e) => setDisk(Number(e.target.value))}
            />
          </div>

          <div
            style={{
              display: "flex",
              alignItems: "center",
              gap: 9,
              fontSize: 12,
              color: "var(--text-3)",
              background: "var(--surface)",
              border: "1px solid var(--border)",
              borderRadius: 10,
              padding: "10px 12px",
            }}
          >
            {isCloud ? <TerminalSquare size={15} /> : <MonitorSmartphone size={15} />}
            {isCloud
              ? `Boots to a console as ${settings?.guest_user ?? "anyos"}. Add a desktop from the machine menu.`
              : "Boots the live desktop straight from the ISO."}
          </div>
        </div>

        <div className="modal-foot">
          <button className="btn ghost" onClick={onClose} disabled={creating}>
            Cancel
          </button>
          <button className="btn primary" onClick={create} disabled={creating}>
            {creating ? <Loader2 size={15} className="spin" /> : <Rocket size={15} />}
            {creating ? "Creating…" : "Create & Start"}
          </button>
        </div>
      </div>
    </div>
  );
}
