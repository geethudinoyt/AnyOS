import { useEffect, useMemo, useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  ArrowLeft,
  ArrowUpRight,
  BookOpen,
  Check,
  Download,
  Film,
  Globe,
  Loader2,
  X,
} from "lucide-react";
import { useStore } from "../lib/store";
import { navigate } from "../lib/router";
import { mediaFor, squareLogo, watchUrl, type Screenshot } from "../lib/media";
import { factsFor } from "../data/distro-facts";
import { DistroOrb } from "../components/DistroOrb";
import type { Distro } from "../types";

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

  const media = mediaFor(distro.id);
  const facts = factsFor(distro.id);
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

  const get = async () => {
    setBusy(true);
    try {
      const path = await prepare(distro);
      onCreate(distro, path);
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(false);
    }
  };

  const open = (url: string) => {
    openUrl(url).catch(() => window.open(url, "_blank"));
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
            {distro.verified && <span className="badge verified">Verified</span>}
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
                {dl && pct >= 100 ? `Create ${distro.name}` : `Get ${distro.name}`}
              </button>
            )}
            <button className="btn" onClick={() => open(distro.homepage)}>
              <Globe size={14} /> Website <ArrowUpRight size={12} style={{ opacity: 0.6 }} />
            </button>
            {media.wikiUrl && (
              <button className="btn ghost" onClick={() => open(media.wikiUrl!)}>
                <BookOpen size={14} /> Wikipedia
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
        >
          <img src={hero.src} alt={hero.title} draggable={false} />
          <div className="cap">{hero.title}</div>
        </div>
      ) : (
        <div className="hero-shot" style={{ cursor: "default", display: "grid", placeItems: "center" }}>
          <div style={{ color: "var(--text-3)", fontSize: 13 }}>
            No screenshot available for this image yet.
          </div>
        </div>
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
                  <div className="shot" key={s.src} onClick={() => setShot(s)}>
                    <img src={s.src} alt={s.title} loading="lazy" draggable={false} />
                  </div>
                ))}
              </div>
            </div>
          )}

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
            <div className="fact">
              <span className="k">Base</span>
              <span className="v">{distro.family}</span>
            </div>
            <div className="fact">
              <span className="k">Desktop</span>
              <span className="v">{distro.desktop}</span>
            </div>
            <div className="fact">
              <span className="k">Packages</span>
              <span className="v">{facts.packageManager}</span>
            </div>
            <div className="fact">
              <span className="k">Releases</span>
              <span className="v">{facts.releaseModel}</span>
            </div>
            <div className="fact">
              <span className="k">Architecture</span>
              <span className="v">{facts.architecture}</span>
            </div>
            <div className="fact">
              <span className="k">Init</span>
              <span className="v">{facts.init}</span>
            </div>
            <div className="fact">
              <span className="k">Install</span>
              <span className="v">{facts.installer}</span>
            </div>
            <div className="fact">
              <span className="k">Download</span>
              <span className="v">{formatSize(distro.size_mb)}</span>
            </div>
            <div className="fact">
              <span className="k">Machine</span>
              <span className="v">
                {Math.round(distro.memory_mb / 1024)} GB RAM · {distro.disk_gb} GB disk
              </span>
            </div>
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

      {shot && (
        <div className="lightbox" onClick={() => setShot(null)}>
          <button className="close" onClick={() => setShot(null)}>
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

