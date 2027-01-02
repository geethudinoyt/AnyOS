import { useState } from "react";
import {
  CheckCircle2,
  Loader2,
  Play,
  ShieldCheck,
  Sparkles,
  Wand2,
  X,
  XCircle,
} from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import { useEscapeKey } from "../lib/useEscape";
import type { ActionPlan, PlanResult } from "../types";

const EXAMPLES = [
  "Set up a Python web-server machine",
  "Make a 4 GB Linux Mint machine",
  "Install Git and Meld on My Linux PC",
  "Apply the Developer role to My Linux PC",
  "Take a restore point of My Linux PC",
  "Back up my projects now",
];

/**
 * Offline natural-language action planner (item 143): turns a plain-English
 * request into a visible plan, and runs only the fixed validated steps after
 * the person confirms. No AI service or network is used.
 */
export function PlannerModal({ onClose }: { onClose: () => void }) {
  const toast = useStore((s) => s.toast);
  const refreshVms = useStore((s) => s.refreshVms);
  const refreshCatalog = useStore((s) => s.refreshCatalog);
  const [text, setText] = useState("");
  const [plan, setPlan] = useState<ActionPlan | null>(null);
  const [result, setResult] = useState<PlanResult | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  useEscapeKey(() => !busy && onClose(), !busy);

  const propose = async (override?: string) => {
    const value = (override ?? text).trim();
    if (!value || busy) return;
    setText(value);
    setBusy("plan");
    setPlan(null);
    setResult(null);
    try {
      const p = await api.planRequest(value);
      setPlan(p);
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const run = async () => {
    if (!plan || !plan.executable || busy) return;
    setBusy("run");
    setResult(null);
    try {
      const res = await api.executeActionPlan(plan);
      setResult(res);
      toast(
        res.machine_name ? `Plan finished - ${res.machine_name}` : "Plan finished",
        "success",
      );
      await refreshVms();
      await refreshCatalog();
    } catch (e) {
      const message = String(e);
      setResult({ ok: false, messages: [message], machine_id: null, machine_name: null });
      toast(message, "error");
      await refreshVms();
    } finally {
      setBusy(null);
    }
  };

  return (
    <div
      className="overlay"
      onMouseDown={(e) => e.target === e.currentTarget && !busy && onClose()}
    >
      <div
        className="modal fade-in"
        role="dialog"
        aria-modal="true"
        aria-label="Action planner"
        style={{ maxWidth: 700 }}
      >
        <div className="modal-head">
          <div
            style={{
              display: "flex",
              alignItems: "flex-start",
              justifyContent: "space-between",
              gap: 12,
            }}
          >
            <div>
              <div className="modal-title">
                <Wand2 size={17} style={{ verticalAlign: -2, marginRight: 6 }} />
                Plan it in words
              </div>
              <div className="modal-sub">
                Describe what you want in plain English. AnyOS proposes a short list of concrete
                steps first; nothing runs until you press <b>Run plan</b>.
              </div>
            </div>
            <button
              className="btn sm ghost"
              onClick={onClose}
              aria-label="Close action planner"
              disabled={!!busy}
            >
              <X size={14} />
            </button>
          </div>
        </div>
        <div className="modal-body">
          <div className="field">
            <label htmlFor="planner-request">What do you want to do?</label>
            <textarea
              id="planner-request"
              className="input"
              rows={3}
              value={text}
              placeholder="e.g. Set up a Python web-server machine"
              onChange={(e) => setText(e.target.value)}
              disabled={!!busy}
              onKeyDown={(e) => {
                if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
                  e.preventDefault();
                  void propose();
                }
              }}
            />
            <div style={{ display: "flex", gap: 8, marginTop: 8, flexWrap: "wrap" }}>
              <button
                className="btn primary"
                onClick={() => void propose()}
                disabled={!!busy || !text.trim()}
              >
                {busy === "plan" ? (
                  <Loader2 size={13} className="spin" />
                ) : (
                  <Sparkles size={13} />
                )}
                Propose steps
              </button>
              <span style={{ fontSize: 11.5, color: "var(--text-3)", alignSelf: "center" }}>
                Offline and deterministic - no AI service or network.
              </span>
            </div>
          </div>

          <div style={{ display: "flex", gap: 6, flexWrap: "wrap", marginTop: 10 }}>
            {EXAMPLES.map((ex) => (
              <button
                key={ex}
                type="button"
                className="btn sm"
                onClick={() => void propose(ex)}
                disabled={!!busy}
                style={{ fontSize: 11.5 }}
              >
                {ex}
              </button>
            ))}
          </div>

          {plan && (
            <div
              className="card"
              style={{ padding: 14, marginTop: 16, background: "var(--surface)" }}
              data-plan-result
            >
              <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                <ShieldCheck size={14} />
                <span style={{ fontSize: 11.5, color: "var(--text-3)" }}>{plan.privacy_note}</span>
              </div>
              <div style={{ fontWeight: 600, marginTop: 8 }}>{plan.summary}</div>

              {plan.steps.length > 0 && (
                <ol style={{ margin: "10px 0 0", paddingLeft: 20, display: "grid", gap: 8 }}>
                  {plan.steps.map((s, i) => (
                    <li key={`${s.kind}-${i}`} data-plan-step={s.kind}>
                      <b>{s.label}</b>
                      <div style={{ fontSize: 12, color: "var(--text-2)" }}>{s.detail}</div>
                    </li>
                  ))}
                </ol>
              )}

              {plan.warnings.length > 0 && (
                <div
                  role="alert"
                  style={{
                    marginTop: 10,
                    padding: "8px 10px",
                    borderRadius: 8,
                    border: "1px solid var(--amber)",
                    color: "var(--amber)",
                    fontSize: 12,
                  }}
                >
                  {plan.warnings.map((w, i) => (
                    <div key={i}>{w}</div>
                  ))}
                </div>
              )}
            </div>
          )}

          {result && (
            <div
              style={{
                marginTop: 12,
                padding: "10px 12px",
                borderRadius: 10,
                border: `1px solid ${result.ok ? "var(--green)" : "var(--red)"}`,
                fontSize: 12.5,
              }}
              role="status"
              data-plan-executed
            >
              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  gap: 6,
                  color: result.ok ? "var(--green)" : "var(--red)",
                  fontWeight: 600,
                  marginBottom: 4,
                }}
              >
                {result.ok ? <CheckCircle2 size={14} /> : <XCircle size={14} />}
                {result.ok ? "Plan finished" : "Plan stopped"}
              </div>
              {result.messages.map((m, i) => (
                <div key={i} style={{ color: "var(--text-2)", marginTop: 2 }}>
                  {m}
                </div>
              ))}
            </div>
          )}
        </div>
        <div className="modal-foot">
          <button className="btn ghost" onClick={onClose} disabled={!!busy}>
            Close
          </button>
          <button
            className="btn primary"
            onClick={() => void run()}
            disabled={!plan || !plan.executable || !!busy || !!result?.ok}
            title={
              !plan
                ? "Propose steps first"
                : !plan.executable
                  ? "Resolve the warnings first"
                  : undefined
            }
          >
            {busy === "run" ? <Loader2 size={13} className="spin" /> : <Play size={13} />}
            {busy === "run" ? "Running..." : "Run plan"}
          </button>
        </div>
      </div>
    </div>
  );
}
