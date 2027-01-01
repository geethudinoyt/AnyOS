import { useEffect, useMemo, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import {
  ArrowLeft,
  ArrowUpRight,
  BookOpen,
  Check,
  Download,
  Film,
  Globe,
  Loader2,
  Trash2,
  X,
} from "lucide-react";
import { useStore } from "../lib/store";
import { api } from "../lib/api";
import { navigate } from "../lib/router";
import { mediaFor, squareLogo, watchUrl, docsUrl, communityUrl, type Screenshot } from "../lib/media";
import { factsFor } from "../data/distro-facts";
import { COMPAT_LABELS, compatNote, metaFor } from "../data/distro-meta";
import { DistroOrb } from "../components/DistroOrb";
import { HelpButton } from "../components/HelpButton";
import { DownloadSpaceModal } from "../components/DownloadSpaceModal";
import type { Distro, DownloadPreflight } from "../types";

function formatSize(mb: number): string {
  if (mb >= 1024) return `${(mb / 1024).toFixed(1)} GB`;
  return `${Math.round(mb)} MB`;
}

export function DistroScreen({
  distro,
  onCreate,
}: {
  distro: Distro;
  onCreate: (d: Distro, path: string) => void;
}) {
  const store = useStore();
  const prepare = useStore((s) => s.prepare);
  const toast = useStore((s) => s.toast);
  const downloads = useStore((s) => s.downloads);
  const vms = useStore((s) => s.vms);
  const [busy, setBusy] = useState(false);
  const [shot, setShot] = useState<Screenshot | null>(null);
  const [cachedBytes, setCachedBytes] = useState<number | null>(null);
  const [spaceIssue, setSpaceIssue] = useState<{
    sizeBytes: number;
    preflight: DownloadPreflight;
  } | null>(null);

  const media = mediaFor(distro.id);
  const facts = factsFor(distro.id);
  const meta = metaFor(distro.id);
  const dl = downloads[distro.filename];
  const pct = dl && dl.total > 0 ? Math.min(100, (dl.downloaded / dl.total) * 100) : 0;
  const existing = vms.find((v) => v.distro_id === distro.id);

  const paragraphs = useMemo(() => {
    const text = (media.summary || distro.description || "").trim();
    if (!text) return [];
    return text.split(/\n+/).filter(Boolean);
  }, [media.summary, distro.description]);

  const related = useMemo(
    () =>
      store.catalog
        .filter((d) => d.id !== distro.id && d.family === distro.family)
        .slice(0, 3),
    [store.catalog, distro.id, distro.family]
  );

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setShot(null);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  useEffect(() => {
    document.querySelector(".main")?.scrollTo({ top: 0 });
    setShot(null);
  }, [distro.id]);

  useEffect(() => {
    let alive = true;
    api
      .cachedImages()
      .then((list) => {
        if (!alive) return;
        const hit = list.find((item) => item.filename === distro.filename);
        setCachedBytes(hit ? hit.size_bytes : null);
      })
      .catch(() => {
        if (alive) setCachedBytes(null);
      });
    return () => {
      alive = false;
    };
  }, [distro.filename]);

  const confirmAndDownload = async (knownCached: number | null) => {
    const yes =
      knownCached != null
        ? await ask(
            `Use the cached copy of ${distro.name} ${distro.version} already on this PC?\n\n` +
              `It is about ${formatSize(knownCached / 1024 / 1024)} and will be verified, then a new virtual machine is created from it. No download is needed.`,
            { title: "Reuse cached Linux image", kind: "info" },
          )
        : await ask(
            `Download ${distro.name} ${distro.version} from the internet now?` +
              (distro.size_mb > 0 ? `\n\nDownload size: about ${formatSize(distro.size_mb)}.` : "") +
              (distro.sha256 || distro.sha512
                ? "\nThe file will be checked after it downloads."
                : "\nHeads up: this entry has no checksum published, so its integrity cannot be verified."),
            { title: "Download Linux image", kind: "info" },
          );
    if (!yes) return;
    setBusy(true);
    try {
      const path = await prepare(distro);
      const hit = (await api.cachedImages().catch(() => [])).find(
        (item) => item.filename === distro.filename,
      );
      setCachedBytes(hit ? hit.size_bytes : null);
      onCreate(distro, path);
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(false);
    }
  };

  const get = async () => {
    if (cachedBytes == null) {
      const sizeBytes = Math.max(0, distro.size_mb) * 1024 * 1024;
      try {
        const preflight = await api.downloadPreflight(sizeBytes);
        if (!preflight.enough) {
          setSpaceIssue({ sizeBytes, preflight });
          return;
        }
      } catch {
        /* let the normal download path try if the check itself failed */
      }
    }
    await confirmAndDownload(cachedBytes);
  };

  const open = (url: string) => {
    api.openTarget(url).catch(() => window.open(url, "_blank"));
  };

  const [hero, ...rest] = media.screenshots;

  return (
    <div className="detail-page fade-in">
      <div className="crumbs">
        <button onClick={() => navigate({ name: "distros" })}>
          <ArrowLeft size={13} /> All distros
        </button>
        <span>/</span>
        <span style={{ color: "var(--text-2)" }}>{distro.name}</span>
      </div>

      <div className="dh">
        <div className="dh-logo">
          {squareLogo(distro.id) ? (
            <img src={squareLogo(distro.id)!} alt={`${distro.name} logo`} draggable={false} />
          ) : (
            <DistroOrb name={distro.name} accent={distro.accent} size={46} />
          )}
        </div>

        <div style={{ flex: 1, minWidth: 0 }}>
          <div className="dh-title">
            {distro.name} <span>{distro.version}</span>
          </div>
          <div className="dh-tag">{facts.tagline || distro.description}</div>
          <div className="dh-chips">
            <span className="badge">{distro.family}</span>
            <span className="badge">{distro.category}</span>
            <span className="badge">{distro.desktop}</span>
            <span className="badge">{distro.kind === "cloud" ? "Cloud image" : "Installer ISO"}</span>
            {distro.firmware === "uefi" && <span className="badge">UEFI boot</span>}
            <span className={`badge difficulty d-${meta.difficulty.toLowerCase()}`}>
              {meta.difficulty}
            </span>
            {meta.beginner && <span className="badge beginner">Best for beginners</span>}
            {distro.verified && <span className="badge verified">Verified</span>}
            {cachedBytes != null && <span className="badge verified">On this PC · reuse without downloading</span>}
          </div>

          <div className="compat-strip" aria-label="Compatibility with AnyOS features">
            {COMPAT_LABELS.map((c) => {
              const state = meta.compat[c.key];
              return (
                <span
                  key={c.key}
                  className={`compat-pill c-${state}`}
                  title={compatNote(state, c.key)}
                >
                  <span className="dot" /> {c.label}:{" "}
                  {state === "yes" ? "Yes" : state === "partial" ? "After setup" : "No"}
                </span>
              );
            })}
          </div>

          <div className="dh-actions">
            {existing ? (
              <button
                className="btn primary"
                onClick={() => navigate({ name: "library" })}
              >
                <Check size={15} /> In your library
              </button>
            ) : (
              <button className="btn primary" onClick={get} disabled={busy}>
                {busy || (dl && dl.total > 0 && pct < 100) ? (
                  <Loader2 size={15} className="spin" />
                ) : (
                  <Download size={15} />
                )}
                {cachedBytes != null
                  ? `Reuse cached ${distro.name}`
                  : dl && pct >= 100
                    ? `Create ${distro.name}`
                    : `Get ${distro.name}`}
              </button>
            )}
            <button className="btn" onClick={() => open(distro.homepage)}>
              <Globe size={14} /> Website <ArrowUpRight size={12} style={{ opacity: 0.6 }} />
            </button>
            <HelpButton topic="choose" />
            {media.wikiUrl && (
              <button className="btn ghost" onClick={() => open(media.wikiUrl!)}>
                <BookOpen size={14} /> Wikipedia
              </button>
            )}
            {distro.id.startsWith("custom-") && (
              <button
                className="btn ghost"
                title="Remove this entry from your catalog"
                onClick={async () => {
                  try {
                    await api.removeCustomDistro(distro.id);
                    await useStore.getState().refreshCatalog();
                    toast("Removed from your catalog", "success");
                    navigate({ name: "distros" });
                  } catch (e) {
                    toast(String(e), "error");
                  }
                }}
              >
                <Trash2 size={14} /> Remove
              </button>
            )}
          </div>
        </div>
      </div>

      {hero ? (
        <div
          className="hero-shot"
          onClick={() => setShot(hero)}
          role="button"
          tabIndex={0}
          aria-label={`Open screenshot: ${hero.title}`}
          onKeyDown={(e) => {
            if (e.key === "Enter" || e.key === " ") {
              e.preventDefault();
              setShot(hero);
            }
          }}
        >
          <img src={hero.src} alt={hero.title} draggable={false} />
          <div className="cap">{hero.title}</div>
        </div>
      ) : (
        <div className="detail-spacer" />
      )}

      <div className="detail-grid">
        <div>
          {paragraphs.length > 0 && (
            <div className="block">
              <div className="block-head">
                <div className="block-title">Overview</div>
              </div>
              <div className="prose">
                {paragraphs.map((p, i) => (
                  <p key={i}>{p}</p>
                ))}
              </div>
            </div>
          )}

          {facts.highlights.length > 0 && (
            <div className="block">
              <div className="block-head">
                <div className="block-title">Why people pick it</div>
              </div>
              <ul className="bullets">
                {facts.highlights.map((h) => (
                  <li key={h}>
                    <Check size={14} /> <span>{h}</span>
                  </li>
                ))}
              </ul>
            </div>
          )}

          {rest.length > 0 && (
            <div className="block">
              <div className="block-head">
                <div className="block-title">Screenshots</div>
                <div className="dh-count">{rest.length + 1} images</div>
              </div>
              <div className="shot-grid">
                {rest.map((s) => (
                  <div
                    className="shot"
                    key={s.src}
                    role="button"
                    tabIndex={0}
                    aria-label={`Open screenshot: ${s.title}`}
                    onClick={() => setShot(s)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" || e.key === " ") {
                        e.preventDefault();
                        setShot(s);
                      }
                    }}
                  >
                    <img src={s.src} alt={s.title} loading="lazy" draggable={false} />
                  </div>
                ))}
              </div>
            </div>
          )}

          <div className="block">
            <div className="block-head">
              <div className="block-title">Learn it</div>
            </div>
            <div className="watch">
              <a
                href={docsUrl(distro.id, distro.name)}
                onClick={(e) => {
                  e.preventDefault();
                  open(docsUrl(distro.id, distro.name));
                }}
              >
                <BookOpen size={14} /> Documentation
                <ArrowUpRight size={11} style={{ opacity: 0.45 }} />
              </a>
              <a
                href={communityUrl(distro.name)}
                onClick={(e) => {
                  e.preventDefault();
                  open(communityUrl(distro.name));
                }}
              >
                <Globe size={14} /> Ask the community
                <ArrowUpRight size={11} style={{ opacity: 0.45 }} />
              </a>
            </div>
            <div style={{ fontSize: 11.5, color: "var(--text-3)", marginTop: 10 }}>
              Opens your browser. The Learn page covers the parts that are the same on
              every distro.
            </div>
          </div>

          <div className="block">
            <div className="block-head">
              <div className="block-title">Watch</div>
            </div>
            <div className="watch">
              {[
                { label: "Overview", q: `${distro.name} ${distro.version} overview` },
                { label: "Install guide", q: `${distro.name} installation guide` },
                {
                  label: "Review",
                  q: `${distro.name} review ${new Date().getFullYear()}`,
                },
              ].map(({ label, q }) => (
                <a
                  key={q}
                  href={watchUrl(q)}
                  onClick={(e) => {
                    e.preventDefault();
                    open(watchUrl(q));
                  }}
                >
                  <Film size={14} /> {label}
                  <ArrowUpRight size={11} style={{ opacity: 0.45 }} />
                </a>
              ))}
            </div>
            <div style={{ fontSize: 11.5, color: "var(--text-3)", marginTop: 10 }}>
              Opens YouTube in your browser.
            </div>
          </div>

          {related.length > 0 && (
            <div className="block">
              <div className="block-head">
                <div className="block-title">More {distro.family}</div>
              </div>
              <div className="related">
                {related.map((d) => (
                  <button
                    className="related-card"
                    key={d.id}
                    onClick={() => navigate({ name: "distro", id: d.id })}
                  >
                    <DistroOrb name={d.name} accent={d.accent} distroId={d.id} size={34} />
                    <div style={{ textAlign: "left" }}>
                      <div className="n">{d.name}</div>
                      <div className="v">{d.version}</div>
                    </div>
                  </button>
                ))}
              </div>
            </div>
          )}
        </div>

        <div>
          <div className="card fact-card">
            {[
              { k: "Base", v: distro.family },
              { k: "Desktop", v: distro.desktop },
              { k: "Packages", v: facts.packageManager },
              { k: "Releases", v: facts.releaseModel },
              { k: "Architecture", v: facts.architecture },
              { k: "Init", v: facts.init },
              { k: "Install", v: facts.installer },
              {
                k: "Download",
                v: distro.size_mb > 0 ? formatSize(distro.size_mb) : "",
              },
              {
                k: "Machine",
                v: `${Math.round(distro.memory_mb / 1024)} GB RAM · ${distro.disk_gb} GB disk`,
              },
            ]
              .filter((row) => row.v && row.v !== "—")
              .map((row) => (
                <div className="fact" key={row.k}>
                  <span className="k">{row.k}</span>
                  <span className="v">{row.v}</span>
                </div>
              ))}
          </div>

          <div className="card" style={{ marginTop: 14, padding: "18px" }}>
            <div className="block-title" style={{ marginBottom: 10 }}>
              Image sources
            </div>
            <div style={{ fontSize: 11.5, color: "var(--text-3)", lineHeight: 1.6 }}>
              Logos and screenshots come from Wikipedia and Wikimedia Commons and
              are stored locally. Each image keeps its author and licence; open a
              screenshot to see them.
            </div>
          </div>
        </div>
      </div>

      {spaceIssue && (
        <DownloadSpaceModal
          distroName={`${distro.name} ${distro.version}`}
          sizeBytes={spaceIssue.sizeBytes}
          initial={spaceIssue.preflight}
          onCancel={() => setSpaceIssue(null)}
          onProceed={() => {
            setSpaceIssue(null);
            void confirmAndDownload(null);
          }}
        />
      )}

      {shot && (
        <div
          className="lightbox"
          role="dialog"
          aria-modal="true"
          aria-label={`Screenshot: ${shot.title}`}
          onClick={() => setShot(null)}
        >
          <button className="close" aria-label="Close screenshot" onClick={() => setShot(null)}>
            <X size={16} />
          </button>
          <img src={shot.src} alt={shot.title} onClick={(e) => e.stopPropagation()} />
          <div className="meta" onClick={(e) => e.stopPropagation()}>
            <b>{shot.title}</b>
            <br />
            {shot.author} · {shot.license} ·{" "}
            <button
              style={{ color: "var(--text-2)", textDecoration: "underline" }}
              onClick={() => open(shot.source)}
            >
              Wikimedia Commons
            </button>
          </div>
        </div>
      )}
    </div>
  );
}

