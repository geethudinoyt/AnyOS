import { useState } from "react";
import { openPath } from "@tauri-apps/plugin-opener";
import {
  Play,
  Square,
  Trash2,
  MemoryStick,
  Cpu,
  HardDrive,
  MonitorPlay,
  MonitorSmartphone,
  TerminalSquare,
  FolderOpen,
  Loader2,
  ArrowDownToLine,
  ArrowUpFromLine,
  Compass,
} from "lucide-react";
import { useStore } from "../lib/store";
import { api } from "../lib/api";
import { DistroOrb } from "../components/DistroOrb";
import type { Vm } from "../types";

export function Library({ onBrowse }: { onBrowse: () => void }) {
  const vms = useStore((s) => s.vms);
  const catalog = useStore((s) => s.catalog);
  const startVm = useStore((s) => s.startVm);
  const stopVm = useStore((s) => s.stopVm);
  const deleteVm = useStore((s) => s.deleteVm);
  const openDisplay = useStore((s) => s.openDisplay);
  const openTerminal = useStore((s) => s.openTerminal);
  const busy = useStore((s) => s.busy);
  const provision = useStore((s) => s.provision);
  const health = useStore((s) => s.health);
  const notices = useStore((s) => s.notices);
  const settings = useStore((s) => s.settings);
  const toast = useStore((s) => s.toast);
  // Deleting a machine throws away a disk, so it takes two clicks. An inline
  // confirmation keeps the gesture on the card instead of throwing up a dialog.
  const [confirming, setConfirming] = useState<string | null>(null);
  const [desktopFor, setDesktopFor] = useState<string | null>(null);

  const installDesktop = (id: string) => {
    api.provisionDesktop(id).catch((e) => toast(String(e), "error"));
  };

  const accentFor = (vm: Vm) =>
    catalog.find((c) => c.id === vm.distro_id)?.accent ?? "#8a8a93";

  if (vms.length === 0) {
    return (
      <div className="page">
        <div className="empty">
          <div className="empty-orb">
            <MonitorPlay size={36} strokeWidth={1.4} />
          </div>
          <h3>No machines yet</h3>
          <p>
            Pick a Linux distro and AnyOS downloads it, boots it, and hands you a
            running desktop. No installers. No config files.
          </p>
          <button className="btn primary" onClick={onBrowse}>
            <Compass size={16} /> Browse distros
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="page fade-in">
      <div className="page-head">
        <div>
          <div className="page-title">Library</div>
          <div className="page-sub">
            {vms.length} machine{vms.length === 1 ? "" : "s"} ·{" "}
            {vms.filter((v) => v.running).length} running
          </div>
        </div>
        <button className="btn" onClick={onBrowse}>
          <Compass size={15} /> Add a distro
        </button>
      </div>

      <div className="vm-grid">
        {vms.map((vm) => {
          const accent = accentFor(vm);
          return (
            <div className="card vm-card" key={vm.id}>
              <div
                className="glow"
                style={{
                  background: `radial-gradient(420px 150px at 18% 0%, ${accent}26, transparent 70%)`,
                }}
              />
              <div className="vm-card-body">
                <div className="vm-top">
                  <DistroOrb name={vm.distro_name} accent={accent} distroId={vm.distro_id} />
                  <div style={{ flex: 1, minWidth: 0 }}>
                    <div
                      className="vm-name"
                      title={`Console login: ${
                        settings?.guest_user ?? "anyos"
                      } / ${vm.guest_password || "anyos"}`}
                    >
                      {vm.name}
                    </div>
                    <div className="vm-meta">{vm.distro_name}</div>
                  </div>
                  <span
                    className={`status-pill ${
                      vm.suspended ? "suspended" : vm.running ? "running" : "stopped"
                    }`}
                  >
                    <span className="dot" />
                    {vm.suspended ? "Suspended" : vm.running ? "Running" : "Stopped"}
                  </span>
                </div>
                <div className="vm-specs">
                  <span className="spec">
                    <MemoryStick size={13} /> {(vm.memory_mb / 1024).toFixed(0)} GB
                  </span>
                  <span className="spec">
                    <Cpu size={13} /> {vm.cpus} vCPU
                  </span>
                  <span className="spec">
                    <HardDrive size={13} /> {vm.disk_gb} GB
                  </span>
                </div>

                {(() => {
                  const h = health[vm.id];
                  if (!h) return null;
                  const used = Math.max(0, h.mem_total - h.mem_avail);
                  const cpu = Math.min(100, Math.round((h.load1 / Math.max(1, h.cpus)) * 100));
                  const free = h.disk_free / 1024 ** 3;
                  return (
                    <div className="vm-health" title={`${h.os} · uptime ${Math.floor(h.uptime / 3600)}h`}>
                      <span className="live-dot" />
                      <span>CPU {cpu}%</span>
                      <span>
                        RAM {(used / 1024 ** 3).toFixed(1)}/{(h.mem_total / 1024 ** 3).toFixed(1)} GB
                      </span>
                      <span>{free.toFixed(0)} GB free</span>
                      {(() => {
                        const n = notices[vm.id];
                        if (!n) return null;
                        return (
                          <>
                            {n.updates > 0 && (
                              <span className="notice" title="Package updates are waiting inside the machine">
                                {n.updates} updates
                              </span>
                            )}
                            {n.reboot_required && (
                              <span className="notice" title="The machine wants a restart">
                                restart required
                              </span>
                            )}
                            {n.failed_units > 0 && (
                              <span className="notice bad" title="systemd units have failed">
                                {n.failed_units} failed
                              </span>
                            )}
                          </>
                        );
                      })()}
                    </div>
                  );
                })()}
              </div>
              <div className="vm-actions">
                {confirming === vm.id ? (
                  <>
                    <span className="confirm-q">
                      Delete this machine and its {vm.disk_gb} GB disk?
                    </span>
                    <div style={{ flex: 1 }} />
                    <button className="btn sm ghost" onClick={() => setConfirming(null)}>
                      Cancel
                    </button>
                    <button
                      className="btn sm danger"
                      onClick={() => {
                        setConfirming(null);
                        deleteVm(vm.id);
                      }}
                    >
                      <Trash2 size={13} /> Delete
                    </button>
                  </>
                ) : desktopFor === vm.id ? (
                  <>
                    <span className="confirm-q">
                      Install a GNOME desktop in this machine? About 1.5 GB inside the
                      guest.
                    </span>
                    <div style={{ flex: 1 }} />
                    <button className="btn sm ghost" onClick={() => setDesktopFor(null)}>
                      Cancel
                    </button>
                    <button
                      className="btn sm primary"
                      onClick={() => {
                        setDesktopFor(null);
                        installDesktop(vm.id);
                      }}
                    >
                      <MonitorSmartphone size={13} /> Install
                    </button>
                  </>
                ) : (
                  <>
                    {vm.suspended ? (
                      <button
                        className="btn sm primary"
                        disabled={busy[vm.id]}
                        onClick={() => startVm(vm.id)}
                      >
                        <Play size={14} /> Resume
                      </button>
                    ) : vm.running ? (
                      <>
                        <button className="btn sm primary" onClick={() => openDisplay(vm.id)}>
                          <MonitorPlay size={14} /> Open
                        </button>
                        <button className="btn sm ghost" onClick={() => stopVm(vm.id)}>
                          <Square size={12} /> Stop
                        </button>
                      </>
                    ) : (
                      <button
                        className="btn sm primary"
                        disabled={busy[vm.id]}
                        onClick={() => startVm(vm.id)}
                      >
                        <Play size={14} /> Start
                      </button>
                    )}

                    {vm.running && provision[vm.id]?.status === "running" ? (
                      <span className="provision-chip" title={provision[vm.id].message}>
                        <Loader2 size={12} className="spin" />
                        {provision[vm.id].message || "Installing…"}
                      </span>
                    ) : vm.running && provision[vm.id]?.status === "done" ? (
                      <span className="provision-chip done" title="A desktop is installed">
                        <MonitorSmartphone size={12} /> Desktop ready
                      </span>
                    ) : (
                      vm.running && (
                        <button
                          className="btn sm ghost"
                          title="Install a GNOME desktop in the guest"
                          onClick={() => setDesktopFor(vm.id)}
                        >
                          <MonitorSmartphone size={13} /> Desktop
                        </button>
                      )
                    )}

                    <div style={{ flex: 1 }} />

                    <button
                      className="btn sm ghost"
                      title="Open a terminal in the machine"
                      onClick={() => openTerminal(vm.id)}
                    >
                      <TerminalSquare size={13} />
                    </button>
                    <button
                      className="btn sm ghost"
                      title="Collect files from the machine into this folder"
                      onClick={async () => {
                        try {
                          const n = await api.syncShare(vm.id, "pull");
                          toast(
                            n > 0
                              ? `${n} item${n === 1 ? "" : "s"} saved from the machine`
                              : "The machine's AnyOS folder is empty",
                            "success",
                          );
                        } catch (e) {
                          toast(String(e), "error");
                        }
                      }}
                    >
                      <ArrowDownToLine size={13} />
                    </button>
                    <button
                      className="btn sm ghost"
                      title="Send files from this folder into the machine"
                      onClick={async () => {
                        try {
                          const n = await api.syncShare(vm.id, "push");
                          toast(
                            n > 0
                              ? `${n} item${n === 1 ? "" : "s"} sent into the machine`
                              : "The shared folder is empty",
                            "success",
                          );
                        } catch (e) {
                          toast(String(e), "error");
                        }
                      }}
                    >
                      <ArrowUpFromLine size={13} />
                    </button>
                    <button
                      className="btn sm ghost"
                      title="Open shared folder on this PC"
                      onClick={() =>
                        api
                          .vmShareDir(vm.id)
                          .then((p) => openPath(p))
                          .catch((e) => toast(String(e), "error"))
                      }
                    >
                      <FolderOpen size={14} />
                    </button>
                    <button
                      className="btn sm ghost"
                      title="Delete"
                      onClick={() => setConfirming(vm.id)}
                    >
                      <Trash2 size={14} />
                    </button>
                  </>
                )}
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}

