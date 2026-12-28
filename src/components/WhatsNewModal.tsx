import { Sparkles, X } from "lucide-react";

const HIGHLIGHTS = [
  ["Performance modes", "Tune now offers Low, Balanced and High: Low caps the desktop at 1280×800 with a light CPU/RAM preset; High raises CPU/RAM, turns guest compositing on and uses Hardware 3D when Display & 3D is Auto."],
  ["Hardware 3D that holds up", "The native GL presenter now embeds the right window after the first-open dialog, fills the whole display area at every DPI, and keeps its geometry through resolution changes and focus switches."],
  ["What can this PC run?", "The GPU & CUDA page now explains, app by app (AI/ML, Blender, CAD, games, video, everyday work), what runs great in AnyOS Linux, what belongs on Windows, and the exact steps."],
  ["Power-aware pausing", "Machines pause by themselves while you are away and resume when you come back, or while the PC runs on battery and resume when the charger is connected — with a Keep running while I'm away switch."],
  ["Quiet mode and load guard", "Quiet mode runs Linux at below-normal priority (also with Windows Battery Saver), and a host-load guard steps machines back whenever other Windows apps push CPU above 85%."],
  ["Everyday polish", "Optional Workbench preload at launch, a volume and mute popover for Linux sound in the desktop toolbar, remembered window size and position, and a restore-point retention policy."],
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
