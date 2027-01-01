import { useCallback, useEffect, useMemo, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { api } from "../lib/api";
import { Search, Download, Loader2, Check, ArrowUpRight, Plus, Star, HardDrive } from "lucide-react";
import { useStore } from "../lib/store";
import { navigate } from "../lib/router";
import { mediaFor } from "../lib/media";
import { DistroOrb } from "../components/DistroOrb";
import { HelpButton } from "../components/HelpButton";
import { DidYouKnow } from "../components/DidYouKnow";
import { AddDistroModal } from "./AddDistro";
import { ImageLibraryModal } from "../components/ImageLibraryModal";
import { DownloadSpaceModal } from "../components/DownloadSpaceModal";
import type { DownloadPreflight } from "../types";
import {
  COMPAT_LABELS,
  DIFFICULTY_ORDER,
  PURPOSES,
  compatNote,
  metaFor,
} from "../data/distro-meta";
import type { Distro } from "../types";

export function Catalog({
  onCreate,
}: {
  onCreate: (d: Distro, imagePath: string) => void;
}) {
  const catalog = useStore((s) => s.catalog);
  const downloads = useStore((s) => s.downloads);
  const prepare = useStore((s) => s.prepare);
  const toast = useStore((s) => s.toast);
  const [q, setQ] = useState("");
  const [cat, setCat] = useState("All");
  const [family, setFamily] = useState("All");
  const [desktop, setDesktop] = useState("All");
  const [level, setLevel] = useState("All");
  const [purpose, setPurpose] = useState("All");
  const [sort, setSort] = useState("featured");
  const [busy, setBusy] = useState<string | null>(null);
  const [adding, setAdding] = useState(false);
  const [showImages, setShowImages] = useState(false);
  const [spaceIssue, setSpaceIssue] = useState<{
    distro: Distro;
    sizeBytes: number;
    preflight: DownloadPreflight;
  } | null>(null);
  const [cached, setCached] = useState<Record<string, number>>({});

  const reloadCached = useCallback(() => {
    api
      .cachedImages()
      .then((list) =>
        setCached(Object.fromEntries(list.map((item) => [item.filename, item.size_bytes]))),
      )
      .catch(() => {});
  }, []);

  useEffect(() => {
    reloadCached();
  }, [catalog.length, reloadCached]);

  const categories = useMemo(
    () => ["All", ...Array.from(new Set(catalog.map((c) => c.category)))],
    [catalog]
  );
  const families = useMemo(
    () => ["All", ...Array.from(new Set(catalog.map((c) => c.family))).sort()],
    [catalog]
  );
  const desktops = useMemo(
    () => ["All", ...Array.from(new Set(catalog.map((c) => c.desktop))).sort()],
    [catalog]
  );
  const filtersActive =
    family !== "All" ||
    desktop !== "All" ||
    level !== "All" ||
    purpose !== "All" ||
    sort !== "featured";

  const clearFilters = () => {
    setFamily("All");
    setDesktop("All");
    setLevel("All");
    setPurpose("All");
    setSort("featured");
  };

  const list = useMemo(() => {
    const needle = q.trim().toLowerCase();
    const filtered = catalog
      .filter((d) => cat === "All" || d.category === cat)
      .filter((d) => family === "All" || d.family === family)
      .filter((d) => desktop === "All" || d.desktop === desktop)
      .filter((d) => level === "All" || metaFor(d.id).difficulty === level)
      .filter((d) => purpose === "All" || metaFor(d.id).purposes.includes(purpose))
      .filter(
        (d) =>
          !needle ||
          `${d.name} ${d.version} ${d.family} ${d.desktop} ${metaFor(d.id).purposes.join(" ")}`
            .toLowerCase()
            .includes(needle)
      );
    const sorters: Record<string, (a: Distro, b: Distro) => number> = {
      featured: (a, b) => Number(b.featured) - Number(a.featured),
      name: (a, b) => a.name.localeCompare(b.name),
      "size-asc": (a, b) => a.size_mb - b.size_mb,
      "size-desc": (a, b) => b.size_mb - a.size_mb,
      difficulty: (a, b) =>
        DIFFICULTY_ORDER[metaFor(a.id).difficulty] - DIFFICULTY_ORDER[metaFor(b.id).difficulty] ||
        a.name.localeCompare(b.name),
    };
    // Copy before sorting so the store's catalog order is never mutated.
    return [...filtered].sort(sorters[sort] ?? sorters.featured);
  }, [catalog, q, cat, family, desktop, level, purpose, sort]);

  const confirmAndDownload = async (d: Distro, cachedBytes: number | null) => {
    const isCached = cachedBytes != null;
    const yes = isCached
      ? await ask(
          `Use the cached copy of ${d.name} ${d.version} already on this PC?\n\n` +
            `It is about ${formatSize((cachedBytes ?? 0) / 1024 / 1024)} and will be verified, then a new virtual machine is created from it. No download is needed.`,
          { title: "Reuse cached Linux image", kind: "info" },
        )
      : await ask(
          `Download ${d.name} ${d.version} from the internet now?` +
            (d.size_mb > 0 ? `\n\nDownload size: about ${formatSize(d.size_mb)}.` : "") +
            (d.sha256 || d.sha512
              ? "\nThe file will be checked after it downloads."
              : "\nHeads up: this entry has no checksum published, so its integrity cannot be verified."),
          { title: "Download Linux image", kind: "info" },
        );
    if (!yes) return;
    setBusy(d.id);
    try {
      const path = await prepare(d);
      reloadCached();
      onCreate(d, path);
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const get = async (d: Distro) => {
    const cachedBytes = cached[d.filename] ?? null;
    if (cachedBytes == null) {
      // Storage alert before downloads (item #107): check that the image plus
      // 1 GB of headroom fits before asking to download anything.
      const sizeBytes = Math.max(0, d.size_mb) * 1024 * 1024;
      try {
        const preflight = await api.downloadPreflight(sizeBytes);
        if (!preflight.enough) {
          setSpaceIssue({ distro: d, sizeBytes, preflight });
          return;
        }
      } catch {
        /* If the check itself fails, let the normal download path try. */
      }
    }
    await confirmAndDownload(d, cachedBytes);
  };

  return (
    <div className="page fade-in">
      <div className="page-head">
        <div>
          <div className="page-title">Distros</div>
          <div className="page-sub">
            {catalog.length} operating systems, one click each
          </div>
        </div>
        <div style={{ display: "flex", gap: 8 }}>
          <HelpButton topic="choose" />
          <button className="btn" onClick={() => setShowImages(true)}>
            <HardDrive size={15} /> Image library
          </button>
          <button className="btn" onClick={() => setAdding(true)}>
            <Plus size={15} /> Add a distro
          </button>
        </div>
      </div>

      <div className="toolbar">
        <div className="search">
          <Search size={15} style={{ opacity: 0.5 }} />
          <input
            type="search"
            aria-label="Search distros"
            placeholder="Search distros…"
            value={q}
            onChange={(e) => setQ(e.target.value)}
          />
        </div>
        <div className="chips" role="group" aria-label="Distro categories">
          {categories.map((c) => (
            <button
              key={c}
              className={`chip ${cat === c ? "active" : ""}`}
              aria-pressed={cat === c}
              onClick={() => setCat(c)}
            >
              {c}
            </button>
          ))}
        </div>
      </div>

      <div className="catalog-filters" role="group" aria-label="Filter and sort distros">
        <label>
          <span>Family</span>
          <select
            className="input catalog-select"
            aria-label="Filter by family"
            value={family}
            onChange={(e) => setFamily(e.target.value)}
          >
            {families.map((f) => (
              <option key={f} value={f}>
                {f === "All" ? "All families" : f}
              </option>
            ))}
          </select>
        </label>
        <label>
          <span>Desktop</span>
          <select
            className="input catalog-select"
            aria-label="Filter by desktop"
            value={desktop}
            onChange={(e) => setDesktop(e.target.value)}
          >
            {desktops.map((d) => (
              <option key={d} value={d}>
                {d === "All" ? "Any desktop" : d}
              </option>
            ))}
          </select>
        </label>
        <label>
          <span>Difficulty</span>
          <select
            className="input catalog-select"
            aria-label="Filter by difficulty"
            value={level}
            onChange={(e) => setLevel(e.target.value)}
          >
            {["All", "Beginner", "Intermediate", "Advanced"].map((l) => (
              <option key={l} value={l}>
                {l === "All" ? "Any level" : l}
              </option>
            ))}
          </select>
        </label>
        <label>
          <span>Purpose</span>
          <select
            className="input catalog-select"
            aria-label="Filter by purpose"
            value={purpose}
            onChange={(e) => setPurpose(e.target.value)}
          >
            <option value="All">Any purpose</option>
            {PURPOSES.map((p) => (
              <option key={p} value={p}>
                {p}
              </option>
            ))}
          </select>
        </label>
        <label>
          <span>Sort</span>
          <select
            className="input catalog-select"
            aria-label="Sort distros"
            value={sort}
            onChange={(e) => setSort(e.target.value)}
          >
            <option value="featured">Featured first</option>
            <option value="name">Name A–Z</option>
            <option value="size-asc">Smallest download</option>
            <option value="size-desc">Largest download</option>
            <option value="difficulty">Easiest first</option>
          </select>
        </label>
        {filtersActive && (
          <button type="button" className="btn sm ghost" onClick={clearFilters}>
            Clear filters
          </button>
        )}
        <span className="catalog-count" role="status" aria-live="polite">
          {list.length} of {catalog.length} shown
        </span>
      </div>

      <div className="distro-grid">
        {list.length === 0 && (
          <div className="apps-empty" style={{ gridColumn: "1 / -1" }}>
            Nothing matches those filters or search.
            <DidYouKnow seed={7} />
          </div>
        )}
        {list.map((d) => {
          const dl = downloads[d.filename];
          const pct = dl && dl.total > 0 ? Math.min(100, (dl.downloaded / dl.total) * 100) : 0;
          const downloading = busy === d.id || (dl && dl.total > 0 && pct < 100);
          const isCached = cached[d.filename] != null;
          const done = (dl && dl.total > 0 && pct >= 100) || isCached;
          const shot = mediaFor(d.id).screenshots[0];
          const meta = metaFor(d.id);

          return (
            <div
              className="card distro-card"
              key={d.id}
              onClick={() => navigate({ name: "distro", id: d.id })}
              role="button"
              tabIndex={0}
              aria-label={`Open ${d.name} ${d.version} details`}
              onKeyDown={(e) => {
                if (e.target !== e.currentTarget) return;
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  navigate({ name: "distro", id: d.id });
                }
              }}
            >
              {shot && (
                <div className="distro-thumb">
                  <img src={shot.src} alt="" loading="lazy" draggable={false} />
                </div>
              )}

              <div className="distro-body">
                <div className="distro-head">
                  <DistroOrb
                    name={d.name}
                    accent={d.accent}
                    distroId={d.id}
                    size={38}
                  />
                  <div style={{ flex: 1, minWidth: 0 }}>
                    <div className="distro-title">{d.name}</div>
                    <div className="distro-ver">
                      {d.version} · {d.family}
                    </div>
                  </div>
                  <div className="distro-badges">
                    {meta.beginner && (
                      <span className="badge beginner" title="Friendly defaults and well-supported in AnyOS">
                        <Star size={10} /> Best for beginners
                      </span>
                    )}
                    {d.featured && <span className="badge featured">Featured</span>}
                  </div>
                </div>

                <div className="distro-desc">{d.description}</div>

                <div className="tag-row">
                  <span className="badge">{d.desktop}</span>
                  <span className="badge">{d.kind === "cloud" ? "Cloud" : "ISO"}</span>
                  {d.firmware === "uefi" && <span className="badge" title="Boots with UEFI firmware (OVMF)">UEFI</span>}
                  <span className="badge">{formatSize(d.size_mb)}</span>
                  <span className={`badge difficulty d-${meta.difficulty.toLowerCase()}`}>
                    {meta.difficulty}
                  </span>
                  {d.verified && <span className="badge verified">Verified</span>}
                  {isCached && <span className="badge verified" title="Already downloaded on this PC - reuse it without downloading again">On this PC</span>}
                </div>
                <div className="compat-row" aria-label={`${d.name} compatibility`}>
                  {COMPAT_LABELS.map((c) => {
                    const state = meta.compat[c.key];
                    return (
                      <span
                        key={c.key}
                        className={`compat-pill c-${state}`}
                        title={`${c.label}: ${compatNote(state, c.key)}`}
                      >
                        <span className="dot" /> {c.short}
                      </span>
                    );
                  })}
                </div>

                <div className="distro-foot" style={{ minHeight: 34 }}>
                  {downloading ? (
                    <div style={{ width: "100%" }}>
                      <div
                        style={{
                          display: "flex",
                          justifyContent: "space-between",
                          fontSize: 11,
                          color: "var(--text-3)",
                          marginBottom: 6,
                        }}
                      >
                        <span>
                          {dl && dl.total > 0
                            ? `${formatSize(dl.downloaded / 1024 / 1024)} / ${formatSize(dl.total / 1024 / 1024)}`
                            : "Connecting…"}
                        </span>
                        <span>{Math.round(pct)}%</span>
                      </div>
                      <div
                        className="progress"
                        role="progressbar"
                        aria-label={`Downloading ${d.name}`}
                        aria-valuemin={0}
                        aria-valuemax={100}
                        aria-valuenow={Math.round(pct)}
                      >
                        <div style={{ width: `${pct}%` }} />
                      </div>
                    </div>
                  ) : (
                    <>
                      <span className="distro-more">
                        Details <ArrowUpRight size={12} />
                      </span>
                      <button
                        className="btn sm primary"
                        onClick={(e) => {
                          e.stopPropagation();
                          get(d);
                        }}
                        disabled={busy !== null}
                        title={isCached ? "Use the cached image on this PC - no download needed" : undefined}
                      >
                        {busy === d.id ? (
                          <Loader2 size={14} className="spin" />
                        ) : done ? (
                          <Check size={14} />
                        ) : (
                          <Download size={14} />
                        )}
                        {done ? (isCached ? "Reuse cached" : "Create") : "Get"}
                      </button>
                    </>
                  )}
                </div>
              </div>
            </div>
          );
        })}
      </div>

      {adding && (
        <AddDistroModal
          onClose={() => setAdding(false)}
          onAdded={(d) => navigate({ name: "distro", id: d.id })}
        />
      )}
      {showImages && (
        <ImageLibraryModal onClose={() => setShowImages(false)} onChanged={reloadCached} />
      )}
      {spaceIssue && (
        <DownloadSpaceModal
          distroName={`${spaceIssue.distro.name} ${spaceIssue.distro.version}`}
          sizeBytes={spaceIssue.sizeBytes}
          initial={spaceIssue.preflight}
          onCancel={() => setSpaceIssue(null)}
          onChanged={reloadCached}
          onProceed={() => {
            const issue = spaceIssue;
            setSpaceIssue(null);
            void confirmAndDownload(issue.distro, null);
          }}
        />
      )}
    </div>
  );
}

function formatSize(mb: number): string {
  if (mb >= 1024) return `${(mb / 1024).toFixed(1)} GB`;
  return `${Math.round(mb)} MB`;
}
