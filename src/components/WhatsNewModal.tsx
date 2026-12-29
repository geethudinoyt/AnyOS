import { Sparkles, X } from "lucide-react";

const HIGHLIGHTS = [
  ["Offline practice machines", "A per-VM network kill switch blocks internet and LAN access from inside Linux while the terminal, agent and shared-folder sync keep working. Toggle it in Tune; it applies instantly on a running machine and on every start."],
  ["Files without leaving AnyOS", "Machine insights has a new Files tab: browse the Linux filesystem over SSH, preview text files, upload from Windows, download, create folders, rename and delete (writes stay inside the Linux home folder)."],
  ["Sharing you can control", "The new Sharing tab can pause or resume folder sync, set the check interval, skip folder names, sync now, show the sync activity log, run a shared-folder health check with one-click repair, and send shared files to another machine."],
  ["Send to PC and clipboard history", "Right-click files in Xfce's Thunar and choose Send to PC to copy them into the shared folder. Text you copy is remembered in a local clipboard history that forgets itself after 5 minutes and never stores passwords, tokens or keys."],
  ["Ephemeral machines and secure delete", "Ephemeral machines reset to a clean copy of the base image on every shutdown while the shared folder is kept. Deleting a machine can securely overwrite its disk first."],
  ["Honest secret warnings", "Backups now spell out that full-disk copies are not encrypted and can contain saved passwords and keys, and config export confirms secrets are removed before the file is written."],
];

/**
 * Shown once after AnyOS updates to a new version (and on demand from
 * Settings or the command palette). Lists only the newest changes.
 */
export function WhatsNewModal({
  open,
  version,
  onClose,
}: {
  open: boolean;
  version: string;
  onClose: () => void;
}) {
  if (!open) return null;
  return (
    <div
      className="overlay"
      style={{ zIndex: 670 }}
      onMouseDown={(e) => e.target === e.currentTarget && onClose()}
    >
      <div
        className="modal fade-in"
        role="dialog"
        aria-modal="true"
        aria-label="What is new in AnyOS"
        style={{ maxWidth: 640 }}
      >
        <div className="modal-head">
          <div style={{ display: "flex", alignItems: "flex-start", justifyContent: "space-between", gap: 12 }}>
            <div>
              <div className="coach-kicker">Updated</div>
              <div className="modal-title">What is new in AnyOS {version}</div>
              <div className="modal-sub">
                A quick look at what changed in this update. You can reopen this from Settings or
                the command palette at any time.
              </div>
            </div>
            <button className="btn sm ghost" onClick={onClose} aria-label="Close what's new">
              <X size={14} />
            </button>
          </div>
        </div>
        <div className="modal-body">
          <div className="whatsnew-list">
            {HIGHLIGHTS.map(([title, body]) => (
              <div className="whatsnew-item" key={title}>
                <Sparkles size={14} />
                <div>
                  <b>{title}</b>
                  <span>{body}</span>
                </div>
              </div>
            ))}
          </div>
        </div>
        <div className="modal-foot">
          <button className="btn primary" onClick={onClose}>
            Start exploring
          </button>
        </div>
      </div>
    </div>
  );
}
