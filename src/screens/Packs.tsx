import { useEffect, useMemo, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { Channel } from "@tauri-apps/api/core";
import {
  AlertTriangle,
  Boxes,
  Check,
  Download,
  Loader2,
  RefreshCw,
  Search,
  ShieldCheck,
  Trash2,
  X,
} from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import { navigate } from "../lib/router";
import { DidYouKnow } from "../components/DidYouKnow";
import { HelpButton } from "../components/HelpButton";
import { useEscapeKey } from "../lib/useEscape";
import type { HostCapacity, Pack, PackEvent, PackVariant, RolePresetInfo } from "../types";

type ActionState = "installing" | "updating" | "uninstalling" | "error" | "remove-error";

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
  const [hostCap, setHostCap] = useState<HostCapacity | null>(null);
  const [removing, setRemoving] = useState<Pack | null>(null);
  const [rolePresets, setRolePresets] = useState<RolePresetInfo[]>([]);

  const target = vms.find((v) => v.id === vmId);
  const targetRunning = target?.running ?? false;
  const rolePreset = rolePresets.find((r) => r.id === target?.role);
  const rolePacks = new Set(rolePreset?.packs ?? []);

  useEffect(() => {
    api.listPacks().then(setPacks).catch(() => {});
    api.hostCapacity().then(setHostCap).catch(() => {});
    api.listRolePresets().then(setRolePresets).catch(() => {});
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
        if (full.disk_mb > freeMb) {
          const lite = p.variants.find((v) => v.id === "lite");
          if (lite && lite.disk_mb <= freeMb) {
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
    const priority = ["starter", "containers", "rust", "gamedev", "study", "security", "data-ai", "electronics", "video", "server", "docker", "design3d"];
    const available = packs.filter((p) => !installed.has(p.id));
    if (available.length === 0) return out;
    const free = freeMb; // MB of free space inside Linux
    const hostMb = hostCap?.memory_mb ?? 0;
    const hostGb = hostMb / 1024;
    const hostLowMem = hostCap != null && hostMb < 8192;
    const hostLowDisk = hostCap != null && hostCap.disk_free_mb > 0 && hostCap.disk_free_mb < 20 * 1024;
    const vmMemMb = target?.memory_mb ?? 4096;
    const buildHeavy = ["rust", "gamedev", "data-ai", "design3d"];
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
        let reason = "Fits comfortably on this machine";
        if (hostLowMem) {
          reason = `Lightweight pick (this PC has ${hostCap ? hostGb.toFixed(0) : "8"} GB RAM)`;
        } else if (hostLowDisk) {
          reason = hostCap
            ? `Modest size - keeps host disk headroom (${Math.round(hostCap.disk_free_mb / 1024)} GB free on this PC)`
            : reason;
        } else if (vmMemMb < 4096 && p.id !== "starter" && p.id !== "security" && p.id !== "study") {
          reason = `Good for a ${Math.round(vmMemMb / 1024)} GB machine`;
        } else if (
          buildHeavy.includes(p.id) &&
          hostCap &&
          hostCap.cpus >= 8 &&
          hostMb >= 16 * 1024
        ) {
          reason = `Good fit for this ${hostCap.cpus}-thread / ${hostGb.toFixed(0)} GB PC`;
        }
        out[p.id] = reason;
        added += 1;
      } else if (lite && free >= lite.disk_mb + 64) {
        out[p.id] = `Suggested with Lite (${formatMb(lite.disk_mb)} fits ${formatMb(free)} free inside Linux)`;
        added += 1;
      }
    }
    return out;
  }, [packs, installed, freeMb, targetRunning, hostCap, target]);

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
        `This needs about ${formatMb(variant.disk_mb)} inside Linux` +
        (freeMb != null ? `; ${formatMb(freeMb)} free.` : ".") +
        `\n\n` +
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

  const performUninstall = async (pack: Pack, deepClean: boolean) => {
    if (!vmId || busy) return;
    setState((s) => ({ ...s, [pack.id]: "uninstalling" }));
    setLog({ pack: pack.name, line: deepClean ? "Starting deep clean…" : "Starting (keeping shared dependencies)…" });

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
          toast(
            deepClean
              ? `${pack.name} pack was removed from Linux with a deep clean`
              : `${pack.name} pack was removed from Linux (shared dependencies kept)`,
            "success",
          );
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
      await api.uninstallPack(vmId, pack.id, deepClean, channel);
    } catch (e) {
      setState((s) => ({ ...s, [pack.id]: "remove-error" }));
      toast(String(e), "error");
      setLog(null);
    }
  };

  const update = async (pack: Pack) => {
    if (!vmId || busy) return;
    const yes = await ask(
      `Update the “${pack.name}” pack inside ${target?.name ?? "this Linux machine"}?\n\n` +
        `AnyOS refreshes the package lists and upgrades only this pack's packages that are already installed. ` +
        `Only changed packages are downloaded; the full pack measures about ${formatMb(pack.download_mb)} download / ${formatMb(pack.disk_mb)} inside Linux.`,
      { title: "Update Workbench Pack", kind: "info" },
    );
    if (!yes) return;
    setState((s) => ({ ...s, [pack.id]: "updating" }));
    setLog({ pack: pack.name, line: "Checking for updates…" });
    const channel = new Channel<PackEvent>();
    channel.onmessage = (event) => {
      if (event.done) {
        setLog(null);
        if (event.ok) {
          setState((s) => {
            const next = { ...s };
            delete next[pack.id];
            return next;
          });
          toast(`${pack.name} pack is up to date`, "success");
          setRefreshKey((k) => k + 1);
        } else {
          setState((s) => ({ ...s, [pack.id]: "error" }));
          toast(`${pack.name} pack could not be updated`, "error");
        }
        return;
      }
      setLog({ pack: pack.name, line: event.line });
    };
    try {
      await api.updatePack(vmId, pack.id, channel);
    } catch (e) {
      setState((s) => ({ ...s, [pack.id]: "error" }));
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
          const working = st === "installing" || st === "updating" || st === "uninstalling";
          const variant = variantOf(pack);
          const spaceShort =
            !isInstalled && freeMb != null && variant.disk_mb > freeMb;
          const hasVariants = pack.variants.length > 1;
          const label = variant.id === "full" ? pack.name : `${pack.name} (${variant.name})`;
          return (
            <div key={pack.id} className="app-card pack-card">
              <div className="app-card-head">
                <div className="app-name">
                  {pack.name}
                  {rolePacks.has(pack.id) && (
                    <span
                      className="recommend-badge"
                      title={`Recommended for the ${rolePreset?.name} role preset`}
                      data-role-recommended={pack.id}
                    >
                      For {rolePreset?.name}
                    </span>
                  )}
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
              {spaceShort && (
                <div className="pack-space-warn" role="status">
                  <AlertTriangle size={12} />
                  Needs about {formatMb(variant.disk_mb)} inside Linux; only {formatMb(freeMb ?? 0)} free.
                  {hasVariants ? " Choose Lite or" : ""} Grow the disk in Tune if needed.
                </div>
              )}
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
                    {st === "uninstalling" ? "Removing" : st === "updating" ? "Updating" : "Installing"}
                  </button>
                ) : isInstalled ? (
                  <div className="pack-installed-actions">
                    <span className="app-done">
                      <Check size={14} /> Installed
                    </span>
                    <button
                      className="btn sm ghost"
                      onClick={() => void update(pack)}
                      disabled={busy}
                      title={`Check for updates to this pack's packages (download at most ${formatMb(pack.download_mb)})`}
                      aria-label={`Update the ${pack.name} pack`}
                    >
                      <RefreshCw size={13} /> Update
                    </button>
                    <button
                      className="btn sm ghost"
                      onClick={() => setRemoving(pack)}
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

      {removing && (
        <PackRemoveModal
          pack={removing}
          machineName={target?.name ?? "this Linux machine"}
          busy={busy}
          onCancel={() => setRemoving(null)}
          onConfirm={(deepClean) => {
            const pack = removing;
            setRemoving(null);
            void performUninstall(pack, deepClean);
          }}
        />
      )}
    </div>
  );
}

function PackRemoveModal({
  pack,
  machineName,
  busy,
  onCancel,
  onConfirm,
}: {
  pack: Pack;
  machineName: string;
  busy: boolean;
  onCancel: () => void;
  onConfirm: (deepClean: boolean) => void;
}) {
  const [deepClean, setDeepClean] = useState(false);
  useEscapeKey(onCancel, !busy);
  return (
    <div
      className="overlay"
      style={{ zIndex: 640 }}
      onMouseDown={(e) => e.target === e.currentTarget && !busy && onCancel()}
    >
      <div
        className="modal fade-in"
        role="dialog"
        aria-modal="true"
        aria-labelledby="pack-remove-title"
        style={{ maxWidth: 500 }}
      >
        <div className="modal-head">
          <div className="modal-title" id="pack-remove-title">
            Remove {pack.name}?
          </div>
          <div className="modal-sub">
            Choose how thoroughly to clean up inside {machineName}. Only packages installed by
            this pack can be removed; packages that came with Linux or are needed by another
            installed pack are always kept.
          </div>
        </div>
        <div className="modal-body">
          <div className="pack-remove-options" role="radiogroup" aria-label="Uninstall cleanup mode">
            <label className={`pack-remove-option ${!deepClean ? "active" : ""}`}>
              <input
                type="radio"
                name="pack-remove-mode"
                checked={!deepClean}
                disabled={busy}
                onChange={() => setDeepClean(false)}
              />
              <div>
                <b>Keep shared dependencies (recommended)</b>
                <span>
                  Removes only the packages this pack installed. Dependencies that other tools
                  or packs might use stay installed, so nothing else breaks.
                </span>
              </div>
            </label>
            <label className={`pack-remove-option ${deepClean ? "active" : ""}`}>
              <input
                type="radio"
                name="pack-remove-mode"
                checked={deepClean}
                disabled={busy}
                onChange={() => setDeepClean(true)}
              />
              <div>
                <b>Deep clean</b>
                <span>
                  Also runs apt autoremove to remove dependencies nothing else needs. Frees
                  more disk space, but can remove packages installed outside AnyOS that are no
                  longer required.
                </span>
              </div>
            </label>
          </div>
        </div>
        <div className="modal-foot">
          <button type="button" className="btn ghost" onClick={onCancel} disabled={busy}>
            Cancel
          </button>
          <button
            type="button"
            className="btn danger"
            onClick={() => onConfirm(deepClean)}
            disabled={busy}
          >
            <Trash2 size={14} /> {deepClean ? "Deep clean & remove" : "Remove pack"}
          </button>
        </div>
      </div>
    </div>
  );
}
