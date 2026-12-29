import { useCallback, useEffect, useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  ArrowUp,
  Download,
  File as FileIcon,
  Folder,
  FolderPlus,
  Info,
  Loader2,
  Pencil,
  RefreshCw,
  Trash2,
  Upload,
  X,
} from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import type { GuestEntry, GuestFilePreview, GuestListing, Vm } from "../types";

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

function joinPath(dir: string, name: string): string {
  const clean = name.trim().replace(/^\/+|\/+$/g, "");
  if (!clean) return dir;
  return dir === "/" ? `/${clean}` : `${dir}/${clean}`;
}

function parentOf(path: string): string {
  const i = path.lastIndexOf("/");
  return i <= 0 ? "/" : path.slice(0, i);
}

/**
 * Built-in file browser for a running machine (item 62): browse the Linux
 * filesystem over SSH, preview text files, download/upload, create folders,
 * rename and delete. Writes are confined to the Linux home folder by the
 * backend.
 */
export function FilesTab({ vm }: { vm: Vm }) {
  const toast = useStore((s) => s.toast);
  const [listing, setListing] = useState<GuestListing | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [preview, setPreview] = useState<GuestFilePreview | null>(null);
  const [previewBusy, setPreviewBusy] = useState<string | null>(null);
  const [busyPath, setBusyPath] = useState<string | null>(null);
  const [editor, setEditor] = useState<{ mode: "mkdir" | "rename"; target?: string } | null>(null);
  const [editorValue, setEditorValue] = useState("");
  const [confirmDelete, setConfirmDelete] = useState<string | null>(null);

  const load = useCallback(
    async (target?: string) => {
      if (!vm.running) return;
      setLoading(true);
      setError(null);
      try {
        const res = await api.guestListDir(vm.id, target ?? null);
        setListing(res);
      } catch (e) {
        setError(String(e));
      } finally {
        setLoading(false);
      }
    },
    [vm.id, vm.running],
  );

  useEffect(() => {
    if (vm.running) {
      void load("~");
    } else {
      setListing(null);
      setPreview(null);
      setEditor(null);
      setConfirmDelete(null);
    }
  }, [vm.id, vm.running, load]);

  if (!vm.running) {
    return (
      <div className="insight-note">
        <Info size={14} /> Start the machine to browse, preview and manage files inside Linux
        (defaults to the Linux home folder).
      </div>
    );
  }

  const view = async (entry: GuestEntry) => {
    if (entry.is_dir) {
      setPreview(null);
      setConfirmDelete(null);
      setEditor(null);
      void load(entry.path);
      return;
    }
    setPreviewBusy(entry.path);
    try {
      setPreview(await api.guestReadFile(vm.id, entry.path));
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setPreviewBusy(null);
    }
  };

  const download = async (entry: GuestEntry) => {
    try {
      const dest = await save({ defaultPath: entry.name, title: "Download from Linux" });
      if (typeof dest !== "string" || !dest) return;
      setBusyPath(entry.path);
      const bytes = await api.guestDownloadFile(vm.id, entry.path, dest);
      toast(`${entry.name} saved to Windows (${fmtBytes(bytes)})`, "success");
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusyPath(null);
    }
  };

  const upload = async () => {
    if (!listing) return;
    try {
      const picked = await open({ multiple: false, directory: false, title: "Upload a file into Linux" });
      if (typeof picked !== "string" || !picked) return;
      setBusyPath("__upload__");
      const msg = await api.guestUploadFile(vm.id, picked, listing.path);
      toast(msg, "success");
      await load(listing.path);
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusyPath(null);
    }
  };

  const submitEditor = async () => {
    if (!editor || !listing) return;
    const name = editorValue.trim();
    if (!name) {
      toast("Type a name first.", "info");
      return;
    }
    if (name.includes("/")) {
      toast("Names cannot contain a slash.", "info");
      return;
    }
    try {
      if (editor.mode === "mkdir") {
        await api.guestMkdir(vm.id, joinPath(listing.path, name));
        toast(`Folder “${name}” created`, "success");
      } else if (editor.target) {
        await api.guestRename(vm.id, editor.target, joinPath(parentOf(editor.target), name));
        toast(`Renamed to “${name}”`, "success");
        if (preview?.path === editor.target) setPreview(null);
      }
      setEditor(null);
      setEditorValue("");
      await load(listing.path);
    } catch (e) {
      toast(String(e), "error");
    }
  };

  const removeEntry = async (entry: GuestEntry) => {
    setBusyPath(entry.path);
    try {
      await api.guestDelete(vm.id, entry.path);
      toast(`${entry.name} deleted`, "success");
      if (preview?.path === entry.path || preview?.path.startsWith(`${entry.path}/`)) setPreview(null);
      setConfirmDelete(null);
      await load(listing?.path);
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusyPath(null);
    }
  };

  return (
    <div className="fs">
      <div className="fs-toolbar">
        <button
          className="btn sm ghost"
          onClick={() => listing?.parent && void load(listing.parent)}
          disabled={!listing?.parent || loading}
          aria-label="Go to parent folder"
          title="Parent folder"
        >
          <ArrowUp size={14} />
        </button>
        <code className="fs-path" title={listing?.path ?? ""}>
          {listing?.path ?? "…"}
        </code>
        <button
          className="btn sm ghost"
          onClick={() => void load(listing?.path)}
          disabled={loading}
          aria-label="Refresh folder"
          title="Refresh"
        >
          {loading ? <Loader2 size={13} className="spin" /> : <RefreshCw size={13} />}
        </button>
        <button
          className="btn sm"
          onClick={() => {
            setEditor({ mode: "mkdir" });
            setEditorValue("");
            setConfirmDelete(null);
          }}
          disabled={!listing || busyPath !== null}
        >
          <FolderPlus size={13} /> New folder
        </button>
        <button className="btn sm" onClick={() => void upload()} disabled={!listing || busyPath !== null}>
          {busyPath === "__upload__" ? <Loader2 size={13} className="spin" /> : <Upload size={13} />}
          Upload
        </button>
      </div>

      {editor && (
        <form
          className="fs-editor"
          onSubmit={(e) => {
            e.preventDefault();
            void submitEditor();
          }}
        >
          <input
            className="input"
            autoFocus
            aria-label={editor.mode === "mkdir" ? "New folder name" : "New name"}
            placeholder={editor.mode === "mkdir" ? "Folder name" : "New name"}
            value={editorValue}
            maxLength={200}
            onChange={(e) => setEditorValue(e.target.value)}
          />
          <button className="btn sm primary" type="submit">
            {editor.mode === "mkdir" ? "Create folder" : "Rename"}
          </button>
          <button
            className="btn sm ghost"
            type="button"
            onClick={() => {
              setEditor(null);
              setEditorValue("");
            }}
          >
            Cancel
          </button>
        </form>
      )}

      {error && <div className="insight-error">{error}</div>}

      {!listing && loading && (
        <div className="fs-empty">
          <Loader2 size={13} className="spin" /> Reading the Linux home folder…
        </div>
      )}

      {listing && (
        <div className="fs-list" role="list" aria-label={`Files in ${listing.path}`}>
          {listing.entries.map((entry) => (
            <div className="fs-row" role="listitem" key={entry.path}>
              <button
                className="fs-name"
                onClick={() => void view(entry)}
                title={entry.is_dir ? `Open ${entry.name}` : `Preview ${entry.name}`}
              >
                {entry.is_dir ? <Folder size={14} /> : <FileIcon size={14} />}
                <span>{entry.name}</span>
                {entry.is_link && <em>link</em>}
                {previewBusy === entry.path && <Loader2 size={12} className="spin" />}
              </button>
              <span className="fs-size">{entry.is_dir ? "—" : fmtBytes(entry.size)}</span>
              <span className="fs-time">
                {new Date(entry.mtime * 1000).toLocaleDateString(undefined, {
                  month: "short",
                  day: "numeric",
                })}
              </span>
              <span className="fs-actions">
                {confirmDelete === entry.path ? (
                  <>
                    <button
                      className="btn sm danger"
                      onClick={() => void removeEntry(entry)}
                      disabled={busyPath === entry.path}
                    >
                      {busyPath === entry.path ? <Loader2 size={12} className="spin" /> : <Trash2 size={12} />}
                      Delete
                    </button>
                    <button className="btn sm ghost" onClick={() => setConfirmDelete(null)}>
                      Cancel
                    </button>
                  </>
                ) : (
                  <>
                    {!entry.is_dir && (
                      <button
                        className="btn sm ghost"
                        aria-label={`Download ${entry.name}`}
                        title="Download to Windows"
                        onClick={() => void download(entry)}
                        disabled={busyPath !== null}
                      >
                        <Download size={13} />
                      </button>
                    )}
                    <button
                      className="btn sm ghost"
                      aria-label={`Rename ${entry.name}`}
                      title="Rename"
                      onClick={() => {
                        setEditor({ mode: "rename", target: entry.path });
                        setEditorValue(entry.name);
                        setConfirmDelete(null);
                      }}
                      disabled={busyPath !== null}
                    >
                      <Pencil size={13} />
                    </button>
                    <button
                      className="btn sm ghost"
                      aria-label={`Delete ${entry.name}`}
                      title="Delete"
                      onClick={() => setConfirmDelete(entry.path)}
                      disabled={busyPath !== null}
                    >
                      <Trash2 size={13} />
                    </button>
                  </>
                )}
              </span>
            </div>
          ))}
          {listing.entries.length === 0 && !loading && <div className="fs-empty">This folder is empty.</div>}
          {listing.truncated && <div className="fs-note">Showing the first 500 items of this folder.</div>}
        </div>
      )}

      {preview && (
        <div className="fs-preview-wrap">
          <div className="fs-preview-head">
            <b>{preview.path.split("/").pop()}</b>
            <span>
              {fmtBytes(preview.size)}
              {preview.truncated ? " · preview of the start" : ""}
            </span>
            <div style={{ flex: 1 }} />
            <button
              className="btn sm ghost"
              onClick={() => setPreview(null)}
              aria-label="Close preview"
              title="Close preview"
            >
              <X size={13} />
            </button>
          </div>
          {preview.message && <div className="fs-note">{preview.message}</div>}
          {!preview.binary && <pre className="fs-preview">{preview.text}</pre>}
        </div>
      )}
      <div className="insight-footnote">
        Files are read over SSH while Linux runs. Creating, renaming and deleting works inside the
        Linux home folder only.
      </div>
    </div>
  );
}
