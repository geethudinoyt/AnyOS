import { Sparkles, X } from "lucide-react";

const HIGHLIGHTS = [
  ["Terminal power tools", "Scrollback search, copy-all, paste, font zoom, saved font size/themes and saved command snippets that explain themselves before running."],
  ["Keyboard shortcut sheet", "Press F1 or Ctrl+? anywhere (or open it from the palette) for AnyOS and Linux desktop shortcuts."],
  ["Ports that find themselves", "The Ports dialog lists servers listening inside Linux with one-click Forward & open, plus common dev-port presets."],
  ["Home folder archive", "Back up the Linux home folder to AnyOS\\Backups in one click (skips caches and heavy build folders)."],
  ["Disk and data care", "Compact stopped machine disks, find old downloads or unused images with the cleanup assistant, and export a private diagnostics bundle."],
  ["Privacy and history", "See exactly where AnyOS keeps data and what it contacts, view local activity/update history, export or import settings, and rotate the guest agent token."],
  ["Smaller touches", "Learning milestones in Learn, Pack recommendations for the current machine, a tip when a list is empty, and a Fresh-start what's-new after updates."],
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
