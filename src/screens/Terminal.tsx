import { useCallback, useEffect, useRef, useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import { Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import "@xterm/xterm/css/xterm.css";
import {
  ArrowLeft,
  Columns2,
  Loader2,
  Plus,
  RefreshCw,
  Rows2,
  ShieldCheck,
  TerminalSquare,
  X,
} from "lucide-react";
import { useStore } from "../lib/store";

interface TerminalEvent {
  data: string;
  done: boolean;
}

type PaneStatus = "connecting" | "live" | "ended";
type SplitLayout = "single" | "vsplit" | "hsplit";

interface PaneDef {
  key: string;
  label: string;
}

interface TabDef {
  key: string;
  layout: SplitLayout;
  panes: PaneDef[];
}

let nextKey = 0;
function freshKey(prefix: string): string {
  nextKey += 1;
  return `${prefix}-${Date.now().toString(36)}-${nextKey}`;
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

const MAX_PANES_PER_TAB = 4;
const MAX_TABS = 8;

type DevTerm = {
  write: (text: string) => Promise<void>;
  resize: (cols: number, rows: number) => Promise<void>;
  size: () => { cols: number; rows: number };
  text: () => string;
};

/**
 * One real shell inside the machine, rendered with xterm. Each pane owns its
 * own PTY session, so every tab and split pane is a genuinely independent
 * shell (vim in one, a build in another).
 */
function TerminalPane({
  id,
  vmName,
  paneKey,
  label,
  active,
  showHead,
  onFocus,
  onClose,
  onStatus,
}: {
  id: string;
  vmName: string;
  paneKey: string;
  label: string;
  active: boolean;
  showHead: boolean;
  onFocus: () => void;
  onClose: () => void;
  onStatus: (paneKey: string, status: PaneStatus) => void;
}) {
  const host = useRef<HTMLDivElement>(null);
  const [status, setStatus] = useState<PaneStatus>("connecting");
  // Reconnect remounts the shell, which is what a person needs when the
  // machine was still booting the first time.
  const [generation, setGeneration] = useState(0);

  useEffect(() => {
    setStatus("connecting");
    onStatus(paneKey, "connecting");
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [generation, paneKey]);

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
    if (node.offsetWidth > 0 && node.offsetHeight > 0) fit.fit();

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
        if (!disposed) {
          setStatus("ended");
          onStatus(paneKey, "ended");
        }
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
        if (disposed) {
          invoke("close_terminal", { session: s }).catch(() => {});
          return;
        }
        session = s;
        setStatus("live");
        onStatus(paneKey, "live");
        term.focus();
        // The container may have been resized while SSH was connecting.
        syncRemoteSize();
        // Automation hooks for the dev harness. Every pane is registered, and
        // the legacy __term alias points at the most recently opened pane.
        if (import.meta.env.DEV) {
          const w = window as unknown as Record<string, unknown>;
          const handle: DevTerm = {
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
          const reg = (w.__anyosTerms ??= {}) as Record<string, unknown>;
          reg[paneKey] = { session: s, label, ...handle };
          w.__term = { ...handle, session: s, label, paneKey };
        }
      })
      .catch((e) => {
        if (disposed) return;
        setStatus("ended");
        onStatus(paneKey, "ended");
        term.writeln("");
        term.writeln(`\x1b[31mCould not open a shell\x1b[0m — ${String(e)}`);
        term.writeln("Is the machine running?");
      });

    const dataSub = term.onData((data) => {
      if (session !== null) invoke("write_terminal", { session, data: encode(data) }).catch(() => {});
    });

    const onResize = () => {
      if (disposed) return;
      // Hidden tabs report a zero-size container; resizing to that would
      // collapse the PTY and garble full-screen programs.
      if (node.offsetWidth === 0 || node.offsetHeight === 0) return;
      try {
        fit.fit();
      } catch {
        /* not visible yet */
      }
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
      if (import.meta.env.DEV) {
        const w = window as unknown as Record<string, unknown>;
        const reg = w.__anyosTerms as Record<string, unknown> | undefined;
        if (reg) delete reg[paneKey];
        const legacy = w.__term as { paneKey?: string } | undefined;
        if (legacy?.paneKey === paneKey) delete w.__term;
      }
      term.dispose();
    };
  }, [id, generation, paneKey, label, onStatus]);

  return (
    <div
      className={`terminal-pane ${active ? "active" : ""}`}
      onMouseDown={onFocus}
      onFocus={onFocus}
      data-pane={paneKey}
    >
      {showHead && (
        <div className="terminal-pane-head">
          <span className={`terminal-pane-dot ${status}`} />
          <span className="terminal-pane-label">
            {vmName} · {label}
          </span>
          {status === "connecting" && <Loader2 size={12} className="spin" />}
          {status === "ended" && (
            <button
              className="btn sm ghost"
              onClick={() => setGeneration((g) => g + 1)}
              title="Reconnect this shell"
              aria-label={`Reconnect ${label}`}
            >
              <RefreshCw size={12} /> Reconnect
            </button>
          )}
          <button
            className="btn sm ghost terminal-pane-close"
            onClick={onClose}
            title="Close this pane"
            aria-label={`Close ${label}`}
          >
            <X size={13} />
          </button>
        </div>
      )}
      <div className="terminal-host" ref={host} />
    </div>
  );
}

/**
 * Terminal workspace with tabs and split panes. Each tab can show one shell or
 * up to four panes (side by side or stacked), and every pane is its own real
 * shell inside the machine. Closing the window closes all of them.
 */
export function TerminalScreen({ id }: { id: string }) {
  const closeScreen = useStore((s) => s.closeTerminal);
  const vm = useStore((s) => s.vms.find((v) => v.id === id));
  const toast = useStore((s) => s.toast);
  const [tips, setTips] = useState(() => localStorage.getItem("anyos.terminal-tip") !== "hidden");

  const [tabs, setTabs] = useState<TabDef[]>(() => [
    { key: freshKey("tab"), layout: "single", panes: [{ key: freshKey("pane"), label: "Shell 1" }] },
  ]);
  const [activeTab, setActiveTab] = useState(0);
  const [activePane, setActivePane] = useState<string | null>(null);
  const [statuses, setStatuses] = useState<Record<string, PaneStatus>>({});
  const paneCounter = useRef(1);

  const vmName = vm?.name ?? "Machine";
  const tab = tabs[activeTab] ?? tabs[0];
  const activePaneKey = tab.panes.some((p) => p.key === activePane)
    ? activePane
    : tab.panes[tab.panes.length - 1]?.key;
  const activeStatus = activePaneKey ? statuses[activePaneKey] : undefined;

  const onStatus = useCallback((paneKey: string, status: PaneStatus) => {
    setStatuses((prev) => (prev[paneKey] === status ? prev : { ...prev, [paneKey]: status }));
  }, []);

  const newTab = () => {
    if (tabs.length >= MAX_TABS) {
      toast(`Up to ${MAX_TABS} tabs at once`, "info");
      return;
    }
    paneCounter.current += 1;
    const key = freshKey("tab");
    const pane: PaneDef = { key: freshKey("pane"), label: `Shell ${paneCounter.current}` };
    setTabs((prev) => [...prev, { key, layout: "single", panes: [pane] }]);
    setActiveTab(tabs.length);
    setActivePane(pane.key);
  };

  const split = (dir: "vsplit" | "hsplit") => {
    if (!tab) return;
    if (tab.panes.length >= MAX_PANES_PER_TAB) {
      toast(`Up to ${MAX_PANES_PER_TAB} panes in one tab`, "info");
      return;
    }
    paneCounter.current += 1;
    const pane: PaneDef = { key: freshKey("pane"), label: `Shell ${paneCounter.current}` };
    setTabs((prev) =>
      prev.map((t, i) =>
        i === activeTab ? { ...t, layout: dir, panes: [...t.panes, pane] } : t,
      ),
    );
    setActivePane(pane.key);
  };

  const closePane = (paneKey: string) => {
    if (!tab) return;
    if (tab.panes.length === 1) {
      closeTab(activeTab);
      return;
    }
    const remaining = tab.panes.filter((p) => p.key !== paneKey);
    setTabs((prev) =>
      prev.map((t, i) =>
        i === activeTab
          ? { ...t, panes: remaining, layout: remaining.length === 1 ? "single" : t.layout }
          : t,
      ),
    );
    if (activePane === paneKey) {
      setActivePane(remaining[remaining.length - 1]?.key ?? null);
    }
  };

  const closeTab = (index: number) => {
    if (tabs.length <= 1) {
      closeScreen();
      return;
    }
    const next = tabs.filter((_, i) => i !== index);
    const nextIndex = Math.min(index, next.length - 1);
    setTabs(next);
    setActiveTab(nextIndex);
    const panes = next[nextIndex]?.panes ?? [];
    setActivePane(panes[panes.length - 1]?.key ?? null);
  };

  const selectTab = (index: number) => {
    setActiveTab(index);
    const panes = tabs[index]?.panes ?? [];
    setActivePane((cur) =>
      cur && panes.some((p) => p.key === cur) ? cur : (panes[panes.length - 1]?.key ?? null),
    );
  };

  return (
    <div className="terminal-screen">
      <div className="terminal-bar">
        <button
          className="btn sm ghost"
          onClick={closeScreen}
          title="Back to library"
          aria-label="Back to library"
        >
          <ArrowLeft size={15} />
        </button>
        <span className="name">{vmName}</span>

        <div className="terminal-tabs" role="tablist" aria-label="Terminal tabs">
          {tabs.map((t, i) => (
            <div
              key={t.key}
              className={`terminal-tab ${i === activeTab ? "active" : ""}`}
              role="presentation"
            >
              <button
                type="button"
                role="tab"
                aria-selected={i === activeTab}
                className="terminal-tab-label"
                onClick={() => selectTab(i)}
                onMouseDown={(e) => {
                  if (e.button === 1) {
                    e.preventDefault();
                    closeTab(i);
                  }
                }}
                title={`${vmName} tab ${i + 1}`}
              >
                <TerminalSquare size={12} />
                Tab {i + 1}
                {t.panes.length > 1 && <span className="terminal-tab-count">{t.panes.length}</span>}
              </button>
              <button
                type="button"
                className="terminal-tab-close"
                onClick={() => closeTab(i)}
                title={`Close tab ${i + 1}`}
                aria-label={`Close tab ${i + 1}`}
              >
                <X size={11} />
              </button>
            </div>
          ))}
          <button
            type="button"
            className="terminal-tab-add"
            onClick={newTab}
            title="New tab"
            aria-label="New tab"
          >
            <Plus size={14} />
          </button>
        </div>

        <div className="grow" />
        <button
          type="button"
          className="btn sm ghost"
          onClick={() => split("vsplit")}
          title="Split right (new shell side by side)"
          aria-label="Split right"
        >
          <Columns2 size={14} /> Split right
        </button>
        <button
          type="button"
          className="btn sm ghost"
          onClick={() => split("hsplit")}
          title="Split down (new shell stacked below)"
          aria-label="Split down"
        >
          <Rows2 size={14} /> Split down
        </button>
        <span
          className={`terminal-pill ${activeStatus ?? "connecting"}`}
          title="Status of the active shell"
        >
          {activeStatus === "live" ? (
            <>
              <TerminalSquare size={12} /> Shell
            </>
          ) : activeStatus === "ended" ? (
            "Closed"
          ) : (
            <>
              <Loader2 size={12} className="spin" /> Opening
            </>
          )}
        </span>
        <button
          className="btn sm ghost"
          onClick={closeScreen}
          title="Close terminal"
          aria-label="Close terminal"
        >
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

      <div className="terminal-workspace">
        {tabs.map((t, i) => (
          <div
            key={t.key}
            className={`terminal-tabpanel ${i === activeTab ? "active" : ""}`}
            role="tabpanel"
            aria-label={`Tab ${i + 1}`}
            style={i === activeTab ? undefined : { display: "none" }}
          >
            <div
              className={`terminal-panes ${
                t.layout === "vsplit" ? "split-v" : t.layout === "hsplit" ? "split-h" : "single"
              }`}
            >
              {t.panes.map((p, pi) => (
                <TerminalPane
                  key={p.key}
                  id={id}
                  vmName={vmName}
                  paneKey={p.key}
                  label={p.label}
                  active={activePane === p.key}
                  showHead={t.panes.length > 1 || t.layout !== "single"}
                  onFocus={() => {
                    if (activeTab !== i) setActiveTab(i);
                    if (activePane !== p.key) setActivePane(p.key);
                  }}
                  onClose={() => {
                    if (i !== activeTab) {
                      // Close panes only in the visible tab; hidden tabs close
                      // their last pane with the tab button.
                      return;
                    }
                    closePane(p.key);
                  }}
                  onStatus={onStatus}
                />
              ))}
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}
