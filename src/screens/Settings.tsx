import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { Channel } from "@tauri-apps/api/core";
import {
  BatteryCharging,
  CheckCircle2,
  Cpu,
  FolderOpen,
  Save,
  ShieldCheck,
  SlidersHorizontal,
  HardDrive,
  RefreshCw,
  RotateCcw,
  Trash2,
  Eye,
  EyeOff,
  Terminal,
  History,
} from "lucide-react";
import { useStore } from "../lib/store";
import { navigate } from "../lib/router";
import { api } from "../lib/api";
import type {
  AppUpdateEvent,
  AppUpdateInfo,
  HostCapacity,
  PowerStatus,
  RecommendedResources,
  Settings as AppSettings,
  UpdateSigningInfo,
} from "../types";
import { ClipboardHistoryCard } from "../components/ClipboardHistoryCard";
import { SelfCare } from "../components/SelfCare";
import { MaintenanceCenter } from "../components/MaintenanceCenter";
import { HelpButton } from "../components/HelpButton";
import { TermHelp } from "../components/TermHelp";
import { ImageLibraryModal } from "../components/ImageLibraryModal";
import { AutomationCard } from "../components/AutomationCard";
import { ScheduleCard } from "../components/ScheduleCard";
import { useEscapeKey } from "../lib/useEscape";

export function Settings() {
  const qemu = useStore((s) => s.qemu);
  const refreshQemu = useStore((s) => s.refreshQemu);
  const toast = useStore((s) => s.toast);
  const settings = useStore((s) => s.settings);
  const saveSettings = useStore((s) => s.saveSettings);
  const vms = useStore((s) => s.vms);

  const [form, setForm] = useState<AppSettings | null>(settings);
  const [cap, setCap] = useState<HostCapacity | null>(null);
  const [saving, setSaving] = useState(false);
  const [shareRoot, setShareRoot] = useState("");
  const [dataDir, setDataDir] = useState("");
  const [version, setVersion] = useState("");
  const [checking, setChecking] = useState(false);
  const [confirmReset, setConfirmReset] = useState(false);
  const [resetting, setResetting] = useState(false);
  const [showPassword, setShowPassword] = useState(false);
  const [recommended, setRecommended] = useState<RecommendedResources | null>(null);
  const [power, setPower] = useState<PowerStatus | null>(null);
  const [showImages, setShowImages] = useState(false);
  useEscapeKey(() => setConfirmReset(false), confirmReset);
  const catalog = useStore((s) => s.catalog);
  const customCount = catalog.filter((d) => d.id.startsWith("custom-")).length;

  const doReset = async (machines: boolean) => {
    setResetting(true);
    try {
      const report = await api.resetAll(machines);
      const fresh = await api.getSettings();
      useStore.setState({ settings: fresh });
      await useStore.getState().refreshVms();
      await useStore.getState().refreshCatalog();
      setConfirmReset(false);
      toast(
        report.machines > 0
          ? `Reset complete — ${report.machines} machine(s) removed`
          : "Reset complete",
        "success",
      );
      navigate({ name: "library" });
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setResetting(false);
    }
  };
  const [available, setAvailable] = useState<AppUpdateInfo | null>(null);
  const [note, setNote] = useState("Check for a newer build.");
  const [updatePct, setUpdatePct] = useState<number | null>(null);
  const [installingUpdate, setInstallingUpdate] = useState(false);
  const [signing, setSigning] = useState<UpdateSigningInfo | null>(null);

  useEffect(() => setForm(settings), [settings]);

  useEffect(() => {
    api.shareRoot().then(setShareRoot).catch(() => {});
    api.dataDir().then(setDataDir).catch(() => {});
    api.recommendedResources().then(setRecommended).catch(() => {});
    api.updateSigningInfo().then(setSigning).catch(() => {});
    getVersion().then(setVersion).catch(() => {});
  }, []);

  // Re-read after an install or re-scan so the numbers match the engine card.
  useEffect(() => {
    api.hostCapacity().then(setCap).catch(() => {});
  }, [qemu]);

  // Live power source for the Power & performance card (AC, battery, saver).
  useEffect(() => {
    let alive = true;
    const load = () => {
      api
        .powerStatus()
        .then((p) => {
          if (alive) setPower(p);
        })
        .catch(() => {});
    };
    load();
    const timer = window.setInterval(load, 10000);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, []);

  const powerLabel = !power
    ? "Checking this PC's power source…"
    : power.source === "battery"
      ? `On battery${power.percent != null ? ` · ${power.percent}%` : ""}${power.saver ? " · battery saver on" : ""}`
      : power.has_battery
        ? `Plugged in${power.percent != null && power.percent < 100 ? ` · ${power.percent}%${power.charging ? ", charging" : ""}` : ""}${power.saver ? " · battery saver on" : ""}`
        : "Desktop / no battery · plugged in";

  const checkUpdates = async () => {
    setChecking(true);
    setAvailable(null);
    setUpdatePct(null);
    const channel = form?.update_channel ?? settings?.update_channel ?? "stable";
    const channelLabel = channel === "beta" ? "Beta" : "Stable";
    setNote(`Checking the ${channelLabel} channel…`);
    try {
      const found = await api.checkAppUpdate(channel);
      const channelNote = found.note ? ` ${found.note}` : "";
      if (found.available && found.version) {
        setAvailable(found);
        setNote(
          `Version ${found.version} is available on ${found.used_channel === "beta" ? "Beta" : "Stable"}.${channelNote}`,
        );
      } else {
        setNote(`You're on the latest version (${found.current_version}).${channelNote}`);
      }
    } catch (e) {
      setNote(`Could not reach the update server — ${String(e).slice(0, 160)}`);
    } finally {
      setChecking(false);
    }
  };

  const installUpdate = async () => {
    if (!available || !available.version || installingUpdate) return;
    setInstallingUpdate(true);
    setUpdatePct(0);
    setNote(`Downloading AnyOS ${available.version}…`);
    let total = 0;
    let done = 0;
    const channel = new Channel<AppUpdateEvent>();
    channel.onmessage = (event) => {
      if (event.stage === "downloading") {
        done = event.downloaded;
        total = event.total ?? total;
        if (total > 0) setUpdatePct(Math.min(100, (done / total) * 100));
      } else if (event.stage === "installing") {
        setUpdatePct(100);
        setNote("Downloaded and verified. Installing the update…");
      } else if (event.stage === "installed") {
        setUpdatePct(100);
        setNote(`AnyOS ${available.version} installed. AnyOS will restart to finish.`);
      } else if (event.stage === "error") {
        setNote(event.message ?? "The update could not be installed.");
      }
    };
    try {
      await api.installAppUpdate(available.channel, channel);
      setNote(`AnyOS ${available.version} installed. AnyOS will restart to finish.`);
    } catch (e) {
      setUpdatePct(null);
      setNote(String(e).slice(0, 200));
      toast(String(e), "error");
    } finally {
      setInstallingUpdate(false);
    }
  };

  const set = <K extends keyof AppSettings>(key: K, value: AppSettings[K]) =>
    setForm((f) => (f ? { ...f, [key]: value } : f));

  const dirty = form && settings && JSON.stringify(form) !== JSON.stringify(settings);

  const save = async () => {
    if (!form) return;
    setSaving(true);
    try {
      await saveSettings(form);
      toast("Settings saved", "success");
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="page fade-in">
      <div className="page-head">
        <div>
          <div className="page-title">Settings</div>
          <div className="page-sub">Account, defaults, shared folders and the engine</div>
        </div>
        <HelpButton topic="anyos" />
      </div>

      {form && (
        <>
          <div className="section-label">
            <ShieldCheck size={13} /> Account inside new machines
          </div>
          <form className="card settings-card" onSubmit={(e) => e.preventDefault()}>
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">Username</div>
                <div className="s">Created on first boot, with passwordless sudo.</div>
              </div>
              <input
                className="input settings-input"
                aria-label="Username inside new machines"
                value={form.guest_user}
                spellCheck={false}
                onChange={(e) => set("guest_user", e.target.value)}
              />
            </div>
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">Password</div>
                <div className="s">
                  Leave empty to generate a unique password per machine. Hover a machine's
                  name in the library to see it.
                </div>
              </div>
              <div className="settings-control">
                <input
                  className="input settings-input"
                  aria-label="Password inside new machines"
                  type={showPassword ? "text" : "password"}
                  value={form.guest_password}
                  placeholder="Generated per machine"
                  spellCheck={false}
                  autoComplete="new-password"
                  onChange={(e) => set("guest_password", e.target.value)}
                />
                <button
                  className="btn sm ghost"
                  type="button"
                  title={showPassword ? "Hide password" : "Show password"}
                  aria-label={showPassword ? "Hide password" : "Show password"}
                  onClick={() => setShowPassword((v) => !v)}
                >
                  {showPassword ? <EyeOff size={14} /> : <Eye size={14} />}
                </button>
              </div>
            </div>
            <div className="settings-note">
              Applies to machines created from now on. Existing machines keep the account
              they were built with.
            </div>
          </form>

          <div className="section-label">
            <SlidersHorizontal size={13} /> Defaults for new machines
          </div>
          <div className="card settings-card">
            <div className="settings-row" style={{ paddingTop: 14 }}>
              <div className="settings-label">
                <div className="k">Recommended for this PC</div>
                <div className="s">
                  {recommended
                    ? `${Math.round(recommended.memory_mb / 1024)} GB RAM · ${recommended.cpus} vCPU · ${recommended.disk_gb} GB disk — leaves room for Windows and still runs a real desktop.`
                    : "Sizing defaults to this PC's processors and memory."}
                </div>
              </div>
              <button
                className="btn sm"
                disabled={!recommended}
                onClick={() => {
                  if (!recommended) return;
                  setForm((f) =>
                    f
                      ? {
                          ...f,
                          default_memory_mb: recommended.memory_mb,
                          default_cpus: recommended.cpus,
                          default_disk_gb: recommended.disk_gb,
                        }
                      : f,
                  );
                  toast("Recommended defaults filled in — press Save changes to keep them", "info");
                }}
              >
                <RotateCcw size={13} /> Use recommended
              </button>
            </div>
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">Memory</div>
                <div className="s">2 GB runs a desktop; 8–16 GB for CAD and compilers.</div>
              </div>
              <div className="settings-control">
                <input
                  className="range"
                  type="range"
                  aria-label="Default memory in GB"
                  min={1024}
                  max={32768}
                  step={1024}
                  value={form.default_memory_mb}
                  onChange={(e) => set("default_memory_mb", Number(e.target.value))}
                />
                <span className="range-value">{Math.round(form.default_memory_mb / 1024)} GB</span>
              </div>
            </div>
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">Processors</div>
                <div className="s">More vCPUs help software rendering and builds.</div>
              </div>
              <div className="settings-control">
                <input
                  className="range"
                  type="range"
                  aria-label="Default processors"
                  min={1}
                  max={16}
                  step={1}
                  value={form.default_cpus}
                  onChange={(e) => set("default_cpus", Number(e.target.value))}
                />
                <span className="range-value">{form.default_cpus} vCPU</span>
              </div>
            </div>
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">Disk</div>
                <div className="s">Grows as it fills; the file stays small until used.</div>
              </div>
              <div className="settings-control">
                <input
                  className="range"
                  type="range"
                  aria-label="Default disk size in GB"
                  min={8}
                  max={200}
                  step={2}
                  value={form.default_disk_gb}
                  onChange={(e) => set("default_disk_gb", Number(e.target.value))}
                />
                <span className="range-value">{form.default_disk_gb} GB</span>
              </div>
            </div>
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">
                  Automatic storage extension <TermHelp id="auto-extend" label="Automatic storage extension" />
                </div>
                <div className="s">
                  When a running machine gets low on disk, extend its virtual disk and Linux
                  filesystem automatically if this PC has enough free space. Off by default:
                  AnyOS first asks with a notification naming the current task and the space it
                  needs. When off, approval is required before anything is resized.
                </div>
              </div>
              <input
                className="settings-check"
                aria-label="Extend machine storage automatically when low"
                type="checkbox"
                checked={form.auto_extend_storage}
                onChange={(e) => set("auto_extend_storage", e.target.checked)}
              />
            </div>
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">Fullscreen</div>
                <div className="s">
                  Entering a desktop takes the whole screen. Press Ctrl+Alt+Shift+Q (or use the
                  back arrow) to return to AnyOS.
                </div>
              </div>
              <input
                className="settings-check"
                aria-label="Open desktops in fullscreen by default"
                type="checkbox"
                checked={form.fullscreen_on_open}
                onChange={(e) => set("fullscreen_on_open", e.target.checked)}
              />
            </div>
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">Fit desktop to window</div>
                <div className="s">
                  When the AnyOS display changes size or enters fullscreen, ask Linux to switch
                  its desktop resolution to match (XRandR). Guests without XRandR keep their own
                  resolution. Per-machine display and 3D modes are in Tune on each machine.
                </div>
              </div>
              <input
                className="settings-check"
                aria-label="Fit the guest desktop resolution to the display window"
                type="checkbox"
                checked={form.auto_fit_resolution}
                onChange={(e) => set("auto_fit_resolution", e.target.checked)}
              />
            </div>
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">3D &amp; CUDA</div>
                <div className="s">
                  Each machine can use Hardware 3D (a native GL window with virgl) or the
                  software display (VNC), chosen in Tune on its card; Hardware 3D falls back to
                  VNC automatically when this PC cannot start it. For GPU compute and CUDA,
                  open GPU &amp; CUDA in the sidebar — it runs natively on this PC&apos;s NVIDIA
                  GPU in a managed environment.
                </div>
              </div>
              <span className="status-pill">Per machine in Tune</span>
            </div>
          </div>

          <div className="section-label">
            <FolderOpen size={13} /> Shared folders
          </div>
          <div className="card settings-card">
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">Folder on this PC</div>
                <div className="s">
                  Every machine gets a folder here and a matching <code>~/AnyOS</code>{" "}
                  inside the guest. When the agent is running, both sides stay in step
                  automatically; the arrows on the machine card force a full send or
                  collect, and stopping a machine collects its folder too. Heavy folders
                  named <code>.git</code>, <code>node_modules</code>, <code>target</code>,{" "}
                  <code>.venv</code>, <code>venv</code>, <code>__pycache__</code>,{" "}
                  <code>.cache</code> and <code>.pytest_cache</code> are skipped ? keep big
                  projects in <code>~/projects</code> and copy deliverables here. It is a live
                  mirror, not a filesystem mount.
                </div>
              </div>
              <button className="btn sm" onClick={() => api.openTarget(shareRoot).catch(() => {})}>
                <FolderOpen size={14} /> Open
              </button>
            </div>
            <div className="path-line" title={shareRoot}>
              {shareRoot || "—"}
            </div>
            {vms.some((vm) => !vm.builder) && (
              <div className="share-list">
                {vms.filter((vm) => !vm.builder).map((vm) => (
                  <button
                    key={vm.id}
                    className="share-chip"
                    onClick={() =>
                      api
                        .vmShareDir(vm.id)
                        .then((p) => api.openTarget(p))
                        .catch(() => {})
                    }
                    title="Open this machine's shared folder"
                  >
                    <FolderOpen size={13} /> {vm.name}
                  </button>
                ))}
              </div>
            )}
          </div>

          <div className="section-label">
            <Cpu size={13} /> Engine
          </div>
          <div className="card settings-card">
            <div className="settings-row" style={{ paddingTop: 0 }}>
              <div className="settings-label">
                <div className="k">AnyOS Engine</div>
                <div className="s">
                  {qemu?.version ?? "The engine is downloaded and verified automatically during setup."}
                </div>
              </div>
              {qemu?.found ? (
                <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
                  <span className="status-pill running">
                    <CheckCircle2 size={13} /> Ready
                  </span>
                  <button className="btn sm" onClick={() => refreshQemu()}>
                    <RefreshCw size={13} /> Re-scan
                  </button>
                </div>
              ) : (
                <span className="status-pill" style={{ color: "var(--amber)" }}>
                  Finishing setup on next launch
                </span>
              )}
            </div>
            <div className="mini-facts">
              <div>
                <span>Acceleration</span>
                <b>{qemu?.whpx ? "WHPX (hardware)" : "TCG (software)"}</b>
              </div>
              <div>
                <span>Accelerators</span>
                <b>{(qemu?.accelerators ?? []).join(", ") || "—"}</b>
              </div>
              <div>
                <span>Source</span>
                <b>{qemu?.source ?? "Not found"}</b>
              </div>
              <div>
                <span>Rendering</span>
                <b>virtio · software 3D</b>
              </div>
              <div>
                <span>This PC</span>
                <b>
                  {cap
                    ? `${cap.cpus} vCPU · ${Math.round(cap.memory_mb / 1024)} GB RAM`
                    : "—"}
                </b>
              </div>
              <div>
                <span>Free disk</span>
                <b>
                  {cap && cap.disk_free_mb > 0
                    ? `${(cap.disk_free_mb / 1024).toFixed(0)} GB`
                    : "—"}
                </b>
              </div>
            </div>
            <div className="path-line" title={qemu?.path ?? ""}>
              {qemu?.path ?? "QEMU not found"}
            </div>

            {qemu?.found && !qemu.whpx && (
              <div
                className="settings-note"
                style={{ paddingBottom: 16, color: "var(--amber)" }}
              >
                Hardware acceleration is off, so machines will be slow. Turn on
                “Windows Hypervisor Platform” in Windows features, then restart Windows.{" "}
                <button
                  className="btn sm"
                  style={{ marginLeft: 8 }}
                  onClick={() => {
                    toast("Look for “Windows Hypervisor Platform” in the list", "info");
                    api.openTarget("optionalfeatures.exe").catch(() => {});
                  }}
                >
                  Open Windows features
                </button>
              </div>
            )}

            {cap && cap.disk_free_mb > 0 && cap.disk_free_mb < 15 * 1024 && (
              <div
                className="settings-note"
                style={{ paddingBottom: 16, color: "var(--amber)" }}
              >
                Only {(cap.disk_free_mb / 1024).toFixed(0)} GB free on the drive that
                holds machine data. Each Linux machine needs at least 10 GB and grows
                as you use it. Free up space before creating another machine.
              </div>
            )}
          </div>

          <div className="section-label">
            <HardDrive size={13} /> Storage
          </div>
          <div className="card settings-card">
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">Image library</div>
                <div className="s">
                  Cached Workbench and distro images: see disk usage and which machines use each
                  file, verify checksums, rename or delete unused images, and download a catalog
                  image again.
                </div>
              </div>
              <button className="btn sm" onClick={() => setShowImages(true)}>
                <HardDrive size={14} /> Manage images
              </button>
            </div>
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">Machine data</div>
                <div className="s">Disks, cloud-init seeds, keys and machine config.</div>
              </div>
              <button className="btn sm" onClick={() => api.openTarget(dataDir).catch(() => {})}>
                <FolderOpen size={14} /> Open
              </button>
            </div>
            <div className="path-line" title={dataDir}>
              {dataDir || "—"}
            </div>
          </div>

          <div className="section-label">
            <History size={13} /> Care &amp; schedules
          </div>
          <ScheduleCard form={form} set={set} />

          <div className="section-label">
            <Terminal size={13} /> Automation
          </div>
          <AutomationCard />

          <div className="section-label">
            <RefreshCw size={13} /> Updates
          </div>
          <div className="card settings-card">
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">Update channel</div>
                <div className="s">
                  Stable gets finished releases. Beta also offers prerelease builds when one is
                  published; if no beta is available, Stable is checked. Choose where updates
                  come from, then Save changes.
                </div>
              </div>
              <div className="segmented" role="radiogroup" aria-label="Update channel">
                {(["stable", "beta"] as const).map((ch) => (
                  <button
                    key={ch}
                    type="button"
                    role="radio"
                    aria-checked={form.update_channel === ch}
                    className={`segmented-btn ${form.update_channel === ch ? "active" : ""}`}
                    onClick={() => set("update_channel", ch)}
                  >
                    {ch === "stable" ? "Stable" : "Beta"}
                  </button>
                ))}
              </div>
            </div>
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">Check when AnyOS starts</div>
                <div className="s">
                  Look for a newer AnyOS build in the background at most every few hours. This
                  only reads a small release manifest — no machine data is sent.
                </div>
              </div>
              <input
                className="settings-check"
                aria-label="Check for updates when AnyOS starts"
                type="checkbox"
                checked={form.update_check_on_start}
                onChange={(e) => set("update_check_on_start", e.target.checked)}
              />
            </div>
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">Notify me about updates</div>
                <div className="s">
                  Show a notification when a new version is found. Turn off to check silently.
                </div>
              </div>
              <input
                className="settings-check"
                aria-label="Notify when an update is available"
                type="checkbox"
                checked={form.update_notify}
                onChange={(e) => set("update_notify", e.target.checked)}
              />
            </div>
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">Download and install automatically</div>
                <div className="s">
                  When an update is found, download it, verify the signature and install it
                  without asking. AnyOS closes and reopens to finish. Off by default — when off,
                  nothing is downloaded until you press Install.
                </div>
              </div>
              <input
                className="settings-check"
                aria-label="Download and install updates automatically"
                type="checkbox"
                checked={form.update_download_install}
                onChange={(e) => set("update_download_install", e.target.checked)}
              />
            </div>
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">AnyOS {version || "0.16.0"}</div>
                <div className="s" role="status" aria-live="polite">
                  {note}
                  {available?.notes && (
                    <div style={{ marginTop: 6, whiteSpace: "pre-wrap" }}>
                      {available.notes.slice(0, 400)}
                    </div>
                  )}
                </div>
                {updatePct !== null && (
                  <div
                    className="progress"
                    role="progressbar"
                    aria-label="App update progress"
                    aria-valuemin={0}
                    aria-valuemax={100}
                    aria-valuenow={Math.round(updatePct)}
                    style={{ marginTop: 10 }}
                  >
                    <div style={{ width: `${updatePct}%` }} />
                  </div>
                )}
              </div>
              {available ? (
                <button
                  className="btn sm primary"
                  onClick={installUpdate}
                  disabled={installingUpdate}
                >
                  {installingUpdate ? (
                    <RefreshCw size={14} className="spin" />
                  ) : (
                    <ShieldCheck size={14} />
                  )}
                  {installingUpdate ? "Installing…" : `Install ${available.version}`}
                </button>
              ) : (
                <button
                  className="btn sm"
                  onClick={checkUpdates}
                  disabled={checking}
                  aria-label="Check for updates"
                >
                  {checking ? <RefreshCw size={14} className="spin" /> : <RefreshCw size={14} />}
                  Check
                </button>
              )}
            </div>
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">Update signing key</div>
                <div className="s">
                  Every app update must be signed by this Minisign key. AnyOS checks the signature
                  before installing; anything that does not verify is refused. Release notes for
                  every app version and content update are kept offline in the app.
                </div>
                {signing && (
                  <div className="signing-box" aria-label="Update signing key details">
                    <span>
                      Key ID: <code>{signing.key_id || "not configured"}</code>
                    </span>
                    <span>
                      Algorithm: <code>{signing.algorithm}</code>
                    </span>
                    {signing.key_id && (
                      <span className="signing-verified">
                        <ShieldCheck size={12} /> Signature required for every update
                      </span>
                    )}
                  </div>
                )}
              </div>
              <div style={{ display: "flex", gap: 8, flexWrap: "wrap", justifyContent: "flex-end" }}>
                <button
                  type="button"
                  className="btn sm"
                  onClick={() => window.dispatchEvent(new Event("anyos:release-notes"))}
                >
                  Release notes
                </button>
                <button
                  type="button"
                  className="btn sm ghost"
                  onClick={() => window.dispatchEvent(new Event("anyos:whats-new"))}
                >
                  What&apos;s new
                </button>
              </div>
            </div>
            <div className="settings-note" style={{ paddingBottom: 16 }}>
              Updates are signed and verified against AnyOS&apos;s update key; anything that does
              not verify is refused. The Check button uses the channel selected above.
            </div>
          </div>

          <div className="section-label">
            <BatteryCharging size={13} /> Power &amp; performance
          </div>
          <div className="card settings-card">
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">Power source right now</div>
                <div className="s">
                  Used by battery-aware pausing and Windows Battery Saver quiet mode. Changes are
                  picked up within a few seconds.
                </div>
              </div>
              <span className={`status-pill ${power?.source === "battery" ? "working" : "running"}`}>
                <span className="dot" /> {powerLabel}
              </span>
            </div>
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">Pause machines while I&apos;m away</div>
                <div className="s">
                  When the AnyOS window has been in the background (or minimised) for a while,
                  running Linux machines pause and free the CPU. They resume on their own the moment
                  you come back to AnyOS. A manual pause is never undone automatically.
                </div>
              </div>
              <input
                className="settings-check"
                aria-label="Pause machines while I am away"
                type="checkbox"
                checked={form.auto_suspend_idle}
                onChange={(e) => set("auto_suspend_idle", e.target.checked)}
              />
            </div>
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">Away timeout</div>
                <div className="s">How long AnyOS stays in the background before machines pause.</div>
              </div>
              <select
                className="input settings-input"
                aria-label="Minutes away before pausing machines"
                value={form.idle_suspend_minutes}
                disabled={!form.auto_suspend_idle || form.keep_running_while_away}
                onChange={(e) => set("idle_suspend_minutes", Number(e.target.value))}
              >
                {[1, 2, 5, 10, 15, 30, 60]
                  .concat(
                    [1, 2, 5, 10, 15, 30, 60].includes(form.idle_suspend_minutes)
                      ? []
                      : [form.idle_suspend_minutes],
                  )
                  .sort((a, b) => a - b)
                  .map((m) => (
                    <option key={m} value={m}>
                      {m === 1 ? "1 minute" : `${m} minutes`}
                    </option>
                  ))}
              </select>
            </div>
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">Keep running while I&apos;m away</div>
                <div className="s">
                  Never pause machines automatically. Turn this on when Linux is rendering,
                  downloading or compiling in the background and must not be interrupted.
                </div>
              </div>
              <input
                className="settings-check"
                aria-label="Keep machines running while I am away"
                type="checkbox"
                checked={form.keep_running_while_away}
                onChange={(e) => set("keep_running_while_away", e.target.checked)}
              />
            </div>
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">Pause on battery power</div>
                <div className="s">
                  While this PC runs on its battery, running machines pause to save power and resume
                  when the charger is connected again. Desktops without a battery are unaffected.
                </div>
              </div>
              <input
                className="settings-check"
                aria-label="Pause machines on battery power"
                type="checkbox"
                checked={form.pause_on_battery}
                onChange={(e) => set("pause_on_battery", e.target.checked)}
              />
            </div>
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">
                  Quiet mode <TermHelp id="quiet-mode" label="Quiet mode" />
                </div>
                <div className="s">
                  Run Linux engines at below-normal priority so Windows stays cool and responsive.
                  Quiet mode also engages by itself while Windows Battery Saver is on.
                </div>
              </div>
              <input
                className="settings-check"
                aria-label="Quiet mode"
                type="checkbox"
                checked={form.quiet_mode}
                onChange={(e) => set("quiet_mode", e.target.checked)}
              />
            </div>
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">
                  Host-load guard <TermHelp id="host-load-guard" label="Host-load guard" />
                </div>
                <div className="s">
                  When other Windows apps keep this PC above 85% CPU for a few seconds, Linux
                  machines drop to below-normal priority so Windows stays responsive, and return to
                  normal when things calm down.
                </div>
              </div>
              <input
                className="settings-check"
                aria-label="Host-load guard"
                type="checkbox"
                checked={form.host_load_guard}
                onChange={(e) => set("host_load_guard", e.target.checked)}
              />
            </div>
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">Preload Workbench when AnyOS starts</div>
                <div className="s">
                  Start the default Workbench machine in the background at launch so clicking Open
                  shows its desktop right away. Off by default — nothing starts in the background
                  unless you turn this on.
                </div>
              </div>
              <input
                className="settings-check"
                aria-label="Preload Workbench when AnyOS starts"
                type="checkbox"
                checked={form.preload_workbench}
                onChange={(e) => set("preload_workbench", e.target.checked)}
              />
            </div>
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">
                  Restore points to keep <TermHelp id="restore-point" label="Restore points" />
                </div>
                <div className="s">
                  Each new restore point removes older ones beyond this number, so the disk does not
                  keep growing. 0 keeps every restore point until you delete it yourself.
                </div>
              </div>
              <select
                className="input settings-input"
                aria-label="Restore points to keep per machine"
                value={form.restore_points_keep}
                onChange={(e) => set("restore_points_keep", Number(e.target.value))}
              >
                <option value={0}>Keep all</option>
                {[1, 2, 3, 5, 10]
                  .concat([1, 2, 3, 5, 10].includes(form.restore_points_keep) ? [] : [form.restore_points_keep])
                  .sort((a, b) => a - b)
                  .map((n) => (
                    <option key={n} value={n}>
                      Keep newest {n}
                    </option>
                  ))}
              </select>
            </div>
          </div>

          <div className="settings-save">
            <button className="btn primary" onClick={save} disabled={!dirty || saving}>
              <Save size={15} /> {saving ? "Saving…" : dirty ? "Save changes" : "Saved"}
            </button>
            <span className="version">AnyOS {version || "0.16.0"}</span>
          </div>

          <div className="section-label">
            <ShieldCheck size={13} /> Clipboard &amp; privacy
          </div>
          <ClipboardHistoryCard />

          <SelfCare />

          <MaintenanceCenter />

          <div className="section-label" style={{ color: "var(--red)" }}>
            <Trash2 size={13} /> Start over
          </div>
          <div className="card settings-card">
            <div className="settings-row">
              <div className="settings-label">
                <div className="k">Reset AnyOS</div>
                <div className="s">
                  Removes every machine and its disk, the downloaded images and any
                  distros you added, then puts the settings back to their defaults.
                  Your shared folders (in your user folder under AnyOS by default) are kept —
                  those are your files.
                </div>
              </div>
              <div style={{ display: "flex", gap: 8 }}>
                <button className="btn sm" onClick={() => doReset(false)} disabled={resetting}>
                  <RotateCcw size={14} /> Settings only
                </button>
                <button className="btn sm danger" onClick={() => setConfirmReset(true)}>
                  <Trash2 size={14} /> Erase everything…
                </button>
              </div>
            </div>
          </div>
        </>
      )}

      {confirmReset && (
        <div className="overlay" onMouseDown={(e) => e.target === e.currentTarget && setConfirmReset(false)}>
          <div className="modal fade-in" role="dialog" aria-modal="true" aria-label="Reset AnyOS" style={{ maxWidth: 460 }}>
            <div className="modal-head">
              <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
                <div className="danger-orb"><Trash2 size={20} /></div>
                <div>
                  <div className="modal-title">Reset AnyOS?</div>
                  <div className="modal-sub">This cannot be undone.</div>
                </div>
              </div>
            </div>
            <div className="modal-body">
              <ul className="reset-list">
                <li><b>{vms.length}</b> machine{vms.length === 1 ? "" : "s"} and their disks</li>
                <li><b>{customCount}</b> custom distro{customCount === 1 ? "" : "s"} you added</li>
                <li>downloaded distro images (the engine and Workbench stay installed)</li>
                <li>settings, back to their defaults</li>
              </ul>
              <div className="field" style={{ marginTop: 14 }}>
                <label>Kept</label>
                <div className="settings-note" style={{ paddingBottom: 0 }}>
                  Your shared folders (in your user folder under AnyOS by default) and your SSH keys.
                </div>
              </div>
            </div>
            <div className="modal-foot">
              <button className="btn ghost" onClick={() => setConfirmReset(false)}>
                Cancel
              </button>
              <button className="btn danger" onClick={() => doReset(true)} disabled={resetting}>
                {resetting ? <RefreshCw size={14} className="spin" /> : <Trash2 size={14} />}
                {resetting ? "Resetting…" : "Erase everything"}
              </button>
            </div>
          </div>
        </div>
      )}

      {showImages && <ImageLibraryModal onClose={() => setShowImages(false)} />}
    </div>
  );
}
