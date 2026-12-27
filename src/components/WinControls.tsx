import { getCurrentWindow } from "@tauri-apps/api/window";
import { Minus, Square, X } from "lucide-react";

const win = getCurrentWindow();

/**
 * Minimise / maximise / close for a frameless window. Shared by the title bar
 * and the display screen, because the display screen covers the title bar and
 * would otherwise leave the user with no way to close the app.
 */
export function WinControls() {
  return (
    <div className="win-controls">
      <button className="win-btn" title="Minimize" aria-label="Minimize" onClick={() => win.minimize()}>
        <Minus size={15} />
      </button>
      <button className="win-btn" title="Maximize" aria-label="Maximize or restore" onClick={() => win.toggleMaximize()}>
        <Square size={11} />
      </button>
      <button className="win-btn close" title="Close" aria-label="Close AnyOS" onClick={() => win.close()}>
        <X size={15} />
      </button>
    </div>
  );
}
