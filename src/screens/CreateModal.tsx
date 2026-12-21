import { useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  Download,
  Loader2,
  Rocket,
  TerminalSquare,
  MonitorSmartphone,
} from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import { DistroOrb } from "../components/DistroOrb";
import type { Distro, HostCapacity } from "../types";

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
  const qemu = useStore((s) => s.qemu);
  const installQemu = useStore((s) => s.installQemu);
  const installingQemu = useStore((s) => s.installingQemu);
  const [name, setName] = useState(`${distro.name} ${distro.version}`);
  const [ram, setRam] = useState(settings?.default_memory_mb ?? distro.memory_mb);
  const [cpus, setCpus] = useState(
    settings?.default_cpus ??
      Math.max(2, Math.min(4, Math.floor((navigator.hardwareConcurrency || 8) / 2))),
  );
  const [disk, setDisk] = useState(settings?.default_disk_gb ?? distro.disk_gb);
  const [creating, setCreating] = useState(false);
  // A desktop is what almost everyone wants from a Linux machine, so the
  // "one click" path installs one instead of leaving a text console.
  const [withDesktop, setWithDesktop] = useState(distro.kind === "cloud");
  const profiles = useStore((s) => s.profiles);
  const [profile, setProfile] = useState<string | null>(null);
  const [preset, setPreset] = useState<string | null>(null);
  const [cap, setCap] = useState<HostCapacity | null>(null);

  useEffect(() => {
    api.hostCapacity().then(setCap).catch(() => {});
  }, []);

  const hostCpus = cap?.cpus || navigator.hardwareConcurrency || 8;
  const hostMem = cap?.memory_mb || 8192;
  // Leave a third of the host's memory for Windows, the compositor and the
  // app itself; a machine that swaps the host is worse than a smaller one.
  const ramCeiling = Math.max(2048, Math.floor((hostMem * 0.66) / 1024) * 1024);
  const presets = useMemo(() => {
    const cores = Math.max(2, hostCpus - 2);
    return [
      {
        id: "daily",
        k: "Everyday",
        s: `${Math.min(4096, ramCeiling) / 1024} GB · ${Math.min(4, hostCpus)} vCPU`,
        ram: Math.min(4096, ramCeiling),
        cpus: Math.min(4, hostCpus),
      },
      {
        id: "work",
        k: "Work",
        s: `${Math.min(8192, ramCeiling) / 1024} GB · ${Math.min(6, cores)} vCPU`,
        ram: Math.min(8192, ramCeiling),
        cpus: Math.min(6, cores),
      },
      {
        id: "3d",
        k: "3D & CAD",
        s: `${ramCeiling / 1024} GB · ${Math.min(8, cores)} vCPU`,
        ram: ramCeiling,
        cpus: Math.min(8, cores),
      },
    ];
  }, [hostCpus, ramCeiling]);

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
        profile,
      });
      await refreshVms();
      onClose();
      await startVm(vm.id);
      if (withDesktop && isCloud) {
        api.provisionDesktop(vm.id).catch((e) => toast(String(e), "error"));
      }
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
          {qemu?.found === false && (
            <div
              style={{
                display: "flex",
                alignItems: "center",
                gap: 11,
                padding: "11px 13px",
                marginBottom: 16,
                borderRadius: 10,
                border: "1px solid rgba(251,191,36,0.3)",
                background: "rgba(251,191,36,0.06)",
                fontSize: 12.5,
              }}
            >
              <AlertTriangle size={16} style={{ color: "var(--amber)", flex: "none" }} />
              <div style={{ flex: 1 }}>
                <b style={{ fontWeight: 600 }}>QEMU is missing.</b>{" "}
                <span style={{ color: "var(--text-2)" }}>
                  Install it once and this dialog can create the machine.
                </span>
              </div>
              <button
                className="btn sm primary"
                onClick={() => installQemu()}
                disabled={installingQemu}
              >
                {installingQemu ? (
                  <Loader2 size={13} className="spin" />
                ) : (
                  <Download size={13} />
                )}
                {installingQemu ? "Installing…" : "Install QEMU"}
              </button>
            </div>
          )}

          <div className="field">
            <label>Name</label>
            <input className="input" value={name} onChange={(e) => setName(e.target.value)} />
          </div>

          <div className="field">
            <label>Preset</label>
            <div className="kit-grid" style={{ gridTemplateColumns: "repeat(3, minmax(0, 1fr))" }}>
              {presets.map((p) => (
                <button
                  key={p.id}
                  type="button"
                  className={`kit ${preset === p.id ? "active" : ""}`}
                  onClick={() => {
                    setPreset(p.id);
                    setRam(p.ram);
                    setCpus(p.cpus);
                  }}
                >
                  <div className="k">{p.k}</div>
                  <div className="s">{p.s}</div>
                </button>
              ))}
            </div>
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
                max={Math.max(2048, ramCeiling)}
                step={1024}
                value={Math.min(ram, Math.max(2048, ramCeiling))}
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
                max={Math.max(2, hostCpus)}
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

          {profiles.length > 0 && (
            <div className="field">
              <label>Start with a kit</label>
              <div className="kit-grid">
                <button
                  type="button"
                  className={`kit ${profile === null ? "active" : ""}`}
                  onClick={() => setProfile(null)}
                >
                  <div className="k">Nothing yet</div>
                  <div className="s">A clean machine.</div>
                </button>
                {profiles.map((p) => (
                  <button
                    key={p.id}
                    type="button"
                    className={`kit ${profile === p.id ? "active" : ""}`}
                    onClick={() => setProfile(p.id)}
                    title={p.packages.join(", ")}
                  >
                    <div className="k">{p.name}</div>
                    <div className="s">{p.blurb}</div>
                  </button>
                ))}
              </div>
            </div>
          )}

          {isCloud && (
            <label className="check-row">
              <input
                type="checkbox"
                checked={withDesktop}
                onChange={(e) => setWithDesktop(e.target.checked)}
              />
              <div>
                <div className="k">Set up a GNOME desktop</div>
                <div className="s">
                  Installs after the first boot, about 1.5 GB inside the machine. Leave
                  it off for a server.
                </div>
              </div>
            </label>
          )}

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
              ? withDesktop
                ? `Boots as ${settings?.guest_user ?? "anyos"}, then installs the desktop automatically.`
                : `Boots to a console as ${settings?.guest_user ?? "anyos"}.`
              : "Boots the live desktop straight from the ISO."}
          </div>
        </div>

        <div className="modal-foot">
          <button className="btn ghost" onClick={onClose} disabled={creating}>
            Cancel
          </button>
          <button
            className="btn primary"
            onClick={create}
            disabled={creating || qemu?.found === false}
          >
            {creating ? <Loader2 size={15} className="spin" /> : <Rocket size={15} />}
            {creating ? "Creating…" : "Create & Start"}
          </button>
        </div>
      </div>
    </div>
  );
}
