import { useEffect, useState } from "react";
import { ArrowDownToLine, ArrowUpFromLine, CheckCircle2, FolderOpen, Loader2 } from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import { navigate } from "../lib/router";
import type { ShareDemoResult } from "../types";

/**
 * Guided shared-folder demo: drop a test file from Windows into the running
 * Linux machine, then create a file inside Linux and collect it back.
 */
export function ShareDemoCard() {
  const vms = useStore((s) => s.vms);
  const toast = useStore((s) => s.toast);
  const running = vms.filter((v) => v.running && !v.builder);
  const [vmId, setVmId] = useState<string | null>(null);
  const [busy, setBusy] = useState<"push" | "pull" | null>(null);
  const [results, setResults] = useState<ShareDemoResult[]>([]);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if ((!vmId || !running.some((v) => v.id === vmId)) && running.length) {
      setVmId(running[0].id);
    }
    if (running.length === 0) setVmId(null);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [vms]);

  const target = running.find((v) => v.id === vmId);

  const run = async (kind: "push" | "pull") => {
    if (!vmId || busy) return;
    setBusy(kind);
    setError(null);
    try {
      const res = kind === "push" ? await api.shareDemoPush(vmId) : await api.shareDemoPull(vmId);
      setResults((prev) => [res, ...prev.filter((r) => r.filename !== res.filename)]);
      toast(res.message, "success");
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const openFolder = (id: string) => {
    api
      .vmShareDir(id)
      .then((p) => api.openTarget(p))
      .catch((e) => toast(String(e), "error"));
  };

  return (
    <div className="card share-demo">
      {running.length === 0 ? (
        <div className="share-demo-empty">
          <b>Start a Linux machine to try the shared folder.</b>
          <span>
            The demo writes a file from Windows into Linux&apos;s <code>~/AnyOS</code> folder, then
            sends one back the other way.
          </span>
          <button className="btn sm" onClick={() => navigate({ name: "library" })}>
            Open Library
          </button>
        </div>
      ) : (
        <>
          <div className="share-demo-head">
            <div>
              <b>Two-way shared folder</b>
              <span>
                Files in the Windows AnyOS folder and <code>~/AnyOS</code> inside Linux mirror each
                other. Try it with a safe test file.
              </span>
            </div>
            <select
              className="input apps-select"
              aria-label="Machine for the shared-folder demo"
              value={vmId ?? ""}
              onChange={(e) => {
                setVmId(e.target.value);
                setResults([]);
                setError(null);
              }}
            >
              {running.map((v) => (
                <option key={v.id} value={v.id}>
                  {v.name}
                </option>
              ))}
            </select>
          </div>
          <div className="share-demo-steps">
            <div className="share-demo-step">
              <span className="num">1</span>
              <div>
                <b>Drop a file on Windows</b>
                <span>
                  Creates <code>hello-from-windows.txt</code> in your Windows shared folder and
                  copies it straight into <code>~/AnyOS</code> inside {target?.name ?? "Linux"}.
                </span>
              </div>
              <button
                type="button"
                className="btn sm"
                onClick={() => void run("push")}
                disabled={busy !== null}
              >
                {busy === "push" ? <Loader2 size={13} className="spin" /> : <ArrowUpFromLine size={13} />}
                {busy === "push" ? "Sending…" : "Send from Windows"}
              </button>
            </div>
            <div className="share-demo-step">
              <span className="num">2</span>
              <div>
                <b>Send one back from Linux</b>
                <span>
                  Writes <code>hello-from-linux.txt</code> inside Linux and collects it into your
                  Windows AnyOS folder. Open it with Notepad on Windows or Thunar in Linux.
                </span>
              </div>
              <button
                type="button"
                className="btn sm"
                onClick={() => void run("pull")}
                disabled={busy !== null}
              >
                {busy === "pull" ? <Loader2 size={13} className="spin" /> : <ArrowDownToLine size={13} />}
                {busy === "pull" ? "Collecting…" : "Fetch from Linux"}
              </button>
            </div>
          </div>
          {error && (
            <div className="linux-error" role="alert">
              {error}
            </div>
          )}
          {results.length > 0 && (
            <div className="share-demo-results" aria-live="polite">
              {results.map((r) => (
                <div className="share-demo-result" key={r.filename}>
                  <CheckCircle2 size={14} />
                  <div>
                    <b>{r.filename}</b>
                    <span>
                      Windows: <code>{r.host_path}</code> · Linux: <code>{r.guest_path}</code>
                    </span>
                  </div>
                </div>
              ))}
              {vmId && (
                <button
                  type="button"
                  className="btn sm ghost"
                  onClick={() => openFolder(vmId)}
                >
                  <FolderOpen size={13} /> Open shared folder on this PC
                </button>
              )}
            </div>
          )}
        </>
      )}
    </div>
  );
}
