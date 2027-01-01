import { useCallback, useEffect, useRef, useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import { Terminal, type ITheme } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import "@xterm/xterm/css/xterm.css";
import {
  ArrowLeft,
  BookMarked,
  ChevronDown,
  ChevronUp,
  ClipboardPaste,
  Columns2,
  Copy,
  LifeBuoy,
  Loader2,
  Plus,
  RefreshCw,
  Rows2,
  Search,
  ShieldCheck,
  TerminalSquare,
  Trash2,
  X,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import { useStore } from "../lib/store";
import { api } from "../lib/api";
import { coachSearch } from "../lib/coach";
import { explainInCoach } from "../lib/coachNav";

interface TerminalEvent {
  data: string;
  done: boolean;
}

type PaneStatus = "connecting" | "live" | "ended";
type SplitLayout = "single" | "vsplit" | "hsplit";
type ThemeId = "dark" | "midnight" | "light" | "high-contrast";

interface PaneDef {
  key: string;
  label: string;
}

interface TabDef {
  key: string;
  layout: SplitLayout;
  panes: PaneDef[];
}

interface TermPrefs {
  fontSize: number;
  theme: ThemeId;
}

interface Snippet {
  id: string;
  label: string;
  command: string;
  note: string;
}

const PREFS_KEY = "anyos.terminal.prefs";
const SNIPPETS_KEY = "anyos.terminal.snippets";

const THEMES: Record<ThemeId, { name: string; theme: ITheme }> = {
  dark: {
    name: "Dark",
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
  },
  midnight: {
    name: "Midnight blue",
    theme: {
      background: "#0a1020",
      foreground: "#dbe6ff",
      cursor: "#8fb6ff",
      selectionBackground: "rgba(143,182,255,0.30)",
      black: "#0d1526",
      brightBlack: "#5a6b8c",
      red: "#ff7b8a",
      green: "#7ee2a8",
      yellow: "#ffd166",
      blue: "#7aa2ff",
      magenta: "#d3a8ff",
      cyan: "#6fe3f2",
      white: "#dbe6ff",
      brightWhite: "#ffffff",
    },
  },
  light: {
    name: "Light",
    theme: {
      background: "#f7f7f9",
      foreground: "#1c1c22",
      cursor: "#1c1c22",
      selectionBackground: "rgba(40,80,180,0.22)",
      black: "#1c1c22",
      red: "#b42318",
      green: "#1b7f3b",
      yellow: "#946200",
      blue: "#1d4ed8",
      magenta: "#7e22ce",
      cyan: "#0e7490",
      white: "#e5e5ea",
      brightBlack: "#6b6b78",
      brightRed: "#d92d20",
      brightGreen: "#15803d",
      brightYellow: "#a16207",
      brightBlue: "#2563eb",
      brightMagenta: "#9333ea",
      brightCyan: "#0891b2",
      brightWhite: "#ffffff",
    },
  },
  "high-contrast": {
    name: "High contrast",
    theme: {
      background: "#000000",
      foreground: "#ffffff",
      cursor: "#ffff00",
      selectionBackground: "rgba(255,255,0,0.35)",
      black: "#000000",
      brightBlack: "#a0a0a0",
      red: "#ff5555",
      green: "#55ff55",
      yellow: "#ffff55",
      blue: "#5599ff",
      magenta: "#ff55ff",
      cyan: "#55ffff",
      white: "#ffffff",
      brightWhite: "#ffffff",
    },
  },
};

const DEFAULT_SNIPPETS: Snippet[] = [
  {
    id: "update",
    label: "Update Linux packages",
    command: "sudo apt update && sudo apt upgrade -y",
    note: "Refreshes the package lists and installs available security and software updates. Safe on Debian, Ubuntu and Workbench; can take a few minutes.",
  },
  {
    id: "disk",
    label: "Show free disk space",
    command: "df -h",
    note: "Read-only: lists each filesystem with its size, used and free space so you can see what is full.",
  },
  {
    id: "clean",
    label: "Clear package caches",
    command: "sudo apt clean && sudo apt autoremove -y",
    note: "Deletes downloaded .deb archives and removes packages nothing depends on any more. It does not touch your personal files.",
  },
  {
    id: "venv",
    label: "Create a Python environment",
    command: "python3 -m venv .venv && source .venv/bin/activate",
    note: "Creates a private .venv folder in the current directory and activates it so pip installs stay isolated from the system Python.",
  },
  {
    id: "http",
    label: "Serve this folder on port 8000",
    command: "python3 -m http.server 8000",
    note: "Starts a small read-only web server for the current folder on port 8000. Press Ctrl+C to stop it; use the Ports dialog to open it from Windows.",
  },
];

function loadPrefs(): TermPrefs {
  try {
    const raw = JSON.parse(localStorage.getItem(PREFS_KEY) || "{}") as Partial<TermPrefs>;
    const fontSize = typeof raw.fontSize === "number" ? Math.min(28, Math.max(9, Math.round(raw.fontSize))) : 13;
    const theme = raw.theme && raw.theme in THEMES ? raw.theme : "dark";
    return { fontSize, theme };
  } catch {
    return { fontSize: 13, theme: "dark" };
  }
}

function loadSnippets(): Snippet[] {
  try {
    const raw = JSON.parse(localStorage.getItem(SNIPPETS_KEY) || "[]") as unknown;
    if (Array.isArray(raw)) {
      const clean = raw.filter(
        (s): s is Snippet =>
          !!s &&
          typeof (s as Snippet).id === "string" &&
          typeof (s as Snippet).label === "string" &&
          typeof (s as Snippet).command === "string" &&
          typeof (s as Snippet).note === "string",
      );
      if (clean.length) return clean;
    }
  } catch {
    /* fall through to defaults */
  }
  return DEFAULT_SNIPPETS;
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

interface PaneControl {
  focus: () => void;
  write: (text: string) => void;
  paste: (text: string) => void;
  selection: () => string;
  copyAll: () => string;
  search: (query: string) => number;
  step: (dir: 1 | -1) => string;
  clearSearch: () => void;
  applyPrefs: (prefs: TermPrefs) => void;
  size: () => { cols: number; rows: number };
}

const paneControls = new Map<string, PaneControl>();

type DevTerm = {
  write: (text: string) => Promise<void>;
  resize: (cols: number, rows: number) => Promise<void>;
  size: () => { cols: number; rows: number };
  text: () => string;
  search: (q: string) => number;
  step: (dir: 1 | -1) => string;
  copyAll: () => string;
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
  prefs,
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
  prefs: TermPrefs;
  onFocus: () => void;
  onClose: () => void;
  onStatus: (paneKey: string, status: PaneStatus) => void;
}) {
  const host = useRef<HTMLDivElement>(null);
  const prefsRef = useRef(prefs);
  prefsRef.current = prefs;
  const controlRef = useRef<PaneControl | null>(null);
  const [status, setStatus] = useState<PaneStatus>("connecting");
  // Reconnect remounts the shell, which is what a person needs when the
  // machine was still booting the first time.
  const [generation, setGeneration] = useState(0);

  useEffect(() => {
    setStatus("connecting");
    onStatus(paneKey, "connecting");
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [generation, paneKey]);

  // Apply theme / font-size changes to the live xterm without restarting the
  // shell session.
  useEffect(() => {
    controlRef.current?.applyPrefs(prefs);
  }, [prefs]);

  useEffect(() => {
    const node = host.current;
    if (!node) return;
    const initialPrefs = prefsRef.current;

    const term = new Terminal({
      fontFamily: '"Cascadia Mono", "Consolas", ui-monospace, monospace',
      fontSize: initialPrefs.fontSize,
      lineHeight: 1.3,
      cursorBlink: true,
      allowProposedApi: true,
      scrollback: 5000,
      theme: THEMES[initialPrefs.theme].theme,
    });
    const fit = new FitAddon();
    term.loadAddon(fit);
    term.open(node);
    if (node.offsetWidth > 0 && node.offsetHeight > 0) fit.fit();

    let session: number | null = null;
    let disposed = false;
    let lastCols = term.cols;
    let lastRows = term.rows;
    let matches: { row: number; col: number; len: number }[] = [];
    let matchIndex = -1;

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

    const applyMatch = () => {
      const m = matches[matchIndex];
      if (!m) return;
      term.select(m.col, m.row, m.len);
      term.scrollToLine(Math.max(0, m.row - Math.floor(term.rows / 2)));
      term.focus();
    };

    const control: PaneControl = {
      focus: () => term.focus(),
      write: (text: string) => {
        if (session !== null) invoke("write_terminal", { session, data: encode(text) }).catch(() => {});
      },
      paste: (text: string) => {
        if (session !== null) term.paste(text);
      },
      selection: () => term.getSelection(),
      copyAll: () => {
        const buf = term.buffer.active;
        const lines: string[] = [];
        for (let i = 0; i < buf.length; i++) {
          lines.push(buf.getLine(i)?.translateToString(true) ?? "");
        }
        return lines.join("\n").replace(/\s+$/, "");
      },
      search: (query: string) => {
        matches = [];
        matchIndex = -1;
        const needle = query.trim().toLowerCase();
        if (needle) {
          const buf = term.buffer.active;
          for (let row = 0; row < buf.length; row++) {
            const text = (buf.getLine(row)?.translateToString(true) ?? "").toLowerCase();
            let from = 0;
            while (from <= text.length - needle.length) {
              const at = text.indexOf(needle, from);
              if (at < 0) break;
              matches.push({ row, col: at, len: needle.length });
              from = at + Math.max(1, needle.length);
            }
          }
        }
        if (matches.length) {
          matchIndex = 0;
          applyMatch();
        } else {
          term.clearSelection();
        }
        return matches.length;
      },
      step: (dir: 1 | -1) => {
        if (!matches.length) return "0/0";
        matchIndex = (matchIndex + dir + matches.length) % matches.length;
        applyMatch();
        return `${matchIndex + 1}/${matches.length}`;
      },
      clearSearch: () => {
        matches = [];
        matchIndex = -1;
        term.clearSelection();
      },
      applyPrefs: (next: TermPrefs) => {
        term.options.fontSize = next.fontSize;
        term.options.theme = THEMES[next.theme].theme;
        if (node.offsetWidth > 0 && node.offsetHeight > 0) {
          try {
            fit.fit();
          } catch {
            /* not visible */
          }
          syncRemoteSize();
        }
      },
      size: () => ({ cols: term.cols, rows: term.rows }),
    };
    controlRef.current = control;
    paneControls.set(paneKey, control);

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
            text: () => control.copyAll(),
            search: (q: string) => control.search(q),
            step: (dir: 1 | -1) => control.step(dir),
            copyAll: () => control.copyAll(),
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
      paneControls.delete(paneKey);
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

  const [prefs, setPrefs] = useState<TermPrefs>(loadPrefs);
  const [snippets, setSnippets] = useState<Snippet[]>(loadSnippets);
  const [searchOpen, setSearchOpen] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");
  const [searchLabel, setSearchLabel] = useState("");
  const [showSnippets, setShowSnippets] = useState(false);
  const [confirmSnippet, setConfirmSnippet] = useState<Snippet | null>(null);
  const [newSnippet, setNewSnippet] = useState({ label: "", command: "", note: "" });
  const searchInput = useRef<HTMLInputElement>(null);
  const searchValue = useRef(searchQuery);
  searchValue.current = searchQuery;

  const vmName = vm?.name ?? "Machine";
  const tab = tabs[activeTab] ?? tabs[0];
  const activePaneKey = tab.panes.some((p) => p.key === activePane)
    ? activePane
    : tab.panes[tab.panes.length - 1]?.key;
  const activeStatus = activePaneKey ? statuses[activePaneKey] : undefined;

  const updatePrefs = (change: (prev: TermPrefs) => TermPrefs) => {
    setPrefs((prev) => {
      const next = change(prev);
      localStorage.setItem(PREFS_KEY, JSON.stringify(next));
      return next;
    });
  };
  const savePrefs = (next: TermPrefs) => {
    setPrefs(next);
    localStorage.setItem(PREFS_KEY, JSON.stringify(next));
  };
  const bumpFont = (delta: number) => {
    updatePrefs((prev) => ({
      ...prev,
      fontSize: Math.min(28, Math.max(9, prev.fontSize + delta)),
    }));
  };

  const saveSnippets = (next: Snippet[]) => {
    setSnippets(next);
    localStorage.setItem(SNIPPETS_KEY, JSON.stringify(next));
  };

  const onStatus = useCallback((paneKey: string, status: PaneStatus) => {
    setStatuses((prev) => (prev[paneKey] === status ? prev : { ...prev, [paneKey]: status }));
  }, []);

  useEffect(() => {
    localStorage.setItem(SNIPPETS_KEY, JSON.stringify(snippets));
  }, [snippets]);

  const newTab = useCallback(() => {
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
  }, [tabs.length, toast]);

  const split = (dir: "vsplit" | "hsplit") => {
    if (!tab) return;
    if (tab.panes.length >= MAX_PANES_PER_TAB) {
      toast(`Up to ${MAX_PANES_PER_TAB} panes in one tab`, "info");
      return;
    }
    paneCounter.current += 1;
    const pane: PaneDef = { key: freshKey("pane"), label: `Shell ${paneCounter.current}` };
    setTabs((prev) =>
      prev.map((t, i) => (i === activeTab ? { ...t, layout: dir, panes: [...t.panes, pane] } : t)),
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

  // Run the search whenever the query, active pane or open state changes.
  useEffect(() => {
    if (!searchOpen) return;
    if (!activePaneKey) return;
    const control = paneControls.get(activePaneKey);
    if (!control) return;
    if (!searchQuery.trim()) {
      control.clearSearch();
      setSearchLabel("");
      return;
    }
    const count = control.search(searchQuery);
    setSearchLabel(count ? `1/${count}` : "0/0");
  }, [searchOpen, searchQuery, activePaneKey, activeTab]);

  const openSearch = () => {
    setSearchOpen(true);
    window.setTimeout(() => searchInput.current?.focus(), 0);
  };
  const closeSearch = () => {
    const control = activePaneKey ? paneControls.get(activePaneKey) : null;
    control?.clearSearch();
    setSearchOpen(false);
    setSearchQuery("");
    setSearchLabel("");
    control?.focus();
  };
  const stepSearch = (dir: 1 | -1) => {
    const control = activePaneKey ? paneControls.get(activePaneKey) : null;
    if (!control || !searchQuery.trim()) return;
    setSearchLabel(control.step(dir));
  };

  const copySelection = async () => {
    const control = activePaneKey ? paneControls.get(activePaneKey) : null;
    const text = control?.selection() || "";
    if (!text) {
      toast("Select some terminal text first (or use Copy all)", "info");
      return;
    }
    try {
      await api.clipboardWriteText(text);
      toast("Selection copied", "success");
    } catch (e) {
      toast(String(e), "error");
    }
  };

  const explainSelection = () => {
    const control = activePaneKey ? paneControls.get(activePaneKey) : null;
    const text = control?.selection().trim() || "";
    if (!text) {
      toast(
        "Select a command or error line in the terminal first, then press Explain",
        "info",
      );
      return;
    }
    explainInCoach(text);
  };

  const copyAll = async () => {
    const control = activePaneKey ? paneControls.get(activePaneKey) : null;
    const text = control?.copyAll() || "";
    if (!text) {
      toast("Nothing to copy yet", "info");
      return;
    }
    try {
      await api.clipboardWriteText(text);
      toast("Copied all terminal text", "success");
    } catch (e) {
      toast(String(e), "error");
    }
  };

  const pasteFromClipboard = async () => {
    const control = activePaneKey ? paneControls.get(activePaneKey) : null;
    if (!control) return;
    try {
      const text = await api.clipboardReadText();
      if (!text) return;
      control.paste(text);
      control.focus();
    } catch (e) {
      toast(String(e), "error");
    }
  };

  const runSnippet = (snippet: Snippet) => {
    const control = activePaneKey ? paneControls.get(activePaneKey) : null;
    if (!control) {
      toast("No open shell to run this in", "error");
      return;
    }
    control.write(snippet.command + "\n");
    control.focus();
    setConfirmSnippet(null);
    setShowSnippets(false);
    toast("Sent to the active shell", "success");
  };

  // Terminal keyboard shortcuts (window capture so xterm cannot swallow them).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const ctrl = e.ctrlKey || e.metaKey;
      const key = e.key.toLowerCase();
      if (ctrl && e.shiftKey && !e.altKey && key === "t") {
        e.preventDefault();
        e.stopPropagation();
        newTab();
      } else if (ctrl && e.shiftKey && !e.altKey && key === "w") {
        e.preventDefault();
        e.stopPropagation();
        closeTab(activeTab);
      } else if (ctrl && !e.shiftKey && !e.altKey && key === "f") {
        e.preventDefault();
        e.stopPropagation();
        openSearch();
      } else if (e.key === "F3") {
        e.preventDefault();
        e.stopPropagation();
        stepSearch(e.shiftKey ? -1 : 1);
      } else if (ctrl && e.shiftKey && !e.altKey && key === "c" && activePaneKey) {
        // Only steal Ctrl+Shift+C when the xterm does not have a selection —
        // xterm's own copy handler covers the selection path, and plain Ctrl+C
        // still goes to the shell as SIGINT.
        const control = paneControls.get(activePaneKey);
        if (control && !control.selection()) {
          e.preventDefault();
          e.stopPropagation();
          void copyAll();
        }
      } else if (ctrl && e.shiftKey && !e.altKey && key === "v") {
        e.preventDefault();
        e.stopPropagation();
        void pasteFromClipboard();
      } else if (ctrl && !e.altKey && (e.key === "+" || e.key === "=")) {
        e.preventDefault();
        e.stopPropagation();
        bumpFont(1);
      } else if (ctrl && !e.altKey && e.key === "-") {
        e.preventDefault();
        e.stopPropagation();
        bumpFont(-1);
      } else if (ctrl && !e.altKey && e.key === "0") {
        e.preventDefault();
        e.stopPropagation();
        savePrefs({ ...prefs, fontSize: 13 });
      } else if (e.key === "Escape" && searchOpen) {
        e.preventDefault();
        e.stopPropagation();
        closeSearch();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeTab, activePaneKey, tabs, searchOpen, searchQuery, prefs, newTab, closeTab, closeSearch, stepSearch]);

  const addSnippet = () => {
    const label = newSnippet.label.trim();
    const command = newSnippet.command.trim();
    if (!label || !command) {
      toast("Give the snippet a name and a command", "info");
      return;
    }
    const snippet: Snippet = {
      id: freshKey("snip"),
      label,
      command,
      note: newSnippet.note.trim(),
    };
    saveSnippets([...snippets, snippet]);
    setNewSnippet({ label: "", command: "", note: "" });
    toast("Snippet saved", "success");
  };

  const explainSnippet = (s: Snippet) =>
    s.note.trim() ||
    coachSearch(s.command)[0]?.topic.meaning ||
    "Review this command in the box above before running it in your active shell.";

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
            title="New tab (Ctrl+Shift+T)"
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

      <div className="terminal-tools" role="toolbar" aria-label="Terminal tools">
        <button
          type="button"
          className="btn sm ghost"
          onClick={() => (searchOpen ? closeSearch() : openSearch())}
          title="Search scrollback (Ctrl+F)"
          aria-label="Search terminal"
        >
          <Search size={13} /> Search
        </button>
        <button
          type="button"
          className="btn sm ghost"
          onClick={() => void copySelection()}
          title="Copy selected text (Ctrl+Shift+C)"
          aria-label="Copy selection"
        >
          <Copy size={13} /> Copy
        </button>
        <button
          type="button"
          className="btn sm ghost"
          onClick={explainSelection}
          title="Explain the selected command or error with Linux Coach (offline)"
          aria-label="Explain selected text with Linux Coach"
        >
          <LifeBuoy size={13} /> Explain
        </button>
        <button
          type="button"
          className="btn sm ghost"
          onClick={() => void copyAll()}
          title="Copy all scrollback text of the active shell"
          aria-label="Copy all terminal text"
        >
          <Copy size={13} /> Copy all
        </button>
        <button
          type="button"
          className="btn sm ghost"
          onClick={() => void pasteFromClipboard()}
          title="Paste clipboard into the active shell (Ctrl+Shift+V)"
          aria-label="Paste into terminal"
        >
          <ClipboardPaste size={13} /> Paste
        </button>
        <span className="terminal-tools-sep" />
        <button
          type="button"
          className="btn sm ghost"
          onClick={() => bumpFont(-1)}
          title="Smaller terminal text (Ctrl+-)"
          aria-label="Zoom terminal out"
        >
          <ZoomOut size={13} />
        </button>
        <span className="terminal-font-size" aria-label="Terminal font size">
          {prefs.fontSize}px
        </span>
        <button
          type="button"
          className="btn sm ghost"
          onClick={() => bumpFont(1)}
          title="Larger terminal text (Ctrl++)"
          aria-label="Zoom terminal in"
        >
          <ZoomIn size={13} />
        </button>
        <select
          className="input terminal-theme-select"
          aria-label="Terminal theme"
          value={prefs.theme}
          onChange={(e) => savePrefs({ ...prefs, theme: e.target.value as ThemeId })}
          title="Terminal theme"
        >
          {Object.entries(THEMES).map(([tid, t]) => (
            <option key={tid} value={tid}>
              {t.name}
            </option>
          ))}
        </select>
        <span className="terminal-tools-sep" />
        <button
          type="button"
          className={`btn sm ghost ${showSnippets ? "active" : ""}`}
          onClick={() => {
            setShowSnippets((v) => !v);
            setConfirmSnippet(null);
          }}
          title="Saved command snippets with an explanation before running"
          aria-label="Saved command snippets"
        >
          <BookMarked size={13} /> Snippets
        </button>
      </div>

      {searchOpen && (
        <div className="terminal-search" role="search" aria-label="Search terminal scrollback">
          <Search size={14} />
          <input
            ref={searchInput}
            className="terminal-search-input"
            aria-label="Search terminal text"
            placeholder="Find in this shell's scrollback…"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                stepSearch(e.shiftKey ? -1 : 1);
              } else if (e.key === "Escape") {
                e.preventDefault();
                closeSearch();
              }
            }}
          />
          <span className="terminal-search-count" aria-live="polite">
            {searchLabel || (searchQuery.trim() ? "0/0" : "")}
          </span>
          <button
            type="button"
            className="btn sm ghost"
            onClick={() => stepSearch(-1)}
            title="Previous match (Shift+F3)"
            aria-label="Previous match"
          >
            <ChevronUp size={14} />
          </button>
          <button
            type="button"
            className="btn sm ghost"
            onClick={() => stepSearch(1)}
            title="Next match (F3)"
            aria-label="Next match"
          >
            <ChevronDown size={14} />
          </button>
          <button
            type="button"
            className="btn sm ghost"
            onClick={closeSearch}
            title="Close search (Esc)"
            aria-label="Close search"
          >
            <X size={14} />
          </button>
        </div>
      )}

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
              {t.panes.map((p) => (
                <TerminalPane
                  key={p.key}
                  id={id}
                  vmName={vmName}
                  paneKey={p.key}
                  label={p.label}
                  active={activePaneKey === p.key}
                  showHead={t.panes.length > 1 || t.layout !== "single"}
                  prefs={prefs}
                  onFocus={() => {
                    if (activeTab !== i) setActiveTab(i);
                    if (activePane !== p.key) setActivePane(p.key);
                  }}
                  onClose={() => {
                    if (i !== activeTab) return;
                    closePane(p.key);
                  }}
                  onStatus={onStatus}
                />
              ))}
            </div>
          </div>
        ))}

        {showSnippets && (
          <aside className="terminal-snippets" aria-label="Command snippets">
            <div className="terminal-snippets-head">
              <div>
                <b>Command snippets</b>
                <span>Review the explanation before anything runs.</span>
              </div>
              <button
                type="button"
                className="btn sm ghost"
                onClick={() => {
                  setShowSnippets(false);
                  setConfirmSnippet(null);
                }}
                aria-label="Close snippets"
              >
                <X size={14} />
              </button>
            </div>
            <div className="terminal-snippets-list">
              {confirmSnippet ? (
                <div className="snippet-confirm" role="alertdialog" aria-label="Explain command before running">
                  <div className="coach-kicker">Before you run this</div>
                  <b>{confirmSnippet.label}</b>
                  <pre>{confirmSnippet.command}</pre>
                  <p>{explainSnippet(confirmSnippet)}</p>
                  <div className="snippet-actions">
                    <button
                      type="button"
                      className="btn sm primary"
                      onClick={() => runSnippet(confirmSnippet)}
                    >
                      Run in active shell
                    </button>
                    <button
                      type="button"
                      className="btn sm ghost"
                      onClick={() => setConfirmSnippet(null)}
                    >
                      Cancel
                    </button>
                  </div>
                </div>
              ) : (
                snippets.map((s) => (
                  <div className="snippet-item" key={s.id}>
                    <div className="snippet-copy">
                      <b>{s.label}</b>
                      <code>{s.command}</code>
                    </div>
                    <div className="snippet-actions">
                      <button
                        type="button"
                        className="btn sm"
                        onClick={() => setConfirmSnippet(s)}
                        aria-label={`Review and run snippet ${s.label}`}
                      >
                        Run…
                      </button>
                      {s.id.startsWith("snip-") && (
                        <button
                          type="button"
                          className="btn sm ghost"
                          onClick={() => saveSnippets(snippets.filter((x) => x.id !== s.id))}
                          aria-label={`Delete snippet ${s.label}`}
                          title="Delete snippet"
                        >
                          <Trash2 size={12} />
                        </button>
                      )}
                    </div>
                  </div>
                ))
              )}
            </div>
            <div className="terminal-snippet-add">
              <b>Add a snippet</b>
              <input
                className="input"
                aria-label="Snippet name"
                placeholder="Name (for example: Check disk)"
                value={newSnippet.label}
                onChange={(e) => setNewSnippet({ ...newSnippet, label: e.target.value })}
              />
              <input
                className="input"
                aria-label="Snippet command"
                placeholder="Command to run"
                value={newSnippet.command}
                spellCheck={false}
                onChange={(e) => setNewSnippet({ ...newSnippet, command: e.target.value })}
              />
              <textarea
                className="input"
                aria-label="Snippet explanation"
                placeholder="What does it do? Shown before it runs."
                rows={2}
                value={newSnippet.note}
                onChange={(e) => setNewSnippet({ ...newSnippet, note: e.target.value })}
              />
              <button
                type="button"
                className="btn sm"
                onClick={addSnippet}
                disabled={!newSnippet.label.trim() || !newSnippet.command.trim()}
              >
                <Plus size={13} /> Save snippet
              </button>
            </div>
          </aside>
        )}
      </div>
    </div>
  );
}
