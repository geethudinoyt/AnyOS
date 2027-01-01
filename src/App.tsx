import { lazy, Suspense, useEffect, useRef, useState } from "react";
import { Channel } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";
import { AlertTriangle, ArrowLeft, CheckCircle2, Info, Loader2, X } from "lucide-react";
import { TitleBar } from "./components/TitleBar";
import { Sidebar } from "./components/Sidebar";
import { CommandPalette } from "./components/CommandPalette";
import { ShortcutsModal } from "./components/ShortcutsModal";
import { WhatsNewModal } from "./components/WhatsNewModal";
import { ReleaseNotesModal } from "./components/ReleaseNotesModal";
import { HelpCenterModal } from "./components/HelpCenterModal";
import { GlossaryModal } from "./components/GlossaryModal";
import { Library } from "./screens/Library";
import { StorageAlertModal } from "./components/StorageAlertModal";
import { CrashRecoveryModal } from "./components/CrashRecoveryModal";
import { DidYouKnow } from "./components/DidYouKnow";
import { SetupScreen } from "./screens/SetupScreen";
import { useStore } from "./lib/store";
import { api } from "./lib/api";
import { useWindowBounds } from "./lib/windowBounds";
import { navigate, useRoute } from "./lib/router";
import { explainInCoach } from "./lib/coachNav";
import type { AppUpdateEvent, Distro } from "./types";

// Screens and overlays load on demand so startup only pays for the Library.
// Each module is bundled separately by Vite; the terminal (xterm) and desktop
// viewer (noVNC) only arrive when a machine is actually opened.
const Catalog = lazy(() => import("./screens/Catalog").then((m) => ({ default: m.Catalog })));
const DistroScreen = lazy(() => import("./screens/Distro").then((m) => ({ default: m.DistroScreen })));
const Learn = lazy(() => import("./screens/Learn").then((m) => ({ default: m.Learn })));
const Coach = lazy(() => import("./screens/Coach").then((m) => ({ default: m.Coach })));
const Apps = lazy(() => import("./screens/Apps").then((m) => ({ default: m.Apps })));
const Packs = lazy(() => import("./screens/Packs").then((m) => ({ default: m.Packs })));
const Gpu = lazy(() => import("./screens/Gpu").then((m) => ({ default: m.Gpu })));
const Settings = lazy(() => import("./screens/Settings").then((m) => ({ default: m.Settings })));
const CreateModal = lazy(() =>
  import("./screens/CreateModal").then((m) => ({ default: m.CreateModal })),
);
const Display = lazy(() => import("./screens/Display").then((m) => ({ default: m.Display })));
const TerminalScreen = lazy(() =>
  import("./screens/Terminal").then((m) => ({ default: m.TerminalScreen })),
);

export default function App() {
  const ready = useStore((s) => s.ready);
  const init = useStore((s) => s.init);
  const catalog = useStore((s) => s.catalog);
  const qemu = useStore((s) => s.qemu);
  const setupDismissed = useStore((s) => s.setupDismissed);
  const displayVm = useStore((s) => s.displayVm);
  const terminalVm = useStore((s) => s.terminalVm);
  const toasts = useStore((s) => s.toasts);
  const dismissToast = useStore((s) => s.dismissToast);
  const vms = useStore((s) => s.vms);
  const crashedVm = vms.find((v) => v.crashed && !v.builder) ?? null;
  const [target, setTarget] = useState<{ distro: Distro; path: string } | null>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [shortcutsOpen, setShortcutsOpen] = useState(false);
  const [whatsNewOpen, setWhatsNewOpen] = useState(false);
  const [releaseNotesOpen, setReleaseNotesOpen] = useState(false);
  const [helpCenterOpen, setHelpCenterOpen] = useState(false);
  const [glossaryTerm, setGlossaryTerm] = useState<string | null | undefined>(undefined);
  const [appVersion, setAppVersion] = useState("0.14.0");
  const settings = useStore((s) => s.settings);
  const updateCheckStarted = useRef(false);
  const preloadStarted = useRef(false);
  const route = useRoute();

  useWindowBounds();

  useEffect(() => {
    init();
  }, [init]);

  // Optional background preload (item 85): when enabled in Settings, start the
  // default Workbench machine at launch so clicking Open shows the desktop
  // immediately. Off by default — nothing starts in the background unless the
  // person turned it on.
  useEffect(() => {
    if (!ready || !setupDismissed || !settings || preloadStarted.current) return;
    if (!settings.preload_workbench) return;
    preloadStarted.current = true;
    const st = useStore.getState();
    const vm = st.vms.find((v) => v.source_kind === "workbench" && !v.builder);
    if (!vm || vm.running || vm.suspended) return;
    api
      .startVm(vm.id, Math.round(window.screen.width), Math.round(window.screen.height), false)
      .then(() => {
        void st.refreshVms();
        st.toast(`${vm.name} started in the background — open it from the Library any time`, "info");
      })
      .catch(() => {
        /* setup not finished yet or the engine is busy: simply skip preload */
      });
  }, [ready, setupDismissed, settings]);

  // Global shortcuts: Ctrl+K command palette, F1 / Ctrl+? shortcut sheet.
  // These belong to the terminal/desktop overlay while one is open, so the
  // app-level listener stays out of their way there.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const st = useStore.getState();
      const inOverlay = !!(st.terminalVm || st.displayVm);
      if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "k") {
        if (inOverlay) return;
        e.preventDefault();
        e.stopPropagation();
        setPaletteOpen((open) => !open);
      } else if (
        e.key === "F1" ||
        ((e.ctrlKey || e.metaKey) && e.key === "?") ||
        ((e.ctrlKey || e.metaKey) && e.shiftKey && e.key === "/")
      ) {
        if (inOverlay) return;
        e.preventDefault();
        e.stopPropagation();
        setShortcutsOpen(true);
      }
    };
    const onOpen = () => setPaletteOpen(true);
    const onShortcuts = () => setShortcutsOpen(true);
    const onWhatsNew = () => setWhatsNewOpen(true);
    const onReleaseNotes = () => setReleaseNotesOpen(true);
    const onHelpCenter = () => setHelpCenterOpen(true);
    const onTerm = (e: Event) => {
      const id = (e as CustomEvent<{ id?: string | null }>).detail?.id ?? null;
      setGlossaryTerm(id);
    };
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("anyos:open-palette", onOpen);
    window.addEventListener("anyos:shortcuts", onShortcuts);
    window.addEventListener("anyos:whats-new", onWhatsNew);
    window.addEventListener("anyos:release-notes", onReleaseNotes);
    window.addEventListener("anyos:help-center", onHelpCenter);
    window.addEventListener("anyos:what-does-this-mean", onTerm);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("anyos:open-palette", onOpen);
      window.removeEventListener("anyos:shortcuts", onShortcuts);
      window.removeEventListener("anyos:whats-new", onWhatsNew);
      window.removeEventListener("anyos:release-notes", onReleaseNotes);
      window.removeEventListener("anyos:help-center", onHelpCenter);
      window.removeEventListener("anyos:what-does-this-mean", onTerm);
    };
  }, []);

  // What's new after an update (not on a brand-new install).
  useEffect(() => {
    if (!ready) return;
    getVersion()
      .then((v) => {
        setAppVersion(v);
        const seen = localStorage.getItem("anyos.lastSeenVersion");
        if (!seen) {
          localStorage.setItem("anyos.lastSeenVersion", v);
        } else if (seen !== v) {
          setWhatsNewOpen(true);
        }
      })
      .catch(() => {});
  }, [ready]);

  const closeWhatsNew = () => {
    localStorage.setItem("anyos.lastSeenVersion", appVersion);
    setWhatsNewOpen(false);
  };

  // Startup update check, following the saved preferences. Nothing is
  // downloaded unless "download and install automatically" is enabled.
  useEffect(() => {
    if (!ready || !settings || updateCheckStarted.current) return;
    updateCheckStarted.current = true;
    if (!settings.update_check_on_start) return;
    const key = "anyos.update.lastCheck";
    const last = Number(localStorage.getItem(key) || "0");
    if (Date.now() - last < 6 * 3600 * 1000) return;
    localStorage.setItem(key, String(Date.now()));
    const channel = settings.update_channel;
    const notify = settings.update_notify;
    const autoInstall = settings.update_download_install;
    api
      .checkAppUpdate(channel)
      .then((info) => {
        if (!info.available || !info.version) return;
        const version = info.version;
        if (autoInstall) {
          useStore.getState().toast(`Downloading AnyOS ${version} update…`, "info");
          const progress = new Channel<AppUpdateEvent>();
          api
            .installAppUpdate(info.channel, progress)
            .then(() =>
              useStore
                .getState()
                .toast(`AnyOS ${version} installed — AnyOS will restart to finish`, "success"),
            )
            .catch((e) => useStore.getState().toast(String(e), "error"));
        } else if (notify) {
          useStore
            .getState()
            .toast(`AnyOS ${version} is available — open Settings to install it`, "info");
        }
      })
      .catch(() => {
        /* offline or rate-limited: try again next time */
      });
  }, [ready, settings]);

  useEffect(() => {
    if (!ready) return;
    const tick = () => {
      useStore.getState().refreshVms();
      useStore.getState().refreshHealth();
    };
    const t = setInterval(tick, 4000);
    return () => clearInterval(t);
  }, [ready]);

  // Guest port auto-preview (item 132): when a common dev server starts
  // listening inside a running Linux machine, offer to forward it and open it
  // in the Windows browser. Each vm+port is offered once while it stays up.
  const previewSeen = useRef<Set<string>>(new Set());
  const runningKey = vms
    .filter((v) => v.running && !v.builder && !v.safe_mode)
    .map((v) => v.id)
    .join(",");
  useEffect(() => {
    if (!ready) return;
    const DEV_PORTS = new Map<number, string>([
      [3000, "Node / React"],
      [3001, "Next.js"],
      [4173, "Vite preview"],
      [4321, "Astro"],
      [5000, "Flask"],
      [5173, "Vite"],
      [5500, "Live Server"],
      [8000, "Python / Django"],
      [8080, "Web server"],
      [8888, "Jupyter"],
    ]);
    let alive = true;
    const poll = async () => {
      if (!alive) return;
      const st = useStore.getState();
      const running = st.vms.filter((v) => v.running && !v.builder && !v.safe_mode);
      const activeKeys = new Set<string>();
      for (const vm of running) {
        let ports: Awaited<ReturnType<typeof api.listGuestPorts>> = [];
        try {
          ports = await api.listGuestPorts(vm.id);
        } catch {
          continue;
        }
        if (!alive) return;
        for (const gp of ports) {
          const label = DEV_PORTS.get(gp.port);
          if (!label) continue;
          const key = `${vm.id}:${gp.port}`;
          activeKeys.add(key);
          if (previewSeen.current.has(key)) continue;
          const forwarded = (vm.port_forwards ?? []).some(
            (r) => r.protocol === "tcp" && r.host_port === gp.port,
          );
          if (forwarded) {
            previewSeen.current.add(key);
            continue;
          }
          previewSeen.current.add(key);
          const proc = gp.process ? ` (${gp.process})` : "";
          st.toast(
            `${vm.name}: port ${gp.port} looks like a ${label} server${proc}. Open it in your browser?`,
            "info",
            {
              label: "Open preview",
              run: () => {
                api
                  .addPortForward(vm.id, gp.port, gp.port, "tcp")
                  .then(() => {
                    useStore.getState().refreshVms();
                    return api.openTarget(`http://127.0.0.1:${gp.port}`);
                  })
                  .catch((e) => st.toast(String(e), "error"));
              },
            },
          );
        }
      }
      // Allow a fresh offer if the server stopped and started again later.
      for (const key of Array.from(previewSeen.current)) {
        if (!activeKeys.has(key)) previewSeen.current.delete(key);
      }
    };
    const first = window.setTimeout(() => void poll(), 3500);
    const timer = window.setInterval(() => void poll(), 9000);
    return () => {
      alive = false;
      window.clearTimeout(first);
      window.clearInterval(timer);
    };
  }, [ready, runningKey]);

  // Each screen starts at the top, like a fresh page.
  useEffect(() => {
    document.querySelector(".main")?.scrollTo({ top: 0 });
  }, [route.name, route.name === "distro" ? route.id : ""]);

  if (!ready) return <Splash />;

  // The shell is small on purpose: until the automatic setup has finished and
  // the person leaves the Ready screen, this is the only screen they see. It
  // never asks them to install a component by hand. An already-working
  // installation (engine + machines) is never sent back here just because a
  // content marker is being repaired.
  if (!setupDismissed) return <SetupScreen />;

  const distro =
    route.name === "distro" ? catalog.find((d) => d.id === route.id) ?? null : null;

  return (
    <div className="app">
      <TitleBar />
      <div className="shell">
        <Sidebar onNew={() => navigate({ name: "distros" })} />
        <main className="main">
          {route.name !== "settings" && qemu?.found && !qemu.whpx && (
            <div style={{ padding: "18px 40px 0" }}>
              <div
                className="card"
                style={{
                  padding: "13px 16px",
                  display: "flex",
                  alignItems: "center",
                  gap: 11,
                  borderColor: "rgba(251,191,36,0.3)",
                  background: "rgba(251,191,36,0.06)",
                }}
              >
                <AlertTriangle size={17} style={{ color: "var(--amber)", flex: "none" }} />
                <div style={{ flex: 1, fontSize: 13 }}>
                  <strong style={{ fontWeight: 600 }}>Hardware acceleration is off.</strong>{" "}
                  <span style={{ color: "var(--text-2)" }}>
                    Linux will still work, but everything will feel slow. Turn on “Windows
                    Hypervisor Platform” in Windows features, then restart Windows. AnyOS
                    can guide you there.
                  </span>
                </div>
                <button
                  className="btn sm"
                  onClick={() => {
                    useStore
                      .getState()
                      .toast("Look for “Windows Hypervisor Platform” in the list, tick it, then restart Windows", "info");
                    api.openTarget("optionalfeatures.exe").catch(() => {});
                  }}
                >
                  Open Windows features
                </button>
              </div>
            </div>
          )}

          <Suspense fallback={<PageLoading />}>
            {route.name === "library" && (
              <Library onBrowse={() => navigate({ name: "distros" })} />
            )}
            {route.name === "distros" && (
              <Catalog onCreate={(d, p) => setTarget({ distro: d, path: p })} />
            )}
            {route.name === "distro" &&
              (distro ? (
                <DistroScreen
                  key={distro.id}
                  distro={distro}
                  onCreate={(d, p) => setTarget({ distro: d, path: p })}
                />
              ) : (
                <NotFound />
              ))}
            {route.name === "settings" && <Settings />}
            {route.name === "learn" && <Learn />}
            {route.name === "coach" && <Coach />}
            {route.name === "apps" && <Apps />}
            {route.name === "packs" && <Packs />}
            {route.name === "gpu" && <Gpu />}
          </Suspense>
        </main>
      </div>

      <Suspense fallback={null}>
        {target && (
          <CreateModal
            distro={target.distro}
            imagePath={target.path}
            onClose={() => setTarget(null)}
          />
        )}

        {displayVm && <Display id={displayVm} />}
        {terminalVm && <TerminalScreen id={terminalVm} />}
      </Suspense>
      <StorageAlertModal />
      {crashedVm && (
        <CrashRecoveryModal key={crashedVm.id} vm={crashedVm} onClose={() => {}} />
      )}
      <CommandPalette open={paletteOpen} onClose={() => setPaletteOpen(false)} />
      <ShortcutsModal open={shortcutsOpen} onClose={() => setShortcutsOpen(false)} />
      <WhatsNewModal open={whatsNewOpen} onClose={closeWhatsNew} version={appVersion} />
      {releaseNotesOpen && (
        <ReleaseNotesModal
          currentVersion={appVersion}
          onClose={() => setReleaseNotesOpen(false)}
        />
      )}
      {helpCenterOpen && <HelpCenterModal onClose={() => setHelpCenterOpen(false)} />}
      {glossaryTerm !== undefined && (
        <GlossaryModal initialTerm={glossaryTerm} onClose={() => setGlossaryTerm(undefined)} />
      )}

      <div className="toast-wrap" role="region" aria-label="Notifications" aria-live="polite">
        {toasts.map((t) => (
          <div key={t.id} className={`toast ${t.kind}`} role={t.kind === "error" ? "alert" : "status"}>
            {t.kind === "error" ? (
              <AlertTriangle size={15} style={{ color: "var(--red)", flex: "none" }} />
            ) : t.kind === "success" ? (
              <CheckCircle2 size={15} style={{ color: "var(--green)", flex: "none" }} />
            ) : (
              <Info size={15} style={{ color: "var(--text-2)", flex: "none" }} />
            )}
            <span style={{ flex: 1 }}>{t.msg}</span>
            {t.action ? (
              <button
                className="toast-action"
                onClick={() => {
                  dismissToast(t.id);
                  t.action?.run();
                }}
              >
                {t.action.label}
              </button>
            ) : t.kind === "error" ? (
              <button
                className="toast-action"
                title="Explain this error with the offline Linux Coach"
                onClick={() => {
                  dismissToast(t.id);
                  explainInCoach(t.msg);
                }}
              >
                Explain
              </button>
            ) : null}
            <button className="toast-close" aria-label="Dismiss notification" onClick={() => dismissToast(t.id)}><X size={13} /></button>
          </div>
        ))}
      </div>
    </div>
  );
}

function NotFound() {
  return (
    <div className="page fade-in">
      <div className="empty">
        <div className="empty-orb">
          <Info size={34} strokeWidth={1.4} />
        </div>
        <h3>That distro is not in the catalog</h3>
        <p>The link points at a version AnyOS does not ship.</p>
        <button className="btn primary" onClick={() => navigate({ name: "distros" })}>
          <ArrowLeft size={14} /> Back to distros
        </button>
      </div>
    </div>
  );
}

function PageLoading() {
  return (
    <div
      className="page fade-in"
      style={{ display: "grid", placeItems: "center", minHeight: 260 }}
      aria-busy="true"
      aria-live="polite"
    >
      <div style={{ display: "flex", flexDirection: "column", alignItems: "center", gap: 14 }}>
        <div style={{ display: "flex", alignItems: "center", gap: 10, color: "var(--text-2)", fontSize: 13 }}>
          <Loader2 size={16} className="spin" /> Loading…
        </div>
        <DidYouKnow seed={3} />
      </div>
    </div>
  );
}

function Splash() {
  return (
    <div
      style={{
        height: "100vh",
        display: "grid",
        placeItems: "center",
        gap: 18,
      }}
    >
      <div style={{ display: "flex", flexDirection: "column", alignItems: "center", gap: 16 }}>
        <div
          style={{
            width: 64,
            height: 64,
            borderRadius: 19,
            background: "linear-gradient(150deg, #ffffff, #c9c9cf)",
            display: "grid",
            placeItems: "center",
            color: "#0a0a0b",
            fontWeight: 800,
            fontSize: 30,
            boxShadow: "0 24px 60px -18px rgba(0,0,0,0.9), inset 0 1px 0 rgba(255,255,255,0.9)",
            animation: "pulse 2.2s infinite",
          }}
        >
          A
        </div>
        <div style={{ fontSize: 12.5, color: "var(--text-3)", letterSpacing: "0.02em" }}>
          Starting AnyOS…
        </div>
        <DidYouKnow seed={1} />
      </div>
    </div>
  );
}
