import { useEffect, useState } from "react";
import { Clock, Download, FileText, History, Monitor, X } from "lucide-react";
import { APP_RELEASE_NOTES, CONTENT_RELEASE_NOTES } from "../data/release-notes";
import { useEscapeKey } from "../lib/useEscape";
import { api } from "../lib/api";
import type { UpdateHistoryEntry } from "../types";

/**
 * In-app release notes and update history: one place to browse what changed
 * in each AnyOS app version and in the Engine / Workbench content updates.
 */
export function ReleaseNotesModal({ currentVersion, onClose }: { currentVersion: string; onClose: () => void }) {
  const [tab, setTab] = useState<"app" | "content" | "history">("app");
  const [selected, setSelected] = useState(0);
  const [history, setHistory] = useState<UpdateHistoryEntry[] | null>(null);
  useEscapeKey(onClose, true);

  useEffect(() => {
    api
      .updateHistory()
      .then(setHistory)
      .catch(() => setHistory([]));
  }, []);
  const note = APP_RELEASE_NOTES[selected] ?? APP_RELEASE_NOTES[0];
  const isCurrent = note.version === currentVersion;

  return (
    <div
      className="overlay"
      style={{ zIndex: 665 }}
      onMouseDown={(e) => e.target === e.currentTarget && onClose()}
    >
      <div
        className="modal fade-in"
        role="dialog"
        aria-modal="true"
        aria-labelledby="release-notes-title"
        style={{ maxWidth: 760 }}
      >
        <div className="modal-head">
          <div style={{ display: "flex", alignItems: "flex-start", justifyContent: "space-between", gap: 12 }}>
            <div>
              <div className="modal-title" id="release-notes-title">
                <FileText size={17} style={{ verticalAlign: -2, marginRight: 7 }} />
                Release notes &amp; update history
              </div>
              <div className="modal-sub">
                What changed in each AnyOS version and in the engine / Workbench content updates.
                Current app version: <b>{currentVersion}</b>.
              </div>
            </div>
            <button className="btn sm ghost" onClick={onClose} aria-label="Close release notes">
              <X size={14} />
            </button>
          </div>
          <div className="rn-tabs" role="tablist" aria-label="Release notes sections">
            <button
              type="button"
              role="tab"
              aria-selected={tab === "app"}
              className={`rn-tab ${tab === "app" ? "active" : ""}`}
              onClick={() => setTab("app")}
            >
              <History size={13} /> AnyOS app
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={tab === "content"}
              className={`rn-tab ${tab === "content" ? "active" : ""}`}
              onClick={() => setTab("content")}
            >
              <Download size={13} /> Engine &amp; Workbench content
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={tab === "history"}
              className={`rn-tab ${tab === "history" ? "active" : ""}`}
              onClick={() => setTab("history")}
            >
              <Monitor size={13} /> This PC&apos;s update history
            </button>
          </div>
        </div>

        {tab === "app" ? (
          <div className="modal-body rn-body">
            <div className="rn-sidebar" role="listbox" aria-label="AnyOS versions">
              {APP_RELEASE_NOTES.map((n, i) => (
                <button
                  key={n.version}
                  type="button"
                  role="option"
                  aria-selected={i === selected}
                  className={`rn-version ${i === selected ? "active" : ""}`}
                  onClick={() => setSelected(i)}
                >
                  <b>v{n.version}</b>
                  <span>{n.date}</span>
                  {n.version === currentVersion && <em>Current</em>}
                </button>
              ))}
            </div>
            <div className="rn-detail">
              <div className="rn-detail-head">
                <h3>
                  AnyOS {note.version}{" "}
                  {isCurrent && <span className="badge verified">Current</span>}
                </h3>
                <span className="rn-date">
                  <Clock size={12} /> {note.date}
                </span>
              </div>
              <div className="rn-title">{note.title}</div>
              <ul className="rn-list">
                {note.highlights.map((h) => (
                  <li key={h}>{h}</li>
                ))}
              </ul>
            </div>
          </div>
        ) : tab === "history" ? (
          <div className="modal-body rn-content">
            {history === null ? (
              <div className="apps-empty" style={{ padding: "18px 0" }}>
                Reading this PC&apos;s update history…
              </div>
            ) : history.length === 0 ? (
              <div className="rn-content-card">
                <div className="rn-detail-head">
                  <h3>No updates installed on this PC yet</h3>
                </div>
                <p style={{ color: "var(--text-2)", fontSize: 12.5, lineHeight: 1.65, marginTop: 8 }}>
                  You are running AnyOS <b>{currentVersion}</b>. Future app updates and
                  Engine/Workbench content updates are recorded here with their version, date,
                  channel, verified signature and release notes.
                </p>
              </div>
            ) : (
              history.map((entry, index) => (
                <div className="rn-content-card" key={`${entry.version}-${entry.date}-${index}`}>
                  <div className="rn-detail-head">
                    <h3>
                      {entry.kind === "content" ? "Content update" : "AnyOS"} {entry.version}{" "}
                      {entry.signed && <span className="badge verified">Signature verified</span>}
                    </h3>
                    <span className="rn-date">
                      <Clock size={12} /> {entry.date}
                    </span>
                  </div>
                  <div className="rn-title">
                    {entry.kind === "content" ? "Engine / Workbench" : "App update"} ·{" "}
                    {entry.channel === "beta" ? "Beta channel" : "Stable channel"} ·{" "}
                    {entry.signed ? "updater signature verified before install" : "unsigned"}
                  </div>
                  {entry.notes && <p style={{ color: "var(--text-2)", fontSize: 12.5, lineHeight: 1.65, marginTop: 8, whiteSpace: "pre-wrap" }}>{entry.notes}</p>}
                </div>
              ))
            )}
            <div className="settings-note" style={{ paddingBottom: 0 }}>
              History is stored locally in <code>update-history.json</code> inside the AnyOS data
              folder and keeps up to 50 entries. No update info is sent anywhere.
            </div>
          </div>
        ) : (
          <div className="modal-body rn-content">
            {CONTENT_RELEASE_NOTES.map((c) => (
              <div className="rn-content-card" key={c.id}>
                <div className="rn-detail-head">
                  <h3>{c.name}</h3>
                  <span className="rn-date">
                    <Clock size={12} /> {c.date} · v{c.version}
                  </span>
                </div>
                <ul className="rn-list">
                  {c.notes.map((line) => (
                    <li key={line}>{line}</li>
                  ))}
                </ul>
              </div>
            ))}
            <div className="settings-note" style={{ paddingBottom: 0 }}>
              Content updates are downloaded and verified on demand. If a new engine fails to
              start, AnyOS falls back to the previous engine automatically; backups and restore
              points stay under Backups.
            </div>
          </div>
        )}

        <div className="modal-foot">
          <button className="btn primary" onClick={onClose}>
            Close
          </button>
        </div>
      </div>
    </div>
  );
}
