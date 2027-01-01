import { useEffect, useMemo, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { Channel } from "@tauri-apps/api/core";
import {
  Check,
  CheckCircle2,
  Download,
  Loader2,
  PackageOpen,
  Play,
  RefreshCw,
  Replace,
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
import { LinuxAlternativesModal } from "../components/LinuxAlternativesModal";
import type { AppCatalogCheck, AppEntry, AppEvent } from "../types";

type ActionState =
  | "installing"
  | "updating"
  | "removing"
  | "done"
  | "error"
  | "remove-error";

function formatMb(mb: number): string {
  if (mb >= 1024) return `${(mb / 1024).toFixed(1)} GB`;
  return `${Math.round(mb)} MB`;
}

function formatSpace(mb: number): string {
  if (!Number.isFinite(mb) || mb <= 0) return "0 MB";
  if (mb >= 1024) return `${(mb / 1024).toFixed(1)} GB`;
  return `${Math.round(mb)} MB`;
}

/**
 * A curated catalog that installs, updates and uninstalls software inside a
 * running machine with its own package manager. Install records live in the
 * guest (~/.local/share/anyos/apps), so Installed state survives restarts and
 * uninstall removes only packages that were added for the app.
 */
export function Apps() {
  const vms = useStore((s) => s.vms);
  const toast = useStore((s) => s.toast);
  const running = vms.filter((v) => v.running && !v.builder);

  const [vmId, setVmId] = useState<string | null>(null);
  const [apps, setApps] = useState<AppEntry[]>([]);
  const [cat, setCat] = useState("All");
  const [q, setQ] = useState("");
  const [state, setState] = useState<Record<string, ActionState>>({});
  const [installed, setInstalled] = useState<Set<string>>(new Set());
  const [checking, setChecking] = useState(false);
  const [refreshKey, setRefreshKey] = useState(0);
  const [log, setLog] = useState<{ app: string; line: string } | null>(null);
  const [flatpakReady, setFlatpakReady] = useState<boolean | null>(null);
  const [alternativesOpen, setAlternativesOpen] = useState(false);
  const [catalogCheck, setCatalogCheck] = useState<AppCatalogCheck | null>(null);
  const [checkingCatalog, setCheckingCatalog] = useState(false);

  useEffect(() => {
    api.listApps().then(setApps).catch(() => {});
  }, []);

  useEffect(() => {
    if (!vmId && running.length) setVmId(running[0].id);
    if (vmId && !running.some((v) => v.id === vmId) && running.length) {
      setVmId(running[0].id);
    }
  }, [running, vmId]);

  useEffect(() => {
    setState({});
    setLog(null);
    setCatalogCheck(null);
  }, [vmId]);

  const target = vms.find((v) => v.id === vmId);
  const targetRunning = target?.running ?? false;
  const aptTarget = target
    ? /workbench|ubuntu|debian|mint|kali|pop|zorin/i.test(
        `${target.distro_id} ${target.distro_name}`,
      )
    : false;

  // Check once per machine (and after setup) whether Flatpak + Flathub is ready.
  useEffect(() => {
    if (!vmId || !targetRunning) {
      setFlatpakReady(null);
      return;
    }
    let cancelled = false;
    api
      .flatpakStatus(vmId)
      .then((ready) => {
        if (!cancelled) setFlatpakReady(ready);
      })
      .catch(() => {
        if (!cancelled) setFlatpakReady(null);
      });
    return () => {
      cancelled = true;
    };
  }, [vmId, targetRunning, refreshKey]);

  // Read install records from the machine. Poll slowly while the page is open
  // so a machine that was still booting catches up, and refresh after actions.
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
        const ids = await api.listInstalledApps(vmId);
        if (!cancelled) setInstalled(new Set(ids));
      } catch {
        /* machine may be starting or stopping */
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
    () => ["All", ...Array.from(new Set(apps.map((a) => a.category)))],
    [apps],
  );

  const visible = useMemo(() => {
    const needle = q.trim().toLowerCase();
    return apps.filter(
      (a) =>
        (cat === "All" || a.category === cat) &&
        (!needle ||
          a.name.toLowerCase().includes(needle) ||
          a.description.toLowerCase().includes(needle)),
    );
  }, [apps, cat, q]);

  const busy = log !== null;

  const runAction = async (
    app: AppEntry,
    action: "install" | "update" | "remove",
  ): Promise<void> => {
    if (!vmId || busy) return;
    const machineId = vmId;
    setState((s) => ({ ...s, [app.id]: action === "install" ? "installing" : action === "update" ? "updating" : "removing" }));
    setLog({ app: app.name, line: "Starting…" });

    const channel = new Channel<AppEvent>();
    channel.onmessage = (event) => {
      if (event.done) {
        setLog(null);
        if (event.ok) {
          setState((s) => {
            const next = { ...s };
            delete next[app.id];
            if (action === "install") next[app.id] = "done";
            return next;
          });
          if (action === "remove") {
            setInstalled((prev) => {
              const next = new Set(prev);
              next.delete(app.id);
              return next;
            });
          }
          const openAction =
            action === "install" && app.exec
              ? {
                  label: `Open ${app.name}`,
                  run: () => {
                    api
                      .launchApp(machineId, app.id)
                      .then((msg) => toast(msg, "success"))
                      .catch((e) => toast(String(e), "error"));
                  },
                }
              : undefined;
          toast(
            action === "install"
              ? app.exec
                ? `${app.name} is installed - where is it? Open it from here`
                : `${app.name} is installed (command-line tool - open a terminal to use it)`
              : action === "update"
                ? `${app.name} is up to date`
                : `${app.name} was removed`,
            "success",
            openAction,
          );
          setRefreshKey((k) => k + 1);
        } else {
          setState((s) => ({ ...s, [app.id]: action === "remove" ? "remove-error" : "error" }));
          toast(
            action === "install"
              ? `${app.name} could not be installed`
              : action === "update"
                ? `${app.name} could not be updated`
                : `${app.name} could not be removed`,
            "error",
          );
        }
        return;
      }
      setLog({ app: app.name, line: event.line });
    };

    try {
      if (action === "install") await api.installApp(vmId, app.id, channel);
      else if (action === "update") await api.updateApp(vmId, app.id, channel);
      else await api.uninstallApp(vmId, app.id, channel);
    } catch (e) {
      setState((s) => ({ ...s, [app.id]: action === "remove" ? "remove-error" : "error" }));
      toast(String(e), "error");
      setLog(null);
    }
  };

  const install = async (app: AppEntry) => {
    if (!vmId) {
      toast("Start a machine first - apps install inside it", "info");
      return;
    }
    const machine = vms.find((v) => v.id === vmId);
    let spaceNote = "";
    const [preview, report] = await Promise.all([
      api.previewAppInstall(vmId, app.id).catch(() => null),
      api.storageReport(vmId).catch(() => null),
    ]);
    if (preview && preview.missing.length > 0) {
      toast(`${app.name}: ${preview.note}`, "error");
      return;
    }
    if (preview?.already_installed) {
      spaceNote =
        "\n\nAll packages for this app are already installed - no download is needed.";
    } else if (preview?.known) {
      const needDisk = preview.disk_mb > 0 ? preview.disk_mb : preview.download_mb;
      spaceNote = `\n\nThis needs about ${formatSpace(preview.download_mb)} to download.`;
      if (report && report.total_mb > 0) {
        spaceNote += ` This needs about ${formatSpace(needDisk)} inside Linux; ${formatSpace(report.free_mb)} free.`;
        if (preview.disk_mb > report.free_mb) {
          spaceNote +=
            " That is not enough room for this app right now - choose a Lite alternative or extend the disk in Tune. AnyOS can also offer to grow the disk when space runs low.";
        } else if (report.low) {
          spaceNote +=
            " Free space is getting low; AnyOS can offer to extend the disk when space runs low.";
        }
      } else {
        spaceNote += ` It uses about ${formatSpace(needDisk)} inside Linux.`;
      }
    } else if (preview?.note) {
      spaceNote = `\n\n${preview.note}`;
      if (report && report.total_mb > 0) {
        spaceNote += ` Free space inside Linux right now: ${formatSpace(report.free_mb)}.`;
      }
    } else if (report && report.total_mb > 0) {
      spaceNote = `\n\nFree space inside Linux right now: ${formatSpace(report.free_mb)}.`;
      if (report.low) {
        spaceNote +=
          " That is low - a large app may need more room. AnyOS can offer to extend the disk when space runs low.";
      }
    }
    const yes = await ask(
      `Install ${app.name} inside ${machine?.name ?? "the Linux machine"}?\n\nThe machine will download and install: ${app.packages.join(", ")}. This needs internet access inside Linux.${spaceNote}`,
      { title: `Install ${app.name}`, kind: "info" },
    );
    if (!yes) return;
    await runAction(app, "install");
  };

  const runCatalogCheck = async () => {
    if (!vmId || checkingCatalog || busy) return;
    setCheckingCatalog(true);
    try {
      const res = await api.checkAppCatalog(vmId);
      setCatalogCheck(res);
      toast(
        res.ok
          ? "Catalog check passed - all package names are available"
          : "Catalog check found package names to review",
        res.ok ? "success" : "info",
      );
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setCheckingCatalog(false);
    }
  };

  const update = async (app: AppEntry) => {
    if (!vmId) return;
    const yes = await ask(
      `Check for updates to ${app.name} and install them inside ${vms.find((v) => v.id === vmId)?.name ?? "the Linux machine"}?\n\nAnyOS will refresh the package lists and upgrade only this app's packages (${app.packages.join(", ")}).`,
      { title: `Update ${app.name}`, kind: "info" },
    );
    if (!yes) return;
    await runAction(app, "update");
  };

  const remove = async (app: AppEntry) => {
    if (!vmId) return;
    const yes = await ask(
      `Uninstall ${app.name} from ${vms.find((v) => v.id === vmId)?.name ?? "the Linux machine"}?\n\nOnly packages that were added when you installed this app are removed. Tools that came with Linux and unused dependencies are kept safe.`,
      { title: `Uninstall ${app.name}`, kind: "warning" },
    );
    if (!yes) return;
    await runAction(app, "remove");
  };

  const setupFlatpak = async () => {
    if (!vmId || busy || flatpakReady) return;
    const yes = await ask(
      `Set up Flatpak and the Flathub catalog inside ${target?.name ?? "this Linux machine"}?\n\n` +
        "AnyOS installs the flatpak package with apt and adds the public Flathub remote. " +
        "Needs internet inside Linux. Once ready you can install apps from Flathub, for example:\n" +
        "flatpak install flathub org.gimp.GIMP",
      { title: "Set up Flatpak + Flathub", kind: "info" },
    );
    if (!yes) return;
    const machineId = vmId;
    setLog({ app: "Flatpak", line: "Starting..." });
    const channel = new Channel<AppEvent>();
    channel.onmessage = (event) => {
      if (event.done) {
        setLog(null);
        if (event.ok) {
          setFlatpakReady(true);
          toast("Flatpak and Flathub are ready inside Linux", "success");
          setRefreshKey((k) => k + 1);
        } else {
          toast("Flatpak setup failed - read the last messages and try again", "error");
        }
        return;
      }
      setLog({ app: "Flatpak", line: event.line });
    };
    try {
      await api.setupFlatpak(machineId, channel);
    } catch (e) {
      setLog(null);
      toast(String(e), "error");
    }
  };

  return (
    <div className="page fade-in">
      <div className="page-head">
        <div>
          <div className="page-title">Apps</div>
          <div className="page-sub">
            Install, update and uninstall software inside a running machine — no
            terminal commands, no copy-paste.
          </div>
        </div>
        <div className="apps-target">
          {running.length === 0 ? (
            <button className="btn sm" onClick={() => navigate({ name: "library" })}>
              <Play size={13} /> Start a machine first
            </button>
          ) : (
            <>
              <span className="apps-target-label">Manage in</span>
              <select
                className="input apps-select"
                aria-label="Install apps into machine"
                value={vmId ?? ""}
                onChange={(e) => setVmId(e.target.value)}
              >
                {running.map((v) => (
                  <option key={v.id} value={v.id}>
                    {v.name}
                  </option>
                ))}
              </select>
            </>
          )}
          <button
            type="button"
            className="btn sm ghost"
            onClick={() => setAlternativesOpen(true)}
            title="Type a Windows app and see the Linux alternative"
          >
            <Replace size={13} /> Linux alternatives
          </button>
          <HelpButton topic="anyos" />
        </div>
      </div>

      {running.length === 0 && (
        <div className="apps-note">
          <PackageOpen size={16} />
          <div>
            <b>Apps need a running machine.</b>
            <span>
              Start one from the Library, then come back — everything here installs
              inside it, not on Windows.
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
            aria-label="Search apps"
            placeholder="Search apps…"
            value={q}
            onChange={(e) => setQ(e.target.value)}
          />
        </div>
        <div className="chips" role="group" aria-label="App categories">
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
        <button
          type="button"
          className="btn sm ghost"
          onClick={() => void runCatalogCheck()}
          disabled={!vmId || !targetRunning || !aptTarget || checkingCatalog || busy}
          title="Refresh package lists and check that every catalog package name still exists in this machine's repositories"
        >
          {checkingCatalog ? (
            <>
              <Loader2 size={13} className="spin" /> Checking…
            </>
          ) : (
            <>
              <ShieldCheck size={13} /> Check catalog
            </>
          )}
        </button>
      </div>

      {catalogCheck && (
        <div className={`catalog-check ${catalogCheck.ok ? "ok" : "warn"}`} role="status">
          <ShieldCheck size={14} />
          <span>{catalogCheck.note}</span>
          <button
            type="button"
            className="toast-close"
            aria-label="Dismiss catalog check result"
            onClick={() => setCatalogCheck(null)}
          >
            <X size={13} />
          </button>
        </div>
      )}

      {targetRunning && aptTarget && (
        <div className="flatpak-strip">
          <div>
            <b>
              <PackageOpen size={14} /> Flatpak apps &amp; Flathub
            </b>
            <span>
              Add the Flathub catalog to install thousands more apps from a terminal. One click
              installs Flatpak with apt and adds the public remote.
            </span>
          </div>
          {flatpakReady ? (
            <span className="flatpak-ready">
              <CheckCircle2 size={14} /> Flatpak + Flathub ready
            </span>
          ) : (
            <button
              type="button"
              className="btn sm"
              onClick={() => void setupFlatpak()}
              disabled={busy || flatpakReady === null}
            >
              {flatpakReady === null ? (
                <>
                  <Loader2 size={13} className="spin" /> Checking
                </>
              ) : (
                <>
                  <Download size={13} /> Set up Flatpak + Flathub
                </>
              )}
            </button>
          )}
        </div>
      )}

      <div className="apps-grid">
        {visible.map((app) => {
          const st = state[app.id];
          const persisted = targetRunning && installed.has(app.id);
          const isInstalled = persisted || st === "done";
          const working = st === "installing" || st === "updating" || st === "removing";
          return (
            <div key={app.id} className="app-card">
              <div className="app-card-head">
                <div className="app-name">{app.name}</div>
                <span className="app-cat">{app.category}</span>
              </div>
              <div className="app-desc">{app.description}</div>
              <div className="app-foot">
                <span className="app-pkg">{app.packages.join(" ")}</span>
                {working ? (
                  <button className="btn sm" disabled>
                    <Loader2 size={13} className="spin" />
                    {st === "installing" ? "Installing" : st === "updating" ? "Updating" : "Removing"}
                  </button>
                ) : isInstalled ? (
                  <div className="pack-installed-actions">
                    <span className="app-done">
                      <Check size={14} /> Installed
                    </span>
                    {persisted && (
                      <>
                        <button
                          className="btn sm ghost"
                          onClick={() => void update(app)}
                          disabled={busy || !vmId}
                          title={`Update ${app.name}`}
                          aria-label={`Update ${app.name}`}
                        >
                          {st === "error" ? <X size={13} /> : <RefreshCw size={13} />}
                          Update
                        </button>
                        <button
                          className="btn sm ghost"
                          onClick={() => void remove(app)}
                          disabled={busy || !vmId}
                          title={`Uninstall ${app.name}`}
                          aria-label={`Uninstall ${app.name}`}
                        >
                          {st === "remove-error" ? <X size={13} /> : <Trash2 size={13} />}
                          {st === "remove-error" ? "Retry remove" : "Uninstall"}
                        </button>
                      </>
                    )}
                  </div>
                ) : st === "error" ? (
                  <button className="btn sm" onClick={() => void install(app)} disabled={busy}>
                    <X size={13} /> Retry
                  </button>
                ) : (
                  <button
                    className="btn sm"
                    onClick={() => void install(app)}
                    disabled={busy || !vmId || checking}
                  >
                    {checking ? (
                      <>
                        <Loader2 size={13} className="spin" /> Checking
                      </>
                    ) : (
                      <>
                        <Download size={13} /> Install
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
            <DidYouKnow seed={visible.length + 5} />
          </div>
        )}
      </div>

      {log && (
        <div className="apps-log" role="status" aria-live="polite">
          <Loader2 size={14} className="spin" />
          <b>{log.app}</b>
          <span>{log.line || "Working…"}</span>
        </div>
      )}

      <div className="apps-foot-note">
        <ShieldCheck size={14} /> Packages come from the machine's own signed repositories.
        Installed state is saved inside the machine and survives restarts; uninstall removes only
        packages added for that app.{" "}
        {target ? `Target: ${target.name}.` : ""}
      </div>

      {alternativesOpen && (
        <LinuxAlternativesModal
          onClose={() => setAlternativesOpen(false)}
          onShowInApps={(query) => {
            setCat("All");
            setQ(query);
          }}
        />
      )}
    </div>
  );
}
