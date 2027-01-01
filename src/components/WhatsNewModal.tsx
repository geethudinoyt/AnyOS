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
    title: "Role presets that set up your desktop",
    body: "Choose Student, Developer, Creator, Tinkerer or Office: AnyOS adds matching starter files and an SVG wallpaper to ~/AnyOS/Starter, applies the wallpaper on the Xfce desktop, and highlights recommended Packs. Change it any time from Machine tools.",
    relevant: () => true,
  },
  {
    title: "Machine tools: rename, clone, export and import",
    body: "A new Machine tools dialog on every card renames a machine, clones a stopped machine with its disk and shared files, exports a portable archive (.anyosvm), an OVA package or a shareable preset JSON, and saves a setup recipe. Library -> Import creates new machines from archives, AnyOS OVAs or presets.",
    relevant: (vms) => hasMachine(vms),
  },
  {
    title: "Setup recipes and a local automation API",
    body: "Save installed packs, apps and role from one machine as a safe JSON recipe, preview a recipe from a file or URL, then apply it to another running machine with a live log. Settings -> Automation adds an off-by-default localhost-only token-protected API for scripts.",
    relevant: () => true,
  },
  {
    title: "Shared-folder conflict resolver",
    body: "When Windows and Linux edit the same file, the Sharing panel now lists the conflict, compares both copies side by side and lets you Keep both, Keep Windows or Keep Linux.",
    relevant: (vms) => hasMachine(vms),
  },
  {
    title: "Trash and version history for shared folders",
    body: "Deleted files and older versions from either side are saved in Trash & versions with origin and time. One click restores a file and syncs it back into Linux, so accidental edits and deletes can be undone.",
    relevant: (vms) => hasMachine(vms),
  },
  {
    title: "Starter project templates",
    body: "Machine tools -> Starter project writes React + Vite, Python + FastAPI, Rust, Go, Embedded (PlatformIO) or Data notebook projects into ~/AnyOS/Projects inside Linux, ready to run.",
    relevant: (vms) => hasMachine(vms),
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
