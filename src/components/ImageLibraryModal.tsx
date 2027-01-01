import { useCallback, useEffect, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Download,
  FolderOpen,
  HardDrive,
  Loader2,
  Pencil,
  RefreshCw,
  ShieldCheck,
  Trash2,
  X,
} from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import { useEscapeKey } from "../lib/useEscape";
import type { ImageCheck, ImageLibrary } from "../types";

function formatBytes(bytes: number): string {
  if (!bytes) return "0 MB";
  if (bytes >= 1024 ** 3) return `${(bytes / 1024 ** 3).toFixed(2)} GB`;
  if (bytes >= 1024 ** 2) return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${bytes} B`;
}

/**
 * Image library manager (item #41): see disk usage and ownership for every
 * cached image, verify checksums, rename or delete unused files, and
 * re-download a catalog image after deleting it.
 */
export function ImageLibraryModal({
  onClose,
  onChanged,
}: {
  onClose: () => void;
  onChanged?: () => void;
}) {
  const toast = useStore((s) => s.toast);
  const prepare = useStore((s) => s.prepare);
  const catalog = useStore((s) => s.catalog);
  const downloads = useStore((s) => s.downloads);
  const [library, setLibrary] = useState<ImageLibrary | null>(null);
  const [loading, setLoading] = useState(true);
  const [verifying, setVerifying] = useState<string | null>(null);
  const [checks, setChecks] = useState<Record<string, ImageCheck>>({});
  const [renaming, setRenaming] = useState<string | null>(null);
  const [renameValue, setRenameValue] = useState("");
  const [confirmDelete, setConfirmDelete] = useState<string | null>(null);
  const [confirmRedownload, setConfirmRedownload] = useState(false);
  const [busy, setBusy] = useState(false);
  const [redownloading, setRedownloading] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    setLoading(true);
    try {
      setLibrary(await api.imageLibrary());
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setLoading(false);
    }
  }, [toast]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  useEscapeKey(onClose, !busy && !redownloading);

  const verify = async (filename: string) => {
    setVerifying(filename);
    try {
      const result = await api.verifyCachedImage(filename);
      setChecks((prev) => ({ ...prev, [filename]: result }));
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setVerifying(null);
    }
  };

  const startRename = (filename: string) => {
    setRenaming(filename);
    setRenameValue(filename);
    setConfirmDelete(null);
  };

  const askDelete = (filename: string, andRedownload: boolean) => {
    setConfirmDelete(filename);
    setConfirmRedownload(andRedownload);
    setRenaming(null);
  };

  const saveRename = async () => {
    if (!renaming) return;
    const oldName = renaming;
    const next = renameValue.trim();
    if (!next || next === oldName) {
      setRenaming(null);
      return;
    }
    setBusy(true);
    try {
      const result = await api.renameCachedImage(oldName, next);
      toast(result.message, "success");
      setChecks((prev) => {
        const copy = { ...prev };
        delete copy[oldName];
        return copy;
      });
      setRenaming(null);
      await refresh();
      onChanged?.();
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(false);
    }
  };

  const removeImage = async (filename: string) => {
    setBusy(true);
    try {
      const result = await api.deleteCachedImage(filename);
      toast(result.message, "success");
      setConfirmDelete(null);
      setChecks((prev) => {
        const copy = { ...prev };
        delete copy[filename];
        return copy;
      });
      await refresh();
      onChanged?.();
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(false);
    }
  };

  const redownload = async (filename: string) => {
    const distro = catalog.find((d) => d.filename === filename);
    if (!distro) {
      toast("This file is not part of the built-in catalog, so it cannot be re-downloaded here.", "info");
      return;
    }
    setRedownloading(filename);
    setBusy(true);
    try {
      // Re-download = delete the unused cached copy, then run the normal
      // verified download flow so progress events and the catalog checksum
      // work exactly as they do from Distros.
      await api.deleteCachedImage(filename);
      await prepare(distro);
      toast(`${filename} was downloaded and verified again`, "success");
      setConfirmDelete(null);
      setChecks((prev) => {
        const copy = { ...prev };
        delete copy[filename];
        return copy;
      });
      await refresh();
      onChanged?.();
    } catch (e) {
      toast(String(e), "error");
      await refresh();
      onChanged?.();
    } finally {
      setBusy(false);
      setRedownloading(null);
    }
  };

  const entries = library?.entries ?? [];
  const total = library?.total_bytes ?? 0;

  return (
    <div
      className="overlay"
      style={{ zIndex: 840 }}
      onMouseDown={(e) => e.target === e.currentTarget && !busy && !redownloading && onClose()}
    >
      <div
        className="modal fade-in"
        role="dialog"
        aria-modal="true"
        aria-label="Image library"
        style={{ maxWidth: 780 }}
      >
        <div className="modal-head">
          <div style={{ display: "flex", alignItems: "flex-start", justifyContent: "space-between", gap: 12 }}>
            <div>
              <div className="coach-kicker">Storage</div>
              <div className="modal-title">Image library</div>
              <div className="modal-sub">
                Images downloaded for distros and Workbench. Check checksums, rename or delete
                unused files, or download a catalog image again.
              </div>
            </div>
            <button
              type="button"
              className="btn sm ghost"
              onClick={onClose}
              disabled={busy || !!redownloading}
              aria-label="Close image library"
            >
              <X size={14} />
            </button>
          </div>
        </div>

        <div className="modal-body">
          <div
            style={{
              display: "flex",
              gap: 12,
              alignItems: "center",
              flexWrap: "wrap",
              padding: "10px 12px",
              border: "1px solid var(--border)",
              borderRadius: 10,
              background: "var(--surface)",
              marginBottom: 14,
              fontSize: 12,
              color: "var(--text-2)",
            }}
          >
            <span>
              <b style={{ color: "var(--text)" }}>{formatBytes(total)}</b> in {entries.length}{" "}
              image{entries.length === 1 ? "" : "s"}
            </span>
            {library && (
              <span>
                <b style={{ color: "var(--text)" }}>{formatBytes(library.free_bytes)}</b> free on
                this drive
              </span>
            )}
            <span style={{ flex: 1 }} />
            <button
              type="button"
              className="btn sm ghost"
              onClick={() => void refresh()}
              disabled={loading || busy}
              aria-label="Refresh image library"
            >
              {loading ? <Loader2 size={12} className="spin" /> : <RefreshCw size={12} />}
              Refresh
            </button>
            {library && (
              <button
                type="button"
                className="btn sm ghost"
                onClick={() => api.openTarget(library.cache_dir).catch((e) => toast(String(e), "error"))}
              >
                <FolderOpen size={12} /> Open folder
              </button>
            )}
          </div>

          {loading && !library ? (
            <div className="care-update-note">
              <Loader2 size={13} className="spin" /> Reading the image cache…
            </div>
          ) : entries.length === 0 ? (
            <div className="care-update-note">
              No cached images yet. Images you download from Distros or Library appear here.
            </div>
          ) : (
            <div style={{ display: "grid", gap: 10 }}>
              {entries.map((entry) => {
                const inUse = entry.used_by.length > 0;
                const check = checks[entry.filename];
                const dl = downloads[entry.filename];
                const pct = dl && dl.total > 0 ? Math.min(100, (dl.downloaded / dl.total) * 100) : 0;
                const isRenaming = renaming === entry.filename;
                const isDeleting = confirmDelete === entry.filename;
                const isRedownloading = redownloading === entry.filename;
                return (
                  <div
                    key={entry.filename}
                    className="card"
                    style={{ padding: "12px 14px", background: "var(--surface)" }}
                    data-image={entry.filename}
                  >
                    <div style={{ display: "flex", gap: 10, alignItems: "flex-start" }}>
                      <HardDrive size={16} style={{ marginTop: 2, color: "var(--text-2)", flex: "none" }} />
                      <div style={{ flex: 1, minWidth: 0 }}>
                        {isRenaming ? (
                          <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
                            <input
                              className="input"
                              aria-label="New image filename"
                              value={renameValue}
                              onChange={(e) => setRenameValue(e.target.value)}
                              disabled={busy}
                              style={{ flex: 1, minWidth: 220, fontFamily: "ui-monospace, monospace" }}
                            />
                            <button
                              type="button"
                              className="btn sm primary"
                              onClick={() => void saveRename()}
                              disabled={busy}
                            >
                              Save name
                            </button>
                            <button
                              type="button"
                              className="btn sm ghost"
                              onClick={() => setRenaming(null)}
                              disabled={busy}
                            >
                              Cancel
                            </button>
                          </div>
                        ) : (
                          <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
                            <b style={{ fontFamily: "ui-monospace, monospace", wordBreak: "break-all" }}>
                              {entry.filename}
                            </b>
                            <span className="badge">{formatBytes(entry.size_bytes)}</span>
                            {entry.catalog_name ? (
                              <span className="badge">
                                {entry.catalog_name} {entry.catalog_version}
                              </span>
                            ) : (
                              <span className="badge">Not in catalog</span>
                            )}
                            {inUse ? (
                              <span className="badge verified" title={entry.used_by.join(", ")}>
                                In use by {entry.used_by.join(", ")}
                              </span>
                            ) : (
                              <span className="badge">Unused</span>
                            )}
                          </div>
                        )}

                        {!isRenaming && !isDeleting && !isRedownloading && (
                          <div style={{ display: "flex", gap: 8, flexWrap: "wrap", marginTop: 8 }}>
                            <button
                              type="button"
                              className="btn sm"
                              onClick={() => void verify(entry.filename)}
                              disabled={verifying !== null || busy}
                            >
                              {verifying === entry.filename ? (
                                <Loader2 size={12} className="spin" />
                              ) : (
                                <ShieldCheck size={12} />
                              )}
                              {verifying === entry.filename ? "Verifying…" : "Verify"}
                            </button>
                            <button
                              type="button"
                              className="btn sm"
                              onClick={() => startRename(entry.filename)}
                              disabled={inUse || busy || verifying !== null}
                              title={inUse ? "Images used by a machine or the Workbench base cannot be renamed." : undefined}
                            >
                              <Pencil size={12} /> Rename
                            </button>
                            <button
                              type="button"
                              className="btn sm"
                              onClick={() => askDelete(entry.filename, false)}
                              disabled={inUse || busy || verifying !== null}
                              title={inUse ? "Images used by a machine or the Workbench base cannot be deleted." : undefined}
                            >
                              <Trash2 size={12} /> Delete
                            </button>
                            {entry.catalog_id && (
                              <button
                                type="button"
                                className="btn sm"
                                onClick={() => askDelete(entry.filename, true)}
                                disabled={inUse || busy || verifying !== null}
                                title={inUse ? "This image is in use. Remove the machine that uses it before downloading it again." : undefined}
                              >
                                <Download size={12} /> Re-download
                              </button>
                            )}
                            {inUse && (
                              <span style={{ fontSize: 11.5, color: "var(--text-3)", alignSelf: "center" }}>
                                In use — rename, delete and re-download are locked.
                              </span>
                            )}
                          </div>
                        )}

                        {isDeleting && (
                          <div
                            style={{
                              display: "flex",
                              gap: 8,
                              alignItems: "center",
                              flexWrap: "wrap",
                              marginTop: 8,
                              fontSize: 12,
                              color: "var(--text-2)",
                            }}
                          >
                            <span>
                              {confirmRedownload
                                ? `Delete and download ${entry.filename} again? It will free ${formatBytes(entry.size_bytes)} first.`
                                : `Delete ${entry.filename}? This frees ${formatBytes(entry.size_bytes)} and cannot be undone.`}
                            </span>
                            {confirmRedownload ? (
                              <button
                                type="button"
                                className="btn sm primary"
                                onClick={() => void redownload(entry.filename)}
                                disabled={busy}
                              >
                                <Download size={12} /> Re-download
                              </button>
                            ) : (
                              <button
                                type="button"
                                className="btn sm danger"
                                onClick={() => void removeImage(entry.filename)}
                                disabled={busy}
                              >
                                <Trash2 size={12} /> Delete
                              </button>
                            )}
                            <button
                              type="button"
                              className="btn sm ghost"
                              onClick={() => setConfirmDelete(null)}
                              disabled={busy}
                            >
                              Cancel
                            </button>
                          </div>
                        )}

                        {isRedownloading && (
                          <div style={{ marginTop: 8 }}>
                            <div style={{ fontSize: 12, color: "var(--text-2)", marginBottom: 4 }}>
                              Downloading and verifying {entry.filename}…
                              {dl && dl.total > 0 ? ` ${formatBytes(dl.downloaded)} / ${formatBytes(dl.total)} (${Math.round(pct)}%)` : ""}
                            </div>
                            <div className="progress" aria-label="Image download progress">
                              <div style={{ width: `${pct}%` }} />
                            </div>
                          </div>
                        )}

                        {check && !isRenaming && (
                          <div
                            role="status"
                            style={{
                              marginTop: 8,
                              display: "flex",
                              gap: 6,
                              alignItems: "flex-start",
                              fontSize: 12,
                              color: check.ok ? "var(--green)" : "var(--red)",
                            }}
                          >
                            {check.ok ? (
                              <CheckCircle2 size={13} style={{ marginTop: 2, flex: "none" }} />
                            ) : (
                              <AlertTriangle size={13} style={{ marginTop: 2, flex: "none" }} />
                            )}
                            <span>
                              {check.message}
                              {check.ok && check.expected && (
                                <span style={{ color: "var(--text-3)" }}>
                                  {" "}
                                  ({check.algorithm}: {check.actual.slice(0, 16)}…)
                                </span>
                              )}
                            </span>
                          </div>
                        )}
                      </div>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        <div className="modal-foot">
          <span style={{ fontSize: 11.5, color: "var(--text-3)", marginRight: "auto" }}>
            Images used by a machine or the Workbench base are protected from rename and delete.
          </span>
          <button type="button" className="btn primary" onClick={onClose} disabled={busy || !!redownloading}>
            Done
          </button>
        </div>
      </div>
    </div>
  );
}
