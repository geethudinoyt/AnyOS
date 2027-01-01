import { useEffect, useRef } from "react";

/**
 * Close a dialog or overlay with Escape while it is open. Listens in the
 * capture phase so dialogs work no matter which control currently has focus,
 * and keeps the latest handler without re-subscribing on every render.
 */
export function useEscapeKey(handler: () => void, enabled = true): void {
  const latest = useRef(handler);
  latest.current = handler;

  useEffect(() => {
    if (!enabled) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      e.preventDefault();
      // Keep the key from also reaching screen-level handlers (for example
      // the desktop viewer behind a dialog).
      e.stopPropagation();
      latest.current();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [enabled]);
}
