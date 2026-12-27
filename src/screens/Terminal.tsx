import { useEffect, useRef, useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import { Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import "@xterm/xterm/css/xterm.css";
import { ArrowLeft, Loader2, RefreshCw, ShieldCheck, TerminalSquare, X } from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";

interface TerminalEvent {
  data: string;
  done: boolean;
}

function decode(b64: string): Uint8Array {
  const raw = atob(b64);
  const out = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i++) out[i] = raw.charCodeAt(i);
  return out;
}

function encode(text: string): string {
  const bytes = new TextEncoder().encode(text);
  let raw = "";
  for (let i = 0; i < bytes.length; i++) raw += String.fromCharCode(bytes[i]);
  return btoa(raw);
}

/**
 * A real shell inside the machine, over the SSH channel it already has.
 *
 * A PTY is allocated remotely (`ssh -tt`), so full-screen programs behave:
 * vim, htop, less and top all work.
 */
export function TerminalScreen({ id }: { id: string }) {
  const host = useRef<HTMLDivElement>(null);
  const close = useStore((s) => s.closeTerminal);
  const vm = useStore((s) => s.vms.find((v) => v.id === id));
  const toast = useStore((s) => s.toast);
  const [tips, setTips] = useState(() => localStorage.getItem("anyos.terminal-tip") !== "hidden");

  const [status, setStatus] = useState<"connecting" | "live" | "ended">("connecting");
  // Reconnect remounts the shell, which is what a person needs when the
  // machine was still booting the first time.
  const [generation, setGeneration] = useState(0);

  useEffect(() => {
    const node = host.current;
    if (!node) return;

    const term = new Terminal({
      fontFamily: '"Cascadia Mono", "Consolas", ui-monospace, monospace',
      fontSize: 13,
      lineHeight: 1.3,
      cursorBlink: true,
      allowProposedApi: true,
      scrollback: 5000,
      theme: {
        background: "#0b0b0c",
        foreground: "#e6e6ea",
        cursor: "#f5f5f7",
        selectionBackground: "rgba(255,255,255,0.18)",
        black: "#151517",
        brightBlack: "#6e6e76",
        red: "#f87171",
        green: "#4ade80",
        yellow: "#fbbf24",
        blue: "#6f9cf5",
        magenta: "#c084fc",
        cyan: "#22d3ee",
        white: "#e6e6ea",
        brightWhite: "#ffffff",
      },
    });
    const fit = new FitAddon();
    term.loadAddon(fit);
    term.open(node);
    fit.fit();
    term.focus();

    let session: number | null = null;
    let disposed = false;
    let lastCols = term.cols;
    let lastRows = term.rows;

    const syncRemoteSize = () => {
      if (disposed || session === null) return;
      if (term.cols === lastCols && term.rows === lastRows) return;
      lastCols = term.cols;
      lastRows = term.rows;
      invoke("resize_terminal", { session, cols: term.cols, rows: term.rows }).catch(() => {});
    };

    const channel = new Channel<TerminalEvent>();
    channel.onmessage = (event) => {
      if (event.done) {
        if (!disposed) setStatus("ended");
        return;
      }
      term.write(decode(event.data));
    };

    invoke<number>("start_terminal", {
      id,
      cols: term.cols,
      rows: term.rows,
      onEvent: channel,
    })
      .then((s) => {
        session = s;
        setStatus("live");
        term.focus();
        // The container may have been resized while SSH was connecting.
        syncRemoteSize();
        // Automation hook for the dev harness.
        if (import.meta.env.DEV) {
          (window as unknown as Record<string, unknown>).__term = {
            session: s,
            write: (text: string) => invoke("write_terminal", { session: s, data: encode(text) }),
            resize: (cols: number, rows: number) =>
              invoke("resize_terminal", { session: s, cols, rows }),
            size: () => ({ cols: term.cols, rows: term.rows }),
            text: () => {
              const buf = term.buffer.active;
              let out = "";
              for (let i = 0; i < buf.length; i++) {
                out += `${buf.getLine(i)?.translateToString(true) ?? ""}\n`;
              }
              return out;
            },
          };
        }
      })
      .catch((e) => {
        setStatus("ended");
        term.writeln("");
        term.writeln(`\x1b[31mCould not open a shell\x1b[0m — ${String(e)}`);
        term.writeln("Is the machine running?");
      });

    const dataSub = term.onData((data) => {
      if (session !== null) invoke("write_terminal", { session, data: encode(data) }).catch(() => {});
    });

    const onResize = () => {
      if (disposed) return;
      fit.fit();
      // Send the new size out-of-band to the PTY bridge. Nothing is typed
      // into the shell, so vim/htop receive a real SIGWINCH instead of stray
      // `stty` keystrokes.
      syncRemoteSize();
    };
    const observer = new ResizeObserver(onResize);
    observer.observe(node);
    window.addEventListener("resize", onResize);

    return () => {
      disposed = true;
      observer.disconnect();
      window.removeEventListener("resize", onResize);
      dataSub.dispose();
      if (session !== null) invoke("close_terminal", { session }).catch(() => {});
      term.dispose();
    };
  }, [id, generation]);

  return (
    <div className="terminal-screen">
      <div className="terminal-bar">
        <button className="btn sm ghost" onClick={close} title="Back to library" aria-label="Back to library">
          <ArrowLeft size={15} />
        </button>
        <span className="name">{vm?.name ?? "Machine"}</span>
        <span className={`terminal-pill ${status}`}>
          {status === "connecting" ? (
            <>
              <Loader2 size={12} className="spin" /> Opening
            </>
          ) : status === "live" ? (
            <>
              <TerminalSquare size={12} /> Shell
            </>
          ) : (
            "Closed"
          )}
        </span>
        <div className="grow" />
        {status === "ended" && (
          <button className="btn sm" onClick={() => setGeneration((g) => g + 1)}>
            <RefreshCw size={13} /> Reconnect
          </button>
        )}
        <button className="btn sm ghost" onClick={close} title="Close terminal" aria-label="Close terminal">
          Close
        </button>
      </div>
      {tips && (
        <div className="terminal-tip">
          <ShieldCheck size={15} />
          <div>
            <b>Pasting commands from the internet can break this machine.</b>
            <span>
              If it breaks, power it off and use Go back on its card to return to your
              last restore point.
            </span>
          </div>
          <button
            className="btn sm ghost"
            onClick={() => {
              localStorage.setItem("anyos.terminal-tip", "hidden");
              setTips(false);
            }}
            title="Hide this tip"
            aria-label="Hide this tip"
          >
            <X size={14} />
          </button>
        </div>
      )}
      <div className="terminal-host" ref={host} />
    </div>
  );
}
