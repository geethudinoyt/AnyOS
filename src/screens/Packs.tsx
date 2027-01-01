import { useEffect, useMemo, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { Channel } from "@tauri-apps/api/core";
import { Boxes, Check, Download, Loader2, Search, ShieldCheck, Trash2, X } from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import { navigate } from "../lib/router";
import { DidYouKnow } from "../components/DidYouKnow";
import { HelpButton } from "../components/HelpButton";
import type { Pack, PackEvent, PackVariant } from "../types";

type ActionState = "installing" | "uninstalling" | "error" | "remove-error";

function formatMb(mb: number): string {
  if (mb >= 1024) return `${(mb / 1024).toFixed(1)} GB`;
  return `${Math.round(mb)} MB`;
}

/**
 * Optional Workbench Packs. The default Workbench stays small enough for the
 * release asset limit; heavier specialist toolchains are installed on demand
 * inside the Linux machine after the person confirms the size and packages.
 * Large packs also offer a smaller "Lite" variant for machines with less free
 * disk space. Installed state is read back from the machine, so it survives
 * restarts.
 */
export function Packs() {
  const vms = useStore((s) => s.vms);
  const toast = useStore((s) => s.toast);
  const running = vms.filter((v) => v.running && !v.builder);
  const aptMachines = running.filter((v) =>
    /workbench|ubuntu|debian|mint|kali|pop|zorin/i.test(`${v.distro_id} ${v.distro_name}`),
  );

  const [vmId, setVmId] = useState<string | null>(null);
  const [packs, setPacks] = useState<Pack[]>([]);
  const [cat, setCat] = useState("All");
  const [q, setQ] = useState("");
  const [state, setState] = useState<Record<string, ActionState>>({});
  const [installed, setInstalled] = useState<Set<string>>(new Set());
  const [checking, setChecking] = useState(false);
  const [refreshKey, setRefreshKey] = useState(0);
  const [log, setLog] = useState<{ pack: string; line: string } | null>(null);
  const [variantByPack, setVariantByPack] = useState<Record<string, string>>({});
  const [freeMb, setFreeMb] = useState<number | null>(null);

  const target = vms.find((v) => v.id === vmId);
  const targetRunning = target?.running ?? false;

  useEffect(() => {
    api.listPacks().then(setPacks).catch(() => {});
  }, []);

  useEffect(() => {
    if ((!vmId || !aptMachines.some((v) => v.id === vmId)) && aptMachines.length) {
      setVmId(aptMachines[0].id);
    }
  }, [aptMachines, vmId]);

  useEffect(() => {
    setState({});
    setLog(null);
  }, [vmId]);

  // Free space inside Linux drives Lite suggestions and Pack recommendations.
  useEffect(() => {
    if (!vmId || !targetRunning) {
      setFreeMb(null);
      return;
    }
    let cancelled = false;
    const load = () => {
      api
        .storageReport(vmId)
        .then((r) => {
          if (!cancelled) setFreeMb(r.total_mb > 0 ? r.free_mb : null);
        })
        .catch(() => {
          if (!cancelled) setFreeMb(null);
        });
    };
    load();
    const t = window.setInterval(load, 10000);
    return () => {
      cancelled = true;
      window.clearInterval(t);
    };
  }, [vmId, targetRunning, refreshKey]);

  // Suggest Lite automatically for large packs when the full variant would
  // not fit; never override an explicit choice.
  useEffect(() => {
    if (freeMb == null) return;
    setVariantByPack((prev) => {
      let changed = false;
      const next = { ...prev };
      for (const p of packs) {
        if (next[p.id] || p.variants.length < 2) continue;
        const full = p.variants[0];
        if (full.disk_mb * 1024 > freeMb) {
          const lite = p.variants.find((v) => v.id === "lite");
          if (lite && lite.disk_mb * 1024 <= freeMb) {
            next[p.id] = "lite";
            changed = true;
          }
        }
      }
      return changed ? next : prev;
    });
  }, [packs, freeMb]);

  const recommendations = useMemo(() => {
    const out: Record<string, string> = {};
    if (!targetRunning) return out;
    const priority = ["starter", "containers", "data-ai", "rust", "gamedev", "study", "electronics", "video", "server", "security", "docker", "design3d"];
    const available = packs.filter((p) => !installed.has(p.id));
    if (available.length === 0) return out;
    const free = freeMb; // MB of free space inside Linux
    const ordered = [...available].sort((a, b) => {
      const ai = priority.indexOf(a.id);
      const bi = priority.indexOf(b.id);
      return (ai < 0 ? 99 : ai) - (bi < 0 ? 99 : bi);
    });
    let added = 0;
    for (const p of ordered) {
      if (added >= 2) break;
      const full = p.variants[0];
      const lite = p.variants.find((v) => v.id === "lite");
      if (free == null) {
        if (installed.size === 0 && p.id === "starter") {
          out[p.id] = "Good first toolkit";
          added += 1;
        } else if (installed.size === 0 && p.id === "containers") {
          out[p.id] = "Good first toolkit";
          added += 1;
        }
        continue;
      }
      const comfortable = free >= full.disk_mb + 512;
      if (comfortable) {
        out[p.id] = "Fits comfortably on this machine";
        added += 1;
      } else if (lite && free >= lite.disk_mb + 64) {
        out[p.id] = `Suggested with Lite (${formatMb(lite.disk_mb)} fits your free space)`;
        added += 1;
      }
    }
    return out;
  }, [packs, installed, freeMb, targetRunning]);

  // Read installed markers from the guest. Poll while this page is open so a
  // machine that is still booting catches up, and refresh after every action.
  useEffect(() => {
    if (!vmId || !targetRunning) {
      setInstalled(new Set());
      setChecking(false);
      return;
    }
    let cancelled = false;
    const load = async (showChecking: boolean) => {
      if (showChecking) setChecking(true);
      try {
        const ids = await api.listInstalledPacks(vmId);
        if (!cancelled) setInstalled(new Set(ids));
      } catch {
        /* transient while the machine starts or stops */
      } finally {
        if (!cancelled && showChecking) setChecking(false);
      }
    };
    void load(true);
    const timer = window.setInterval(() => void load(false), 6000);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [vmId, targetRunning, refreshKey]);

  const categories = useMemo(
    () => ["All", ...Array.from(new Set(packs.map((p) => p.category)))],
    [packs],
  );

  function variantOf(pack: Pack): PackVariant {
    return pack.variants.find((v) => v.id === variantByPack[pack.id]) ?? pack.variants[0];
  }

  const visible = useMemo(() => {
    const needle = q.trim().toLowerCase();
    return packs.filter(
      (p) =>
        (cat === "All" || p.category === cat) &&
        (!needle ||
          p.name.toLowerCase().includes(needle) ||
          p.blurb.toLowerCase().includes(needle) ||
          p.packages.some((pkg) => pkg.includes(needle)) ||
          p.variants.some((v) => v.packages.some((pkg) => pkg.includes(needle)))),
    );
  }, [packs, cat, q]);

  const busy = log !== null;

  const install = async (pack: Pack) => {
    if (!vmId || busy) {
      if (!vmId) toast("Start AnyOS Workbench or an Ubuntu/Debian machine first", "info");
      return;
    }
    const variant = variantOf(pack);
    const label = variant.id === "full" ? pack.name : `${pack.name} (${variant.name})`;
    let spaceNote = "";
    try {
      const report = await api.storageReport(vmId);
      if (report.total_mb > 0) {
        spaceNote = ` Free space inside Linux right now: ${formatMb(report.free_mb)}.`;
        if (report.free_mb < variant.disk_mb) {
          spaceNote +=
            ` This variant needs about ${formatMb(variant.disk_mb)} — the machine may need more room.` +
            (pack.variants.length > 1
              ? ` Try the Lite variant, or let AnyOS extend the disk when space runs low.`
              : ` AnyOS can offer to extend the disk when space runs low.`);
        }
      }
    } catch {
      /* storage note is a bonus; install still works without it */
    }
    const yes = await ask(
      `Install the “${label}” pack inside ${target?.name ?? "this Linux machine"}?\n\n` +
        `Download: about ${formatMb(variant.download_mb)}. ` +
        `Disk space inside Linux after installation: about ${formatMb(variant.disk_mb)}.\n\n` +
        `Packages: ${variant.packages.join(", ")}\n\n` +
        `Needs internet inside Linux. Packages already present in the machine are skipped.${spaceNote}`,
      { title: "Install Workbench Pack", kind: "info" },
    );
    if (!yes) return;

    setState((s) => ({ ...s, [pack.id]: "installing" }));
    setLog({ pack: label, line: "Starting…" });

    const channel = new Channel<PackEvent>();
    channel.onmessage = (event) => {
      if (event.done) {
        setLog(null);
        if (event.ok) {
          setInstalled((prev) => new Set(prev).add(pack.id));
          setState((s) => {
            const next = { ...s };
            delete next[pack.id];
            return next;
          });
          toast(`${label} pack is installed inside Linux`, "success");
          setRefreshKey((k) => k + 1);
        } else {
          setState((s) => ({ ...s, [pack.id]: "error" }));
          toast(`${label} pack could not be installed`, "error");
        }
        return;
      }
      setLog({ pack: label, line: event.line });
    };

    try {
      await api.installPack(vmId, pack.id, variant.id, channel);
    } catch (e) {
      setState((s) => ({ ...s, [pack.id]: "error" }));
      toast(String(e), "error");
      setLog(null);
    }
  };

  const uninstall = async (pack: Pack) => {
    if (!vmId || busy) return;
    const yes = await ask(
      `Remove the “${pack.name}” pack from ${target?.name ?? "this Linux machine"}?\n\n` +
        `Only packages installed by this pack are removed. Packages that came with Workbench ` +
        `or are still needed by another installed pack are kept.`,
      { title: "Remove Workbench Pack", kind: "warning" },
    );
    if (!yes) return;

    setState((s) => ({ ...s, [pack.id]: "uninstalling" }));
    setLog({ pack: pack.name, line: "Starting…" });

    const channel = new Channel<PackEvent>();
    channel.onmessage = (event) => {
      if (event.done) {
        setLog(null);
        if (event.ok) {
          setInstalled((prev) => {
            const next = new Set(prev);
            next.delete(pack.id);
            return next;
          });
          setState((s) => {
            const next = { ...s };
            delete next[pack.id];
            return next;
          });
          toast(`${pack.name} pack was removed from Linux`, "success");
          setRefreshKey((k) => k + 1);
        } else {
          setState((s) => ({ ...s, [pack.id]: "remove-error" }));
          toast(`${pack.name} pack could not be removed`, "error");
        }
        return;
      }
      setLog({ pack: pack.name, line: event.line });
    };

    try {
      await api.uninstallPack(vmId, pack.id, channel);
    } catch (e) {
      setState((s) => ({ ...s, [pack.id]: "remove-error" }));
      toast(String(e), "error");
      setLog(null);
    }
  };

  return (
    <div className="page fade-in">
      <div className="page-head">
        <div>
          <div className="page-title">Packs</div>
          <div className="page-sub">
            Extra toolkits for Workbench — choose only what you need, installed inside Linux.
            {targetRunning && installed.size > 0
              ? ` ${installed.size} installed in ${target?.name ?? "this machine"}.`
              : ""}
          </div>
        </div>
        <div className="apps-target">
          {aptMachines.length === 0 ? (
            <button className="btn sm" onClick={() => navigate({ name: "library" })}>
              <Boxes size={13} /> Open Workbench first
            </button>
          ) : (
            <>
              <span className="apps-target-label">Install into</span>
              <select
                className="input apps-select"
                aria-label="Pack machine"
                value={vmId ?? ""}
                onChange={(e) => setVmId(e.target.value)}
              >
                {aptMachines.map((v) => (
                  <option key={v.id} value={v.id}>
                    {v.name}
                  </option>
                ))}
              </select>
            </>
          )}
          <HelpButton topic="anyos" />
        </div>
      </div>

      {aptMachines.length === 0 && (
        <div className="apps-note">
          <Boxes size={16} />
          <div>
            <b>Packs install inside a running Linux machine.</b>
            <span>
              Start AnyOS Workbench (or an Ubuntu/Debian-family machine) from the Library, then
              come back. Packs currently use apt-based Linux systems.
            </span>
          </div>
        </div>
      )}

      <div className="toolbar apps-toolbar">
        <div className="input-wrap">
          <Search size={15} aria-hidden="true" />
          <input
            className="input"
            type="search"
            aria-label="Search packs or packages"
            placeholder="Search packs or packages…"
            value={q}
            onChange={(e) => setQ(e.target.value)}
          />
        </div>
        <div className="chips" role="group" aria-label="Pack categories">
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

      <div className="apps-grid">
        {visible.map((pack) => {
          const st = state[pack.id];
          const isInstalled = targetRunning && installed.has(pack.id);
          const working = st === "installing" || st === "uninstalling";
          const variant = variantOf(pack);
          const hasVariants = pack.variants.length > 1;
          const label = variant.id === "full" ? pack.name : `${pack.name} (${variant.name})`;
          return (
            <div key={pack.id} className="app-card pack-card">
              <div className="app-card-head">
                <div className="app-name">
                  {pack.name}
                  {recommendations[pack.id] && (
                    <span className="recommend-badge" title={recommendations[pack.id]}>
                      Suggested
                    </span>
                  )}
                </div>
                <span className="app-cat">{pack.category}</span>
              </div>
              {recommendations[pack.id] && !isInstalled && (
                <div className="recommend-line">{recommendations[pack.id]}</div>
              )}
              <div className="app-desc">{variant.blurb}</div>
              {hasVariants && (
                <div
                  className="pack-variants"
                  role="group"
                  aria-label={`${pack.name} edition`}
                >
                  {pack.variants.map((v) => (
                    <button
                      key={v.id}
                      type="button"
                      className={`pack-variant ${variant.id === v.id ? "active" : ""}`}
                      aria-pressed={variant.id === v.id}
                      disabled={working || isInstalled}
                      onClick={() =>
                        setVariantByPack((prev) => ({ ...prev, [pack.id]: v.id }))
                      }
                      title={`${v.blurb} Download ${formatMb(v.download_mb)}; about ${formatMb(v.disk_mb)} inside Linux.`}
                    >
                      <b>{v.name}</b>
                      <span>
                        {formatMb(v.download_mb)} · {formatMb(v.disk_mb)} disk
                      </span>
                    </button>
                  ))}
                </div>
              )}
              <div className="pack-packages">
                {variant.packages.map((pkg) => (
                  <span className="pack-pkg" key={pkg}>
                    {pkg}
                  </span>
                ))}
              </div>
              <div className="app-foot">
                <span
                  className="pack-size"
                  title={`Measured on Debian 13 Workbench: about ${formatMb(variant.download_mb)} download, about ${formatMb(variant.disk_mb)} used inside Linux.`}
                >
                  {formatMb(variant.download_mb)} download · {formatMb(variant.disk_mb)} inside Linux
                </span>
                {working ? (
                  <button className="btn sm" disabled>
                    <Loader2 size={13} className="spin" />
                    {st === "uninstalling" ? "Removing" : "Installing"}
                  </button>
                ) : isInstalled ? (
                  <div className="pack-installed-actions">
                    <span className="app-done">
                      <Check size={14} /> Installed
                    </span>
                    <button
                      className="btn sm ghost"
                      onClick={() => uninstall(pack)}
                      disabled={busy}
                      title={`Remove the ${pack.name} pack`}
                      aria-label={`Remove the ${pack.name} pack`}
                    >
                      {st === "remove-error" ? (
                        <>
                          <X size={13} /> Retry remove
                        </>
                      ) : (
                        <>
                          <Trash2 size={13} /> Remove
                        </>
                      )}
                    </button>
                  </div>
                ) : st === "error" ? (
                  <button className="btn sm" onClick={() => install(pack)} disabled={busy}>
                    <X size={13} /> Retry
                  </button>
                ) : (
                  <button
                    className="btn sm"
                    onClick={() => install(pack)}
                    disabled={working || !vmId || checking || busy}
                    title={`Install ${label}`}
                    aria-label={`Install ${label}`}
                  >
                    {checking ? (
                      <>
                        <Loader2 size={13} className="spin" /> Checking
                      </>
                    ) : (
                      <>
                        <Download size={13} /> Install {hasVariants ? variant.name : ""}
                      </>
                    )}
                  </button>
                )}
              </div>
            </div>
          );
        })}
        {visible.length === 0 && (
          <div className="apps-empty">
            Nothing matches that search.
            <DidYouKnow seed={visible.length + 3} />
          </div>
        )}
      </div>

      {log && (
        <div className="apps-log" role="status" aria-live="polite">
          <Loader2 size={14} className="spin" />
          <b>{log.pack}</b>
          <span>{log.line || "Working…"}</span>
        </div>
      )}

      <div className="apps-foot-note">
        <ShieldCheck size={14} />
        Packs are installed or removed only after you confirm. They come from the Linux machine's
        own signed repositories and live inside that machine, never on Windows. Larger packs offer
        a Lite variant for smaller disks.
      </div>
    </div>
  );
}
