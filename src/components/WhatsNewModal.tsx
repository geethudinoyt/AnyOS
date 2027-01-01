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
    title: "A desktop tour on first login",
    body: "The first Xfce login now follows the checklist with a four-step tour that outlines the Applications menu, Terminal, Files and Start Here. Finish or Skip it once and it stays out of the way; reopen it any time from the checklist.",
    relevant: () => true,
  },
  {
    title: "Tune network and USB hardware",
    body: "Tune now edits the network adapter model (Virtio or Intel e1000e) and the USB controller/tablet alongside RAM, vCPU, disk and display. Changes apply on the next start and your network address stays the same.",
    relevant: (vms) => hasMachine(vms),
  },
  {
    title: "Content updates show progress and can be rolled back",
    body: "Installing an Engine or Workbench update opens a progress dialog. Afterwards, Settings shows Roll back last content update so you can restore the previous Engine and Workbench with one confirmed click.",
    relevant: () => true,
  },
  {
    title: "Crash recovery with logs",
    body: "If a Linux machine stops unexpectedly, AnyOS keeps its disk, shows what happened, lets you read or copy the emulator and console logs, and restarts it with the display reopened in one click.",
    relevant: (vms) => hasMachine(vms),
  },
  {
    title: "Zorin OS completes all 8 verified distros",
    body: "Zorin OS 18.2 Core joined Linux Mint 22, openSUSE Tumbleweed, Fedora Workstation 45, Pop!_OS 24.04, CachyOS, Bazzite and Kali. Every partial roadmap item is now finished - 101 of 150 upgrades are done.",
    relevant: () => true,
  },
  {
    title: "Image library and storage checks before downloads",
    body: "Settings -> Storage -> Manage images shows cached image sizes and owners, verifies checksums, renames or deletes unused files and re-downloads catalog images. Before a download that will not fit, AnyOS now shows the shortfall and frees cleanup items in one click.",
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
