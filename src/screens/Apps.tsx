import { useEffect, useMemo, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { Channel } from "@tauri-apps/api/core";
import {
  Check,
  Download,
  Loader2,
  PackageOpen,
  Play,
  Search,
  ShieldCheck,
  X,
} from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import { navigate } from "../lib/router";
import type { AppEntry, AppEvent } from "../types";

type State = "installing" | "done" | "error";

/**
 * A curated catalog that installs software inside a running machine with its
 * own package manager. The point is that a beginner never has to paste an apt
 * command from a chat window to get a browser or a Bible study tool.
 */
export function Apps() {
  const vms = useStore((s) => s.vms);
  const toast = useStore((s) => s.toast);
  const running = vms.filter((v) => v.running);

  const [vmId, setVmId] = useState<string | null>(null);
  const [apps, setApps] = useState<AppEntry[]>([]);
  const [cat, setCat] = useState("All");
  const [q, setQ] = useState("");
  const [state, setState] = useState<Record<string, State>>({});
  const [log, setLog] = useState<{ app: string; line: string } | null>(null);

  useEffect(() => {
    api.listApps().then(setApps).catch(() => {});
  }, []);

  useEffect(() => {
    if (!vmId && running.length) setVmId(running[0].id);
  }, [running, vmId]);

  const categories = useMemo(
    () => ["All", ...Array.from(new Set(apps.map((a) => a.category)))],
    [apps],
  );

  const visible = useMemo(() => {
    const needle = q.trim().toLowerCase();
    return apps.filter(
      (a) =>
        (cat === "All" || a.category === cat) &&
        (!needle ||
          a.name.toLowerCase().includes(needle) ||
          a.description.toLowerCase().includes(needle)),
    );
  }, [apps, cat, q]);

  const install = async (app: AppEntry) => {
    if (!vmId) {
      toast("Start a machine first — apps install inside it", "info");
      return;
    }
    const machine = vms.find((v) => v.id === vmId);
    const yes = await ask(
      `Install ${app.name} inside ${machine?.name ?? "the Linux machine"}?\n\nThe machine will download and install: ${app.packages.join(", ")}. This needs internet access inside Linux.`,
      { title: `Install ${app.name}`, kind: "info" },
    );
    if (!yes) return;
    setState((s) => ({ ...s, [app.id]: "installing" }));
    setLog({ app: app.name, line: "Starting…" });

    const channel = new Channel<AppEvent>();
    channel.onmessage = (event) => {
      if (event.done) {
        setState((s) => ({ ...s, [app.id]: event.ok ? "done" : "error" }));
        toast(
          event.ok ? `${app.name} is installed` : `${app.name} could not be installed`,
          event.ok ? "success" : "error",
        );
        setLog(null);
        return;
      }
      setLog({ app: app.name, line: event.line });
    };

    try {
      await api.installApp(vmId, app.id, channel);
    } catch (e) {
      setState((s) => ({ ...s, [app.id]: "error" }));
      toast(String(e), "error");
      setLog(null);
    }
  };

  const target = vms.find((v) => v.id === vmId);

  return (
    <div className="page fade-in">
      <div className="page-head">
        <div>
          <div className="page-title">Apps</div>
          <div className="page-sub">
            Install software inside a running machine — no terminal commands, no
            copy-paste.
          </div>
        </div>
        <div className="apps-target">
          {running.length === 0 ? (
            <button className="btn sm" onClick={() => navigate({ name: "library" })}>
              <Play size={13} /> Start a machine first
            </button>
          ) : (
            <>
              <span className="apps-target-label">Install into</span>
              <select
                className="input apps-select"
                aria-label="Install apps into machine"
                value={vmId ?? ""}
                onChange={(e) => setVmId(e.target.value)}
              >
                {running.map((v) => (
                  <option key={v.id} value={v.id}>
                    {v.name}
                  </option>
                ))}
              </select>
            </>
          )}
        </div>
      </div>

      {running.length === 0 && (
        <div className="apps-note">
          <PackageOpen size={16} />
          <div>
            <b>Apps need a running machine.</b>
            <span>
              Start one from the Library, then come back — everything here installs
              inside it, not on Windows.
            </span>
          </div>
        </div>
      )}

      <div className="toolbar apps-toolbar">
        <div className="input-wrap">
          <Search size={15} aria-hidden="true" />
          <input
            className="input"
            type="search"
            aria-label="Search apps"
            placeholder="Search apps…"
            value={q}
            onChange={(e) => setQ(e.target.value)}
          />
        </div>
        <div className="chips" role="group" aria-label="App categories">
          {categories.map((c) => (
            <button
              key={c}
              className={`chip ${cat === c ? "active" : ""}`}
              aria-pressed={cat === c}
              onClick={() => setCat(c)}
            >
              {c}
            </button>
          ))}
        </div>
      </div>

      <div className="apps-grid">
        {visible.map((app) => {
          const st = state[app.id];
          return (
            <div key={app.id} className="app-card">
              <div className="app-card-head">
                <div className="app-name">{app.name}</div>
                <span className="app-cat">{app.category}</span>
              </div>
              <div className="app-desc">{app.description}</div>
              <div className="app-foot">
                <span className="app-pkg">{app.packages.join(" ")}</span>
                {st === "done" ? (
                  <span className="app-done">
                    <Check size={14} /> Installed
                  </span>
                ) : st === "error" ? (
                  <button className="btn sm" onClick={() => install(app)}>
                    <X size={13} /> Retry
                  </button>
                ) : (
                  <button
                    className="btn sm"
                    onClick={() => install(app)}
                    disabled={st === "installing" || !vmId}
                  >
                    {st === "installing" ? (
                      <>
                        <Loader2 size={13} className="spin" /> Installing
                      </>
                    ) : (
                      <>
                        <Download size={13} /> Install
                      </>
                    )}
                  </button>
                )}
              </div>
            </div>
          );
        })}
        {visible.length === 0 && (
          <div className="apps-empty">Nothing matches that search.</div>
        )}
      </div>

      {log && (
        <div className="apps-log" role="status" aria-live="polite">
          <Loader2 size={14} className="spin" />
          <b>{log.app}</b>
          <span>{log.line || "Working…"}</span>
        </div>
      )}

      <div className="apps-foot-note">
        <ShieldCheck size={14} />
        Packages come from the machine's own signed repositories.{" "}
        {target ? `Target: ${target.name}.` : ""}
      </div>
    </div>
  );
}
