import { useEffect, useRef } from "react";

// Open dialogs stack their Escape handlers here. Only the most recently
// opened dialog reacts to Escape, so a glossary or confirmation opened on top
// of another dialog closes first instead of closing both (or the wrong one).
const stack: symbol[] = [];

/**
 * Close a dialog or overlay with Escape while it is open. Listens in the
 * capture phase so dialogs work no matter which control currently has focus,
 * and keeps the latest handler without re-subscribing on every render.
 */
export function useEscapeKey(handler: () => void, enabled = true): void {
  const latest = useRef(handler);
  latest.current = handler;
  const idRef = useRef<symbol | null>(null);
  if (idRef.current === null) idRef.current = Symbol("escape-dialog");

  useEffect(() => {
    if (!enabled) return;
    const id = idRef.current as symbol;
    stack.push(id);
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      if (stack[stack.length - 1] !== id) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      // Pop before running the handler so the dialog that closes cannot be
      // handled twice by a lingering listener.
      const index = stack.lastIndexOf(id);
      if (index >= 0) stack.splice(index, 1);
      latest.current();
    };
    window.addEventListener("keydown", onKey, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      const index = stack.lastIndexOf(id);
      if (index >= 0) stack.splice(index, 1);
    };
  }, [enabled]);
}
