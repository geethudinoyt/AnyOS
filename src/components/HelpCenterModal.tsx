import { useMemo, useState } from "react";
import { BookOpen, Search, X } from "lucide-react";
import { HELP_ARTICLES, searchHelp, type HelpArticle } from "../data/help-center";
import { useEscapeKey } from "../lib/useEscape";

/**
 * Offline Help Center: searchable guides bundled with the app. No network
 * request is ever made.
 */
export function HelpCenterModal({ onClose }: { onClose: () => void }) {
  const [q, setQ] = useState("");
  const [selectedId, setSelectedId] = useState<string>(HELP_ARTICLES[0].id);
  useEscapeKey(onClose, true);
  const results = useMemo(() => searchHelp(q), [q]);
  const selected: HelpArticle =
    results.find((a) => a.id === selectedId) ?? results[0] ?? HELP_ARTICLES[0];

  // Group filtered results by category, preserving article order.
  const groups = useMemo(() => {
    const out: { category: string; items: HelpArticle[] }[] = [];
    for (const article of results) {
      const group = out.find((g) => g.category === article.category);
      if (group) group.items.push(article);
      else out.push({ category: article.category, items: [article] });
    }
    return out;
  }, [results]);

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
        aria-labelledby="help-center-title"
        style={{ maxWidth: 800 }}
      >
        <div className="modal-head">
          <div style={{ display: "flex", alignItems: "flex-start", justifyContent: "space-between", gap: 12 }}>
            <div>
              <div className="modal-title" id="help-center-title">
                <BookOpen size={17} style={{ verticalAlign: -2, marginRight: 7 }} />
                Help Center
              </div>
              <div className="modal-sub">
                Local guides for every part of AnyOS. Works completely offline; nothing you type
                leaves this computer.
              </div>
            </div>
            <button className="btn sm ghost" onClick={onClose} aria-label="Close Help Center">
              <X size={14} />
            </button>
          </div>
          <div className="help-center-search">
            <Search size={15} aria-hidden="true" />
            <input
              className="input"
              type="search"
              autoFocus
              aria-label="Search Help Center"
              placeholder="Search help: ports, shared folder, backups, Flatpak, GPU..."
              value={q}
              onChange={(e) => setQ(e.target.value)}
            />
          </div>
        </div>

        <div className="modal-body help-center-body">
          <div className="help-center-list" aria-label="Help articles">
            {results.length === 0 && (
              <div className="apps-empty" style={{ padding: "18px 0" }}>
                No guide matches “{q.trim()}”.
              </div>
            )}
            {groups.map((g) => (
              <div key={g.category}>
                <div className="help-center-cat">{g.category}</div>
                {g.items.map((article) => (
                  <button
                    key={article.id}
                    type="button"
                    className={`help-article-btn ${selected.id === article.id ? "active" : ""}`}
                    aria-current={selected.id === article.id ? "true" : undefined}
                    onClick={() => setSelectedId(article.id)}
                  >
                    <b>{article.title}</b>
                    <span>{article.summary}</span>
                  </button>
                ))}
              </div>
            ))}
          </div>

          <article className="help-article" aria-live="polite">
            <div className="hc-kicker">{selected.category}</div>
            <h3>{selected.title}</h3>
            <p>{selected.intro}</p>
            <ul>
              {selected.points.map((point) => (
                <li key={point}>{renderInlineCode(point)}</li>
              ))}
            </ul>
          </article>
        </div>

        <div className="modal-foot">
          <span className="alt-foot-note">
            {HELP_ARTICLES.length} offline guides · use the Help button on a screen for its matching
            Learn section.
          </span>
          <button className="btn primary" onClick={onClose}>
            Close
          </button>
        </div>
      </div>
    </div>
  );
}

/** Render `backticked` pieces as inline code without pulling in a Markdown parser. */
function renderInlineCode(text: string) {
  const parts = text.split(/(`[^`]+`)/g);
  return parts.map((part, index) => {
    if (part.startsWith("`") && part.endsWith("`") && part.length > 2) {
      return <code key={index}>{part.slice(1, -1)}</code>;
    }
    return part;
  });
}
