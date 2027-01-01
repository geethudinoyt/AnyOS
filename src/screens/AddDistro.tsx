import { useMemo, useState } from "react";
import { Loader2, Plus, Sparkles } from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import { useEscapeKey } from "../lib/useEscape";
import { detectDistroFromUrl } from "../lib/distroDetect";
import type { Distro } from "../types";

/**
 * Any Linux ISO can join the catalog. That is how CachyOS, Bazzite, Nobara or a
 * distro released last week are supported without waiting for an app update.
 */
export function AddDistroModal({
  onClose,
  onAdded,
}: {
  onClose: () => void;
  onAdded: (d: Distro) => void;
}) {
  const toast = useStore((s) => s.toast);
  const refreshCatalog = useStore((s) => s.refreshCatalog);
  const [name, setName] = useState("");
  const [version, setVersion] = useState("");
  const [family, setFamily] = useState("");
  const [desktop, setDesktop] = useState("Live desktop");
  const [url, setUrl] = useState("");
  const [sha256, setSha256] = useState("");
  const [size, setSize] = useState("");
  const [busy, setBusy] = useState(false);
  useEscapeKey(onClose, !busy);
  const suggestion = useMemo(() => detectDistroFromUrl(url), [url]);
  const canApply =
    !!suggestion &&
    (suggestion.name !== "" || suggestion.version !== "" || suggestion.family !== "");

  const applySuggestion = () => {
    if (!suggestion) return;
    if (suggestion.name && !name.trim()) setName(suggestion.name);
    if (suggestion.version && !version.trim()) setVersion(suggestion.version);
    if (suggestion.family && !family.trim()) setFamily(suggestion.family);
    if (suggestion.desktop && (!desktop.trim() || desktop.trim() === "Live desktop")) {
      setDesktop(suggestion.desktop);
    }
  };

  const submit = async () => {
    if (!name.trim() || !url.trim()) {
      toast("A name and an ISO URL are required", "error");
      return;
    }
    setBusy(true);
    try {
      const distro = await api.addCustomDistro({
        id: "",
        name: name.trim(),
        version: version.trim(),
        family: family.trim() || "Custom",
        category: "Mine",
        kind: "iso",
        desktop: desktop.trim() || "Live desktop",
        accent: "#8a8a93",
        description: `${name.trim()} ${version.trim()} — added by you from ${new URL(
          url.trim(),
        ).hostname}.`,
        homepage: new URL(url.trim()).origin,
        url: url.trim(),
        filename: "",
        sha256: sha256.trim(),
        sha512: "",
        size_mb: Number(size) || 0,
        memory_mb: 4096,
        disk_gb: 20,
        featured: false,
        verified: !!sha256.trim(),
      } as Distro);
      await refreshCatalog();
      toast(`${distro.name} added to your catalog`, "success");
      onAdded(distro);
      onClose();
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      className="overlay"
      onMouseDown={(e) => e.target === e.currentTarget && !busy && onClose()}
    >
      <div className="modal fade-in" role="dialog" aria-modal="true" aria-label="Add a distro">
        <div className="modal-head">
          <div className="modal-title">Add a distro</div>
          <div className="modal-sub">
            Paste a direct ISO link from any distribution. It stays in your catalog.
          </div>
        </div>

        <div className="modal-body">
          <div className="row2">
            <div className="field">
              <label>Name</label>
              <input
                className="input"
                aria-label="Distro name"
                value={name}
                placeholder="CachyOS"
                onChange={(e) => setName(e.target.value)}
              />
            </div>
            <div className="field">
              <label>Version</label>
              <input
                className="input"
                aria-label="Distro version"
                value={version}
                placeholder="2026.01"
                onChange={(e) => setVersion(e.target.value)}
              />
            </div>
          </div>

          <div className="row2">
            <div className="field">
              <label>Family</label>
              <input
                className="input"
                aria-label="Distro family"
                value={family}
                placeholder="Arch"
                onChange={(e) => setFamily(e.target.value)}
              />
            </div>
            <div className="field">
              <label>Desktop</label>
              <input
                className="input"
                aria-label="Desktop environment"
                value={desktop}
                placeholder="KDE Plasma"
                onChange={(e) => setDesktop(e.target.value)}
              />
            </div>
          </div>

          <div className="field">
            <label>ISO URL</label>
            <input
              className="input"
              aria-label="ISO download URL"
              value={url}
              placeholder="https://mirror.example.org/distro-1.0-amd64.iso"
              spellCheck={false}
              onChange={(e) => setUrl(e.target.value)}
            />
          </div>

          {suggestion && (
            <div className="alt-preview" role="status" aria-live="polite">
              <Sparkles size={15} style={{ color: "var(--focus)", flex: "none" }} />
              <div>
                <b>
                  {canApply
                    ? `Looks like ${suggestion.name || "a Linux ISO"}${
                        suggestion.version ? ` ${suggestion.version}` : ""
                      }`
                    : "Linux ISO detected"}
                </b>
                <span>
                  {suggestion.note}
                  {canApply && (
                    <>
                      {" "}
                      · Family {suggestion.family || "?"} · Desktop {suggestion.desktop}
                    </>
                  )}
                </span>
              </div>
              {canApply && (
                <button type="button" className="btn sm" onClick={applySuggestion}>
                  Use suggestions
                </button>
              )}
            </div>
          )}

          <div className="row2">
            <div className="field">
              <label>
                SHA-256 <span style={{ color: "var(--text-3)" }}>(optional)</span>
              </label>
              <input
                className="input"
                aria-label="SHA-256 checksum, optional"
                value={sha256}
                placeholder="Verified downloads only"
                spellCheck={false}
                onChange={(e) => setSha256(e.target.value)}
              />
            </div>
            <div className="field">
              <label>
                Size in MB <span style={{ color: "var(--text-3)" }}>(optional)</span>
              </label>
              <input
                className="input"
                aria-label="ISO size in MB, optional"
                value={size}
                placeholder="2600"
                inputMode="numeric"
                onChange={(e) => setSize(e.target.value.replace(/[^0-9]/g, ""))}
              />
            </div>
          </div>

          <div
            style={{
              fontSize: 11.5,
              color: "var(--text-3)",
              lineHeight: 1.55,
              borderTop: "1px solid var(--border)",
              paddingTop: 14,
            }}
          >
            The ISO is downloaded once into the shared image cache and reused by every
            machine you make from it. Without a checksum the download is trusted as-is.
          </div>
        </div>

        <div className="modal-foot">
          <button className="btn ghost" onClick={onClose} disabled={busy}>
            Cancel
          </button>
          <button className="btn primary" onClick={submit} disabled={busy}>
            {busy ? <Loader2 size={15} className="spin" /> : <Plus size={15} />}
            {busy ? "Adding…" : "Add distro"}
          </button>
        </div>
      </div>
    </div>
  );
}
