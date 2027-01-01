import { useCallback, useEffect, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import {
  Copy,
  KeyRound,
  Loader2,
  RefreshCw,
  ShieldCheck,
  Terminal,
} from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import type { AutomationCall, AutomationInfo } from "../types";

/**
 * Localhost-only, token-protected automation API (item 139). Off by default.
 * The token stays in its own file and is never exported with settings.
 */
export function AutomationCard() {
  const toast = useStore((s) => s.toast);
  const [info, setInfo] = useState<AutomationInfo | null>(null);
  const [calls, setCalls] = useState<AutomationCall[]>([]);
  const [busy, setBusy] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      const [s, c] = await Promise.all([api.automationStatus(), api.automationRecent()]);
      setInfo(s);
      setCalls(c);
    } catch {
      /* app is still starting */
    }
  }, []);

  useEffect(() => {
    void load();
    const timer = window.setInterval(() => void load(), 3000);
    return () => window.clearInterval(timer);
  }, [load]);

  const toggle = async () => {
    if (!info || busy) return;
    setBusy("toggle");
    try {
      const next = await api.setAutomationEnabled(!info.enabled);
      setInfo(next);
      toast(
        next.enabled
          ? "Local automation API enabled on 127.0.0.1"
          : "Local automation API stopped",
        "success",
      );
      await load();
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const rotate = async () => {
    if (!info || busy) return;
    const yes = await ask(
      "Generate a new token? Any script using the old token will stop working until it is updated.",
      { title: "Replace automation token", kind: "warning" },
    );
    if (!yes) return;
    setBusy("rotate");
    try {
      const next = await api.regenerateAutomationToken();
      setInfo(next);
      toast("New automation token generated", "success");
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const copy = async (label: string, text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      toast(`${label} copied`, "success");
    } catch {
      toast("Could not copy to the clipboard", "error");
    }
  };

  const enabled = Boolean(info?.enabled);
  const running = Boolean(info?.running);
  const example = info?.url
    ? `curl -H "Authorization: Bearer ${info.token}" ${info.url}/v1/status`
    : "";

  return (
    <div className="settings-card card" style={{ padding: 0 }} data-automation-card>
      <div className="settings-row">
        <div className="settings-label">
          <div className="k">
            <Terminal size={13} style={{ verticalAlign: -2, marginRight: 5 }} />
            Local automation API
          </div>
          <div className="s">
            Let local scripts check and start/stop machines over HTTP on 127.0.0.1 with a bearer
            token. Off by default; the listener is never opened to other PCs and the token is not
            included in exports or diagnostics.
          </div>
        </div>
        <div style={{ display: "flex", gap: 8 }}>
          <button
            className={`btn sm ${enabled ? "" : "primary"}`}
            onClick={() => void toggle()}
            disabled={!!busy || !info}
            aria-label={enabled ? "Disable automation API" : "Enable automation API"}
          >
            {busy === "toggle" ? <Loader2 size={13} className="spin" /> : <ShieldCheck size={13} />}
            {enabled ? "Disable" : "Enable"}
          </button>
          <button
            className="btn sm"
            onClick={() => void load()}
            disabled={!!busy}
            aria-label="Refresh automation status"
          >
            <RefreshCw size={13} />
          </button>
        </div>
      </div>

      {info && (
        <div style={{ padding: "0 16px 14px", display: "grid", gap: 10 }}>
          <div
            role="status"
            style={{
              fontSize: 12,
              color: running ? "var(--green)" : enabled ? "var(--amber)" : "var(--text-3)",
            }}
          >
            {running
              ? `Running at ${info.url}`
              : enabled
                ? "Enabled, but not listening - toggle off and on to retry."
                : "Stopped"}
            <span style={{ color: "var(--text-3)" }}> - {info.note}</span>
          </div>

          {enabled && (
            <>
              <div>
                <div className="section-label" style={{ marginTop: 0 }}>
                  Endpoint
                </div>
                <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
                  <code style={{ flex: 1, wordBreak: "break-all" }}>{info.url || "(not listening)"}</code>
                  <button
                    className="btn sm"
                    onClick={() => void copy("Endpoint", info.url)}
                    disabled={!info.url}
                  >
                    <Copy size={12} /> Copy
                  </button>
                </div>
              </div>
              <div>
                <div className="section-label" style={{ marginTop: 0 }}>
                  Bearer token
                </div>
                <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
                  <code
                    aria-label="Automation token"
                    style={{ flex: 1, wordBreak: "break-all", fontSize: 11.5 }}
                  >
                    {info.token}
                  </code>
                  <button className="btn sm" onClick={() => void copy("Token", info.token)}>
                    <Copy size={12} /> Copy
                  </button>
                  <button className="btn sm" onClick={() => void rotate()} disabled={!!busy}>
                    {busy === "rotate" ? (
                      <Loader2 size={12} className="spin" />
                    ) : (
                      <KeyRound size={12} />
                    )}
                    New token
                  </button>
                </div>
              </div>
              <div>
                <div className="section-label" style={{ marginTop: 0 }}>
                  Example request
                </div>
                <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
                  <code style={{ flex: 1, wordBreak: "break-all", fontSize: 11.5 }}>{example}</code>
                  <button className="btn sm" onClick={() => void copy("Example", example)}>
                    <Copy size={12} /> Copy
                  </button>
                </div>
              </div>
              <div>
                <div className="section-label" style={{ marginTop: 0 }}>
                  Endpoints
                </div>
                <div style={{ display: "flex", flexWrap: "wrap", gap: 6 }}>
                  {info.endpoints.map((e) => (
                    <span className="pack-pkg" key={e}>
                      {e}
                    </span>
                  ))}
                </div>
              </div>
              <div>
                <div className="section-label" style={{ marginTop: 0 }}>
                  Recent calls
                </div>
                {calls.length === 0 ? (
                  <div style={{ fontSize: 12, color: "var(--text-3)" }}>
                    No calls yet. Requests can come from curl, PowerShell, Python or any local script.
                  </div>
                ) : (
                  <div className="sync-log" aria-label="Recent automation calls" style={{ maxHeight: 140, overflow: "auto" }}>
                    {calls.slice(0, 10).map((c, i) => (
                      <div className="sync-log-row" key={`${c.time}-${i}`}>
                        <span className="sync-log-time">
                          {new Date(c.time).toLocaleTimeString()}
                        </span>
                        <span className="sync-log-nums">
                          <em className={c.status < 300 ? "up" : "bad"}>
                            {c.status} {c.method} {c.path}
                          </em>
                        </span>
                        <span className="sync-log-meta">{c.note}</span>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            </>
          )}
        </div>
      )}
    </div>
  );
}
