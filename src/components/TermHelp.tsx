/**
 * Small "?" button next to a technical label. Opens the plain-language
 * "What does this mean?" panel for that term.
 */
export function TermHelp({ id, label }: { id: string; label: string }) {
  return (
    <button
      type="button"
      className="term-help"
      aria-label={`What does ${label} mean?`}
      title={`What does ${label} mean?`}
      onClick={(e) => {
        e.preventDefault();
        e.stopPropagation();
        window.dispatchEvent(
          new CustomEvent("anyos:what-does-this-mean", { detail: { id } }),
        );
      }}
    >
      ?
    </button>
  );
}
