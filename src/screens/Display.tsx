import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import RFB from "@novnc/novnc";
import { getCurrentWindow } from "@tauri-apps/api/window";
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
  ShieldAlert,
  Volume2,
  VolumeX,
  X,
} from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import { WinControls } from "../components/WinControls";
import { RoleWelcomeModal } from "../components/RoleWelcomeModal";
import type { GuestAudio } from "../types";

type Status = "connecting" | "connected" | "lost";

let gpuFallbackNotified = new Set<string>();

export function Display({ id }: { id: string }) {
  const target = useRef<HTMLDivElement>(null);
  const wrap = useRef<HTMLDivElement>(null);
  const glSurface = useRef<HTMLDivElement>(null);
  const rfb = useRef<RFB | null>(null);
  const vm = useStore((s) => s.vms.find((v) => v.id === id));
  const gl = vm?.use_gl ?? false;
  const closeDisplay = useStore((s) => s.closeDisplay);
  const stopVm = useStore((s) => s.stopVm);
  const toast = useStore((s) => s.toast);
  const provision = useStore((s) => s.provision[id]);
  const fullscreenOnOpen = useStore((s) => s.settings?.fullscreen_on_open ?? true);
  const autoFit = useStore((s) => s.settings?.auto_fit_resolution ?? true);
  const [status, setStatus] = useState<Status>("connecting");
  const [full, setFull] = useState(false);
  const [barShown, setBarShown] = useState(true);
  const [hint, setHint] = useState(false);
  const [everRan, setEverRan] = useState(false);
  // Stable identity: getCurrentWindow() returns a new object each call, and a
  // changing dependency would re-run the fullscreen effect on every render —
  // which fights the user's attempt to leave fullscreen.
  const win = useMemo(() => getCurrentWindow(), []);
  const [attempt, setAttempt] = useState(0);
  const [session, setSession] = useState<string | null>(null);

  // Guest volume/mute popover (item 48). The controls drive PulseAudio inside
  // Linux over SSH, so they work for VNC and the Hardware 3D presenter alike.
  const [audioOpen, setAudioOpen] = useState(false);
  const [audio, setAudio] = useState<GuestAudio | null>(null);
  const [audioBusy, setAudioBusy] = useState(false);
  const audioWrapRef = useRef<HTMLDivElement>(null);
  const audioSaveTimer = useRef<number | undefined>(undefined);

  const loadAudio = useCallback(async () => {
    try {
      setAudio(await api.guestAudioStatus(id));
    } catch (e) {
      setAudio({ available: false, volume: 0, muted: false, message: String(e) });
    }
  }, [id]);

  const toggleAudio = () => {
    setAudioOpen((open) => {
      const next = !open;
      if (next) {
        setAudio(null);
        void loadAudio();
      }
      return next;
    });
  };

  const applyMute = async () => {
    if (!audio || !audio.available || audioBusy) return;
    setAudioBusy(true);
    try {
      const res = await api.setGuestAudio(id, null, !audio.muted);
      setAudio(res);
      if (!res.available && res.message) toast(res.message, "error");
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setAudioBusy(false);
    }
  };

  const applyVolume = (value: number) => {
    setAudio((a) => (a ? { ...a, volume: value } : a));
    window.clearTimeout(audioSaveTimer.current);
    audioSaveTimer.current = window.setTimeout(async () => {
      try {
        const res = await api.setGuestAudio(id, value, null);
        setAudio(res);
      } catch (e) {
        toast(String(e), "error");
      }
    }, 220);
  };

  useEffect(() => {
    if (!audioOpen) return;
    const onDown = (e: MouseEvent) => {
      if (audioWrapRef.current && !audioWrapRef.current.contains(e.target as Node)) {
        setAudioOpen(false);
      }
    };
    window.addEventListener("mousedown", onDown, true);
    return () => window.removeEventListener("mousedown", onDown, true);
  }, [audioOpen]);

  useEffect(() => () => window.clearTimeout(audioSaveTimer.current), []);

  useEffect(() => {
    if (gl) {
      // The native GL window is the screen; there is no VNC stream to connect.
      setStatus("connected");
      return;
    }
    let dead = false;
    let client: RFB | null = null;

    (async () => {
      try {
        const bridge = await api.vncWsPort(id);
        if (dead || !target.current) return;

        target.current.innerHTML = "";
        // The bridge only accepts this per-machine token, so another local page
        // or process that guesses the port cannot drive the display.
        client = new RFB(
          target.current,
          `ws://127.0.0.1:${bridge.port}?token=${encodeURIComponent(bridge.token)}`,
        );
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
        // On loopback, compression costs more CPU than it saves bandwidth.
        client.compressionLevel = 1;
        client.qualityLevel = 7;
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
            api.clipboardWriteText(text).catch(() => {});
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
  }, [id, attempt, gl]);

  // Auto-heal a dropped session a few times before asking the user — but never
  // when the machine itself is gone.
  // Auto-fit the Linux desktop to the display area with XRandR. Resizes are
  // debounced; a guest that is still booting or has no XRandR is retried a few
  // times and then left alone (it keeps its own resolution).
  useEffect(() => {
    if (!autoFit || status !== "connected") return;
    let cancelled = false;
    let timer: number | undefined;
    let retry = 0;
    let lastW = 0;
    let lastH = 0;
    let lastSent = 0;
    let inFlight = false;

    const send = async (force: boolean) => {
      const el = wrap.current;
      if (!el || inFlight || cancelled) return;
      const w = Math.floor(el.clientWidth);
      const h = Math.floor(el.clientHeight);
      if (w < 400 || h < 300) return;
      if (!force && Math.abs(w - lastW) < 8 && Math.abs(h - lastH) < 8) return;
      if (!force && Date.now() - lastSent < 450) return;
      lastW = w;
      lastH = h;
      lastSent = Date.now();
      inFlight = true;
      try {
        const res = await api.fitGuestDisplay(id, w, h);
        if (cancelled) return;
        if (res.supported) {
          retry = 0;
        } else if (retry < 10) {
          // The desktop session may not be up yet; try again shortly.
          retry += 1;
          lastW = 0;
          lastH = 0;
          timer = window.setTimeout(() => {
            lastSent = 0;
            void send(true);
          }, 2500);
        }
      } catch {
        /* the machine may be stopping */
      } finally {
        inFlight = false;
      }
    };

    void send(true);
    const observer = new ResizeObserver(() => {
      window.clearTimeout(timer);
      timer = window.setTimeout(() => void send(false), 380);
    });
    if (wrap.current) observer.observe(wrap.current);
    return () => {
      cancelled = true;
      observer.disconnect();
      window.clearTimeout(timer);
    };
  }, [id, status, autoFit]);

  // Tell the person once when hardware 3D could not start and AnyOS fell back
  // to the software display.
  useEffect(() => {
    if (!vm || vm.use_gl || !vm.gpu_fallback || gpuFallbackNotified.has(vm.id)) return;
    gpuFallbackNotified.add(vm.id);
    const key = `anyos.gpu-fallback-${vm.id}`;
    if (sessionStorage.getItem(key)) return;
    sessionStorage.setItem(key, "1");
    toast(
      "Hardware 3D could not start on this PC \u2014 using the software display (VNC) instead.",
      "info",
    );
  }, [vm, toast]);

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
      const next = !(await win.isFullscreen());
      await win.setFullscreen(next);
      setFull(next);
    } catch {
      /* ignore */
    }
  }, [win]);

  // Opening a machine is like switching to a PC: take the whole screen unless
  // the person turned that off in Settings. Leaving gives the app back.
  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        if (fullscreenOnOpen) await win.setFullscreen(true);
        if (!cancelled) setFull(await win.isFullscreen());
      } catch {
        /* ignore */
      }
    })();
    return () => {
      cancelled = true;
      win.setFullscreen(false).catch(() => {});
    };
  }, [fullscreenOnOpen, win]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey && e.altKey && e.shiftKey && (e.key === "Q" || e.key === "q")) {
        e.preventDefault();
        e.stopPropagation();
        closeDisplay();
        return;
      }
      // Ctrl+Alt+Shift+F, not Escape: Escape belongs to the guest (vim, games),
      // and a fullscreen desktop should not eat it.
      if (e.ctrlKey && e.altKey && e.shiftKey && (e.key === "F" || e.key === "f")) {
        e.preventDefault();
        e.stopPropagation();
        toggleFull();
        return;
      }
      if (e.key === "Escape" && !full) closeDisplay();
    };
    // Capture phase: noVNC stops propagation of the keys it forwards, so a
    // bubble-phase listener never sees our own shortcuts.
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [closeDisplay, full, toggleFull]);

  // In fullscreen the desktop owns the screen; the toolbar slides away and
  // returns when the pointer rests against the very top edge. The dwell
  // matters: the guest's own top bar lives there, and a passing pointer must
  // not eat clicks meant for its clock or quick settings.
  useEffect(() => {
    if (!full || gl) {
      setBarShown(true);
      return;
    }
    let hideTimer: number | undefined;
    let showTimer: number | undefined;
    const hideLater = (ms: number) => {
      if (hideTimer) window.clearTimeout(hideTimer);
      hideTimer = window.setTimeout(() => setBarShown(false), ms);
    };
    const onMove = (e: MouseEvent) => {
      if (e.clientY <= 6) {
        if (hideTimer) {
          window.clearTimeout(hideTimer);
          hideTimer = undefined;
        }
        if (!showTimer) {
          showTimer = window.setTimeout(() => {
            showTimer = undefined;
            setBarShown(true);
          }, 260);
        }
      } else {
        if (showTimer) {
          window.clearTimeout(showTimer);
          showTimer = undefined;
        }
        if (hideTimer === undefined) hideLater(1200);
      }
    };
    window.addEventListener("mousemove", onMove);
    hideLater(2400);
    return () => {
      window.removeEventListener("mousemove", onMove);
      if (hideTimer) window.clearTimeout(hideTimer);
      if (showTimer) window.clearTimeout(showTimer);
    };
  }, [full, gl]);

  // One-time pointer hint, so a hidden toolbar never feels like a trap.
  useEffect(() => {
    if (!full || gl) return;
    if (localStorage.getItem("anyos.fullscreen-hint")) return;
    localStorage.setItem("anyos.fullscreen-hint", "1");
    setHint(true);
    const t = window.setTimeout(() => setHint(false), 6000);
    return () => window.clearTimeout(t);
  }, [full, gl]);

  // The GL presenter is a native child window, so it has to be told where to
  // sit whenever the layout changes. Attach retries while QEMU is still
  // creating its window on boot.
  const glBlocked =
    !!vm && (!vm.welcome_done || provision?.status === "running");
  useEffect(() => {
    if (!gl) return;
    if (glBlocked) {
      // A modal or provisioning overlay lives in the app webview; the native
      // GL window is a separate top-level window above it, so hide the GL
      // window while an overlay needs to be seen and clicked.
      api.glDetach(id).catch(() => {});
      return;
    }
    let tries = 0;
    let raf = 0;
    let cancelled = false;

    const rect = () => {
      const el = glSurface.current;
      if (!el) return null;
      const r = el.getBoundingClientRect();
      const dpr = window.devicePixelRatio || 1;
      return {
        x: Math.round(r.left * dpr),
        y: Math.round(r.top * dpr),
        w: Math.max(1, Math.round(r.width * dpr)),
        h: Math.max(1, Math.round(r.height * dpr)),
      };
    };

    const attach = () => {
      if (cancelled) return;
      const box = rect();
      if (!box) return;
      api
        .glAttach(id, box.x, box.y, box.w, box.h)
        .then(() => {
          if (!cancelled) setStatus("connected");
        })
        .catch(() => {
          if (!cancelled && ++tries < 30) window.setTimeout(attach, 700);
        });
    };

    attach();
    const onResize = () => {
      cancelAnimationFrame(raf);
      raf = requestAnimationFrame(() => {
        const box = rect();
        if (box) api.glResize(id, box.x, box.y, box.w, box.h).catch(() => {});
      });
    };
    window.addEventListener("resize", onResize);
    // QEMU's SDL window resizes itself whenever the guest changes resolution
    // (auto-fit) and briefly shrinks to the framebuffer size. Re-assert the
    // display area on a short cadence so the desktop always fills it.
    const fitTimer = window.setInterval(() => {
      const box = rect();
      if (box) api.glFit(id, box.x, box.y, box.w, box.h).catch(() => {});
    }, 600);
    return () => {
      cancelled = true;
      window.removeEventListener("resize", onResize);
      cancelAnimationFrame(raf);
      window.clearInterval(fitTimer);
      api.glDetach(id).catch(() => {});
    };
  }, [gl, id, glBlocked]);

  // A machine that was running and then stops did so on purpose (poweroff,
  // reboot, or a crash): say what happened and offer the way back instead of
  // pretending the display simply dropped.
  // A machine that stops (poweroff from inside, or a crash) should hand the
  // app back instead of leaving a black screen. Close the desktop first; the
  // library then shows the machine as stopped with a Start button.
  useEffect(() => {
    if (!vm) return;
    if (vm.running) {
      setEverRan(true);
      return;
    }
    if (everRan) {
      toast(`${vm.name} has shut down`, "info");
      closeDisplay();
    }
  }, [vm, everRan, toast, closeDisplay]);

  const paste = async () => {
    try {
      const text = await api.clipboardReadText();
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
    <div className={`display-screen ${full ? "full" : ""}`}>
      <div className={`display-bar ${full && !gl ? "floating" : ""} ${barShown ? "" : "hidden"}`}>
        <button className="btn sm ghost" onClick={closeDisplay} title="Back to library (Ctrl+Alt+Shift+Q)" aria-label="Back to library">
          <ArrowLeft size={15} />
        </button>
        <span className="name">{vm?.name ?? "Virtual machine"}</span>
        {status === "connecting" && (
          <span className="status-pill">
            <Loader2 size={12} className="spin" /> Connecting
          </span>
        )}
        {status === "connected" && (
          <span className={`status-pill running${gl ? " gl" : ""}`}>
            <span className="dot" /> {gl ? "Hardware 3D" : "Live"}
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
        {vm?.safe_mode && (
          <span
            className="status-pill safe"
            title="Safe mode: shared-folder sync, port forwards, audio and starter extras are off for this session. Power off and start normally to restore them."
          >
            <ShieldAlert size={12} /> Safe mode
          </span>
        )}
        <div className="grow" />
        {session && <span className="display-hint">{session}</span>}
        {!gl && (
          <button className="btn sm ghost" onClick={paste} title="Clipboard" aria-label="Paste clipboard into the machine">
            <Clipboard size={15} />
          </button>
        )}
        <div className="audio-wrap" ref={audioWrapRef}>
          <button
            className="btn sm ghost"
            onClick={toggleAudio}
            title="Machine sound — volume and mute"
            aria-label="Machine sound volume and mute"
            aria-expanded={audioOpen}
          >
            {audio?.available && audio.muted ? <VolumeX size={15} /> : <Volume2 size={15} />}
          </button>
          {audioOpen && (
            <div className="audio-pop" role="dialog" aria-label="Machine sound">
              <div className="audio-pop-head">
                <b>Machine sound</b>
                <button
                  className="btn sm ghost"
                  onClick={() => setAudioOpen(false)}
                  aria-label="Close sound controls"
                >
                  <X size={13} />
                </button>
              </div>
              {!audio ? (
                <div className="audio-pop-note">Reading the volume…</div>
              ) : !audio.available ? (
                <div className="audio-pop-note">
                  {audio.message || "Sound controls are not available in this machine."}
                </div>
              ) : (
                <>
                  <div className="audio-pop-row">
                    <button
                      className="btn sm"
                      onClick={() => void applyMute()}
                      aria-pressed={audio.muted}
                      aria-label={audio.muted ? "Unmute machine sound" : "Mute machine sound"}
                      disabled={audioBusy}
                    >
                      {audio.muted ? <VolumeX size={14} /> : <Volume2 size={14} />}
                      {audio.muted ? "Muted" : "Sound on"}
                    </button>
                    <span className="audio-value">{audio.volume}%</span>
                  </div>
                  <input
                    className="range"
                    type="range"
                    min={0}
                    max={100}
                    step={5}
                    value={audio.volume}
                    aria-label="Machine volume"
                    disabled={audio.muted}
                    onChange={(e) => applyVolume(Number(e.target.value))}
                  />
                  <div className="audio-pop-note">
                    Controls the Linux default output (PulseAudio): videos, music and app sounds.
                  </div>
                </>
              )}
            </div>
          )}
        </div>
        <button
          className="btn sm ghost"
          onClick={() => rfb.current?.sendCtrlAltDel()}
          title="Send Ctrl+Alt+Del"
          aria-label="Send Ctrl+Alt+Del"
        >
          <Keyboard size={15} />
        </button>
        <button className="btn sm ghost" onClick={toggleFull} title="Fullscreen (Ctrl+Alt+Shift+F)" aria-label={full ? "Leave fullscreen" : "Enter fullscreen"}>
          {full ? <Minimize2 size={15} /> : <Maximize2 size={15} />}
        </button>
        <button
          className="btn sm ghost"
          onClick={() => useStore.getState().openTerminal(id)}
          title="Terminal"
          aria-label="Open terminal"
        >
          <TerminalSquare size={14} />
        </button>
        <button
          className="btn sm ghost"
          onClick={() => useStore.getState().suspendVm(id)}
          aria-label="Suspend machine"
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
        {!full && (
          <>
            <div className="bar-sep" />
            <WinControls />
          </>
        )}
      </div>

      <div className="canvas-wrap" ref={wrap}>
        <div ref={target} className="rfb-target" style={gl ? { display: "none" } : undefined} />
        <div ref={glSurface} className="gl-surface" style={gl ? undefined : { display: "none" }} />
        {provision?.status === "running" && (
          <div className="display-toast">
            <Loader2 size={15} className="spin" />
            <div>
              <b>Setting up the desktop</b>
              <span>{provision.message || "Working inside the machine…"}</span>
            </div>
          </div>
        )}

        {hint && (
          <div className="display-hint-toast" role="status" aria-live="polite">
            Top edge: toolbar · Ctrl+Alt+Shift+F fullscreen · Ctrl+Alt+Shift+Q back to AnyOS
          </div>
        )}

        {vm && !vm.welcome_done && !vm.safe_mode && (
          <RoleWelcomeModal vmId={vm.id} machineName={vm.name} />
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
