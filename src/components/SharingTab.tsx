import { useCallback, useEffect, useState } from "react";
import {
  Activity,
  ArrowRight,
  CheckCircle2,
  Clock,
  FolderSync,
  Info,
  Loader2,
  Pause,
  Play,
  RefreshCw,
  Send,
  ShieldAlert,
  Wrench,
  XCircle,
} from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import type { ShareFile, ShareHealth, SyncEvent, Vm } from "../types";

function fmtBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  let value = bytes;
  let i = 0;
  while (value >= 1024 && i < units.length - 1) {
    value /= 1024;
    i++;
  }
  return `${value.toFixed(value >= 100 || i === 0 ? 0 : 1)} ${units[i]}`;
}

const INTERVALS = [2, 3, 5, 10, 15, 30, 60];

/**
 * Sharing panel (items 63, 64, 74, 75): shared-folder sync controls, the sync
 * activity log, a shared-folder health check with repair, and moving files to
 * another machine.
 */
export function SharingTab({ vm }: { vm: Vm }) {
  const toast = useStore((s) => s.toast);
  const vms = useStore((s) => s.vms);
  const refreshVms = useStore((s) => s.refreshVms);

  // ── Controls ─────────────────────────────────────────────────────────────
  const [busy, setBusy] = useState<string | null>(null);
  const [intervalSecs, setIntervalSecs] = useState(vm.sync_interval_secs ?? 3);
  const [excludesText, setExcludesText] = useState((vm.sync_excludes ?? []).join(", "));
  const [events, setEvents] = useState<SyncEvent[] | null>(null);
  const [logBusy, setLogBusy] = useState(false);

  useEffect(() => {
    setIntervalSecs(vm.sync_interval_secs ?? 3);
    setExcludesText((vm.sync_excludes ?? []).join(", "));
  }, [vm.id, vm.sync_interval_secs, vm.sync_excludes]);

  const loadLog = useCallback(async () => {
    setLogBusy(true);
    try {
      setEvents(await api.syncActivity(vm.id, 20));
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setLogBusy(false);
    }
  }, [vm.id, toast]);

  useEffect(() => {
    void loadLog();
  }, [loadLog, vm.running]);

  const saveControls = async (
    patch: { paused?: boolean; interval?: number; excludes?: string[] },
    okay: string,
  ) => {
    setBusy("controls");
    try {
      await api.setSyncControls(
        vm.id,
        patch.paused ?? null,
        patch.interval ?? null,
        patch.excludes ?? null,
      );
      await refreshVms();
      toast(okay, "success");
      await loadLog();
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const syncNow = async () => {
    setBusy("now");
    try {
      await api.syncNow(vm.id);
      toast("Syncing the shared folder now…", "success");
      window.setTimeout(() => void loadLog(), 1500);
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const parseExcludes = (text: string): string[] =>
    text
      .split(/[,\n]/)
      .map((s) => s.trim())
      .filter(Boolean);

  const dirtyExcludes =
    parseExcludes(excludesText).join("\u0000").toLowerCase() !==
      (vm.sync_excludes ?? []).join("\u0000").toLowerCase() ||
    parseExcludes(excludesText).length !== (vm.sync_excludes ?? []).length;

  // ── Health ───────────────────────────────────────────────────────────────
  const [health, setHealth] = useState<ShareHealth | null>(null);
  const [healthBusy, setHealthBusy] = useState(false);
  const [repairBusy, setRepairBusy] = useState(false);

  const checkHealth = useCallback(async () => {
    setHealthBusy(true);
    try {
      setHealth(await api.shareHealth(vm.id));
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setHealthBusy(false);
    }
  }, [vm.id, toast]);

  useEffect(() => {
    setHealth(null);
    void checkHealth();
  }, [checkHealth, vm.running]);

  const repair = async () => {
    setRepairBusy(true);
    try {
      const msg = await api.repairShareFolder(vm.id);
      toast(msg, "success");
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setRepairBusy(false);
      void checkHealth();
    }
  };

  // ── Move files to another machine ────────────────────────────────────────
  const [shareFiles, setShareFiles] = useState<ShareFile[] | null>(null);
  const [filesBusy, setFilesBusy] = useState(false);
  const [selected, setSelected] = useState<Record<string, boolean>>({});
  const [targetId, setTargetId] = useState("");
  const [sendBusy, setSendBusy] = useState(false);
  const [sentMessage, setSentMessage] = useState<string | null>(null);
  const others = vms.filter((v) => v.id !== vm.id);

  useEffect(() => {
    if (!others.some((v) => v.id === targetId)) {
      setTargetId(others[0]?.id ?? "");
    }
  }, [others, targetId]);

  const loadShareFiles = useCallback(async () => {
    setFilesBusy(true);
    try {
      const list = await api.listShareFiles(vm.id);
      setShareFiles(list);
      setSelected((prev) => {
        const next: Record<string, boolean> = {};
        for (const f of list) if (prev[f.rel]) next[f.rel] = true;
        return next;
      });
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setFilesBusy(false);
    }
  }, [vm.id, toast]);

  useEffect(() => {
    setSentMessage(null);
    setShareFiles(null);
    setSelected({});
    void loadShareFiles();
  }, [loadShareFiles]);

  const chosen = (shareFiles ?? []).filter((f) => selected[f.rel]).map((f) => f.rel);
  const target = others.find((v) => v.id === targetId);

  const sendFiles = async () => {
    if (!target || chosen.length === 0) return;
    setSendBusy(true);
    setSentMessage(null);
    try {
      const res = await api.transferShareFiles(vm.id, target.id, chosen);
      setSentMessage(res.message);
      toast(res.message, "success");
      setSelected({});
      await refreshVms();
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setSendBusy(false);
    }
  };

  return (
    <div className="sharing">
      {/* Shared-folder health (item 74) */}
      <div className="insight-section">
        <div className="insight-section-head">
          <div>
            <b>Shared-folder health</b>
            <span>
              Checks that the Windows folder is writable and, while Linux runs, that SSH, the guest
              helper and ~/AnyOS inside Linux all answer.
            </span>
          </div>
          <button className="btn sm" onClick={() => void checkHealth()} disabled={healthBusy || repairBusy}>
            {healthBusy ? <Loader2 size={13} className="spin" /> : <RefreshCw size={13} />}
            {healthBusy ? "Checking…" : health ? "Check again" : "Check health"}
          </button>
        </div>
        {health && (
          <div className={`share-health ${health.ok ? "ok" : "bad"}`} role="status" aria-live="polite">
            <div className="share-health-top">
              <span className="share-health-icon">
                {health.ok ? <CheckCircle2 size={16} /> : <ShieldAlert size={16} />}
              </span>
              <div className="share-health-text">
                <b>{health.summary}</b>
                <span className="share-health-path" title={health.share_dir}>
                  {health.share_dir}
                </span>
              </div>
              {!health.ok && (
                <button className="btn sm" onClick={() => void repair()} disabled={repairBusy}>
                  {repairBusy ? <Loader2 size={12} className="spin" /> : <Wrench size={12} />}
                  {repairBusy ? "Repairing…" : "Repair folder"}
                </button>
              )}
            </div>
            <div className="share-health-checks">
              <span className={`share-pill ${health.share_exists ? "ok" : "bad"}`}>
                {health.share_exists ? <CheckCircle2 size={11} /> : <XCircle size={11} />} Folder exists
              </span>
              <span className={`share-pill ${health.writable ? "ok" : "bad"}`}>
                {health.writable ? <CheckCircle2 size={11} /> : <XCircle size={11} />} Windows writable
              </span>
              {health.running ? (
                <>
                  <span className={`share-pill ${health.ssh_ok ? "ok" : "bad"}`}>
                    {health.ssh_ok ? <CheckCircle2 size={11} /> : <XCircle size={11} />} SSH
                  </span>
                  <span className={`share-pill ${health.guest_share_ok ? "ok" : "bad"}`}>
                    {health.guest_share_ok ? <CheckCircle2 size={11} /> : <XCircle size={11} />} Linux ~/AnyOS
                  </span>
                  <span className={`share-pill ${health.agent_ok ? "ok" : "bad"}`}>
                    {health.agent_ok ? <CheckCircle2 size={11} /> : <XCircle size={11} />} Guest helper
                  </span>
                </>
              ) : (
                <span className="share-pill">Linux side checked on start</span>
              )}
              <span className="share-pill">
                {health.files} file(s) · {fmtBytes(health.bytes)}
              </span>
              {health.sync_paused && <span className="share-pill warn">Sync paused</span>}
            </div>
            {health.issues.length > 0 && (
              <ul className="share-issues">
                {health.issues.map((issue, i) => (
                  <li key={i}>{issue}</li>
                ))}
              </ul>
            )}
          </div>
        )}
      </div>

      {/* Sync controls (item 63) */}
      <div className="insight-section">
        <div className="insight-section-head">
          <div>
            <b>Shared-folder sync</b>
            <span>
              Pause or resume syncing, choose how often AnyOS checks for changes, skip folder or file
              names, or sync right now.
            </span>
          </div>
          <button
            className="btn sm"
            onClick={() => void syncNow()}
            disabled={!vm.running || Boolean(vm.sync_paused) || busy !== null}
            title={
              !vm.running
                ? "Start the machine first"
                : vm.sync_paused
                  ? "Sync is paused — resume it first"
                  : "Sync the shared folder now"
            }
          >
            {busy === "now" ? <Loader2 size={13} className="spin" /> : <FolderSync size={13} />}
            Sync now
          </button>
        </div>

        <div className="share-controls">
          <div className="share-control-row">
            <div className="share-control-label">
              <b>Syncing</b>
              <span>
                {vm.sync_paused
                  ? "Paused — files stay as they are until you resume."
                  : vm.running
                    ? `Active — checking for changes every ${vm.sync_interval_secs ?? 3} seconds.`
                    : "Will resume automatically the next time the machine starts."}
              </span>
            </div>
            <button
              className={`btn sm ${vm.sync_paused ? "primary" : ""}`}
              onClick={() =>
                void saveControls(
                  { paused: !vm.sync_paused },
                  vm.sync_paused ? "Shared-folder sync resumed" : "Shared-folder sync paused",
                )
              }
              disabled={busy !== null}
            >
              {busy === "controls" ? (
                <Loader2 size={13} className="spin" />
              ) : vm.sync_paused ? (
                <Play size={13} />
              ) : (
                <Pause size={13} />
              )}
              {vm.sync_paused ? "Resume sync" : "Pause sync"}
            </button>
          </div>

          <div className="share-control-row">
            <div className="share-control-label">
              <b>Check for changes every</b>
              <span>Shorter means changes show up sooner; longer uses a little less CPU.</span>
            </div>
            <div className="share-inline">
              <select
                className="select sm"
                aria-label="Sync interval"
                value={intervalSecs}
                onChange={(e) => setIntervalSecs(Number(e.target.value))}
              >
                {INTERVALS.map((s) => (
                  <option key={s} value={s}>
                    {s} seconds
                  </option>
                ))}
              </select>
              <button
                className="btn sm"
                onClick={() =>
                  void saveControls({ interval: intervalSecs }, `Sync interval set to ${intervalSecs} seconds`)
                }
                disabled={busy !== null || intervalSecs === (vm.sync_interval_secs ?? 3)}
              >
                Save
              </button>
            </div>
          </div>

          <div className="share-control-row">
            <div className="share-control-label">
              <b>Skip these names</b>
              <span>
                Extra folder or file names to leave out of sync, separated by commas (whole names, any
                folder depth). Build, node_modules, .git and similar are always skipped.
              </span>
            </div>
            <div className="share-inline share-excludes">
              <input
                className="input"
                aria-label="Names to skip during sync"
                placeholder="e.g. Footage, *.iso…"
                value={excludesText}
                maxLength={600}
                onChange={(e) => setExcludesText(e.target.value)}
              />
              <button
                className="btn sm"
                onClick={() =>
                  void saveControls(
                    { excludes: parseExcludes(excludesText) },
                    "Sync skip list saved",
                  )
                }
                disabled={busy !== null || !dirtyExcludes}
              >
                Save
              </button>
            </div>
          </div>
        </div>
      </div>

      {/* Sync activity log (item 64) */}
      <div className="insight-section">
        <div className="insight-section-head">
          <div>
            <b>Sync activity</b>
            <span>
              The last 20 syncs that changed something or hit an error (newest first). Steady ticks
              with nothing to do are not logged.
            </span>
          </div>
          <button className="btn sm" onClick={() => void loadLog()} disabled={logBusy}>
            {logBusy ? <Loader2 size={13} className="spin" /> : <RefreshCw size={13} />}
            Refresh
          </button>
        </div>
        {events && events.length === 0 && (
          <div className="insight-note">
            <Info size={14} /> Nothing has synced yet for this machine. Copy a file into the shared
            folder or inside ~/AnyOS in Linux and it will appear here.
          </div>
        )}
        {events && events.length > 0 && (
          <div className="sync-log" role="list" aria-label="Sync activity">
            {events.map((e, i) => (
              <div className="sync-log-row" role="listitem" key={`${e.time}-${i}`}>
                <span className="sync-log-time" title={new Date(e.time).toLocaleString()}>
                  <Clock size={11} />{" "}
                  {new Date(e.time).toLocaleTimeString(undefined, {
                    hour: "2-digit",
                    minute: "2-digit",
                    second: "2-digit",
                  })}
                </span>
                <span className="sync-log-nums">
                  {e.sent > 0 && <em className="up">↑ {e.sent} sent</em>}
                  {e.received > 0 && <em className="down">↓ {e.received} received</em>}
                  {e.deleted > 0 && <em className="del">{e.deleted} deleted</em>}
                  {e.conflicts > 0 && <em className="warn">{e.conflicts} conflict(s)</em>}
                  {e.errors > 0 && <em className="bad">{e.errors} error(s)</em>}
                </span>
                <span className="sync-log-meta">
                  {fmtBytes(e.bytes_sent + e.bytes_received)} · {e.duration_ms} ms
                </span>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Move files to another machine (item 75) */}
      <div className="insight-section">
        <div className="insight-section-head">
          <div>
            <b>Send files to another machine</b>
            <span>
              Pick files from this machine's shared folder and copy them into another machine's shared
              folder, under a <code>from-…</code> subfolder so they show up in its ~/AnyOS.
            </span>
          </div>
          <button className="btn sm" onClick={() => void loadShareFiles()} disabled={filesBusy || sendBusy}>
            {filesBusy ? <Loader2 size={13} className="spin" /> : <RefreshCw size={13} />}
            Refresh
          </button>
        </div>
        {others.length === 0 ? (
          <div className="insight-note">
            <Info size={14} /> This is your only machine. Create another one first (Create machine),
            then come back here to send files between them.
          </div>
        ) : (
          <>
            {shareFiles && shareFiles.length === 0 && (
              <div className="insight-note">
                <Info size={14} /> This machine's shared folder is empty. Copy a file into it or put
                a file in ~/AnyOS inside Linux and let it sync first.
              </div>
            )}
            {shareFiles && shareFiles.length > 0 && (
              <div className="transfer-list">
                {shareFiles.map((f) => (
                  <label className="transfer-row" key={f.rel}>
                    <input
                      type="checkbox"
                      checked={Boolean(selected[f.rel])}
                      onChange={(e) =>
                        setSelected((prev) => ({ ...prev, [f.rel]: e.target.checked }))
                      }
                    />
                    <span className="transfer-name" title={f.rel}>
                      {f.rel}
                    </span>
                    <span className="transfer-size">{fmtBytes(f.size)}</span>
                  </label>
                ))}
              </div>
            )}
            <div className="transfer-actions">
              <span className="transfer-pick">
                Send <b>{chosen.length}</b> selected file(s) to:
              </span>
              <select
                className="select sm"
                aria-label="Target machine"
                value={targetId}
                onChange={(e) => setTargetId(e.target.value)}
              >
                {others.map((v) => (
                  <option key={v.id} value={v.id}>
                    {v.name}
                    {v.running ? " (running)" : " (stopped)"}
                  </option>
                ))}
              </select>
              <button
                className="btn sm primary"
                onClick={() => void sendFiles()}
                disabled={chosen.length === 0 || !target || sendBusy}
              >
                {sendBusy ? <Loader2 size={13} className="spin" /> : <Send size={13} />}
                {sendBusy ? "Sending…" : "Send files"}
              </button>
            </div>
            {target && !target.running && chosen.length > 0 && (
              <div className="insight-note">
                <Info size={14} /> {target.name} is stopped. The files are placed in its shared
                folder now and will appear inside Linux the next time it starts.
              </div>
            )}
            {sentMessage && (
              <div className="transfer-done">
                <ArrowRight size={13} /> {sentMessage}
              </div>
            )}
          </>
        )}
      </div>

      <div className="insight-footnote">
        <Activity size={11} style={{ verticalAlign: -1, marginRight: 4 }} />
        Folder sync runs only while Linux is running; nothing leaves this PC.
      </div>
    </div>
  );
}
