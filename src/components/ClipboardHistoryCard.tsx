import { useCallback, useEffect, useState } from "react";
import { ClipboardCopy, ClipboardList, Loader2, RefreshCw, ShieldCheck, Trash2 } from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import type { ClipboardItem } from "../types";

function ageLabel(secs: number): string {
  if (secs < 60) return `${secs}s ago`;
  if (secs < 3600) return `${Math.floor(secs / 60)}m ago`;
  return `${Math.floor(secs / 3600)}h ago`;
}

/**
 * Local clipboard history card (items 70 / 118): recently copied text with an
 * auto-clear timer and a "never remember secrets" rule. One click puts an old
 * entry back on the clipboard.
 */
export function ClipboardHistoryCard() {
  const toast = useStore((s) => s.toast);
  const settings = useStore((s) => s.settings);
  const saveSettings = useStore((s) => s.saveSettings);
  const [items, setItems] = useState<ClipboardItem[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [saving, setSaving] = useState(false);
  const [confirmClear, setConfirmClear] = useState(false);

  const load = useCallback(async () => {
    setBusy(true);
    try {
      setItems(await api.clipboardHistory());
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(false);
    }
  }, [toast]);

  useEffect(() => {
    void load();
    const timer = window.setInterval(() => void load(), 5000);
    return () => window.clearInterval(timer);
  }, [load]);

  const clear = async () => {
    setBusy(true);
    try {
      await api.clipboardClearHistory();
      setItems([]);
      setConfirmClear(false);
      toast("Clipboard history cleared", "success");
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(false);
    }
  };

  const copyBack = async (item: ClipboardItem) => {
    try {
      await api.clipboardWriteText(item.text);
      toast("Copied back to the clipboard", "success");
      await load();
    } catch (e) {
      toast(String(e), "error");
    }
  };

  const setClearMinutes = async (minutes: number) => {
    if (!settings) return;
    setSaving(true);
    try {
      await saveSettings({ ...settings, clipboard_clear_minutes: minutes });
      toast(
        minutes === 0
          ? "Clipboard history will be kept until you clear it"
          : `Copied text is forgotten after ${minutes} minute${minutes === 1 ? "" : "s"}`,
        "success",
      );
      await load();
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setSaving(false);
    }
  };

  const minutes = settings?.clipboard_clear_minutes ?? 5;
  const options = [1, 5, 15, 30, 60, 0];

  return (
    <div className="card settings-card clipboard-card">
      <div className="settings-row">
        <div className="settings-label">
          <div className="k">
            <ClipboardList size={14} style={{ verticalAlign: -2, marginRight: 6 }} />
            Clipboard history
          </div>
          <div className="s">
            Text you copy with AnyOS tools is remembered for a short while so you can paste it again
            with one click. Passwords, tokens, API keys and private keys are never stored.
          </div>
        </div>
        <div className="clip-actions">
          <button className="btn sm ghost" onClick={() => void load()} disabled={busy} title="Refresh">
            {busy ? <Loader2 size={13} className="spin" /> : <RefreshCw size={13} />}
          </button>
          {confirmClear ? (
            <>
              <button className="btn sm danger" onClick={() => void clear()} disabled={busy}>
                <Trash2 size={13} /> Clear all
              </button>
              <button className="btn sm ghost" onClick={() => setConfirmClear(false)} disabled={busy}>
                Cancel
              </button>
            </>
          ) : (
            <button
              className="btn sm"
              onClick={() => setConfirmClear(true)}
              disabled={busy || !items || items.length === 0}
            >
              <Trash2 size={13} /> Clear history
            </button>
          )}
        </div>
      </div>

      <div className="settings-row">
        <div className="settings-label">
          <div className="k">Forget copied text after</div>
          <div className="s">
            Entries older than this are removed automatically. 0 keeps them until you clear them.
          </div>
        </div>
        <select
          className="input settings-input"
          aria-label="Clipboard history clear timer"
          value={minutes}
          disabled={saving || !settings}
          onChange={(e) => void setClearMinutes(Number(e.target.value))}
        >
          {options.map((n) => (
            <option key={n} value={n}>
              {n === 0 ? "Never (keep until cleared)" : `${n} minute${n === 1 ? "" : "s"}`}
            </option>
          ))}
        </select>
      </div>

      <div className="clip-rule">
        <ShieldCheck size={13} /> Never-remember rule: secret-looking text (password / token / key
        markers, bearer strings, long random keys) is skipped and never written to disk.
      </div>

      {items && items.length === 0 && (
        <div className="settings-note clip-empty">
          Nothing in the clipboard history right now. Copy some text and it will show up here.
        </div>
      )}
      {items && items.length > 0 && (
        <div className="clip-list" role="list" aria-label="Clipboard history entries">
          {items.map((item, i) => (
            <div className="clip-row" role="listitem" key={`${item.age_secs}-${i}`}>
              <span className="clip-text" title={item.text}>
                {item.text.length > 160 ? `${item.text.slice(0, 160)}…` : item.text}
              </span>
              <span className="clip-age">{ageLabel(item.age_secs)}</span>
              <button
                className="btn sm ghost"
                onClick={() => void copyBack(item)}
                aria-label={`Copy entry ${i + 1} back to clipboard`}
                title="Copy to clipboard again"
              >
                <ClipboardCopy size={13} />
              </button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
