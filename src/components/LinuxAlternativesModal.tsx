import { useMemo, useState } from "react";
import { ExternalLink, Replace, Search, X } from "lucide-react";
import { searchAlternatives, WINDOWS_ALTERNATIVES } from "../data/alternatives";
import { useEscapeKey } from "../lib/useEscape";

/**
 * "Find a Linux alternative": type the Windows app you are used to and see
 * the practical Linux options, where to get them, and what stays on Windows.
 */
export function LinuxAlternativesModal({
  onClose,
  onShowInApps,
}: {
  onClose: () => void;
  onShowInApps: (query: string) => void;
}) {
  const [q, setQ] = useState("");
  useEscapeKey(onClose, true);
  const results = useMemo(() => searchAlternatives(q), [q]);
  const suggestions = ["Office", "Photoshop", "Chrome", "Outlook", "Docker", "Steam"];

  return (
    <div
      className="overlay"
      style={{ zIndex: 640 }}
      onMouseDown={(e) => e.target === e.currentTarget && onClose()}
    >
      <div
        className="modal fade-in"
        role="dialog"
        aria-modal="true"
        aria-labelledby="alt-title"
        style={{ maxWidth: 720 }}
      >
        <div className="modal-head">
          <div style={{ display: "flex", alignItems: "flex-start", justifyContent: "space-between", gap: 12 }}>
            <div>
              <div className="modal-title" id="alt-title">
                <Replace size={17} style={{ verticalAlign: -2, marginRight: 7 }} />
                Find a Linux alternative
              </div>
              <div className="modal-sub">
                Type a Windows app you use. AnyOS suggests the closest native app, Flatpak app,
                Workbench Pack or web option — all offline data.
              </div>
            </div>
            <button className="btn sm ghost" onClick={onClose} aria-label="Close Linux alternatives">
              <X size={14} />
            </button>
          </div>
          <div className="alt-search">
            <Search size={15} aria-hidden="true" />
            <input
              className="input"
              type="search"
              autoFocus
              aria-label="Search for a Windows app"
              placeholder="Photoshop, Office, Notepad++, Docker, Task Manager..."
              value={q}
              onChange={(e) => setQ(e.target.value)}
            />
          </div>
          <div className="alt-chips" aria-label="Common searches">
            {suggestions.map((s) => (
              <button key={s} type="button" className="coach-chip" onClick={() => setQ(s)}>
                {s}
              </button>
            ))}
          </div>
        </div>

        <div className="modal-body">
          {results.length === 0 ? (
            <div className="apps-empty" style={{ padding: "20px 0" }}>
              No exact match for “{q.trim()}”.
              <p style={{ maxWidth: 430, marginTop: 6, color: "var(--text-2)", fontSize: 12.5 }}>
                Try a category such as Office, Photoshop, browser, email or Docker. You can also
                search the {WINDOWS_ALTERNATIVES.length} guides below or set up Flatpak + Flathub
                on the Apps page to browse thousands more.
              </p>
            </div>
          ) : (
            <div className="alt-list">
              {results.map((item) => (
                <div className="alt-card" key={item.id}>
                  <div className="alt-card-head">
                    <div>
                      <b>{item.name}</b>
                      <span>{item.replaces}</span>
                    </div>
                  </div>
                  <div className="alt-options">
                    {item.options.map((opt) => (
                      <div className="alt-option" key={`${item.id}-${opt.name}`}>
                        <span className={`badge alt-kind k-${opt.kind.split(" ")[0].toLowerCase()}`}>
                          {opt.kind}
                        </span>
                        <div>
                          <b>{opt.name}</b>
                          <span>{opt.detail}</span>
                        </div>
                        {opt.appName && (
                          <button
                            type="button"
                            className="btn sm ghost"
                            title={`Show ${opt.appName} in Apps`}
                            onClick={() => {
                              onShowInApps(opt.appName!);
                              onClose();
                            }}
                          >
                            Show in Apps <ExternalLink size={11} />
                          </button>
                        )}
                      </div>
                    ))}
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
        <div className="modal-foot">
          <span className="alt-foot-note">
            Flatpak apps need the one-click "Set up Flatpak + Flathub" button on the Apps page.
          </span>
          <button className="btn" onClick={onClose}>
            Done
          </button>
        </div>
      </div>
    </div>
  );
}
