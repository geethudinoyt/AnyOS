import { useEffect, useState } from "react";
import { Channel } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import {
  Download,
  FileJson,
  Globe,
  Loader2,
  Play,
  ShieldCheck,
  Sparkles,
  X,
} from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import { useEscapeKey } from "../lib/useEscape";
import type { RecipeEvent, RecipePreview } from "../types";

/**
 * Setup recipes (items 33 and 148): load a safe JSON recipe from a URL, a file
 * or one saved from another machine, preview exactly what it would install,
 * then apply the chosen packs, apps and role preset to a running machine with
 * a live log.
 */
export function RecipesModal({ onClose }: { onClose: () => void }) {
  const toast = useStore((s) => s.toast);
  const vms = useStore((s) => s.vms);
  const refreshVms = useStore((s) => s.refreshVms);
  const running = vms.filter((v) => v.running && !v.builder);
  const [targetId, setTargetId] = useState("");
  const [url, setUrl] = useState("");
  const [preview, setPreview] = useState<RecipePreview | null>(null);
  const [selPacks, setSelPacks] = useState<Record<string, boolean>>({});
  const [selApps, setSelApps] = useState<Record<string, boolean>>({});
  const [selRole, setSelRole] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const [lines, setLines] = useState<string[]>([]);
  const [applying, setApplying] = useState(false);
  const [finished, setFinished] = useState<null | { ok: boolean; message: string }>(null);
  useEscapeKey(() => !applying && onClose(), !applying);

  useEffect(() => {
    if (!running.some((v) => v.id === targetId)) {
      setTargetId(running[0]?.id ?? "");
    }
  }, [running, targetId]);

  const loadPreview = (p: RecipePreview) => {
    setPreview(p);
    const packs: Record<string, boolean> = {};
    for (const item of p.pack_items) packs[item.id] = true;
    setSelPacks(packs);
    const appsList: Record<string, boolean> = {};
    for (const item of p.app_items) appsList[item.id] = true;
    setSelApps(appsList);
    setSelRole(Boolean(p.recipe.role));
    setFinished(null);
    setLines([]);
  };

  const fetchUrl = async () => {
    if (busy || !url.trim()) return;
    setBusy("url");
    try {
      const p = await api.fetchSetupRecipe(url.trim());
      loadPreview(p);
      toast(p.summary, "success");
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const pickFile = async () => {
    if (busy) return;
    const path = await open({
      title: "Open an AnyOS setup recipe",
      multiple: false,
      filters: [{ name: "AnyOS setup recipe (.json)", extensions: ["json"] }],
    });
    if (!path || Array.isArray(path)) return;
    setBusy("file");
    try {
      const p = await api.readSetupRecipeFile(path);
      loadPreview(p);
      toast(p.summary, "success");
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const chosenPacks = preview
    ? preview.pack_items.filter((i) => selPacks[i.id]).map((i) => i.id)
    : [];
  const chosenApps = preview
    ? preview.app_items.filter((i) => selApps[i.id]).map((i) => i.id)
    : [];
  const chosenRole = Boolean(preview?.recipe.role && selRole);
  const count = chosenPacks.length + chosenApps.length + (chosenRole ? 1 : 0);

  const apply = async () => {
    if (!preview || !targetId || applying || count === 0) return;
    setApplying(true);
    setFinished(null);
    setLines([`Applying "${preview.recipe.name}" to ${running.find((v) => v.id === targetId)?.name ?? "machine"}...`]);
    const channel = new Channel<RecipeEvent>();
    let failed = false;
    channel.onmessage = (event) => {
      if (event.line) setLines((prev) => [...prev.slice(-160), event.line]);
      if (event.done && event.stage === "done") {
        setFinished({ ok: event.ok, message: event.line });
        setApplying(false);
        failed = !event.ok;
        if (event.ok) {
          toast(event.line, "success");
          void refreshVms();
        } else {
          toast(event.line || "The recipe did not finish", "error");
        }
      } else if (event.done && !event.ok) {
        setFinished({ ok: false, message: event.line || "A step failed" });
        setApplying(false);
        failed = true;
        toast(event.line || "The recipe did not finish", "error");
      }
    };
    try {
      await api.applySetupRecipe(
        targetId,
        preview.recipe,
        chosenPacks,
        chosenApps,
        chosenRole,
        channel,
      );
    } catch (e) {
      setApplying(false);
      setFinished({ ok: false, message: String(e) });
      toast(String(e), "error");
    } finally {
      if (failed) setApplying(false);
    }
  };

  return (
    <div
      className="overlay"
      onMouseDown={(e) => e.target === e.currentTarget && !applying && onClose()}
    >
      <div
        className="modal fade-in"
        role="dialog"
        aria-modal="true"
        aria-label="Setup recipes"
        style={{ maxWidth: 760 }}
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
              <div className="modal-title">Setup recipes</div>
              <div className="modal-sub">
                Save the apps, packs and role from one machine and apply them to another. Recipes
                are safe JSON with no credentials or files; a URL recipe is previewed before anything
                runs.
              </div>
            </div>
            <button
              className="btn sm ghost"
              onClick={onClose}
              aria-label="Close recipes"
              disabled={applying}
            >
              <X size={14} />
            </button>
          </div>
        </div>

        <div className="modal-body">
          <div className="field">
            <label>Target machine (must be running)</label>
            <select
              className="input"
              aria-label="Target machine"
              value={targetId}
              onChange={(e) => setTargetId(e.target.value)}
              disabled={applying}
            >
              {running.length === 0 && <option value="">No running machine - start one first</option>}
              {running.map((v) => (
                <option key={v.id} value={v.id}>
                  {v.name} ({v.distro_name})
                </option>
              ))}
            </select>
          </div>

          <div className="field" style={{ marginTop: 14 }}>
            <label>
              <Globe size={13} style={{ verticalAlign: -2, marginRight: 5 }} />
              Recipe URL
            </label>
            <div style={{ display: "flex", gap: 8 }}>
              <input
                className="input"
                aria-label="Recipe URL"
                placeholder="https://example.com/anyos-recipe.json"
                value={url}
                onChange={(e) => setUrl(e.target.value)}
                disabled={applying}
              />
              <button
                className="btn"
                onClick={() => void fetchUrl()}
                disabled={applying || !!busy || !url.trim()}
              >
                {busy === "url" ? <Loader2 size={13} className="spin" /> : <Download size={13} />}
                Preview URL
              </button>
            </div>
            <div style={{ fontSize: 11.5, color: "var(--text-3)", marginTop: 4 }}>
              HTTPS only (http://localhost works for local testing). Downloads are limited to 256 KB
              and nothing is installed until you confirm below.
            </div>
          </div>

          <div className="field" style={{ marginTop: 12 }}>
            <div style={{ display: "flex", alignItems: "center", gap: 10, flexWrap: "wrap" }}>
              <button className="btn" onClick={() => void pickFile()} disabled={applying || !!busy}>
                {busy === "file" ? <Loader2 size={13} className="spin" /> : <FileJson size={13} />}
                Open recipe file
              </button>
              <span style={{ fontSize: 12, color: "var(--text-3)" }}>
                Use <b>Library &gt; Manage machine &gt; Save setup recipe</b> to make one from a
                running machine.
              </span>
            </div>
          </div>

          {preview && (
            <div
              className="card"
              style={{ padding: 14, marginTop: 16, background: "var(--surface)" }}
            >
              <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                <Sparkles size={15} />
                <b>{preview.recipe.name}</b>
                {preview.recipe.role && (
                  <span className="recommend-badge">Role: {preview.role_name}</span>
                )}
              </div>
              {preview.recipe.description && (
                <div style={{ fontSize: 12, color: "var(--text-2)", marginTop: 4 }}>
                  {preview.recipe.description}
                </div>
              )}
              {preview.source_url && (
                <div style={{ fontSize: 11.5, color: "var(--text-3)", marginTop: 4, wordBreak: "break-all" }}>
                  Source: {preview.source_url}
                </div>
              )}
              <div style={{ fontSize: 12, color: "var(--text-2)", marginTop: 8 }}>
                {preview.summary}
              </div>
              {(preview.unknown_packs.length > 0 || preview.unknown_apps.length > 0) && (
                <div style={{ fontSize: 12, color: "var(--amber)", marginTop: 8 }}>
                  Unknown in this version and not installable here:{" "}
                  {[...preview.unknown_packs, ...preview.unknown_apps].join(", ")}
                </div>
              )}

              {preview.pack_items.length > 0 && (
                <div style={{ marginTop: 12 }}>
                  <div className="section-label">Packs</div>
                  <div style={{ display: "grid", gap: 6 }}>
                    {preview.pack_items.map((item) => (
                      <label key={item.id} className="check-line">
                        <input
                          type="checkbox"
                          checked={Boolean(selPacks[item.id])}
                          onChange={(e) =>
                            setSelPacks((p) => ({ ...p, [item.id]: e.target.checked }))
                          }
                          disabled={applying}
                        />
                        <span>
                          <b>{item.name}</b> <code>{item.id}</code>
                        </span>
                      </label>
                    ))}
                  </div>
                </div>
              )}

              {preview.app_items.length > 0 && (
                <div style={{ marginTop: 12 }}>
                  <div className="section-label">Apps</div>
                  <div style={{ display: "grid", gap: 6 }}>
                    {preview.app_items.map((item) => (
                      <label key={item.id} className="check-line">
                        <input
                          type="checkbox"
                          checked={Boolean(selApps[item.id])}
                          onChange={(e) =>
                            setSelApps((p) => ({ ...p, [item.id]: e.target.checked }))
                          }
                          disabled={applying}
                        />
                        <span>
                          <b>{item.name}</b> <code>{item.id}</code>
                        </span>
                      </label>
                    ))}
                  </div>
                </div>
              )}

              {preview.recipe.role && (
                <div style={{ marginTop: 12 }}>
                  <label className="check-line">
                    <input
                      type="checkbox"
                      checked={selRole}
                      onChange={(e) => setSelRole(e.target.checked)}
                      disabled={applying}
                    />
                    <span>
                      Apply the <b>{preview.role_name}</b> role preset (starter files, wallpaper and
                      recommended packs)
                    </span>
                  </label>
                </div>
              )}

              {preview.pack_items.length === 0 &&
                preview.app_items.length === 0 &&
                !preview.recipe.role && (
                  <div style={{ fontSize: 12, color: "var(--text-3)", marginTop: 8 }}>
                    Nothing in this recipe can be applied.
                  </div>
                )}
            </div>
          )}

          {(lines.length > 0 || finished) && (
            <div style={{ marginTop: 14 }}>
              <div className="section-label" style={{ display: "flex", alignItems: "center", gap: 6 }}>
                {applying ? <Loader2 size={12} className="spin" /> : <ShieldCheck size={12} />}
                Progress
              </div>
              <pre
                aria-label="Recipe progress log"
                style={{
                  maxHeight: 220,
                  overflow: "auto",
                  background: "var(--bg)",
                  border: "1px solid var(--border)",
                  borderRadius: 10,
                  padding: 10,
                  fontSize: 11.5,
                  whiteSpace: "pre-wrap",
                  margin: 0,
                }}
              >
                {lines.join("\n")}
              </pre>
              {finished && (
                <div
                  style={{
                    marginTop: 8,
                    fontSize: 12,
                    color: finished.ok ? "var(--green)" : "var(--red)",
                  }}
                >
                  {finished.ok ? "Finished: " : "Stopped: "}
                  {finished.message}
                </div>
              )}
            </div>
          )}
        </div>

        <div className="modal-foot">
          <button className="btn ghost" onClick={onClose} disabled={applying}>
            Close
          </button>
          <button
            className="btn primary"
            onClick={() => void apply()}
            disabled={!preview || !targetId || applying || count === 0}
            title={
              !targetId
                ? "Start a Linux machine first"
                : count === 0
                  ? "Select at least one item"
                  : undefined
            }
          >
            {applying ? <Loader2 size={13} className="spin" /> : <Play size={13} />}
            {applying ? "Applying..." : `Apply ${count} item${count === 1 ? "" : "s"}`}
          </button>
        </div>
      </div>
    </div>
  );
}
