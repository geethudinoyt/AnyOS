import { Sparkles, X } from "lucide-react";

const HIGHLIGHTS = [
  ["Machine insights", "A new insights button on every machine card shows live CPU, memory, disk and network graphs for Windows and Linux, plus the busiest Linux processes with a confirm-first Stop action."],
  ["Why is this slow? and benchmark", "One click explains bottlenecks in plain words (hardware acceleration, vCPU, memory, swap, disk space, display path) and a built-in benchmark scores single-core, all-core, disk write and disk read speed with tuning advice."],
  ["Storage and disk health", "See actual versus virtual disk use, images, caches and backups; check a stopped virtual disk for leaked clusters or corruption with qemu-img and repair it after confirmation."],
  ["End-to-end self-test", "Checks the engine, Workbench content, acceleration, machine disk, display stream, guest agent, a real shared-folder round-trip and Linux networking, with a clear result per step."],
  ["Repairs that explain themselves", "Every Self-check row can be re-run or fixed on its own, and you can repair one component at a time: engine, Workbench image, guest agent or shared folders."],
  ["Health badges and Safe mode", "Machine cards show Healthy, Needs attention or Problem with the reason. A stopped machine can start in Safe mode with shared-folder sync, port forwards, audio and starter extras off."],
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
