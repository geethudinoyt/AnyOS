import { create } from "zustand";
import { listen } from "@tauri-apps/api/event";
import { api } from "./api";
import type {
  AgentHealth,
  AgentNotices,
  BootstrapStatus,
  Distro,
  DistroProfile,
  QemuStatus,
  Settings,
  SetupEvent,
  StorageExtendResult,
  StorageReport,
  Vm,
} from "../types";

export interface ToastAction {
  label: string;
  run: () => void;
}

export interface Toast {
  id: number;
  msg: string;
  kind: "info" | "error" | "success";
  action?: ToastAction;
}

interface DownloadState {
  downloaded: number;
  total: number;
}

interface Store {
  vms: Vm[];
  catalog: Distro[];
  profiles: DistroProfile[];
  health: Record<string, AgentHealth | null>;
  notices: Record<string, AgentNotices | null>;
  noticesAt: number;
  healthMisses: Record<string, number>;
  healthRepairAt: Record<string, number>;
  diskWarned: Record<string, boolean>;
  qemu: QemuStatus | null;
  bootstrap: BootstrapStatus | null;
  setupEvent: SetupEvent | null;
  setupVmId: string | null;
  setupDismissed: boolean;
  setupRunning: boolean;
  setupError: string | null;
  settings: Settings | null;
  ready: boolean;
  displayVm: string | null;
  terminalVm: string | null;
  downloads: Record<string, DownloadState>;
  toasts: Toast[];
  busy: Record<string, boolean>;
  provision: Record<string, { status: "running" | "done" | "failed"; message: string }>;
  storageAlerts: StorageReport[];

  init: () => Promise<void>;
  refreshQemu: () => Promise<void>;
  refreshBootstrap: () => Promise<BootstrapStatus | null>;
  runBootstrap: () => Promise<void>;
  runEngineSetup: () => Promise<void>;
  installWorkbench: () => Promise<void>;
  afterSetupReady: (vmId?: string | null) => Promise<void>;
  dismissSetup: () => void;
  refreshCatalog: () => Promise<void>;
  refreshHealth: () => Promise<void>;
  refreshNotices: () => Promise<void>;
  refreshVms: () => Promise<void>;
  saveSettings: (s: Settings) => Promise<void>;
  openDisplay: (id: string) => void;
  closeDisplay: () => void;
  openTerminal: (id: string) => void;
  closeTerminal: () => void;
  coachDraft: string | null;
  setCoachDraft: (text: string | null) => void;
  toast: (msg: string, kind?: Toast["kind"], action?: ToastAction) => void;
  dismissToast: (id: number) => void;
  startVm: (id: string, safeMode?: boolean) => Promise<void>;
  startWorkbench: () => Promise<void>;
  stopVm: (id: string) => Promise<void>;
  suspendVm: (id: string) => Promise<void>;
  deleteVm: (id: string, shred?: boolean) => Promise<void>;
  extendStorage: (id: string, extraGb: number) => Promise<StorageExtendResult | null>;
  snoozeStorageAlert: (id: string, minutes?: number) => Promise<void>;
  prepare: (d: Distro) => Promise<string>;
}

let toastId = 1;

export const useStore = create<Store>((set, get) => ({
  vms: [],
  catalog: [],
  profiles: [],
  health: {},
  notices: {},
  noticesAt: 0,
  healthMisses: {},
  healthRepairAt: {},
  diskWarned: {},
  qemu: null,
  bootstrap: null,
  setupEvent: null,
  setupVmId: null,
  setupDismissed: false,
  setupRunning: false,
  setupError: null,
  settings: null,
  ready: false,
  displayVm: null,
  terminalVm: null,
  downloads: {},
  toasts: [],
  coachDraft: null,
  busy: {},
  provision: {},
  storageAlerts: [],

  init: async () => {
    // Listen before reading state so a setup event emitted immediately after
    // launch (for example on resume) cannot be missed.
    await listen<SetupEvent>("anyos://setup", (e) => {
      const ev = e.payload;
      set({ setupEvent: ev, setupError: ev.phase === "error" ? ev.message : null });
      if (ev.phase === "ready") {
        // First-run setup lands on the Ready screen; a repair or content
        // update started from Settings must not take the window over, so an
        // already-dismissed setup stays dismissed.
        set({
          setupVmId: ev.vm_id ?? null,
          setupDismissed: get().setupDismissed,
          setupError: null,
        });
        void get().afterSetupReady(ev.vm_id ?? null);
      }
      if (ev.phase === "error") set({ setupRunning: false, setupError: ev.message });
      if (ev.phase === "updated") set({ setupRunning: false, setupError: null });
    });

    await listen<{ filename: string; downloaded: number; total: number }>(
      "anyos://download",
      (e) => {
        set((s) => ({
          downloads: { ...s.downloads, [e.payload.filename]: e.payload },
        }));
      },
    );

    // Desktop installs run inside the guest; the backend streams progress.
    await listen<{ id: string; status: "running" | "done" | "failed"; message: string }>(
      "anyos://provision",
      (e) => {
        const { id, status, message } = e.payload;
        set((s) => ({ provision: { ...s.provision, [id]: { status, message } } }));
        if (status === "done") {
          get().toast("Desktop installed", "success");
          void get().refreshVms();
        }
        if (status === "failed") get().toast(message || "Desktop install failed", "error");
      },
    );

    // Power watcher notices: idle/battery pauses and resumes, host-load guard
    // lowering or restoring machine priority.
    await listen<{ kind: string; message: string; vm?: string | null }>(
      "anyos://power-event",
      (e) => {
        const { kind, message } = e.payload;
        const good = kind.endsWith("resumed") || kind === "host-load-ok";
        get().toast(message, good ? "success" : "info");
        void get().refreshVms();
      },
    );
    await listen<{ cpu_percent: number; state: string; message: string }>(
      "anyos://host-load",
      () => {
        /* the readable notice arrives through anyos://power-event */
      },
    );

    // Storage alerts are persistent until approved or snoozed, so they are
    // queued here and shown on top of whatever screen (or desktop) is open.
    await listen<StorageReport>("anyos://storage-alert", (e) => {
      const report = e.payload;
      set((s) => ({
        storageAlerts: [
          ...s.storageAlerts.filter((a) => a.vm_id !== report.vm_id),
          report,
        ],
      }));
    });
    await listen<StorageExtendResult>("anyos://storage-extended", (e) => {
      const result = e.payload;
      set((s) => ({
        storageAlerts: s.storageAlerts.filter((a) => a.vm_id !== result.vm_id),
      }));
      get().toast(result.message, result.requires_restart ? "info" : "success");
      void get().refreshVms();
      void get().refreshHealth();
    });
    await listen<{ vm_id: string; message: string }>("anyos://storage-error", (e) => {
      get().toast(e.payload.message, "error");
    });

    const [qemu, bootstrap, catalog, vms, settings, profiles] = await Promise.all([
      api.qemuStatus().catch(() => null),
      api.bootstrapStatus().catch(() => null),
      api.catalog().catch(() => [] as Distro[]),
      api.listVms().catch(() => [] as Vm[]),
      api.getSettings().catch(() => null),
      api.profiles().catch(() => [] as DistroProfile[]),
    ]);
    const workbench = vms.find((v) => v.source_kind === "workbench" && !v.builder);
    const engineReady = Boolean(qemu?.found && qemu?.qemu_img);
    const prepared = Boolean(bootstrap?.ready && engineReady);
    // An existing installation (engine + machines) keeps going even when a
    // repair is temporarily re-downloading content with its marker reset:
    // never drop the person back into first-run setup because of that.
    const existingInstall = engineReady && vms.length > 0;
    set({
      qemu,
      bootstrap,
      catalog,
      vms,
      settings,
      profiles,
      ready: true,
      // A machine that already finished setup goes straight to the library.
      setupDismissed: prepared || existingInstall,
      setupVmId: prepared && workbench ? workbench.id : null,
    });
  },

  refreshQemu: async () => {
    const qemu = await api.qemuStatus().catch(() => get().qemu);
    set({ qemu });
  },

  refreshBootstrap: async () => {
    const bootstrap = await api.bootstrapStatus().catch(() => get().bootstrap);
    set({ bootstrap });
    return bootstrap;
  },

  afterSetupReady: async (vmId) => {
    const [bootstrap, qemu, catalog, vms] = await Promise.all([
      api.bootstrapStatus().catch(() => get().bootstrap),
      api.qemuStatus().catch(() => get().qemu),
      api.catalog().catch(() => get().catalog),
      api.listVms().catch(() => get().vms),
    ]);
    const resolvedVm =
      vmId ??
      get().setupVmId ??
      vms.find((v) => v.source_kind === "workbench" && !v.builder)?.id ??
      null;
    set({
      bootstrap,
      qemu,
      catalog,
      vms,
      setupVmId: resolvedVm,
      setupRunning: false,
      setupError: null,
    });
  },

  runBootstrap: async () => {
    if (get().setupRunning) return;
    // Double-check the backend before showing progress; a previous window may
    // already have completed setup.
    const status = await api.bootstrapStatus().catch(() => null);
    if (!status) {
      set({ setupError: "Could not read the setup state. Press Retry to try again." });
      return;
    }
    if (status.ready) {
      set({ bootstrap: status });
      await get().afterSetupReady();
      if (get().qemu?.found && get().qemu?.qemu_img) return;
      set({
        setupError:
          "The engine files are installed but could not be detected. Restart AnyOS; if this keeps happening, reinstall the app so setup can repair the runtime.",
      });
      return;
    }
    set({ bootstrap: status, setupError: status.message });
    if (status && !status.message) {
      set({ setupRunning: true, setupError: null });
      try {
        await api.bootstrapRun();
      } catch (e) {
        set({ setupError: String(e) });
      } finally {
        const latest = await get().refreshBootstrap();
        if (latest?.ready) {
          await get().afterSetupReady(get().setupVmId);
        } else {
          set({ setupRunning: false });
        }
      }
    }
  },

  // First run only installs the small AnyOS engine. No distro image is
  // downloaded from the setup screen: when this finishes the Library opens
  // and the person picks a Linux there.
  runEngineSetup: async () => {
    if (get().setupRunning) throw new Error("Another AnyOS setup is already running. Wait for it to finish.");
    set({ setupRunning: true, setupError: null });
    try {
      await api.bootstrapPrepareEngine();
    } catch (e) {
      set({ setupError: String(e), setupRunning: false });
      throw e;
    }
    set({ setupRunning: false });
    const [bootstrap, qemu] = await Promise.all([
      api.bootstrapStatus().catch(() => get().bootstrap),
      api.qemuStatus().catch(() => get().qemu),
    ]);
    set({ bootstrap, qemu });
  },

  // Explicitly choose AnyOS Workbench from the Library. Unlike runBootstrap,
  // this does not stop early just because first-run engine setup is complete.
  installWorkbench: async () => {
    if (get().setupRunning) throw new Error("Another AnyOS setup is already running. Wait for it to finish.");
    const before = await api.bootstrapStatus().catch(() => get().bootstrap);
    if (!before) {
      const msg = "Could not read the setup state. Try again.";
      set({ setupError: msg });
      throw new Error(msg);
    }
    if (before.workbench_installed) {
      const id = await api.createWorkbenchVm();
      await api.saveSetupChoice("workbench", "anyos-workbench", "AnyOS Workbench");
      const [bootstrap, qemu, catalog, vms] = await Promise.all([
        api.bootstrapStatus().catch(() => get().bootstrap),
        api.qemuStatus().catch(() => get().qemu),
        api.catalog().catch(() => get().catalog),
        api.listVms().catch(() => get().vms),
      ]);
      set({
        bootstrap,
        qemu,
        catalog,
        vms,
        setupVmId: id,
        setupError: null,
        setupRunning: false,
      });
      return;
    }
    if (before.message) {
      set({ bootstrap: before, setupError: before.message });
      throw new Error(before.message);
    }
    set({ setupRunning: true, setupError: null, bootstrap: before });
    let failure: string | null = null;
    try {
      await api.bootstrapRun();
    } catch (e) {
      failure = String(e);
    }
    const [bootstrap, qemu, catalog, vms] = await Promise.all([
      api.bootstrapStatus().catch(() => get().bootstrap),
      api.qemuStatus().catch(() => get().qemu),
      api.catalog().catch(() => get().catalog),
      api.listVms().catch(() => get().vms),
    ]);
    const wb = vms.find((v) => v.source_kind === "workbench" && !v.builder);
    const error =
      failure ??
      (bootstrap?.workbench_installed
        ? null
        : get().setupError ?? "AnyOS Workbench did not finish installing.");
    set({
      bootstrap,
      qemu,
      catalog,
      vms,
      setupVmId: wb?.id ?? get().setupVmId,
      setupError: error,
      setupRunning: false,
    });
    if (error) throw new Error(error);
  },

  dismissSetup: () => set({ setupDismissed: true }),

  refreshCatalog: async () => {
    const catalog = await api.catalog().catch(() => get().catalog);
    set({ catalog });
  },

  refreshHealth: async () => {
    const running = get().vms.filter((v) => v.running);
    const next: Record<string, AgentHealth | null> = {};
    await Promise.all(
      running.map(async (v) => {
        next[v.id] = await api.agentHealth(v.id).catch(() => null);
      }),
    );

    // Self-healing: if a running machine stops answering, reinstall the agent
    // once in a while instead of leaving the person with a dead panel. Do not
    // thrash while the guest is still booting.
    const misses = { ...get().healthMisses };
    const repairedAt = { ...get().healthRepairAt };
    for (const v of running) {
      if (next[v.id]) {
        misses[v.id] = 0;
        continue;
      }
      // Safe mode deliberately runs without the guest agent; do not try to
      // reinstall it there or it would undo the isolation.
      if (v.safe_mode) continue;
      misses[v.id] = (misses[v.id] ?? 0) + 1;
      const last = repairedAt[v.id] ?? 0;
      if (misses[v.id] >= 6 && Date.now() - last > 180_000) {
        repairedAt[v.id] = Date.now();
        misses[v.id] = 0;
        get().toast(`Reconnecting to ${v.name}…`, "info");
        api.agentReinstall(v.id).catch(() => {});
      }
    }
    set({ health: next, healthMisses: misses, healthRepairAt: repairedAt });

    // Warn once when a machine is genuinely short of space, and re-arm after
    // it recovers so a second fill is noticed too.
    const warned = { ...get().diskWarned };
    for (const [id, h] of Object.entries(next)) {
      if (!h) continue;
      const gb = h.disk_free / 1024 ** 3;
      const name = get().vms.find((v) => v.id === id)?.name ?? "a machine";
      if (gb < 2 && !warned[id]) {
        warned[id] = true;
        get().toast(`${name} is low on disk — ${gb.toFixed(1)} GB left`, "error");
      } else if (gb > 3 && warned[id]) {
        delete warned[id];
      }
    }
    set({ diskWarned: warned });
  },

  refreshNotices: async () => {
    const now = Date.now();
    if (now - get().noticesAt < 30_000) return;
    const running = get().vms.filter((v) => v.running);
    const next: Record<string, AgentNotices | null> = {};
    await Promise.all(
      running.map(async (v) => {
        next[v.id] = await api.agentNotices(v.id).catch(() => null);
      }),
    );
    set({ notices: next, noticesAt: now });
  },

  refreshVms: async () => {
    const vms = await api.listVms().catch(() => get().vms);
    set((s) => ({
      vms,
      storageAlerts: s.storageAlerts.filter((a) =>
        vms.some((v) => v.id === a.vm_id && v.running),
      ),
    }));
  },

  suspendVm: async (id) => {
    try {
      await api.suspendVm(id);
      await get().refreshVms();
      if (get().displayVm === id) set({ displayVm: null });
      get().toast("Machine suspended — resume it any time", "success");
    } catch (e) {
      get().toast(String(e), "error");
    }
  },

  saveSettings: async (next) => {
    const saved = await api.saveSettings(next);
    set({ settings: saved });
  },

  openDisplay: (id) => {
    const vm = get().vms.find((v) => v.id === id);
    if (vm?.suspended) {
      api
        .resumeVm(id)
        .then(() => get().refreshVms())
        .catch(() => {});
    }
    set({ displayVm: id });
  },
  closeDisplay: () => set({ displayVm: null }),
  openTerminal: (id) => {
    const vm = get().vms.find((v) => v.id === id);
    if (vm && !vm.running) {
      get().toast("Start the machine first — its shell only exists while it runs", "info");
      return;
    }
    set({ terminalVm: id });
  },
  closeTerminal: () => set({ terminalVm: null }),
  setCoachDraft: (text) => set({ coachDraft: text }),

  toast: (msg, kind = "info", action) => {
    const id = toastId++;
    set((s) => ({ toasts: [...s.toasts, { id, msg, kind, action }] }));
    // Actionable toasts stay a little longer so there is time to click.
    setTimeout(() => get().dismissToast(id), action ? 12000 : 5200);
  },
  dismissToast: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),

  startVm: async (id, safeMode = false) => {
    set((s) => ({ busy: { ...s.busy, [id]: true } }));
    try {
      // Give the guest the shape of this screen, so a fullscreen desktop fills
      // it exactly instead of being letterboxed. CSS pixels, because that is
      // the size noVNC draws into.
      await api.startVm(
        id,
        Math.round(window.screen.width),
        Math.round(window.screen.height),
        safeMode,
      );
      await get().refreshVms();
      if (safeMode) {
        get().toast(
          "Started in Safe mode — shared-folder sync, port forwards, audio and starter extras are off for this session",
          "info",
        );
      }
      set({ displayVm: id });
    } catch (e) {
      get().toast(String(e), "error");
    } finally {
      set((s) => ({ busy: { ...s.busy, [id]: false } }));
    }
  },

  startWorkbench: async () => {
    try {
      const id = await api.createWorkbenchVm();
      await get().refreshVms();
      await get().startVm(id);
    } catch (e) {
      get().toast(String(e), "error");
    }
  },

  stopVm: async (id) => {
    set((s) => ({ busy: { ...s.busy, [id]: true } }));
    try {
      await api.stopVm(id);
      await get().refreshVms();
      if (get().displayVm === id) set({ displayVm: null });
      get().toast("Virtual machine stopped", "success");
    } catch (e) {
      get().toast(String(e), "error");
    } finally {
      set((s) => ({ busy: { ...s.busy, [id]: false } }));
    }
  },

  deleteVm: async (id, shred = false) => {
    try {
      await api.deleteVm(id, shred);
      if (get().displayVm === id) set({ displayVm: null });
      await get().refreshVms();
      get().toast(
        shred ? "Virtual machine securely deleted (disk overwritten first)" : "Virtual machine deleted",
        "success",
      );
    } catch (e) {
      get().toast(String(e), "error");
    }
  },

  extendStorage: async (id, extraGb) => {
    try {
      const res = await api.extendVmStorage(id, extraGb);
      set((s) => ({ storageAlerts: s.storageAlerts.filter((a) => a.vm_id !== id) }));
      get().toast(res.message, res.requires_restart ? "info" : "success");
      await get().refreshVms();
      await get().refreshHealth();
      return res;
    } catch (e) {
      get().toast(String(e), "error");
      return null;
    }
  },

  snoozeStorageAlert: async (id, minutes = 15) => {
    set((s) => ({ storageAlerts: s.storageAlerts.filter((a) => a.vm_id !== id) }));
    await api.snoozeStorageAlert(id, minutes).catch(() => {});
  },

  prepare: async (d) => {
    set((s) => ({
      downloads: { ...s.downloads, [d.filename]: { downloaded: 0, total: 0 } },
    }));
    try {
      return await api.prepareImage(d.url, d.filename, d.sha256, d.sha512 ?? "");
    } catch (e) {
      set((s) => {
        const downloads = { ...s.downloads };
        delete downloads[d.filename];
        return { downloads };
      });
      throw e;
    }
  },
}));
