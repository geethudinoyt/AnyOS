import { Sparkles, X } from "lucide-react";
import { useEscapeKey } from "../lib/useEscape";

const HIGHLIGHTS = [
  ["A faster, lighter window", "AnyOS now starts on the latest interface stack: React 19, Vite 8, TypeScript 7, framer-motion 15 and lucide-react 1.98. Screens, the terminal and the desktop viewer load only when you open them, so the Library appears sooner and the first bundle is much smaller."],
  ["Dialogs that feel native", "Escape now closes every dialog: Backups, Tune, Ports, Add a distro, New virtual machine and this What's New sheet. The command palette returns focus to wherever you were, and keyboard selection is announced to screen readers."],
  ["Safer when things go wrong", "A new crash guard replaces a blank window with a clear message, the error details, a Copy button and a Reload button. Your machines and shared folders are never touched by an interface error."],
  ["Cleaner engine, smaller footprint", "The single-instance guard is built in, so AnyOS no longer pulls a D-Bus stack into the dependency graph. Date handling moved to the maintained time crate, the FAT seed writer no longer carries an unused date feature, and the lockfile was refreshed with no known vulnerabilities."],
  ["Polish from real use", "Settings collects the account fields in a proper form, native controls follow the dark theme, the password helper no longer triggers browser form warnings, and buttons, checkboxes and dialog focus states are clearer."],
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
  useEscapeKey(onClose, open);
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
