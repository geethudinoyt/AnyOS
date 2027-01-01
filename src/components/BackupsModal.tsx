import { useCallback, useEffect, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { useEscapeKey } from "../lib/useEscape";
import {
  Archive,
  Clock,
  ShieldAlert,
  FolderOpen,
  HardDrive,
  Loader2,
  Plus,
  RotateCcw,
  Trash2,
  X,
} from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import type { BackupInfo, RestorePointInfo } from "../types";

function formatBytes(bytes: number): string {
  if (!bytes) return "0 MB";
  const units = ["B", "KB", "MB", "GB"];
  let value = bytes;
  let i = 0;
  while (value >= 1024 && i < units.length - 1) {
    value /= 1024;
    i++;
  }
  return `${value.toFixed(value >= 100 || i === 0 ? 0 : 1)} ${units[i]}`;
}

function formatWhen(iso: string): string {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? iso : d.toLocaleString();
}

/**
 * Restore points (fast qcow2 snapshots kept inside a machine) and full
 * standalone backups (compressed whole-disk copies under AnyOS/Backups that
 * survive deleting the machine). With no `vmId` it lists every backup so a
 * deleted machine can still be restored.
 */
export function BackupsModal({ vmId, onClose }: { vmId?: string | null; onClose: () => void }) {
  const vm = useStore((s) => (vmId ? s.vms.find((v) => v.id === vmId) : undefined));
  const refreshVms = useStore((s) => s.refreshVms);
  const toast = useStore((s) => s.toast);
  const pointsKeep = useStore((s) => s.settings?.restore_points_keep ?? 0);

  const [points, setPoints] = useState<RestorePointInfo[]>([]);
  const [backups, setBackups] = useState<BackupInfo[]>([]);
  const [loading, setLoading] = useState(true);
  const [pointsError, setPointsError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [label, setLabel] = useState("");
  const [folder, setFolder] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [homeResult, setHomeResult] = useState<string | null>(null);
  const [compactResult, setCompactResult] = useState<string | null>(null);
  useEscapeKey(onClose, !busy);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const list = await api.listBackups().catch(() => []);
      setBackups(list);
      if (vmId && vm) {
        try {
          setPoints(await api.listRestorePoints(vmId));
          setPointsError(null);
        } catch (e) {
          setPoints([]);
          setPointsError(String(e));
        }
      } else {
        setPoints([]);
      }
    } finally {
      setLoading(false);
    }
  }, [vmId, vm]);

  useEffect(() => {
    void api.backupsFolder().then(setFolder).catch(() => {});
    void load();
    // Reload only when the machine identity or running state changes, not on
    // every store poll (that would reset an in-progress list constantly).
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [vmId, vm?.running]);

  const running = vm?.running ?? false;
  const machineBackups = vmId ? backups.filter((b) => b.source_vm_id === vmId) : backups;

  const createPoint = async () => {
    if (!vm) return;
    setError(null);
    setBusy("create-point");
    try {
      setPoints(await api.createRestorePoint(vm.id, label.trim() || undefined));
      setLabel("");
      toast("Restore point saved", "success");
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const restorePoint = async (pt: RestorePointInfo) => {
    if (!vm) return;
    const yes = await ask(
      `Go back to “${pt.label}”${pt.when ? ` from ${pt.when}` : ""}?\n\nAnything written in this machine since that restore point will be lost.`,
      { title: "Restore point", kind: "warning" },
    );
    if (!yes) return;
    setError(null);
    setBusy(`restore-${pt.tag}`);
    try {
      setPoints(await api.restoreToPoint(vm.id, pt.tag));
      toast("Machine rolled back to the restore point", "success");
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const deletePoint = async (pt: RestorePointInfo) => {
    if (!vm) return;
    const yes = await ask(`Delete the restore point “${pt.label}”?`, {
      title: "Delete restore point",
      kind: "warning",
    });
    if (!yes) return;
    setError(null);
    setBusy(`delete-${pt.tag}`);
    try {
      setPoints(await api.deleteRestorePoint(vm.id, pt.tag));
      toast("Restore point deleted", "success");
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const backUpNow = async () => {
    if (!vm) return;
    setError(null);
    setBusy("backup");
    try {
      const info = await api.createBackup(vm.id);
      setBackups(await api.listBackups().catch(() => backups));
      toast(`Backup saved (${formatBytes(info.size_bytes)}) in AnyOS/Backups`, "success");
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const restoreBackup = async (b: BackupInfo) => {
    const yes = await ask(
      `Restore the backup of “${b.name}” as a new machine?\n\nYour existing machines stay untouched. The restored machine gets a fresh name ending in “(restored)” and a new shared folder; all files inside the backup are kept.`,
      { title: "Restore backup", kind: "info" },
    );
    if (!yes) return;
    setError(null);
    setBusy(`restore-backup-${b.id}`);
    try {
      const newId = await api.restoreBackup(b.id);
      await refreshVms();
      const fresh = useStore.getState().vms.find((v) => v.id === newId);
      toast(
        `Restored as “${fresh?.name ?? "Restored machine"}” — press Start in Library to open it`,
        "success",
      );
      onClose();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const deleteBackup = async (b: BackupInfo) => {
    const yes = await ask(
      `Delete the backup “${b.name}” from ${formatWhen(b.created_at)}? This cannot be undone.`,
      { title: "Delete backup", kind: "warning" },
    );
    if (!yes) return;
    setError(null);
    setBusy(`delete-backup-${b.id}`);
    try {
      await api.deleteBackup(b.id);
      setBackups(await api.listBackups().catch(() => backups.filter((x) => x.id !== b.id)));
      toast("Backup deleted", "success");
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const openFolder = () => {
    api
      .backupsFolder()
      .then((p) => api.openTarget(p))
      .catch((e) => toast(String(e), "error"));
  };

  const backupHomeNow = async () => {
    if (!vm) return;
    setError(null);
    setHomeResult(null);
    setBusy("home");
    try {
      const info = await api.backupHome(vm.id);
      setHomeResult(info.message);
      toast("Home folder archived", "success");
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const compactNow = async () => {
    if (!vm) return;
    setError(null);
    setCompactResult(null);
    setBusy("compact");
    try {
      const res = await api.compactVmDisk(vm.id);
      setCompactResult(res.message);
      toast(res.message, "success");
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const labelStyle = { fontSize: 11.5, color: "var(--text-3)", lineHeight: 1.5 } as const;

  return (
    <div
      className="overlay"
      onMouseDown={(e) => e.target === e.currentTarget && !busy && onClose()}
    >
      <div
        className="modal fade-in"
        role="dialog"
        aria-modal="true"
        aria-label={vm ? `Backups for ${vm.name}` : "Backups"}
        style={{ maxWidth: 660 }}
      >
        <div className="modal-head">
          <div style={{ display: "flex", alignItems: "flex-start", justifyContent: "space-between", gap: 12 }}>
            <div>
              <div className="modal-title">
                <Archive size={17} style={{ verticalAlign: -2, marginRight: 7 }} />
                {vm ? `Backups · ${vm.name}` : "Backups"}
              </div>
              <div className="modal-sub">
                {vm
                  ? "Restore points roll this machine back; full backups are standalone copies that survive deleting it."
                  : "Full machine backups stored on this PC. Restore one as a new machine at any time."}
              </div>
            </div>
            <button className="btn sm ghost" onClick={onClose} aria-label="Close backups panel" disabled={!!busy}>
              <X size={14} />
            </button>
          </div>
        </div>

        <div className="modal-body">
          {error && (
            <div
              role="alert"
              style={{
                marginBottom: 14,
                padding: "9px 11px",
                borderRadius: 9,
                border: "1px solid rgba(248,113,113,0.35)",
                background: "rgba(248,113,113,0.08)",
                color: "var(--red)",
                fontSize: 12,
                lineHeight: 1.5,
              }}
            >
              {error}
            </div>
          )}

          {vm && (
            <section aria-label="Restore points">
              <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 10, marginBottom: 6 }}>
                <div className="block-title">
                  <Clock size={13} style={{ verticalAlign: -2, marginRight: 6 }} />
                  Restore points
                </div>
                <span className="badge">Inside this disk · machine stopped</span>
              </div>
              <div style={labelStyle}>
                Fast snapshots kept inside this machine's disk. Create as many as you like before
                trying something new. They are removed if the machine is deleted — use a full
                backup below for something that must survive.
              </div>
              {pointsKeep > 0 && (
                <div style={{ ...labelStyle, marginTop: 6 }}>
                  Retention is on: the newest {pointsKeep} restore point{pointsKeep === 1 ? "" : "s"}{" "}
                  {pointsKeep === 1 ? "is" : "are"} kept and older ones are removed automatically
                  when you save a new one (Settings → Power &amp; performance).
                </div>
              )}

              {running && (
                <div className="settings-note" style={{ color: "var(--amber)", paddingBottom: 0, marginTop: 8 }}>
                  Stop {vm.name} to create, restore or delete its restore points.
                </div>
              )}

              <div style={{ display: "flex", gap: 8, marginTop: 12, flexWrap: "wrap" }}>
                <input
                  className="input"
                  style={{ flex: "1 1 200px" }}
                  placeholder="Name (optional), e.g. before installing 3D pack"
                  aria-label="Restore point name"
                  value={label}
                  maxLength={40}
                  onChange={(e) => setLabel(e.target.value)}
                  disabled={running || !!busy}
                />
                <button
                  className="btn"
                  onClick={() => void createPoint()}
                  disabled={running || !!busy}
                >
                  {busy === "create-point" ? <Loader2 size={14} className="spin" /> : <Plus size={14} />}
                  Save restore point
                </button>
              </div>

              {pointsError && (
                <div style={{ ...labelStyle, color: "var(--amber)", marginTop: 8 }}>{pointsError}</div>
              )}

              <div style={{ display: "flex", flexDirection: "column", gap: 7, marginTop: 10 }}>
                {loading && points.length === 0 && (
                  <div style={labelStyle}>
                    <Loader2 size={12} className="spin" style={{ verticalAlign: -2, marginRight: 6 }} />
                    Reading restore points…
                  </div>
                )}
                {!loading && points.length === 0 && !pointsError && (
                  <div style={labelStyle}>No restore points yet.</div>
                )}
                {points.map((pt) => {
                  const isLegacy = pt.tag === "anyos-restore";
                  const rowBusy = busy === `restore-${pt.tag}` || busy === `delete-${pt.tag}`;
                  return (
                    <div
                      key={pt.tag}
                      style={{
                        display: "flex",
                        alignItems: "center",
                        gap: 10,
                        padding: "9px 11px",
                        border: "1px solid var(--border)",
                        borderRadius: 10,
                        background: "var(--surface)",
                      }}
                    >
                      <Clock size={14} style={{ color: "var(--text-3)", flex: "none" }} />
                      <div style={{ flex: 1, minWidth: 0 }}>
                        <div style={{ fontSize: 13, fontWeight: 550, textTransform: isLegacy ? "none" : "capitalize" }}>
                          {pt.label}
                        </div>
                        <div style={{ fontSize: 11.5, color: "var(--text-3)" }}>
                          {pt.when ?? "Saved before names were added"}
                        </div>
                      </div>
                      <button
                        className="btn sm"
                        aria-label={`Restore ${pt.label}`}
                        onClick={() => void restorePoint(pt)}
                        disabled={running || !!busy}
                      >
                        {rowBusy && busy?.startsWith("restore-") ? (
                          <Loader2 size={13} className="spin" />
                        ) : (
                          <RotateCcw size={13} />
                        )}
                        Restore
                      </button>
                      <button
                        className="btn sm ghost danger-ghost"
                        aria-label={`Delete restore point ${pt.label}`}
                        title="Delete restore point"
                        onClick={() => void deletePoint(pt)}
                        disabled={running || !!busy}
                      >
                        {rowBusy && busy?.startsWith("delete-") ? (
                          <Loader2 size={13} className="spin" />
                        ) : (
                          <Trash2 size={13} />
                        )}
                      </button>
                    </div>
                  );
                })}
              </div>
            </section>
          )}

          {vm && (
            <section aria-label="Home folder and disk tools" style={{ marginTop: 24 }}>
              <div className="block-title" style={{ marginBottom: 6 }}>
                <FolderOpen size={13} style={{ verticalAlign: -2, marginRight: 6 }} />
                Home folder archive &amp; disk space
              </div>
              <div style={labelStyle}>
                Archive the Linux home folder into <code>AnyOS\Backups</code> while the machine is
                running (skips the shared folder, caches and heavy build trees), or compact the
                virtual disk after it is stopped to reclaim unused space on Windows.
              </div>
              <div className="secret-warning" role="note">
                <ShieldAlert size={13} />
                <span>
                  The archive is not encrypted. It can contain saved passwords, browser cookies, SSH
                  keys and private files from inside Linux — keep it somewhere safe and delete it
                  when no longer needed.
                </span>
              </div>
              <div style={{ display: "flex", gap: 8, marginTop: 12, flexWrap: "wrap" }}>
                <button
                  className="btn"
                  onClick={() => void backupHomeNow()}
                  disabled={!running || !!busy}
                  title="Archive the Linux home folder into AnyOS\Backups"
                >
                  {busy === "home" ? <Loader2 size={14} className="spin" /> : <Archive size={14} />}
                  {busy === "home" ? "Archiving home folder?" : "Back up home folder"}
                </button>
                <button
                  className="btn"
                  onClick={() => void compactNow()}
                  disabled={running || !!busy}
                  title="Compress and compact this machine's disk file"
                >
                  {busy === "compact" ? <Loader2 size={14} className="spin" /> : <HardDrive size={14} />}
                  {busy === "compact" ? "Compacting disk?" : "Compact disk"}
                </button>
              </div>
              {!running && (
                <div style={labelStyle}>
                  Start the machine to archive its home folder.
                </div>
              )}
              {running && (
                <div style={labelStyle}>
                  Stop the machine to compact its disk file.
                </div>
              )}
              {homeResult && (
                <div className="settings-note" style={{ color: "var(--green)", paddingBottom: 0, marginTop: 8 }}>
                  {homeResult}
                </div>
              )}
              {compactResult && (
                <div className="settings-note" style={{ color: "var(--green)", paddingBottom: 0, marginTop: 8 }}>
                  {compactResult}
                </div>
              )}
            </section>
          )}

          <section aria-label="Full backups" style={{ marginTop: vm ? 24 : 0 }}>
            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 10, marginBottom: 6 }}>
              <div className="block-title">
                <HardDrive size={13} style={{ verticalAlign: -2, marginRight: 6 }} />
                Full backups on this PC
              </div>
              <button className="btn sm" onClick={openFolder} title="Open AnyOS/Backups in File Explorer">
                <FolderOpen size={13} /> Open backups folder
              </button>
            </div>
            <div style={labelStyle}>
              A compact, standalone copy of the entire disk (every file in Linux, not just{" "}
              <code>~/AnyOS</code>) plus its login and settings metadata, saved under{" "}
              <code>AnyOS\Backups</code>. It survives deleting or resetting the machine and can be
              restored as a new machine.
            </div>
            <div className="secret-warning" role="note">
              <ShieldAlert size={13} />
              <span>
                <b>Backups are not encrypted.</b> A full backup contains everything on the Linux disk —
                saved passwords, browser logins, SSH and GPG keys, API tokens and personal files.
                Anyone with access to this PC or the backups folder can read them. Store backups
                somewhere safe (an encrypted drive is best) and delete old copies you no longer need.
              </span>
            </div>
            {folder && (
              <div className="path-line" style={{ marginTop: 8 }} title={folder}>
                {folder}
              </div>
            )}

            {vm && (
              <>
                {running && (
                  <div className="settings-note" style={{ color: "var(--amber)", paddingBottom: 0, marginTop: 8 }}>
                    Stop the machine before making a full backup.
                  </div>
                )}
                <div style={{ display: "flex", alignItems: "center", gap: 10, marginTop: 12, flexWrap: "wrap" }}>
                  <button
                    className="btn primary"
                    onClick={() => void backUpNow()}
                    disabled={running || !!busy}
                  >
                    {busy === "backup" ? <Loader2 size={14} className="spin" /> : <Archive size={14} />}
                    {busy === "backup" ? "Backing up… compressing the disk" : "Back up this machine now"}
                  </button>
                  {busy === "backup" && (
                    <span style={labelStyle}>This can take a minute for a machine with lots of files.</span>
                  )}
                </div>
              </>
            )}

            <div style={{ display: "flex", flexDirection: "column", gap: 7, marginTop: 12 }}>
              {loading && machineBackups.length === 0 && (
                <div style={labelStyle}>
                  <Loader2 size={12} className="spin" style={{ verticalAlign: -2, marginRight: 6 }} />
                  Reading backups…
                </div>
              )}
              {!loading && machineBackups.length === 0 && (
                <div style={labelStyle}>
                  {vm
                    ? "No full backup of this machine yet."
                    : "No backups yet. Open a machine's Backups panel on its card to create one."}
                </div>
              )}
              {machineBackups.map((b) => {
                const rowBusy =
                  busy === `restore-backup-${b.id}` || busy === `delete-backup-${b.id}`;
                return (
                  <div
                    key={b.id}
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: 10,
                      padding: "9px 11px",
                      border: "1px solid var(--border)",
                      borderRadius: 10,
                      background: "var(--surface)",
                    }}
                  >
                    <Archive size={15} style={{ color: "var(--text-3)", flex: "none" }} />
                    <div style={{ flex: 1, minWidth: 0 }}>
                      <div style={{ fontSize: 13, fontWeight: 550 }}>
                        {b.name}{" "}
                        <span style={{ color: "var(--text-3)", fontWeight: 400 }}>
                          · {formatWhen(b.created_at)}
                        </span>
                      </div>
                      <div style={{ fontSize: 11.5, color: "var(--text-3)" }}>
                        {b.distro_name} · {formatBytes(b.size_bytes)} · {Math.round(b.memory_mb / 1024)} GB RAM ·{" "}
                        {b.cpus} vCPU · {b.disk_gb} GB disk
                      </div>
                    </div>
                    <button
                      className="btn sm"
                      aria-label={`Restore backup ${b.name}`}
                      onClick={() => void restoreBackup(b)}
                      disabled={!!busy}
                    >
                      {rowBusy && busy?.startsWith("restore-") ? (
                        <Loader2 size={13} className="spin" />
                      ) : (
                        <RotateCcw size={13} />
                      )}
                      Restore
                    </button>
                    <button
                      className="btn sm ghost danger-ghost"
                      aria-label={`Delete backup ${b.name}`}
                      title="Delete backup"
                      onClick={() => void deleteBackup(b)}
                      disabled={!!busy}
                    >
                      {rowBusy && busy?.startsWith("delete-") ? (
                        <Loader2 size={13} className="spin" />
                      ) : (
                        <Trash2 size={13} />
                      )}
                    </button>
                  </div>
                );
              })}
            </div>
          </section>
        </div>

        <div className="modal-foot">
          <button className="btn" onClick={onClose} disabled={!!busy}>
            Done
          </button>
        </div>
      </div>
    </div>
  );
}
