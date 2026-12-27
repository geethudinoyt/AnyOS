import { useEffect, useState } from "react";
import {
  Play,
  Square,
  Trash2,
  MemoryStick,
  Cpu,
  HardDrive,
  Camera,
  GraduationCap,
  History,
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
import { ask } from "@tauri-apps/plugin-dialog";
import { api } from "../lib/api";
import { navigate } from "../lib/router";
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
  const settings = useStore((s) => s.settings);
  const bootstrap = useStore((s) => s.bootstrap);
  const startWorkbench = useStore((s) => s.startWorkbench);
  const toast = useStore((s) => s.toast);
  const [points, setPoints] = useState<Record<string, boolean>>({});

  // Ask once per stopped machine whether it already has a restore point, so
  // the Go back button only appears when there is something to go back to.
  useEffect(() => {
    const stopped = vms.filter((v) => !v.running && points[v.id] === undefined);
    if (!stopped.length) return;
    stopped.forEach(async (v) => {
      const rp = await api.restorePoint(v.id).catch(() => null);
      setPoints((p) => ({ ...p, [v.id]: rp?.exists ?? false }));
    });
  }, [vms, points]);

  const savePoint = async (vm: Vm) => {
    try {
      await api.saveRestorePoint(vm.id);
      setPoints((p) => ({ ...p, [vm.id]: true }));
      toast("Restore point saved — use Go back if something breaks", "success");
    } catch (e) {
      toast(String(e), "error");
    }
  };

  const goBack = async (vm: Vm) => {
    const yes = await ask(
      `Go back to the restore point on ${vm.name}? Anything changed since then will be lost.`,
      { title: "Go back", kind: "warning" },
    );
    if (!yes) return;
    try {
      await api.goBack(vm.id);
      toast("Machine restored to the restore point", "success");
    } catch (e) {
      toast(String(e), "error");
    }
  };
  // Deleting a machine throws away a disk, so it takes two clicks. An inline
  // confirmation keeps the gesture on the card instead of throwing up a dialog.
  const [confirming, setConfirming] = useState<string | null>(null);
  const [desktopFor, setDesktopFor] = useState<string | null>(null);

  const installDesktop = (id: string) => {
    api.provisionDesktop(id).catch((e) => toast(String(e), "error"));
  };

  // One-click GNOME provisioning currently uses apt and is only offered on
  // Debian/Ubuntu-family cloud images. Other distros stay honest: use the ISO
  // desktop editions or AnyOS Workbench.
  const supportsAptDesktop = (vm: Vm) =>
    /ubuntu|debian|mint|kali|pop|zorin/i.test(`${vm.distro_id} ${vm.distro_name}`);

  const accentFor = (vm: Vm) =>
    catalog.find((c) => c.id === vm.distro_id)?.accent ?? "#8a8a93";

  // Desktop images, so a first machine boots into a GUI instead of a console.
  const firstPicks = ["ubuntu-desktop-2404", "linux-mint-22", "zorin-17"]
    .map((id) => catalog.find((d) => d.id === id))
    .filter((d): d is NonNullable<typeof d> => !!d);

  if (vms.length === 0) {
    return (
      <div className="page fade-in">
        <div className="welcome">
          <div className="welcome-head">
            <div className="empty-orb">
              <MonitorPlay size={34} strokeWidth={1.4} />
            </div>
            <h3>{bootstrap?.ready ? "Your Linux PC is ready" : "Your first Linux machine"}</h3>
            <p>
              {bootstrap?.ready
                ? "AnyOS Workbench is installed and checked. Open your Linux desktop to browse, write code, make things and learn — everything runs inside AnyOS, never on Windows itself."
                : "Choose a Linux system and AnyOS will download, verify and start it for you."}
            </p>
          </div>
          <div className="welcome-steps">
            {bootstrap?.ready ? (
              <>
                <div className="welcome-step">
                  <span className="num">1</span>
                  <div>
                    <b>Open your ready Linux PC</b>
                    <span>
                      Workbench is already installed, checked and waiting. It starts in seconds.
                    </span>
                  </div>
                </div>
                <div className="welcome-step">
                  <span className="num">2</span>
                  <div>
                    <b>Your files stay with you</b>
                    <span>
                      Everything in Linux's ~/AnyOS folder appears in your Windows AnyOS folder.
                    </span>
                  </div>
                </div>
                <div className="welcome-step">
                  <span className="num">3</span>
                  <div>
                    <b>Experiment without fear</b>
                    <span>
                      Save a restore point on the machine card, or delete the machine and start
                      fresh — Windows is never touched.
                    </span>
                  </div>
                </div>
              </>
            ) : (
              <>
                <div className="welcome-step">
                  <span className="num">1</span>
                  <div>
                    <b>Pick a distro</b>
                    <span>Ubuntu is the easiest first one — most guides online assume it.</span>
                  </div>
                </div>
                <div className="welcome-step">
                  <span className="num">2</span>
                  <div>
                    <b>It downloads once, then boots</b>
                    <span>You confirm the download first; later machines start from the cache.</span>
                  </div>
                </div>
                <div className="welcome-step">
                  <span className="num">3</span>
                  <div>
                    <b>Experiment without fear</b>
                    <span>Delete or restore a machine without touching Windows.</span>
                  </div>
                </div>
              </>
            )}
          </div>
          <div className="welcome-actions">
            {bootstrap?.ready && (
              <button className="btn primary" onClick={() => void startWorkbench()}>
                <Play size={15} /> Open my Linux PC
              </button>
            )}
            <button className={`btn ${bootstrap?.ready ? "" : "primary"}`} onClick={onBrowse}>
              <Compass size={16} /> Explore other Linux systems
            </button>
            <button className="btn" onClick={() => navigate({ name: "learn" })}>
              <GraduationCap size={15} /> What is Linux?
            </button>
          </div>
          {firstPicks.length > 0 && (
            <div className="welcome-picks">
              <span>Boots straight to a desktop:</span>
              {firstPicks.map((d) => (
                <button
                  key={d.id}
                  className="welcome-pick"
                  onClick={() => navigate({ name: "distro", id: d.id })}
                >
                  <DistroOrb
                    name={d.name}
                    accent={d.accent}
                    distroId={d.id}
                    size={20}
                  />
                  {d.name}
                </button>
              ))}
            </div>
          )}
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
        <div style={{ display: "flex", gap: 8 }}>
          {bootstrap?.ready && !vms.some((v) => v.source_kind === "workbench") && (
            <button className="btn" onClick={() => void startWorkbench()}>
              <Play size={14} /> New Workbench PC
            </button>
          )}
          <button className="btn" onClick={onBrowse}>
            <Compass size={15} /> Add a distro
          </button>
        </div>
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
                        vm.guest_user || settings?.guest_user || "anyos"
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
                      vm.running &&
                      supportsAptDesktop(vm) && (
                        <button
                          className="btn sm ghost"
                          title="Install a GNOME desktop in the guest (downloads about 1.5 GB inside Linux)"
                          onClick={() => setDesktopFor(vm.id)}
                        >
                          <MonitorSmartphone size={13} /> Desktop
                        </button>
                      )
                    )}

                    <div className="vm-tools">
                    {!vm.running && (
                      <>
                        <button
                          className="btn sm ghost"
                          title="Save a restore point — taken while the machine is off"
                          aria-label="Save a restore point"
                          onClick={() => savePoint(vm)}
                        >
                          <Camera size={13} />
                        </button>
                        {points[vm.id] && (
                          <button
                            className="btn sm ghost"
                            title="Go back to the restore point"
                            aria-label="Go back to the restore point"
                            onClick={() => goBack(vm)}
                          >
                            <History size={13} />
                          </button>
                        )}
                      </>
                    )}

                    <button
                      className="btn sm ghost"
                      title="Open a terminal in the machine"
                      aria-label="Open a terminal in the machine"
                      onClick={() => openTerminal(vm.id)}
                    >
                      <TerminalSquare size={13} />
                    </button>
                    <button
                      className="btn sm ghost"
                      title="Collect files from the machine into this folder"
                      aria-label="Collect files from the machine"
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
                      aria-label="Send files into the machine"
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
                      aria-label="Open shared folder on this PC"
                      onClick={() =>
                        api
                          .vmShareDir(vm.id)
                          .then((p) => api.openTarget(p))
                          .catch((e) => toast(String(e), "error"))
                      }
                    >
                      <FolderOpen size={14} />
                    </button>
                    <button
                      className="btn sm ghost danger-ghost"
                      title="Delete this machine"
                      aria-label="Delete this machine"
                      onClick={() => setConfirming(vm.id)}
                    >
                      <Trash2 size={13} />
                    </button>
                    </div>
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

