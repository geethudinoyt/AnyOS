import { useMemo, useState } from "react";
import { BookOpen, Search, X } from "lucide-react";
import { GLOSSARY_BY_ID, GLOSSARY_TERMS, searchGlossary } from "../data/glossary";
import { useEscapeKey } from "../lib/useEscape";

/**
 * Plain-language "What does this mean?" panel for technical terms, with a
 * "Why this matters" sentence for each one.
 */
export function GlossaryModal({
  initialTerm,
  onClose,
}: {
  initialTerm?: string | null;
  onClose: () => void;
}) {
  const initial =
    initialTerm && GLOSSARY_BY_ID[initialTerm] ? initialTerm : GLOSSARY_TERMS[0].id;
  const [selectedId, setSelectedId] = useState(initial);
  const [q, setQ] = useState("");
  useEscapeKey(onClose, true);
  const results = useMemo(() => searchGlossary(q), [q]);
  const selected = GLOSSARY_BY_ID[selectedId] ?? results[0] ?? GLOSSARY_TERMS[0];
  const visible = results.some((t) => t.id === selected.id) ? results : [selected, ...results];

  return (
    <div
      className="overlay"
      style={{ zIndex: 645 }}
      onMouseDown={(e) => e.target === e.currentTarget && onClose()}
    >
      <div
        className="modal fade-in"
        role="dialog"
        aria-modal="true"
        aria-labelledby="glossary-title"
        style={{ maxWidth: 720 }}
      >
        <div className="modal-head">
          <div style={{ display: "flex", alignItems: "flex-start", justifyContent: "space-between", gap: 12 }}>
            <div>
              <div className="modal-title" id="glossary-title">
                <BookOpen size={17} style={{ verticalAlign: -2, marginRight: 7 }} />
                What does this mean?
              </div>
              <div className="modal-sub">
                Technical terms in plain words, plus why they matter for your machines.
              </div>
            </div>
            <button className="btn sm ghost" onClick={onClose} aria-label="Close what does this mean">
              <X size={14} />
            </button>
          </div>
          <div className="help-center-search">
            <Search size={15} aria-hidden="true" />
            <input
              className="input"
              type="search"
              autoFocus={!initialTerm}
              aria-label="Search glossary terms"
              placeholder="Search terms: memory, vCPU, snapshot, WHPX, Flatpak..."
              value={q}
              onChange={(e) => setQ(e.target.value)}
            />
          </div>
        </div>

        <div className="modal-body help-center-body">
          <div className="help-center-list" aria-label="Glossary terms">
            {visible.length === 0 && (
              <div className="apps-empty" style={{ padding: "18px 0" }}>
                No term matches “{q.trim()}”.
              </div>
            )}
            {visible.map((t) => (
              <button
                key={t.id}
                type="button"
                className={`help-article-btn ${selected.id === t.id ? "active" : ""}`}
                aria-current={selected.id === t.id ? "true" : undefined}
                onClick={() => setSelectedId(t.id)}
              >
                <b>{t.term}</b>
                <span>{t.plain.slice(0, 72)}…</span>
              </button>
            ))}
          </div>
          <article className="help-article glossary-detail" aria-live="polite">
            <div className="hc-kicker">In plain words</div>
            <h3>{selected.term}</h3>
            <p>{selected.plain}</p>
            <div className="glossary-why">
              <b>Why this matters</b>
              <span>{selected.why}</span>
            </div>
          </article>
        </div>

        <div className="modal-foot">
          <span className="alt-foot-note">
            {GLOSSARY_TERMS.length} terms · also open this from any ? button or the command palette.
          </span>
          <button className="btn primary" onClick={onClose}>
            Close
          </button>
        </div>
      </div>
    </div>
  );
}
