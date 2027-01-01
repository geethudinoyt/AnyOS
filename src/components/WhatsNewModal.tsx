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
    title: "Try the shared folder in two clicks",
    body: "Learn now has a guided shared-folder demo for a running Linux machine: send a test file from Windows into ~/AnyOS, then create one inside Linux and collect it back to Windows.",
    relevant: (vms) => hasRunning(vms),
  },
  {
    title: "Launch apps straight from the Library",
    body: "Running machine cards now show shortcuts for the GUI apps you installed through AnyOS. Click one to open it on the Linux desktop without opening a terminal or the Apps page first.",
    relevant: (vms) => hasRunning(vms),
  },
  {
    title: "Packs can update, and remove the way you want",
    body: "Installed Packs now have an Update button that upgrades only their packages. Removing a Pack offers Keep shared dependencies (the safe default) or Deep clean, which also runs apt autoremove to free more disk space. Pack recommendations now consider this PC's RAM, CPU threads and host disk too.",
    relevant: (vms) => hasMachine(vms),
  },
  {
    title: "A full offline Help Center",
    body: "The sidebar now has Help Center: searchable local guides for first steps, machines, shared folders, ports, apps, packs, backups, GPU and troubleshooting. No internet needed. The Help button on each screen still jumps straight to the matching Learn section.",
    relevant: () => true,
  },
  {
    title: "Your first command now counts",
    body: "Shell starter now unlocks when you type your first command in a terminal, not just when you open one. Learn's first-hour steps are still checkable with progress saved on this PC.",
    relevant: (vms) => hasMachine(vms),
  },
  {
    title: "New here? Start with the Library",
    body: "Pick AnyOS Workbench or any Linux in the Library, run the four-step PC check first, and use the Help button on every screen whenever a term is unfamiliar.",
    relevant: (vms) => !hasMachine(vms),
  },
  {
    title: "Tips while things load",
    body: "“Did you know?” tips now appear in loading states (setup, splash and page loading), empty search results and Learn, alongside the Apps and Packs tips.",
    relevant: () => true,
  },
  {
    title: "A tour tailored to this PC",
    body: "This What's New sheet now picks the notes that fit what you actually have installed and running. You can always browse every app and content update in Settings → Release notes.",
    relevant: () => true,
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
  const tailored = HIGHLIGHTS.filter((h) => h.relevant(vms)).slice(0, 5);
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
