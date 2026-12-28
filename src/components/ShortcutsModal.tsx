import { useEffect } from "react";
import { Keyboard, X } from "lucide-react";

const ANYOS_SHORTCUTS: [string, string][] = [
  ["Ctrl + K", "Open the command palette"],
  ["F1 or Ctrl + ?", "Show this shortcut sheet"],
  ["Esc", "Close a dialog, palette or overlay"],
  ["Ctrl + Alt + Shift + F", "Toggle fullscreen in a desktop"],
  ["Ctrl + Alt + Shift + Q", "Leave the Linux desktop"],
  ["Ctrl + F", "Search terminal scrollback (terminal open)"],
  ["F3 / Shift + F3", "Next / previous search match"],
  ["Ctrl + Shift + C / V", "Copy selection / paste in the terminal"],
  ["Ctrl + + / - / 0", "Zoom terminal text in, out, reset"],
  ["Ctrl + Shift + T", "New terminal tab"],
  ["Ctrl + Shift + W", "Close the current terminal tab"],
];

const LINUX_SHORTCUTS: [string, string][] = [
  ["Super (Windows key)", "Open the Applications menu"],
  ["Alt + F2", "Run a program by name"],
  ["Alt + Tab", "Switch between open windows"],
  ["Alt + F4", "Close the focused window"],
  ["Ctrl + Alt + T", "Open a terminal in Workbench"],
  ["Ctrl + Shift + T", "New tab in the Xfce terminal"],
  ["Ctrl + Alt + L", "Lock the Linux desktop"],
  ["Ctrl + Alt + Del", "Log out / restart dialog"],
];

/**
 * Keyboard shortcut cheat sheet for both AnyOS and the Linux desktop inside
 * it. Opened with F1 or Ctrl+? from any app screen, or from the palette.
 */
export function ShortcutsModal({ open, onClose }: { open: boolean; onClose: () => void }) {
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [open, onClose]);

  if (!open) return null;
  return (
    <div
      className="overlay"
      style={{ zIndex: 660 }}
      onMouseDown={(e) => e.target === e.currentTarget && onClose()}
    >
      <div
        className="modal fade-in"
        role="dialog"
        aria-modal="true"
        aria-label="Keyboard shortcuts"
        style={{ maxWidth: 720 }}
      >
        <div className="modal-head">
          <div style={{ display: "flex", alignItems: "flex-start", justifyContent: "space-between", gap: 12 }}>
            <div>
              <div className="modal-title">
                <Keyboard size={17} style={{ verticalAlign: -2, marginRight: 7 }} />
                Keyboard shortcuts
              </div>
              <div className="modal-sub">
                AnyOS on Windows and the Linux desktop inside a machine. In a browser or terminal,
                use Ctrl+Shift+C / V for copy and paste.
              </div>
            </div>
            <button className="btn sm ghost" onClick={onClose} aria-label="Close shortcuts">
              <X size={14} />
            </button>
          </div>
        </div>
        <div className="modal-body">
          <div className="shortcut-grid">
            <section aria-label="AnyOS shortcuts">
              <div className="coach-kicker">AnyOS</div>
              {ANYOS_SHORTCUTS.map(([keys, what]) => (
                <div className="shortcut-row" key={keys}>
                  <kbd>{keys}</kbd>
                  <span>{what}</span>
                </div>
              ))}
            </section>
            <section aria-label="Linux desktop shortcuts">
              <div className="coach-kicker">Linux desktop in Workbench</div>
              {LINUX_SHORTCUTS.map(([keys, what]) => (
                <div className="shortcut-row" key={keys}>
                  <kbd>{keys}</kbd>
                  <span>{what}</span>
                </div>
              ))}
            </section>
          </div>
          <div className="settings-note" style={{ paddingBottom: 0, marginTop: 12 }}>
            Tip: right-click a terminal selection to copy, or use the terminal toolbar for search,
            copy-all, paste, zoom and saved snippets.
          </div>
        </div>
        <div className="modal-foot">
          <button className="btn primary" onClick={onClose}>
            Got it
          </button>
        </div>
      </div>
    </div>
  );
}
