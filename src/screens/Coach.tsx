import { useEffect, useMemo, useRef, useState } from "react";
import {
  BookOpen,
  Check,
  Copy,
  LifeBuoy,
  Search,
  ShieldAlert,
  Sparkles,
  TerminalSquare,
} from "lucide-react";
import {
  coachSearch,
  COACH_QUICK_PROMPTS,
  COACH_TOPICS,
  type CoachTopic,
} from "../lib/coach";
import { navigate } from "../lib/router";
import { useStore } from "../lib/store";
import { api } from "../lib/api";
import { HelpButton } from "../components/HelpButton";

function matchesQuery(topic: CoachTopic, query: string): number {
  const q = query.trim().toLowerCase();
  if (!q) return 0;
  let score = topic.title.toLowerCase().includes(q) ? 2 : 0;
  if (topic.keywords.some((k) => k.toLowerCase().includes(q))) score += 1;
  return score;
}

/**
 * Linux Coach: offline, plain-language explanations for common Linux errors
 * and everyday questions. The whole knowledge base ships in the app; pasting
 * an error never leaves this computer.
 */
export function Coach() {
  const toast = useStore((s) => s.toast);
  const coachDraft = useStore((s) => s.coachDraft);
  const setCoachDraft = useStore((s) => s.setCoachDraft);
  const [query, setQuery] = useState("");
  const [submitted, setSubmitted] = useState("");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [browse, setBrowse] = useState("");
  const [copied, setCopied] = useState<string | null>(null);
  const inputRef = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  // A command or error sent here from the terminal or a toast is explained
  // immediately, with the text left editable in the box.
  useEffect(() => {
    if (!coachDraft) return;
    setQuery(coachDraft);
    setSelectedId(null);
    setSubmitted(coachDraft);
    setCoachDraft(null);
    window.setTimeout(() => inputRef.current?.focus(), 0);
  }, [coachDraft, setCoachDraft]);

  const results = useMemo(() => coachSearch(submitted), [submitted]);
  const selectedTopic = selectedId
    ? COACH_TOPICS.find((t) => t.id === selectedId) ?? null
    : null;
  const primary = selectedTopic ?? results[0]?.topic ?? null;
  const alternatives = results.slice(selectedTopic ? 0 : 1).map((r) => r.topic);

  const explain = (text?: string) => {
    const value = (text ?? query).trim();
    setQuery(value);
    setSelectedId(null);
    setSubmitted(value);
  };

  const pickTopic = (topic: CoachTopic) => {
    setSelectedId(topic.id);
    setSubmitted("");
  };

  const copy = async (cmd: string) => {
    try {
      await api.clipboardWriteText(cmd);
      setCopied(cmd);
      toast("Command copied", "success");
      window.setTimeout(() => setCopied((c) => (c === cmd ? null : c)), 1600);
    } catch (e) {
      toast(String(e), "error");
    }
  };

  const browseLower = browse.trim().toLowerCase();
  const errorTopics = COACH_TOPICS.filter(
    (t) =>
      t.group === "errors" &&
      (!browseLower || t.title.toLowerCase().includes(browseLower)),
  );
  const howtoTopics = COACH_TOPICS.filter(
    (t) =>
      t.group === "howto" &&
      (!browseLower || t.title.toLowerCase().includes(browseLower)),
  );

  return (
    <div className="page fade-in coach-page">
      <div className="page-head">
        <div>
          <div className="page-title">Linux Coach</div>
          <div className="page-sub">
            Paste an error or ask a question and get a plain-language explanation with safe next
            steps. Works completely offline - nothing you type leaves this computer.
          </div>
        </div>
        <HelpButton topic="commands" />
      </div>

      <div className="coach-layout">
        <div>
          <div className="coach-ask">
            <label htmlFor="coach-input" style={{ fontSize: 13, fontWeight: 600 }}>
              What happened, or what do you want to do?
            </label>
            <textarea
              id="coach-input"
              ref={inputRef}
              aria-label="Describe your problem or paste an error"
              placeholder={'Example: E: Unable to locate package code   or   Permission denied when running ./build.sh'}
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
                  e.preventDefault();
                  explain();
                }
              }}
            />
            <div className="coach-ask-row">
              <button
                type="button"
                className="btn primary"
                onClick={() => explain()}
                disabled={!query.trim()}
              >
                <Search size={14} /> Explain
              </button>
              <button
                type="button"
                className="btn ghost"
                onClick={() => {
                  setQuery("");
                  setSubmitted("");
                  setSelectedId(null);
                }}
              >
                Clear
              </button>
              <span style={{ fontSize: 11.5, color: "var(--text-3)" }}>
                Ctrl+Enter explains · pasted text is matched locally
              </span>
            </div>
            <div className="coach-chips" aria-label="Common problems">
              {COACH_QUICK_PROMPTS.slice(0, 8).map((prompt) => (
                <button
                  key={prompt}
                  type="button"
                  className="coach-chip"
                  onClick={() => explain(prompt)}
                >
                  {prompt.length > 42 ? `${prompt.slice(0, 40)}…` : prompt}
                </button>
              ))}
            </div>
          </div>

          {primary && (
            <article className="coach-result primary" aria-live="polite">
              <div className="coach-kicker">
                {selectedTopic
                  ? selectedTopic.group === "errors"
                    ? "Common error"
                    : "How-to"
                  : results[0]?.score >= 10
                    ? "Best match"
                    : "Likely match"}
              </div>
              <h3>{primary.title}</h3>
              <p>{primary.meaning}</p>

              {primary.steps.length > 0 && (
                <>
                  <div style={{ fontSize: 12.5, fontWeight: 600, margin: "4px 0 6px" }}>
                    Try this
                  </div>
                  <ol className="coach-steps">
                    {primary.steps.map((step) => (
                      <li key={step}>{step}</li>
                    ))}
                  </ol>
                </>
              )}

              {primary.commands && primary.commands.length > 0 && (
                <>
                  <div style={{ fontSize: 12.5, fontWeight: 600, margin: "10px 0 6px" }}>
                    Commands
                  </div>
                  {primary.commands.map((c) => (
                    <div className="coach-cmd" key={c.cmd}>
                      <code>
                        {c.cmd}
                        {c.note && <span className="coach-cmd-note">{c.note}</span>}
                      </code>
                      <button
                        type="button"
                        className="btn sm ghost"
                        onClick={() => void copy(c.cmd)}
                        aria-label={`Copy command ${c.cmd}`}
                        title="Copy command"
                      >
                        {copied === c.cmd ? <Check size={13} /> : <Copy size={13} />}
                        {copied === c.cmd ? "Copied" : "Copy"}
                      </button>
                    </div>
                  ))}
                </>
              )}

              {primary.warning && (
                <div className="apps-note" style={{ marginTop: 10 }}>
                  <ShieldAlert size={16} />
                  <div>
                    <b>Be careful</b>
                    <span>{primary.warning}</span>
                  </div>
                </div>
              )}

              <div className="coach-result-foot">
                <button
                  type="button"
                  className="btn sm"
                  onClick={() => navigate({ name: "learn" })}
                >
                  <BookOpen size={13} /> Open Learn
                  {primary.learn ? ` · ${primary.learn}` : ""}
                </button>
                <button
                  type="button"
                  className="btn sm ghost"
                  onClick={() => {
                    setQuery("");
                    setSubmitted("");
                    setSelectedId(null);
                    inputRef.current?.focus();
                  }}
                >
                  <Sparkles size={13} /> Start over
                </button>
              </div>
            </article>
          )}

          {submitted.trim() && results.length === 0 && (
            <article className="coach-result" aria-live="polite">
              <div className="coach-kicker">No exact match</div>
              <h3>I do not recognise that message yet</h3>
              <p>
                That is okay. Try pasting only the most important line of the error (the line
                with <code>error:</code>, <code>E:</code> or <code>Permission</code> in it), or
                describe what you were trying to do in a few words.
              </p>
              <ol className="coach-steps">
                <li>Read the line right after the command you ran — that is usually the real error.</li>
                <li>Search the topic list on the right for the closest match.</li>
                <li>
                  Open <b>Learn</b> for guided lessons, or ask again with the exact error text.
                </li>
              </ol>
              <div className="coach-result-foot">
                <button
                  type="button"
                  className="btn sm"
                  onClick={() => navigate({ name: "learn" })}
                >
                  <BookOpen size={13} /> Open Learn
                </button>
              </div>
            </article>
          )}

          {!primary && alternatives.length > 0 && (
            <div className="coach-result">
              <div className="coach-kicker">Other possible matches</div>
              <ol className="coach-steps">
                {alternatives.map((t) => (
                  <li key={t.id}>
                    <button
                      type="button"
                      className="link-btn"
                      onClick={() => setSelectedId(t.id)}
                    >
                      {t.title}
                    </button>
                  </li>
                ))}
              </ol>
            </div>
          )}

          {primary && alternatives.length > 0 && (
            <div className="coach-result">
              <div className="coach-kicker">Also possibly related</div>
              <div className="coach-chips">
                {alternatives.map((t) => (
                  <button
                    key={t.id}
                    type="button"
                    className="coach-chip"
                    onClick={() => setSelectedId(t.id)}
                  >
                    {t.title}
                  </button>
                ))}
              </div>
            </div>
          )}

          {!submitted.trim() && !selectedTopic && (
            <div className="apps-note" style={{ marginTop: 14 }}>
              <LifeBuoy size={16} />
              <div>
                <b>Tip: explain the exact line, not the whole screen.</b>
                <span>
                  The Coach looks for familiar messages such as “Permission denied”, “command not
                  found”, “No space left on device” or “Connection refused”. It also answers
                  everyday questions like “How do I share files with Windows?”.
                </span>
              </div>
            </div>
          )}
        </div>

        <aside className="coach-side" aria-label="Browse help topics">
          <div className="card" style={{ padding: 14 }}>
            <h4 style={{ display: "flex", alignItems: "center", gap: 7 }}>
              <TerminalSquare size={14} /> Browse topics
            </h4>
            <div className="input-wrap" style={{ marginBottom: 10 }}>
              <Search size={14} aria-hidden="true" />
              <input
                className="input"
                type="search"
                aria-label="Filter help topics"
                placeholder="Filter topics…"
                value={browse}
                onChange={(e) => setBrowse(e.target.value)}
              />
            </div>
            {errorTopics.length > 0 && (
              <>
                <div className="coach-kicker" style={{ marginTop: 4 }}>
                  Error messages
                </div>
                <div className="coach-topic-list">
                  {errorTopics.map((t) => (
                    <button
                      key={t.id}
                      type="button"
                      className={`coach-topic-btn ${primary?.id === t.id ? "active" : ""}`}
                      onClick={() => pickTopic(t)}
                    >
                      {t.title}
                    </button>
                  ))}
                </div>
              </>
            )}
            {howtoTopics.length > 0 && (
              <>
                <div className="coach-kicker" style={{ marginTop: 12 }}>
                  How-to questions
                </div>
                <div className="coach-topic-list">
                  {howtoTopics.map((t) => (
                    <button
                      key={t.id}
                      type="button"
                      className={`coach-topic-btn ${primary?.id === t.id ? "active" : ""}`}
                      onClick={() => pickTopic(t)}
                    >
                      {t.title}
                    </button>
                  ))}
                </div>
              </>
            )}
            {errorTopics.length === 0 && howtoTopics.length === 0 && (
              <div style={{ fontSize: 12.5, color: "var(--text-3)" }}>
                No topics match that filter.
              </div>
            )}
          </div>
          <div className="apps-foot-note" style={{ marginTop: 12, padding: "0 4px" }}>
            The Coach never sends your text anywhere. For a guided path through Linux basics,
            open Learn in the sidebar.
          </div>
        </aside>
      </div>
    </div>
  );
}
