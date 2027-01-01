import { Sparkles, X } from "lucide-react";
import { useEscapeKey } from "../lib/useEscape";

const HIGHLIGHTS = [
  ["Help is always one click away", "Every main screen now has a Help button that opens and highlights the matching Learn section. The first-run PC check explains RAM, CPU and free disk in four short steps and recommends a safe machine size."],
  ["Find your way from Windows", "Apps has a Find a Linux alternative search: type Office, Photoshop, Chrome, Docker, Steam or any Windows app and see the native app, Flatpak app, Pack or web option. The Apps page can also set up Flatpak + Flathub in one click, and there is a new Starter essentials pack."],
  ["Apps open where you expect", "After installing a GUI app, the success toast now has an Open button that launches it on the Linux desktop. Learn's first-hour steps are checkable with a progress bar and completion badge."],
  ["Better distro discovery", "The Distros page adds Family, Desktop, Difficulty, Purpose and Sort controls, plus Best for beginners badges and per-distro compatibility badges for agent, shared folders, clipboard, auto-resize and snapshots. Pasting an ISO URL in Add a distro now suggests the name, version, family and desktop."],
  ["Smarter terminal and updates", "Select a command or error in the terminal and press Explain to get an offline Linux Coach answer; error toasts also get an Explain button. Common dev servers opened inside Linux are offered for one-click browser preview. Release notes for every version, content update notes and the verified update-signing key ID live in Settings."],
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
