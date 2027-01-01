import { useCallback, useEffect, useMemo, useState } from "react";
import { ask, open as pickFile, save as pickSavePath } from "@tauri-apps/plugin-dialog";
import {
  Activity,
  Copy,
  Download,
  FileArchive,
  FileUp,
  HardDrive,
  History,
  KeyRound,
  Loader2,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
  Sparkles,
  Trash2,
} from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import type {
  AuditEntry,
  CleanupReport,
  DiagnosticsBundle,
  PrivacyReport,
} from "../types";

function formatBytes(bytes: number): string {
  if (!bytes) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  let value = bytes;
  let i = 0;
  while (value >= 1024 && i < units.length - 1) {
    value /= 1024;
    i += 1;
  }
  return `${value.toFixed(value >= 100 || i === 0 ? 0 : 1)} ${units[i]}`;
}

function formatWhen(iso: string): string {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? iso : d.toLocaleString();
}

/**
 * Settings tools for storage care, diagnostics and privacy: cleanup scan,
 * disk compaction lives in Backups, diagnostics bundle + problem report,
 * config export/import, privacy report, local activity/update history and
 * guest agent token rotation.
 */
export function MaintenanceCenter() {
  const toast = useStore((s) => s.toast);
  const vms = useStore((s) => s.vms);
  const refreshVms = useStore((s) => s.refreshVms);
  const running = vms.filter((v) => v.running);

  const [panel, setPanel] = useState<
    null | "cleanup" | "diagnostics" | "privacy" | "history"
  >(null);
  const [busy, setBusy] = useState<string | null>(null);

  const [cleanup, setCleanup] = useState<CleanupReport | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [cleanupMessage, setCleanupMessage] = useState<string | null>(null);

  const [bundle, setBundle] = useState<DiagnosticsBundle | null>(null);
  const [reportText, setReportText] = useState("");

  const [privacy, setPrivacy] = useState<PrivacyReport | null>(null);
  const [audit, setAudit] = useState<AuditEntry[]>([]);
  const [configResult, setConfigResult] = useState<string | null>(null);
  const [showAllHistory, setShowAllHistory] = useState(false);

  const loadAudit = useCallback(async () => {
    try {
      setAudit(await api.listAudit(120));
    } catch {
      setAudit([]);
    }
  }, []);

  useEffect(() => {
    void loadAudit();
  }, [loadAudit]);

  const selectedBytes = useMemo(() => {
    if (!cleanup) return 0;
    return cleanup.items.filter((i) => selected.has(i.id)).reduce((sum, i) => sum + i.bytes, 0);
  }, [cleanup, selected]);

  const scanCleanup = async () => {
    setBusy("cleanup-scan");
    setCleanupMessage(null);
    try {
      const report = await api.cleanupScan();
      setCleanup(report);
      setSelected(new Set(report.items.map((i) => i.id)));
      setPanel("cleanup");
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const deleteSelected = async () => {
    if (!cleanup || selected.size === 0 || busy) return;
    const yes = await ask(
      `Delete ${selected.size} item(s) (${formatBytes(selectedBytes)})?\n\nThis permanently removes the selected old downloads, unused images or leftover folders. Your machines, backups and shared folders are not included.`,
      { title: "Clean up storage", kind: "warning" },
    );
    if (!yes) return;
    setBusy("cleanup-delete");
    try {
      const result = await api.cleanupDelete([...selected]);
      setCleanupMessage(
        `Deleted ${result.deleted} item(s) and freed ${formatBytes(result.freed_bytes)}.` +
          (result.errors.length ? ` Errors: ${result.errors.join("; ")}` : ""),
      );
      toast(`Freed ${formatBytes(result.freed_bytes)}`, "success");
      const report = await api.cleanupScan();
      setCleanup(report);
      setSelected(new Set());
      void loadAudit();
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const makeDiagnostics = async () => {
    setBusy("diagnostics");
    try {
      const result = await api.createDiagnostics();
      setBundle(result);
      setReportText(result.report_markdown);
      setPanel("diagnostics");
      void loadAudit();
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const copyText = async (text: string, what: string) => {
    try {
      await api.clipboardWriteText(text);
      toast(`${what} copied`, "success");
    } catch (e) {
      toast(String(e), "error");
    }
  };

  const openIssue = () => {
    const title = `[v${bundle ? "0.10.0" : ""}] ${reportText.split("\n")[0].replace(/^#+\s*/, "").slice(0, 70) || "Problem report"}`;
    const body = reportText.slice(0, 1800);
    const url = `https://github.com/geethudinoyt/AnyOS/issues/new?title=${encodeURIComponent(title)}&body=${encodeURIComponent(body)}`;
    api.openTarget(url).catch((e) => toast(String(e), "error"));
  };

  const exportConfig = async () => {
    try {
      const path = await pickSavePath({
        title: "Export AnyOS configuration",
        defaultPath: "AnyOS-config.json",
        filters: [{ name: "JSON", extensions: ["json"] }],
      });
      if (!path) return;
      setBusy("config-export");
      const message = await api.exportConfig(path);
      setConfigResult(message);
      toast(message, "success");
      void loadAudit();
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const importConfig = async () => {
    try {
      const path = await pickFile({
        title: "Import AnyOS configuration",
        multiple: false,
        directory: false,
        filters: [{ name: "JSON", extensions: ["json"] }],
      });
      if (!path || Array.isArray(path)) return;
      setBusy("config-import");
      const result = await api.importConfig(path);
      setConfigResult(result.message);
      toast("Configuration imported", "success");
      await refreshVms();
      void loadAudit();
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const showPrivacy = async () => {
    setBusy("privacy");
    try {
      setPrivacy(await api.privacyReport());
      setPanel("privacy");
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const rotateToken = async (id: string, name: string) => {
    const yes = await ask(
      `Rotate the guest agent token for “${name}”?\n\nThe old token stops working immediately and AnyOS restarts the agent and folder sync inside Linux with a new secret.`,
      { title: "Rotate agent token", kind: "warning" },
    );
    if (!yes) return;
    setBusy(`token-${id}`);
    try {
      const message = await api.rotateAgentToken(id);
      toast(message, "success");
      void loadAudit();
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const clearHistory = async () => {
    const yes = await ask("Clear the local activity and update history? This only affects this PC.", {
      title: "Clear history",
      kind: "warning",
    });
    if (!yes) return;
    try {
      await api.clearAudit();
      await loadAudit();
      toast("History cleared", "success");
    } catch (e) {
      toast(String(e), "error");
    }
  };

  const shownAudit = showAllHistory ? audit : audit.slice(0, 12);

  return (
    <>
      <div className="section-label">
        <ShieldCheck size={13} /> Care, privacy &amp; history
      </div>
      <div className="card settings-card maintenance-card">
        <div className="settings-row">
          <div className="settings-label">
            <div className="k">Cleanup assistant</div>
            <div className="s">
              Find old downloaded files, unused images, leftover machine folders and a previous
              engine copy that can be reclaimed. Nothing is deleted until you choose and confirm.
            </div>
          </div>
          <button className="btn sm" onClick={() => void scanCleanup()} disabled={!!busy}>
            {busy === "cleanup-scan" ? <Loader2 size={13} className="spin" /> : <HardDrive size={13} />}
            Scan for cleanup
          </button>
        </div>
        <div className="settings-row">
          <div className="settings-label">
            <div className="k">Diagnostics &amp; problem report</div>
            <div className="s">
              Create a local bundle with sanitized versions, checks, machine configurations and
              recent activity. Preview what is included before sharing anything; no passwords or
              tokens are included.
            </div>
          </div>
          <button className="btn sm" onClick={() => void makeDiagnostics()} disabled={!!busy}>
            {busy === "diagnostics" ? <Loader2 size={13} className="spin" /> : <FileArchive size={13} />}
            Create diagnostics bundle
          </button>
        </div>
        <div className="settings-row">
          <div className="settings-label">
            <div className="k">Settings &amp; machine configuration</div>
            <div className="s">
              Export preferences and machine configurations (resources, display mode, ports) to a
              JSON file, or import them on another PC. Disks, shared files and secrets are not
              included.
            </div>
            <div className="secret-warning" role="note">
              <ShieldAlert size={13} />
              <span>
                <b>Exported config is cleaned:</b> passwords, tokens, SSH keys, guest agent tokens and
                the Windows account password are removed before the file is written, so it is safe
                to move to another PC. Disks are never exported — for full-disk copies use Backups,
                which contain everything inside Linux and are not encrypted.
              </span>
            </div>
            <div style={{ display: "flex", gap: 8, marginTop: 8, flexWrap: "wrap" }}>
              <button className="btn sm" onClick={() => void exportConfig()} disabled={!!busy}>
                {busy === "config-export" ? <Loader2 size={13} className="spin" /> : <Download size={13} />}
                Export config…
              </button>
              <button className="btn sm" onClick={() => void importConfig()} disabled={!!busy}>
                {busy === "config-import" ? <Loader2 size={13} className="spin" /> : <FileUp size={13} />}
                Import config…
              </button>
            </div>
            {configResult && (
              <div className="settings-note" style={{ color: "var(--green)", paddingBottom: 0, marginTop: 6 }}>
                {configResult}
              </div>
            )}
          </div>
          <span className="status-pill">JSON · no secrets</span>
        </div>
        <div className="settings-row">
          <div className="settings-label">
            <div className="k">Privacy report</div>
            <div className="s">
              See the network destinations AnyOS can contact and every local file or folder it
              keeps. AnyOS has no telemetry, analytics or crash reporting.
            </div>
          </div>
          <button className="btn sm" onClick={() => void showPrivacy()} disabled={!!busy}>
            {busy === "privacy" ? <Loader2 size={13} className="spin" /> : <ShieldCheck size={13} />}
            View privacy report
          </button>
        </div>
        <div className="settings-row">
          <div className="settings-label">
            <div className="k">Activity &amp; update history</div>
            <div className="s">
              Local record of machine starts and stops, installs, restores, updates and tool
              actions. Stored only on this PC in <code>audit.log</code>.
            </div>
          </div>
          <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
            <button
              className="btn sm"
              onClick={() => {
                setPanel(panel === "history" ? null : "history");
                void loadAudit();
              }}
            >
              <History size={13} /> {panel === "history" ? "Hide history" : "View history"}
            </button>
            <button className="btn sm ghost" onClick={() => void loadAudit()} title="Reload history" aria-label="Reload history">
              <RefreshCw size={13} />
            </button>
          </div>
        </div>
        <div className="settings-row">
          <div className="settings-label">
            <div className="k">Guest agent tokens</div>
            <div className="s">
              Each running machine has its own loopback agent token. Rotate it if you want to
              invalidate the old secret; AnyOS restarts the agent and folder sync with the new one.
            </div>
            <div style={{ display: "flex", gap: 8, flexWrap: "wrap", marginTop: 8 }}>
              {running.length === 0 ? (
                <span className="status-pill">Start a machine to rotate its token</span>
              ) : (
                running.map((vm) => (
                  <button
                    key={vm.id}
                    className="btn sm"
                    onClick={() => void rotateToken(vm.id, vm.name)}
                    disabled={!!busy}
                    aria-label={`Rotate agent token for ${vm.name}`}
                  >
                    {busy === `token-${vm.id}` ? (
                      <Loader2 size={13} className="spin" />
                    ) : (
                      <KeyRound size={13} />
                    )}
                    Rotate token · {vm.name}
                  </button>
                ))
              )}
            </div>
          </div>
        </div>
        <div className="settings-row">
          <div className="settings-label">
            <div className="k">What&apos;s new</div>
            <div className="s">Reopen the highlights of this AnyOS version.</div>
          </div>
          <button
            className="btn sm"
            onClick={() => window.dispatchEvent(new Event("anyos:whats-new"))}
          >
            <Sparkles size={13} /> Show what&apos;s new
          </button>
        </div>

        {panel === "cleanup" && cleanup && (
          <div className="tools-panel" aria-label="Cleanup results">
            <div className="tools-panel-head">
              <div>
                <b>Cleanup candidates · {formatBytes(cleanup.total_bytes)}</b>
                <span>
                  {cleanup.items.length === 0
                    ? "Nothing to clean up — any old downloads, unused images or leftover folders will appear here."
                    : "Tick what to remove. Unchecked items stay untouched; machine disks, backups and shared folders are never listed."}
                </span>
              </div>
              <button className="btn sm ghost" onClick={() => setPanel(null)} aria-label="Close cleanup results">
                ✕
              </button>
            </div>
            {cleanup.items.length > 0 && (
              <>
                <div className="cleanup-list">
                  {cleanup.items.map((item) => (
                    <label className="cleanup-row" key={item.id}>
                      <input
                        type="checkbox"
                        className="settings-check"
                        checked={selected.has(item.id)}
                        onChange={(e) => {
                          setSelected((prev) => {
                            const next = new Set(prev);
                            if (e.target.checked) next.add(item.id);
                            else next.delete(item.id);
                            return next;
                          });
                        }}
                      />
                      <span className="cleanup-copy">
                        <b>{item.label}</b>
                        <small>
                          {item.kind} · {item.detail}
                        </small>
                      </span>
                      <span className="cleanup-size">{formatBytes(item.bytes)}</span>
                    </label>
                  ))}
                </div>
                <div className="tools-panel-foot">
                  <span>
                    Selected: {selected.size} item(s), {formatBytes(selectedBytes)}
                  </span>
                  <button
                    className="btn sm"
                    onClick={() => void deleteSelected()}
                    disabled={selected.size === 0 || !!busy}
                  >
                    {busy === "cleanup-delete" ? <Loader2 size={13} className="spin" /> : <Trash2 size={13} />}
                    Delete selected
                  </button>
                </div>
              </>
            )}
            {cleanupMessage && (
              <div className="settings-note" style={{ color: "var(--green)", padding: "0 0 4px" }}>
                {cleanupMessage}
              </div>
            )}
          </div>
        )}

        {panel === "diagnostics" && bundle && (
          <div className="tools-panel" aria-label="Diagnostics bundle">
            <div className="tools-panel-head">
              <div>
                <b>Diagnostics bundle ready · {formatBytes(bundle.size_bytes)}</b>
                <span>{bundle.summary}</span>
              </div>
              <button className="btn sm ghost" onClick={() => setPanel(null)} aria-label="Close diagnostics">
                ✕
              </button>
            </div>
            <div className="path-line" title={bundle.path}>
              {bundle.path}
            </div>
            <div className="diagnostics-preview">
              <b>Privacy preview — what is inside</b>
              <ul>
                {bundle.included.map((line) => (
                  <li key={line}>{line}</li>
                ))}
              </ul>
            </div>
            <div className="field" style={{ marginTop: 10 }}>
              <label htmlFor="report-text">Problem report (edit before sending)</label>
              <textarea
                id="report-text"
                className="input diagnostics-report"
                rows={7}
                value={reportText}
                onChange={(e) => setReportText(e.target.value)}
              />
            </div>
            <div className="tools-panel-foot" style={{ flexWrap: "wrap" }}>
              <button
                className="btn sm"
                onClick={() => void copyText(reportText, "Report")}
              >
                <Copy size={13} /> Copy report
              </button>
              <button
                className="btn sm"
                onClick={() => void copyText(bundle.path, "Bundle path")}
              >
                <Copy size={13} /> Copy bundle path
              </button>
              <button className="btn sm" onClick={openIssue}>
                Open GitHub issue
              </button>
              <span style={{ fontSize: 11.5, color: "var(--text-3)" }}>
                The bundle stays on this PC until you attach it yourself.
              </span>
            </div>
          </div>
        )}

        {panel === "privacy" && privacy && (
          <div className="tools-panel" aria-label="Privacy report">
            <div className="tools-panel-head">
              <div>
                <b>Privacy report · telemetry: {privacy.telemetry ? "yes" : "none"}</b>
                <span>Everything AnyOS stores or contacts, read from this installation.</span>
              </div>
              <button className="btn sm ghost" onClick={() => setPanel(null)} aria-label="Close privacy report">
                ✕
              </button>
            </div>
            <div className="privacy-grid">
              <div>
                <div className="coach-kicker">Network destinations</div>
                <ul className="privacy-list">
                  {privacy.network_destinations.map((line) => (
                    <li key={line}>{line}</li>
                  ))}
                </ul>
                <div className="coach-kicker" style={{ marginTop: 10 }}>
                  Notes
                </div>
                <ul className="privacy-list">
                  {privacy.notes.map((line) => (
                    <li key={line}>{line}</li>
                  ))}
                </ul>
              </div>
              <div>
                <div className="coach-kicker">Local data on this PC</div>
                <div className="privacy-files">
                  {privacy.local_files.map((f) => (
                    <div className="privacy-file" key={f.path} title={f.path}>
                      <b>{f.what}</b>
                      <small>
                        {f.exists ? formatBytes(f.bytes) : "not created yet"} · {f.path}
                      </small>
                    </div>
                  ))}
                </div>
              </div>
            </div>
          </div>
        )}

        {panel === "history" && (
          <div className="tools-panel" aria-label="Activity and update history">
            <div className="tools-panel-head">
              <div>
                <b>Local activity &amp; update history</b>
                <span>
                  Newest first. Update events are marked with <code>update.</code>.
                </span>
              </div>
              <div style={{ display: "flex", gap: 6 }}>
                <button className="btn sm ghost" onClick={() => void clearHistory()}>
                  Clear history
                </button>
                <button className="btn sm ghost" onClick={() => setPanel(null)} aria-label="Close history">
                  ✕
                </button>
              </div>
            </div>
            {audit.length === 0 ? (
              <div style={{ fontSize: 12.5, color: "var(--text-3)" }}>
                No activity recorded yet. Starting a machine, installing a Pack or checking for
                updates will appear here.
              </div>
            ) : (
              <div className="history-list">
                {shownAudit.map((entry, idx) => (
                  <div className="history-row" key={`${entry.time}-${idx}`}>
                    <span className="history-when">{formatWhen(entry.time)}</span>
                    <span className="history-event">
                      {entry.event.startsWith("update.") ? (
                        <Activity size={12} style={{ verticalAlign: -2, marginRight: 5 }} />
                      ) : null}
                      <code>{entry.event}</code> {entry.detail}
                    </span>
                  </div>
                ))}
                {audit.length > 12 && (
                  <button
                    className="btn sm ghost"
                    onClick={() => setShowAllHistory((v) => !v)}
                    style={{ alignSelf: "flex-start", marginTop: 4 }}
                  >
                    {showAllHistory ? "Show fewer" : `Show all ${audit.length}`}
                  </button>
                )}
              </div>
            )}
          </div>
        )}
      </div>
    </>
  );
}
