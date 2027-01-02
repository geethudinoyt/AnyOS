import { Sparkles, X } from "lucide-react";
import { useEscapeKey } from "../lib/useEscape";
import { useStore } from "../lib/store";
import type { Vm } from "../types";

interface Highlight {
  title: string;
  body: string;
  /** Returns true when this highlight is especially relevant to this PC. */
  relevant: (vms: Vm[]) => boolean;
}

function hasMachine(vms: Vm[]) {
  return vms.some((v) => !v.builder);
}

function hasRunning(vms: Vm[]) {
  return vms.some((v) => v.running && !v.builder);
}

const HIGHLIGHTS: Highlight[] = [
  {
    title: "Scheduled care and restore-point prompts",
    body: "Settings -> Care & schedules saves scheduled restore points and project/config backup zips on a timer, with status and Run now buttons. Changing a stopped machine in Tune asks Save a restore point first? and can snapshot it before applying.",
    relevant: () => true,
  },
  {
    title: "Guest screenshots land in Pictures\\AnyOS",
    body: "New screenshots saved in Linux ~/Pictures are copied into ~/AnyOS/Screenshots, synced to Windows and auto-exported into Pictures\\AnyOS. A small guest watcher starts with the desktop.",
    relevant: (vms) => hasMachine(vms),
  },
  {
    title: "Read-only or two-way shared folders",
    body: "Sharing -> Permissions review switches a machine between two-way sync, Windows read-only (Linux writer) and Linux read-only (Windows writer), so edits and deletes on the read-only side are reverted safely.",
    relevant: (vms) => hasMachine(vms),
  },
  {
    title: "Built-in resettable tutorial VM",
    body: "Library -> Tutorial creates a 4 GB Workbench machine with Student starter files for a first hour in Linux. It resets to a clean disk on every shutdown and from the Reset button on its card.",
    relevant: () => true,
  },
  {
    title: "Open AnyOS in VS Code, Cursor or Zed",
    body: "Machine tools -> Editors detects installed editors, writes a managed Remote-SSH block in ~/.ssh/config, installs the Remote-SSH extension and opens ~/AnyOS or ~/AnyOS/Projects on the machine.",
    relevant: (vms) => hasMachine(vms),
  },
  {
    title: "Plan it in words",
    body: "Library -> Plan turns plain-English requests such as Set up a Python web-server machine or Install Git and Meld on My Linux PC into visible steps and runs only after you confirm. It works offline with no AI service.",
    relevant: () => true,
  },
  {
    title: "New here? Start with the Library",
    body: "Pick AnyOS Workbench or any Linux in the Library, run the four-step PC check first, and use the Help button or Help Center whenever a term is unfamiliar.",
    relevant: (vms) => !hasMachine(vms),
  },
];

/**
 * Shown once after AnyOS updates to a new version (and on demand from
 * Settings or the command palette). Highlights are filtered by this PC's
 * state (machines, running machines) so the tour stays relevant.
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
  const vms = useStore((s) => s.vms);
  useEscapeKey(onClose, open);
  if (!open) return null;
  const tailored = HIGHLIGHTS.filter((h) => h.relevant(vms)).slice(0, 6);
  const personal = tailored.length < HIGHLIGHTS.length;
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
                A quick look at what changed in this update
                {personal ? ", picked for what this PC is doing right now" : ""}. You can reopen
                this from Settings or the command palette at any time.
              </div>
            </div>
            <button className="btn sm ghost" onClick={onClose} aria-label="Close what's new">
              <X size={14} />
            </button>
          </div>
        </div>
        <div className="modal-body">
          {personal && (
            <div className="whatsnew-tailored">
              <Sparkles size={13} /> Tailored to this PC · browse all notes in Settings → Release notes
            </div>
          )}
          <div className="whatsnew-list">
            {tailored.map((h) => (
              <div className="whatsnew-item" key={h.title}>
                <Sparkles size={14} />
                <div>
                  <b>{h.title}</b>
                  <span>{h.body}</span>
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
