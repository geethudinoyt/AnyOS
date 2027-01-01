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
    title: "Six more desktops ready to boot",
    body: "openSUSE Tumbleweed GNOME, Fedora Workstation 45, Pop!_OS 24.04, CachyOS, Bazzite and Kali Linux 2026.4 are now in Distros. Every link and SHA-256 was checked and each image was booted in AnyOS; elementary OS is still waiting for a stable direct download.",
    relevant: () => true,
  },
  {
    title: "UEFI boot for newer installer images",
    body: "Bazzite and other UEFI-only ISOs now boot with the engine's built-in OVMF firmware. A UEFI badge on the catalog card and detail page marks images that use it.",
    relevant: () => true,
  },
  {
    title: "Find a gaming or security desktop faster",
    body: "Distros adds Gaming and Security purposes plus Performance, Gaming and Security categories. Filter for Gaming to see Pop!_OS, CachyOS and Bazzite, or Security for Kali Linux.",
    relevant: () => true,
  },
  {
    title: "Know what an image will do before you start it",
    body: "The New virtual machine dialog now says whether an ISO boots a live desktop, runs an installer, or needs UEFI mode, so there are no surprises after Create & Start.",
    relevant: () => true,
  },
  {
    title: "Exact size before installing an app",
    body: "Apps now checks the package simulation first and shows exactly how much will be downloaded and installed, with a clear “This needs about X inside Linux; Y free.” warning when disk space is tight. Packs confirmations and cards use the same warning.",
    relevant: () => true,
  },
  {
    title: "Check the app catalog against your machine",
    body: "On a running apt-based machine, Check catalog refreshes its package lists and verifies every catalog package name, telling you if anything is missing so an install never fails halfway.",
    relevant: (vms) => hasMachine(vms),
  },
  {
    title: "“What does this mean?” in plain words",
    body: "A new offline glossary explains 17 technical terms with a Why this matters sentence. Look for the small ? buttons beside key labels in Tune and Settings, or open it from the command palette.",
    relevant: () => true,
  },
  {
    title: "Reuse images you already downloaded",
    body: "Distros and the Library picker now show when an image is already on this PC and offer Reuse cached to create another machine from it without downloading again. A small On this PC badge marks it.",
    relevant: (vms) => hasMachine(vms),
  },
  {
    title: "This PC's update history",
    body: "Settings → Release notes has a new This PC tab: installed app and Engine/Workbench updates are recorded locally with version, date, channel, verified signature and release notes.",
    relevant: () => true,
  },
  {
    title: "New here? Start with the Library",
    body: "Pick AnyOS Workbench or any Linux in the Library, run the four-step PC check first, and use the Help button or Help Center whenever a term is unfamiliar.",
    relevant: (vms) => !hasMachine(vms),
  },
  {
    title: "A tour tailored to this PC",
    body: "This What's New sheet picks the notes that fit what you actually have installed and running. You can always browse every app and content update in Settings → Release notes.",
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
