import { useEffect } from "react";
import { currentMonitor, getCurrentWindow, LogicalPosition, LogicalSize } from "@tauri-apps/api/window";

const KEY = "anyos.window.bounds";

interface SavedBounds {
  w?: number;
  h?: number;
  x?: number;
  y?: number;
}

/**
 * Remember the AnyOS window's size and position between launches (item 51).
 * Bounds are stored in logical pixels in localStorage and clamped to the
 * current monitor so a window saved on a second screen never reopens
 * off-screen. Resizing and moving are debounced so dragging stays smooth.
 */
export function useWindowBounds(): void {
  useEffect(() => {
    let win: ReturnType<typeof getCurrentWindow>;
    try {
      win = getCurrentWindow();
    } catch {
      return;
    }
    let disposed = false;
    let restoreDone = false;
    let saveTimer: number | undefined;
    let unlisten: Array<() => void> = [];

    const clampToMonitor = async (w: number, h: number, x: number | null, y: number | null) => {
      let nx = x;
      let ny = y;
      try {
        const monitor = await currentMonitor();
        if (monitor) {
          const scale = monitor.scaleFactor || 1;
          const mx = monitor.position.x / scale;
          const my = monitor.position.y / scale;
          const mw = monitor.size.width / scale;
          const mh = monitor.size.height / scale;
          if (nx !== null) nx = Math.max(mx - w + 200, Math.min(mx + mw - 200, nx));
          if (ny !== null) ny = Math.max(my, Math.min(my + mh - 120, ny));
        }
      } catch {
        /* no monitor information: keep the saved position */
      }
      return { nx, ny };
    };

    const restore = async () => {
      try {
        const raw = localStorage.getItem(KEY);
        if (!raw) return;
        const saved = JSON.parse(raw) as SavedBounds;
        const w = Math.round(Number(saved.w));
        const h = Math.round(Number(saved.h));
        if (!Number.isFinite(w) || !Number.isFinite(h) || w < 900 || h < 560) return;
        const x = Number.isFinite(Number(saved.x)) ? Math.round(Number(saved.x)) : null;
        const y = Number.isFinite(Number(saved.y)) ? Math.round(Number(saved.y)) : null;
        const clamped = await clampToMonitor(w, h, x, y);
        if (disposed) return;
        await win.setSize(new LogicalSize(w, h));
        if (clamped.nx !== null && clamped.ny !== null) {
          await win.setPosition(new LogicalPosition(clamped.nx, clamped.ny));
        }
      } catch {
        /* first run, or window APIs unavailable */
      }
    };

    const save = async () => {
      if (disposed || !restoreDone) return;
      window.clearTimeout(saveTimer);
      saveTimer = window.setTimeout(async () => {
        try {
          const [size, pos, scale] = await Promise.all([
            win.innerSize(),
            win.outerPosition(),
            win.scaleFactor(),
          ]);
          const s = scale || 1;
          const bounds: SavedBounds = {
            w: Math.round(size.width / s),
            h: Math.round(size.height / s),
            x: Math.round(pos.x / s),
            y: Math.round(pos.y / s),
          };
          localStorage.setItem(KEY, JSON.stringify(bounds));
        } catch {
          /* ignore transient window states while minimising or closing */
        }
      }, 600);
    };

    void (async () => {
      await restore();
      restoreDone = true;
      if (disposed) return;
      try {
        unlisten.push(await win.onResized(() => void save()));
        unlisten.push(await win.onMoved(() => void save()));
      } catch {
        /* ignore */
      }
    })();

    return () => {
      disposed = true;
      window.clearTimeout(saveTimer);
      unlisten.forEach((off) => {
        try {
          off();
        } catch {
          /* ignore */
        }
      });
      unlisten = [];
    };
  }, []);
}
