import { lazy, Suspense, useEffect, useState, type ReactNode } from "react";
import {
  Activity,
  PauseCircle,
  Play,
  RefreshCcw,
  WifiOff,
  Square,
  Trash2,
  MemoryStick,
  Cpu,
  HardDrive,
  Archive,
  MonitorPlay,
  MonitorSmartphone,
  TerminalSquare,
  FolderOpen,
  Loader2,
  ArrowDownToLine,
  ArrowUpFromLine,
  Compass,
  Network,
  ShieldAlert,
  SlidersHorizontal,
  Rocket,
  Wrench,
  FileJson,
  FolderInput,
  Wand2,
  GraduationCap,
  RotateCcw,
} from "lucide-react";
import { useStore } from "../lib/store";
import { api } from "../lib/api";
import { DistroOrb } from "../components/DistroOrb";
import { ChooseLinux } from "../components/ChooseLinux";
import { HelpButton } from "../components/HelpButton";
import type { InsightTab } from "../components/InsightModal";
import type { AppEntry, Vm, VmHealth } from "../types";

// Dialogs are loaded the first time a card action opens them; they do not
// weigh down the Library's first paint.
const TuneModal = lazy(() =>
  import("../components/TuneModal").then((m) => ({ default: m.TuneModal })),
);
const PortsModal = lazy(() =>
  import("../components/PortsModal").then((m) => ({ default: m.PortsModal })),
);
const BackupsModal = lazy(() =>
  import("../components/BackupsModal").then((m) => ({ default: m.BackupsModal })),
);
const InsightModal = lazy(() =>
  import("../components/InsightModal").then((m) => ({ default: m.InsightModal })),
);
const MachineToolsModal = lazy(() =>
  import("../components/MachineToolsModal").then((m) => ({ default: m.MachineToolsModal })),
);
const ImportMachineModal = lazy(() =>
  import("../components/MachineToolsModal").then((m) => ({ default: m.ImportMachineModal })),
);
const RecipesModal = lazy(() =>
  import("../components/RecipesModal").then((m) => ({ default: m.RecipesModal })),
);
const PlannerModal = lazy(() =>
  import("../components/PlannerModal").then((m) => ({ default: m.PlannerModal })),
);

export function Library({ onBrowse }: { onBrowse: () => void }) {
  const vms = useStore((s) => s.vms);
  const catalog = useStore((s) => s.catalog);
  const startVm = useStore((s) => s.startVm);
  const stopVm = useStore((s) => s.stopVm);
  const deleteVm = useStore((s) => s.deleteVm);
  const refreshVms = useStore((s) => s.refreshVms);
  const openDisplay = useStore((s) => s.openDisplay);
  const openTerminal = useStore((s) => s.openTerminal);
  const busy = useStore((s) => s.busy);
  const provision = useStore((s) => s.provision);
  const health = useStore((s) => s.health);
  const settings = useStore((s) => s.settings);
  const bootstrap = useStore((s) => s.bootstrap);
  const startWorkbench = useStore((s) => s.startWorkbench);
  const toast = useStore((s) => s.toast);
  const [tuning, setTuning] = useState<Vm | null>(null);
  const [toolsFor, setToolsFor] = useState<Vm | null>(null);
  const [importOpen, setImportOpen] = useState(false);
  const [recipesOpen, setRecipesOpen] = useState(false);
  const [plannerOpen, setPlannerOpen] = useState(false);
  const [tutorialBusy, setTutorialBusy] = useState(false);
  const [tutorialReset, setTutorialReset] = useState<string | null>(null);
  const [portsFor, setPortsFor] = useState<string | null>(null);
  const [backupsOpen, setBackupsOpen] = useState<{ vmId: string | null } | null>(null);
  const [insightFor, setInsightFor] = useState<{ vmId: string; tab: InsightTab } | null>(null);
  const [safeFor, setSafeFor] = useState<string | null>(null);
  const [vmHealth, setVmHealth] = useState<Record<string, VmHealth>>({});
  const [appCatalog, setAppCatalog] = useState<AppEntry[]>([]);
  const [installedApps, setInstalledApps] = useState<Record<string, string[]>>({});

  const openInsight = (vm: Vm, tab: InsightTab = "performance") =>
    setInsightFor({ vmId: vm.id, tab });

  // Health badges (item 108): cheap poll of local state plus one short agent
  // probe per running machine. Polled here rather than in the global store so
  // other screens never pay for it.
  useEffect(() => {
    let alive = true;
    const load = () => {
      api
        .listVmHealth()
        .then((list) => {
          if (!alive) return;
          const next: Record<string, VmHealth> = {};
          for (const h of list) next[h.vm_id] = h;
          setVmHealth(next);
        })
        .catch(() => {});
    };
    load();
    const timer = window.setInterval(load, 7000);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, [vms.length, vms.filter((v) => v.running).length]);

  // App shortcuts on running machine cards: read the apps installed through
  // AnyOS into each machine and show one-click launchers for GUI apps.
  useEffect(() => {
    api.listApps().then(setAppCatalog).catch(() => {});
  }, []);

  const runningIdsKey = vms
    .filter((v) => v.running && !v.builder)
    .map((v) => v.id)
    .join(",");
  useEffect(() => {
    if (!runningIdsKey) {
      setInstalledApps({});
      return;
    }
    let alive = true;
    const ids = runningIdsKey.split(",");
    const load = async () => {
      const next: Record<string, string[]> = {};
      await Promise.all(
        ids.map(async (id) => {
          next[id] = await api.listInstalledApps(id).catch(() => []);
        }),
      );
      if (alive) setInstalledApps(next);
    };
    void load();
    const timer = window.setInterval(() => void load(), 12000);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, [runningIdsKey]);

  // Deleting a machine throws away a disk, so it takes two clicks. An inline
  // confirmation keeps the gesture on the card instead of throwing up a dialog.
  const [confirming, setConfirming] = useState<string | null>(null);
  const [shredDelete, setShredDelete] = useState(false);
  const [desktopFor, setDesktopFor] = useState<string | null>(null);

  const installDesktop = (id: string) => {
    api.provisionDesktop(id).catch((e) => toast(String(e), "error"));
  };

  const startTutorial = async () => {
    if (tutorialBusy) return;
    setTutorialBusy(true);
    try {
      const created = await api.createTutorialVm();
      await refreshVms();
      if (created.running) openDisplay(created.id);
      else await startVm(created.id);
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setTutorialBusy(false);
    }
  };

  const resetTutorial = async (vm: Vm) => {
    if (tutorialReset) return;
    setTutorialReset(vm.id);
    try {
      if (vm.running) await stopVm(vm.id);
      const msg = await api.resetVmNow(vm.id);
      await refreshVms();
      toast(msg, "success");
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setTutorialReset(null);
    }
  };

  // One-click GNOME provisioning currently uses apt and is only offered on
  // Debian/Ubuntu-family cloud images. Other distros stay honest: use the ISO
  // desktop editions or AnyOS Workbench.
  const supportsAptDesktop = (vm: Vm) =>
    /ubuntu|debian|mint|kali|pop|zorin/i.test(`${vm.distro_id} ${vm.distro_name}`);

  const accentFor = (vm: Vm) =>
    catalog.find((c) => c.id === vm.distro_id)?.accent ?? "#8a8a93";

  // The headless AnyOS Builder belongs to anyos-build. Keep it out of the
  // person's machine list (and out of the Library's counts) so the Library is
  // about their own Linux machines. It is still visible to `anyos-build`.
  const personalVms = vms.filter((v) => !v.builder);
  const builderVm = vms.find((v) => v.builder);

  if (personalVms.length === 0) {
    return (
      <div className="page fade-in">
        <div className="page-head">
          <div>
            <div className="page-title">Library</div>
            <div className="page-sub">
              {bootstrap?.engine_installed
                ? "Choose your first Linux - only what you pick is downloaded."
                : "Getting things ready..."}
              {builderVm?.running ? "  Your AI build worker is running in the background." : ""}
            </div>
          </div>
          <div style={{ display: "flex", gap: 8 }}>
            <button
              className="btn"
              onClick={() => void startTutorial()}
              disabled={tutorialBusy}
              title="Create and start the built-in first-hour tutorial VM"
            >
              {tutorialBusy ? <Loader2 size={15} className="spin" /> : <GraduationCap size={15} />} Tutorial
            </button>
            <button className="btn" onClick={() => setPlannerOpen(true)} title="Plan it in words">
              <Wand2 size={15} /> Plan
            </button>
            <HelpButton topic="first-hour" />
            <button className="btn" onClick={onBrowse}>
              <Compass size={15} /> Browse all distros
            </button>
          </div>
        </div>
        <ChooseLinux onBrowse={onBrowse} />
      </div>
    );
  }

  return (
    <div className="page fade-in">
      <div className="page-head">
        <div>
          <div className="page-title">Library</div>
          <div className="page-sub">
            {personalVms.length} machine{personalVms.length === 1 ? "" : "s"} -{" "}
            {personalVms.filter((v) => v.running).length} running
            {builderVm?.running ? " - AI build worker running" : ""}
          </div>
        </div>
        <div style={{ display: "flex", gap: 8 }}>
          {bootstrap?.ready && bootstrap.workbench_installed && !personalVms.some((v) => v.source_kind === "workbench") && (
            <button className="btn" onClick={() => void startWorkbench()}>
              <Play size={14} /> New Workbench PC
            </button>
          )}
          <button className="btn" onClick={() => setBackupsOpen({ vmId: null })}>
            <Archive size={15} /> Backups
          </button>
          <button
            className="btn"
            onClick={() => void startTutorial()}
            disabled={tutorialBusy}
            title="Create or open the built-in first-hour tutorial VM (resets on demand)"
          >
            {tutorialBusy ? <Loader2 size={15} className="spin" /> : <GraduationCap size={15} />} Tutorial
          </button>
          <button className="btn" onClick={() => setPlannerOpen(true)} title="Describe what you want in plain English">
            <Wand2 size={15} /> Plan
          </button>
          <button className="btn" onClick={() => setRecipesOpen(true)} title="Save or apply setup recipes (packs, apps and role)">
            <FileJson size={15} /> Recipes
          </button>
          <button className="btn" onClick={() => setImportOpen(true)} title="Import a machine archive, OVA or preset">
            <FolderInput size={15} /> Import
          </button>
          <button className="btn" onClick={onBrowse}>
            <Compass size={15} /> Add a distro
          </button>
          <HelpButton topic="first-hour" />
        </div>
      </div>

      <div className="vm-grid">
        {personalVms.map((vm) => {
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
                    <div className="vm-meta">
                      {vm.distro_name}
                      {vm.tutorial ? " ? Tutorial (resets on shutdown)" : ""}
                    </div>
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
                  const h = vmHealth[vm.id];
                  const showHealth = vm.running && h && h.status !== "stopped";
                  const chips: ReactNode[] = [];
                  if (showHealth && h) {
                    chips.push(
                      <button
                        key="health"
                        className={`health-chip ${h.status}`}
                        title={
                          h.reasons.length > 0
                            ? `${h.reasons.join(" · ")} — click for details`
                            : "Everything looks healthy — click for live performance"
                        }
                        onClick={() => openInsight(vm, "performance")}
                      >
                        <span className="dot" />
                        {h.label}
                        {h.reasons.length > 0 ? ` · ${h.reasons[0]}` : ""}
                      </button>,
                    );
                  }
                  if (vm.safe_mode) {
                    chips.push(
                      <span
                        key="safe"
                        className="health-chip safe"
                        title="Safe mode: shared-folder sync, port forwards, audio and starter extras are off"
                      >
                        <ShieldAlert size={11} /> Safe mode
                      </span>,
                    );
                  }
                  if (vm.offline) {
                    chips.push(
                      <span
                        key="offline"
                        className="health-chip offline"
                        title="Offline practice machine — internet and LAN access is blocked inside Linux"
                      >
                        <WifiOff size={11} /> Offline
                      </span>,
                    );
                  }
                  if (vm.ephemeral) {
                    chips.push(
                      <span
                        key="ephemeral"
                        className="health-chip ephemeral"
                        title="Ephemeral machine — resets to a clean disk on every shutdown"
                      >
                        <RefreshCcw size={11} /> Ephemeral
                      </span>,
                    );
                  }
                  if (vm.sync_paused) {
                    chips.push(
                      <span
                        key="sync-paused"
                        className="health-chip paused"
                        title="Shared-folder sync is paused — use Sharing in Machine insights to resume"
                      >
                        <PauseCircle size={11} /> Sync paused
                      </span>,
                    );
                  }
                  if (chips.length === 0) return null;
                  return <div className="vm-badges">{chips}</div>;
                })()}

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

                {(() => {
                  if (!vm.running) return null;
                  const ids = installedApps[vm.id] ?? [];
                  const launchable = ids
                    .map((id) => appCatalog.find((a) => a.id === id))
                    .filter((a): a is AppEntry => !!a && !!a.exec)
                    .slice(0, 4);
                  if (launchable.length === 0) return null;
                  return (
                    <div className="vm-apps" aria-label={`Apps installed in ${vm.name}`}>
                      {launchable.map((app) => (
                        <button
                          key={app.id}
                          type="button"
                          className="vm-app-shortcut"
                          title={`Open ${app.name} on the ${vm.name} desktop`}
                          aria-label={`Open ${app.name} in ${vm.name}`}
                          onClick={() => {
                            api
                              .launchApp(vm.id, app.id)
                              .then((msg) => {
                                toast(msg, "success");
                                openDisplay(vm.id);
                              })
                              .catch((e) => toast(String(e), "error"));
                          }}
                        >
                          <Rocket size={11} /> {app.name}
                        </button>
                      ))}
                    </div>
                  );
                })()}
              </div>
              <div className="vm-actions">
                {confirming === vm.id ? (
                  <>
                    <span className="confirm-q">
                      Delete this machine and its {vm.disk_gb} GB disk?{" "}
                      <label className="confirm-check" title="Overwrites the disk file with random data before removing it, so the data inside Linux cannot be recovered">
                        <input
                          type="checkbox"
                          checked={shredDelete}
                          onChange={(e) => setShredDelete(e.target.checked)}
                        />
                        Securely erase the disk (overwrites data first)
                      </label>
                    </span>
                    <div style={{ flex: 1 }} />
                    <button className="btn sm ghost" onClick={() => setConfirming(null)}>
                      Cancel
                    </button>
                    <button
                      className="btn sm danger"
                      onClick={() => {
                        setConfirming(null);
                        deleteVm(vm.id, shredDelete);
                      }}
                    >
                      <Trash2 size={13} /> {shredDelete ? "Erase & delete" : "Delete"}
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
                ) : safeFor === vm.id ? (
                  <>
                    <span className="confirm-q">
                      Start in Safe mode? Shared-folder sync, port forwards, audio and starter
                      extras stay off for this session, and the software display is used.
                    </span>
                    <div style={{ flex: 1 }} />
                    <button className="btn sm ghost" onClick={() => setSafeFor(null)}>
                      Cancel
                    </button>
                    <button
                      className="btn sm primary"
                      disabled={busy[vm.id]}
                      onClick={() => {
                        setSafeFor(null);
                        useStore.getState().startVm(vm.id, true);
                      }}
                    >
                      <ShieldAlert size={13} /> Start Safe mode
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
                      <>
                        <button
                          className="btn sm primary"
                          disabled={busy[vm.id]}
                          onClick={() => startVm(vm.id)}
                        >
                          <Play size={14} /> Start
                        </button>
                        <button
                          className="btn sm ghost"
                          disabled={busy[vm.id]}
                          title="Start in Safe mode: no shared-folder sync, port forwards, audio or starter extras"
                          onClick={() => setSafeFor(vm.id)}
                        >
                          <ShieldAlert size={13} /> Safe mode
                        </button>
                      </>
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
                    <button
                      className="btn sm ghost"
                      title="Machine insights: live performance, processes, storage, disk health and self-test"
                      aria-label="Machine insights: live performance, processes, storage, disk health and self-test"
                      onClick={() => openInsight(vm)}
                    >
                      <Activity size={13} />
                    </button>
                    <button
                      className="btn sm ghost"
                      title="Tune memory, processors and disk"
                      aria-label="Tune memory, processors and disk"
                      onClick={() => setTuning(vm)}
                    >
                      <SlidersHorizontal size={13} />
                    </button>
                    <button
                      className="btn sm ghost"
                      title="Restore points & full backups"
                      aria-label="Restore points and full backups"
                      onClick={() => setBackupsOpen({ vmId: vm.id })}
                    >
                      <Archive size={13} />
                    </button>
                    <button
                      className="btn sm ghost"
                      title="Forward ports from Linux to this PC"
                      aria-label="Forward ports from Linux to this PC"
                      onClick={() => setPortsFor(vm.id)}
                    >
                      <Network size={13} />
                    </button>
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
                    {vm.tutorial && (
                      <button
                        className="btn sm ghost"
                        title="Reset tutorial to a clean disk"
                        aria-label="Reset tutorial to a clean disk"
                        onClick={() => void resetTutorial(vm)}
                        disabled={tutorialReset === vm.id}
                      >
                        {tutorialReset === vm.id ? (
                          <Loader2 size={13} className="spin" />
                        ) : (
                          <RotateCcw size={13} />
                        )}
                      </button>
                    )}
                    <button
                      className="btn sm ghost"
                      title="Machine tools: rename, clone, export, role preset and starter projects"
                      aria-label="Machine tools: rename, clone, export, role preset and starter projects"
                      onClick={() => setToolsFor(vm)}
                    >
                      <Wrench size={13} />
                    </button>
                    <button
                      className="btn sm ghost danger-ghost"
                      title="Delete this machine"
                      aria-label="Delete this machine"
                      onClick={() => {
                        setShredDelete(false);
                        setConfirming(vm.id);
                      }}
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
      <Suspense fallback={null}>
        {tuning && <TuneModal vm={tuning} onClose={() => setTuning(null)} />}
        {insightFor &&
          (() => {
            const target = vms.find((v) => v.id === insightFor.vmId);
            if (!target) return null;
            return (
              <InsightModal
                key={`${target.id}-${insightFor.tab}`}
                vm={target}
                initialTab={insightFor.tab}
                onClose={() => setInsightFor(null)}
                onTune={() => {
                  setInsightFor(null);
                  setTuning(target);
                }}
              />
            );
          })()}
        {portsFor && <PortsModal vmId={portsFor} onClose={() => setPortsFor(null)} />}
        {backupsOpen && (
          <BackupsModal vmId={backupsOpen.vmId} onClose={() => setBackupsOpen(null)} />
        )}
        {toolsFor && <MachineToolsModal vm={toolsFor} onClose={() => setToolsFor(null)} />}
        {importOpen && <ImportMachineModal onClose={() => setImportOpen(false)} />}
        {recipesOpen && <RecipesModal onClose={() => setRecipesOpen(false)} />}
        {plannerOpen && <PlannerModal onClose={() => setPlannerOpen(false)} />}
      </Suspense>
    </div>
  );
}

