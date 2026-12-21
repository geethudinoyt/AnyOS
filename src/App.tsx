import { useEffect, useRef, useState } from "react";
import { AlertTriangle, ArrowLeft, CheckCircle2, Download, Info, Loader2, X } from "lucide-react";
import { TitleBar } from "./components/TitleBar";
import { Sidebar } from "./components/Sidebar";
import { Library } from "./screens/Library";
import { Catalog } from "./screens/Catalog";
import { DistroScreen } from "./screens/Distro";
import { Learn } from "./screens/Learn";
import { Apps } from "./screens/Apps";
import { Settings } from "./screens/Settings";
import { CreateModal } from "./screens/CreateModal";
import { Display } from "./screens/Display";
import { TerminalScreen } from "./screens/Terminal";
import { useStore } from "./lib/store";
import { api } from "./lib/api";
import { navigate, useRoute } from "./lib/router";
import type { Distro } from "./types";

export default function App() {
  const ready = useStore((s) => s.ready);
  const init = useStore((s) => s.init);
  const catalog = useStore((s) => s.catalog);
  const qemu = useStore((s) => s.qemu);
  const installQemu = useStore((s) => s.installQemu);
  const installingQemu = useStore((s) => s.installingQemu);
  const displayVm = useStore((s) => s.displayVm);
  const terminalVm = useStore((s) => s.terminalVm);
  const toasts = useStore((s) => s.toasts);
  const dismissToast = useStore((s) => s.dismissToast);
  const [target, setTarget] = useState<{ distro: Distro; path: string } | null>(null);
  const route = useRoute();
  const autoSetupTried = useRef(false);

  useEffect(() => {
    init();
  }, [init]);

  // A fresh download has no QEMU: set it up on first launch instead of making
  // someone find an installer. One attempt per run; if it fails, the banner
  // keeps the manual button and the reason.
  useEffect(() => {
    if (!ready || !qemu || qemu.found || autoSetupTried.current) return;
    autoSetupTried.current = true;
    installQemu();
  }, [ready, qemu, installQemu]);

  useEffect(() => {
    const tick = () => {
      useStore.getState().refreshVms();
      useStore.getState().refreshHealth();
    };
    const t = setInterval(tick, 4000);
    return () => clearInterval(t);
  }, []);

  // Each screen starts at the top, like a fresh page.
  useEffect(() => {
    document.querySelector(".main")?.scrollTo({ top: 0 });
  }, [route.name, route.name === "distro" ? route.id : ""]);

  if (!ready) return <Splash />;

  const distro =
    route.name === "distro" ? catalog.find((d) => d.id === route.id) ?? null : null;

  return (
    <div className="app">
      <TitleBar />
      <div className="shell">
        <Sidebar onNew={() => navigate({ name: "distros" })} />
        <main className="main">
          {route.name !== "settings" && (
            <div style={{ padding: "18px 40px 0", display: "grid", gap: 10 }}>
              {qemu && !qemu.found && (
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
                    <strong style={{ fontWeight: 600 }}>
                      {installingQemu ? "Setting up QEMU…" : "QEMU is not installed."}
                    </strong>{" "}
                    <span style={{ color: "var(--text-2)" }}>
                      {installingQemu
                        ? "Downloading and installing it for you. Windows may ask for permission."
                        : "AnyOS needs it to run machines. Install it once here and this PC is ready."}
                    </span>
                  </div>
                  <button className="btn sm" onClick={() => navigate({ name: "settings" })}>
                    Details
                  </button>
                  <button
                    className="btn sm primary"
                    onClick={installQemu}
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

              {qemu?.found && !qemu.whpx && (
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
                      Machines will run, but slowly. Turn on “Windows Hypervisor Platform”
                      in Windows features, then restart Windows.
                    </span>
                  </div>
                  <button
                    className="btn sm"
                    onClick={() => {
                      useStore.getState().toast(
                        "Look for “Windows Hypervisor Platform” in the list",
                        "info",
                      );
                      api.openTarget("optionalfeatures.exe").catch(() => {});
                    }}
                  >
                    Open Windows features
                  </button>
                </div>
              )}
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

      <div className="toast-wrap">
        {toasts.map((t) => (
          <div key={t.id} className={`toast ${t.kind}`} onClick={() => dismissToast(t.id)}>
            {t.kind === "error" ? (
              <AlertTriangle size={15} style={{ color: "var(--red)", flex: "none" }} />
            ) : t.kind === "success" ? (
              <CheckCircle2 size={15} style={{ color: "var(--green)", flex: "none" }} />
            ) : (
              <Info size={15} style={{ color: "var(--text-2)", flex: "none" }} />
            )}
            <span style={{ flex: 1 }}>{t.msg}</span>
            <X size={13} style={{ opacity: 0.4, flex: "none" }} />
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
