import { useCallback, useEffect, useRef, useState } from "react";
import RFB from "@novnc/novnc";
import {
  ArrowLeft,
  Maximize2,
  Minimize2,
  Keyboard,
  Pause,
  Power,
  Loader2,
  RefreshCw,
  Clipboard,
  TerminalSquare,
} from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import { WinControls } from "../components/WinControls";

type Status = "connecting" | "connected" | "lost";

export function Display({ id }: { id: string }) {
  const target = useRef<HTMLDivElement>(null);
  const rfb = useRef<RFB | null>(null);
  const vm = useStore((s) => s.vms.find((v) => v.id === id));
  const closeDisplay = useStore((s) => s.closeDisplay);
  const stopVm = useStore((s) => s.stopVm);
  const toast = useStore((s) => s.toast);
  const provision = useStore((s) => s.provision[id]);
  const [status, setStatus] = useState<Status>("connecting");
  const [full, setFull] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const [session, setSession] = useState<string | null>(null);

  useEffect(() => {
    let dead = false;
    let client: RFB | null = null;

    (async () => {
      try {
        const port = await api.vncWsPort(id);
        if (dead || !target.current) return;

        target.current.innerHTML = "";
        client = new RFB(target.current, `ws://127.0.0.1:${port}`);
        // QEMU's "extended key event" message carries an XT scancode, and on
        // QEMU 11 that path loses modifier state: Ctrl, Alt, Shift and Super
        // arrive as bare key taps, so Ctrl+C, Alt+Tab and every shortcut in
        // the guest do nothing. The plain X11-keysym path is correct and also
        // preserves the host layout, so pin the flag to false for the whole
        // session instead of letting the server capability flip it back on.
        Object.defineProperty(client, "_qemuExtKeyEventSupported", {
          get: () => false,
          set: () => {},
          configurable: true,
        });
        client.scaleViewport = true;
        client.resizeSession = false;
        client.clipViewport = false;
        client.background = "#000000";
        client.addEventListener("connect", () => {
          if (dead) return;
          setStatus("connected");
          client?.focus();
        });
        client.addEventListener("disconnect", () => {
          if (dead) return;
          setStatus("lost");
        });
        client.addEventListener("clipboard", (e: unknown) => {
          const text = (e as { detail?: { text?: string } })?.detail?.text;
          if (text) {
            navigator.clipboard?.writeText(text).catch(() => {});
            setSession(text.slice(0, 60));
          }
        });
        rfb.current = client;
        // Handy for automation and for debugging the display during dev.
        if (import.meta.env.DEV) {
          (window as unknown as Record<string, unknown>).__rfb = client;
        }
      } catch {
        if (!dead) setStatus("lost");
      }
    })();

    return () => {
      dead = true;
      try {
        client?.disconnect();
      } catch {
        /* already gone */
      }
      rfb.current = null;
    };
  }, [id, attempt]);

  // Auto-heal a dropped session a few times before asking the user.
  useEffect(() => {
    if (status !== "lost" || attempt >= 4) return;
    const t = setTimeout(() => {
      setStatus("connecting");
      setAttempt((a) => a + 1);
    }, 1200);
    return () => clearTimeout(t);
  }, [status, attempt]);

  const toggleFull = useCallback(async () => {
    try {
      if (!document.fullscreenElement) {
        await document.documentElement.requestFullscreen();
        setFull(true);
      } else {
        await document.exitFullscreen();
        setFull(false);
      }
    } catch {
      /* ignore */
    }
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !document.fullscreenElement) closeDisplay();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [closeDisplay]);

  const paste = async () => {
    try {
      const text = await navigator.clipboard.readText();
      if (!text) return;
      // noVNC forwards this to the guest as a VNC client cut-text event, which
      // the guest's clipboard manager picks up.
      rfb.current?.clipboardPasteFrom(text);
      setSession(text.slice(0, 60));
      toast("Pasted into the machine", "success");
    } catch {
      toast("Clipboard permission denied", "error");
    }
  };

  return (
    <div className="display-screen">
      <div className="display-bar">
        <button className="btn sm ghost" onClick={closeDisplay} title="Back to library">
          <ArrowLeft size={15} />
        </button>
        <span className="name">{vm?.name ?? "Virtual machine"}</span>
        {status === "connecting" && (
          <span className="status-pill">
            <Loader2 size={12} className="spin" /> Connecting
          </span>
        )}
        {status === "connected" && (
          <span className="status-pill running">
            <span className="dot" /> Live
          </span>
        )}
        {status === "lost" && (
          <span className="status-pill" style={{ color: "var(--red)" }}>
            <span className="dot" style={{ background: "var(--red)" }} /> Disconnected
          </span>
        )}
        {provision?.status === "running" && (
          <span className="status-pill working">
            <Loader2 size={12} className="spin" /> Setting up
          </span>
        )}
        <div className="grow" />
        {session && <span className="display-hint">{session}</span>}
        <button className="btn sm ghost" onClick={paste} title="Clipboard">
          <Clipboard size={15} />
        </button>
        <button
          className="btn sm ghost"
          onClick={() => rfb.current?.sendCtrlAltDel()}
          title="Send Ctrl+Alt+Del"
        >
          <Keyboard size={15} />
        </button>
        <button className="btn sm ghost" onClick={toggleFull} title="Fullscreen">
          {full ? <Minimize2 size={15} /> : <Maximize2 size={15} />}
        </button>
        <button
          className="btn sm ghost"
          onClick={() => useStore.getState().openTerminal(id)}
          title="Terminal"
        >
          <TerminalSquare size={14} />
        </button>
        <button
          className="btn sm ghost"
          onClick={() => useStore.getState().suspendVm(id)}
          title="Suspend — keeps the machine, frees the CPU"
        >
          <Pause size={14} />
        </button>
        <button
          className="btn sm danger"
          onClick={() => stopVm(id)}
          title="Power off"
        >
          <Power size={14} /> Power off
        </button>
        <div className="bar-sep" />
        <WinControls />
      </div>

      <div className="canvas-wrap">
        <div ref={target} className="rfb-target" />
        {provision?.status === "running" && (
          <div className="display-toast">
            <Loader2 size={15} className="spin" />
            <div>
              <b>Setting up the desktop</b>
              <span>{provision.message || "Working inside the machine…"}</span>
            </div>
          </div>
        )}

        {status === "lost" && attempt >= 4 && (
          <div className="display-overlay">
            <div className="display-overlay-card">
              <RefreshCw size={22} />
              <div className="t">Display disconnected</div>
              <div className="s">
                The machine is still running — the screen stream stopped.
              </div>
              <button
                className="btn primary sm"
                onClick={() => {
                  setAttempt(0);
                  setStatus("connecting");
                }}
              >
                <RefreshCw size={14} /> Reconnect
              </button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
