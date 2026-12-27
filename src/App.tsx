import { useEffect, useState } from "react";
import { AlertTriangle, ArrowLeft, CheckCircle2, Info, X } from "lucide-react";
import { TitleBar } from "./components/TitleBar";
import { Sidebar } from "./components/Sidebar";
import { Library } from "./screens/Library";
import { Catalog } from "./screens/Catalog";
import { DistroScreen } from "./screens/Distro";
import { Learn } from "./screens/Learn";
import { Apps } from "./screens/Apps";
import { Packs } from "./screens/Packs";
import { Gpu } from "./screens/Gpu";
import { Settings } from "./screens/Settings";
import { CreateModal } from "./screens/CreateModal";
import { Display } from "./screens/Display";
import { TerminalScreen } from "./screens/Terminal";
import { StorageAlertModal } from "./components/StorageAlertModal";
import { SetupScreen } from "./screens/SetupScreen";
import { useStore } from "./lib/store";
import { api } from "./lib/api";
import { navigate, useRoute } from "./lib/router";
import type { Distro } from "./types";

export default function App() {
  const ready = useStore((s) => s.ready);
  const init = useStore((s) => s.init);
  const catalog = useStore((s) => s.catalog);
  const qemu = useStore((s) => s.qemu);
  const bootstrap = useStore((s) => s.bootstrap);
  const setupDismissed = useStore((s) => s.setupDismissed);
  const displayVm = useStore((s) => s.displayVm);
  const terminalVm = useStore((s) => s.terminalVm);
  const toasts = useStore((s) => s.toasts);
  const dismissToast = useStore((s) => s.dismissToast);
  const [target, setTarget] = useState<{ distro: Distro; path: string } | null>(null);
  const route = useRoute();

  useEffect(() => {
    init();
  }, [init]);

  useEffect(() => {
    if (!ready) return;
    const tick = () => {
      useStore.getState().refreshVms();
      useStore.getState().refreshHealth();
    };
    const t = setInterval(tick, 4000);
    return () => clearInterval(t);
  }, [ready]);

  // Each screen starts at the top, like a fresh page.
  useEffect(() => {
    document.querySelector(".main")?.scrollTo({ top: 0 });
  }, [route.name, route.name === "distro" ? route.id : ""]);

  if (!ready) return <Splash />;

  // The shell is small on purpose: until the automatic setup has finished,
  // this is the only screen the person sees. It never asks them to install a
  // component by hand.
  const setupComplete = Boolean(bootstrap?.ready && qemu?.found && qemu?.qemu_img);
  if (!setupComplete || !setupDismissed) return <SetupScreen />;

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
          {route.name === "apps" && <Apps />}
          {route.name === "packs" && <Packs />}
          {route.name === "gpu" && <Gpu />}
        </main>
      </div>

      {target && (
        <CreateModal
          distro={target.distro}
          imagePath={target.path}
          onClose={() => setTarget(null)}
        />
      )}

      {displayVm && <Display id={displayVm} />}
      {terminalVm && <TerminalScreen id={terminalVm} />}
      <StorageAlertModal />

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
      </div>
    </div>
  );
}
