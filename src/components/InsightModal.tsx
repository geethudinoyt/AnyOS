import { useCallback, useEffect, useId, useRef, useState } from "react";
import {
  Activity,
  AlertTriangle,
  CheckCircle2,
  Cpu,
  FolderOpen,
  Gauge,
  HardDrive,
  Info,
  ListTree,
  Loader2,
  MemoryStick,
  Play,
  RefreshCw,
  Share2,
  ShieldCheck,
  Square,
  Wrench,
  X,
  XCircle,
} from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import type {
  BenchmarkResult,
  DiskCheck,
  GuestProcess,
  SlowFinding,
  SlowReport,
  StorageDashboard,
  Vm,
  VmMetrics,
} from "../types";
import { FilesTab } from "./FilesTab";
import { SelfTestPanel } from "./SelfTestPanel";
import { SharingTab } from "./SharingTab";

export type InsightTab =
  | "performance"
  | "processes"
  | "files"
  | "sharing"
  | "storage"
  | "selftest";

const HISTORY = 60;

function pushVal(arr: number[], value: number): number[] {
  return [...arr.slice(-(HISTORY - 1)), value];
}

function fmtBytes(bytes: number, digits = 1): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 MB";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let i = 0;
  while (value >= 1024 && i < units.length - 1) {
    value /= 1024;
    i++;
  }
  return `${value.toFixed(value >= 100 || i === 0 ? 0 : digits)} ${units[i]}`;
}

function fmtUptime(secs: number): string {
  if (!Number.isFinite(secs) || secs <= 0) return "0m";
  const d = Math.floor(secs / 86400);
  const h = Math.floor((secs % 86400) / 3600);
  const m = Math.floor((secs % 3600) / 60);
  if (d > 0) return `${d}d ${h}h`;
  if (h > 0) return `${h}h ${m}m`;
  return `${m}m`;
}

function fmtElapsed(secs: number): string {
  if (secs < 60) return `${secs}s`;
  if (secs < 3600) return `${Math.floor(secs / 60)}m ${secs % 60}s`;
  if (secs < 86400) return `${Math.floor(secs / 3600)}h ${Math.floor((secs % 3600) / 60)}m`;
  return `${Math.floor(secs / 86400)}d ${Math.floor((secs % 86400) / 3600)}h`;
}

function Sparkline({
  data,
  max = 100,
  color,
  label,
}: {
  data: number[];
  max?: number;
  color: string;
  label: string;
}) {
  const id = useId();
  const n = data.length;
  const points = data.map((v, i) => {
    const x = n <= 1 ? 0 : (i / (n - 1)) * 200;
    const y = 54 - Math.max(0, Math.min(1, v / max)) * 48;
    return `${x.toFixed(1)},${y.toFixed(1)}`;
  });
  const line = points.join(" ");
  const area =
    n > 1 ? `M0,56 L${points.join(" L")} L200,56 Z` : "";
  return (
    <svg
      className="spark"
      viewBox="0 0 200 56"
      preserveAspectRatio="none"
      role="img"
      aria-label={label}
    >
      <defs>
        <linearGradient id={id} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor={color} stopOpacity="0.32" />
          <stop offset="100%" stopColor={color} stopOpacity="0" />
        </linearGradient>
      </defs>
      <line x1="0" y1="54" x2="200" y2="54" stroke="rgba(255,255,255,0.08)" strokeWidth="1" />
      <line x1="0" y1="30" x2="200" y2="30" stroke="rgba(255,255,255,0.05)" strokeWidth="1" strokeDasharray="2 3" />
      {n > 1 && <path d={area} fill={`url(#${id})`} />}
      {n > 1 && (
        <polyline
          points={line}
          fill="none"
          stroke={color}
          strokeWidth="2"
          strokeLinejoin="round"
          strokeLinecap="round"
          vectorEffect="non-scaling-stroke"
        />
      )}
      {n === 1 && <circle cx="200" cy={54 - Math.max(0, Math.min(1, data[0] / max)) * 48} r="0" />}
    </svg>
  );
}

function Bar({ pct, color }: { pct: number; color: string }) {
  const clamped = Math.max(0, Math.min(100, Number.isFinite(pct) ? pct : 0));
  return (
    <div className="meter" role="presentation">
      <div className="meter-fill" style={{ width: `${clamped}%`, background: color }} />
    </div>
  );
}

function toneForPct(pct: number, warn: number, bad: number, invert = false): string {
  if (invert) {
    if (pct <= bad) return "var(--red)";
    if (pct <= warn) return "var(--amber)";
    return "var(--green)";
  }
  if (pct >= bad) return "var(--red)";
  if (pct >= warn) return "var(--amber)";
  return "var(--green)";
}

function FindingIcon({ severity }: { severity: SlowFinding["severity"] }) {
  if (severity === "error") return <XCircle size={15} />;
  if (severity === "warning") return <AlertTriangle size={15} />;
  if (severity === "good") return <CheckCircle2 size={15} />;
  return <Info size={15} />;
}

/**
 * Per-machine insights (v0.6.0): live performance graphs, the "Why is this
 * slow?" diagnostic, a benchmark, the guest process list, the storage
 * dashboard with a virtual-disk health check/repair, and the end-to-end
 * self-test with component repairs.
 */
export function InsightModal({
  vm,
  initialTab = "performance",
  onClose,
  onTune,
}: {
  vm: Vm;
  initialTab?: InsightTab;
  onClose: () => void;
  onTune?: () => void;
}) {
  const toast = useStore((s) => s.toast);
  const [tab, setTab] = useState<InsightTab>(initialTab);
  const [now, setNow] = useState(() => Date.now());

  // ── Performance ──────────────────────────────────────────────────────────
  const [metrics, setMetrics] = useState<VmMetrics | null>(null);
  const [hist, setHist] = useState({
    hostCpu: [] as number[],
    qemuCpu: [] as number[],
    guestCpu: [] as number[],
    memPct: [] as number[],
    netRx: [] as number[],
    netTx: [] as number[],
  });
  const lastNet = useRef<{ rx: number; tx: number; uptime: number } | null>(null);

  useEffect(() => {
    if (tab !== "performance") return;
    let alive = true;
    let timer: number | undefined;
    const tick = async () => {
      try {
        const m = await api.vmMetrics(vm.id);
        if (!alive) return;
        setMetrics(m);
        setNow(Date.now());
        const g = m.guest;
        let rxRate = 0;
        let txRate = 0;
        const prev = lastNet.current;
        if (g && prev && g.uptime > prev.uptime) {
          const dt = g.uptime - prev.uptime;
          rxRate = Math.max(0, (g.net_rx_bytes - prev.rx) / dt / 1024);
          txRate = Math.max(0, (g.net_tx_bytes - prev.tx) / dt / 1024);
        }
        if (g) lastNet.current = { rx: g.net_rx_bytes, tx: g.net_tx_bytes, uptime: g.uptime };
        const memUsedPct = g && g.mem_total > 0 ? ((g.mem_total - g.mem_avail) / g.mem_total) * 100 : 0;
        setHist((h) => ({
          hostCpu: pushVal(h.hostCpu, m.host.cpu_percent),
          qemuCpu: pushVal(h.qemuCpu, m.host.qemu_cpu_percent),
          guestCpu: pushVal(h.guestCpu, g ? g.cpu_percent : 0),
          memPct: pushVal(h.memPct, memUsedPct),
          netRx: g ? pushVal(h.netRx, rxRate) : h.netRx,
          netTx: g ? pushVal(h.netTx, txRate) : h.netTx,
        }));
      } catch {
        /* keep the last sample; the next tick retries */
      }
      if (alive) timer = window.setTimeout(tick, 1500);
    };
    void tick();
    return () => {
      alive = false;
      if (timer) window.clearTimeout(timer);
    };
  }, [tab, vm.id, vm.running]);

  // ── Why is it slow? ───────────────────────────────────────────────────────
  const [slow, setSlow] = useState<SlowReport | null>(null);
  const [slowBusy, setSlowBusy] = useState(false);
  const checkSlow = async () => {
    setSlowBusy(true);
    try {
      setSlow(await api.whyIsItSlow(vm.id));
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setSlowBusy(false);
    }
  };

  // ── Benchmark ────────────────────────────────────────────────────────────
  const [bench, setBench] = useState<BenchmarkResult | null>(null);
  const [benchBusy, setBenchBusy] = useState(false);
  const runBench = async () => {
    setBenchBusy(true);
    try {
      setBench(await api.vmBenchmark(vm.id));
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBenchBusy(false);
    }
  };

  // ── Processes ────────────────────────────────────────────────────────────
  const [procs, setProcs] = useState<GuestProcess[] | null>(null);
  const [procBusy, setProcBusy] = useState(false);
  const [procError, setProcError] = useState<string | null>(null);
  const [confirmPid, setConfirmPid] = useState<number | null>(null);
  const [killBusy, setKillBusy] = useState<number | null>(null);
  const loadProcs = useCallback(async () => {
    if (!vm.running) return;
    setProcBusy(true);
    setProcError(null);
    try {
      setProcs(await api.listGuestProcesses(vm.id));
    } catch (e) {
      setProcError(String(e));
    } finally {
      setProcBusy(false);
    }
  }, [vm.id, vm.running]);
  useEffect(() => {
    if (tab === "processes") void loadProcs();
  }, [tab, loadProcs]);
  const stopProc = async (p: GuestProcess) => {
    setKillBusy(p.pid);
    try {
      const msg = await api.killGuestProcess(vm.id, p.pid);
      toast(msg, "success");
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setKillBusy(null);
      setConfirmPid(null);
      void loadProcs();
    }
  };

  // ── Storage & disk ───────────────────────────────────────────────────────
  const [dash, setDash] = useState<StorageDashboard | null>(null);
  const [dashBusy, setDashBusy] = useState(false);
  const [disk, setDisk] = useState<DiskCheck | null>(null);
  const [diskBusy, setDiskBusy] = useState(false);
  const [repairBusy, setRepairBusy] = useState(false);
  const [confirmDisk, setConfirmDisk] = useState(false);
  const loadStorage = useCallback(async () => {
    setDashBusy(true);
    try {
      setDash(await api.storageDashboard());
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setDashBusy(false);
    }
  }, [toast]);
  const loadDisk = useCallback(async () => {
    setDiskBusy(true);
    try {
      setDisk(await api.diskCheck(vm.id));
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setDiskBusy(false);
    }
  }, [vm.id, toast]);
  useEffect(() => {
    if (tab !== "storage") return;
    void loadStorage();
    void loadDisk();
  }, [tab, loadStorage, loadDisk, vm.running]);
  const repairDisk = async () => {
    setRepairBusy(true);
    try {
      const result = await api.repairDisk(vm.id);
      setDisk(result);
      toast(
        result.status === "ok"
          ? "Disk repaired — no errors remain"
          : "Disk repair finished; see the remaining notes",
        result.status === "ok" ? "success" : "info",
      );
      await loadStorage();
    } catch (e) {
      toast(String(e), "error");
      await loadDisk();
    } finally {
      setRepairBusy(false);
      setConfirmDisk(false);
    }
  };
  const refreshStorageTab = async () => {
    await Promise.all([loadStorage(), loadDisk()]);
  };

  // Escape closes the dialog (unless a confirmation step is showing).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const host = metrics?.host;
  const guest = metrics?.guest ?? null;
  const memUsedPct = guest && guest.mem_total > 0 ? ((guest.mem_total - guest.mem_avail) / guest.mem_total) * 100 : 0;
  const diskFreePct = guest && guest.disk_total > 0 ? (guest.disk_free / guest.disk_total) * 100 : 0;
  const netRxRate = hist.netRx.length ? hist.netRx[hist.netRx.length - 1] : 0;
  const netTxRate = hist.netTx.length ? hist.netTx[hist.netTx.length - 1] : 0;
  const swapUsed = guest ? Math.max(0, guest.swap_total - guest.swap_free) : 0;
  const hostMemUsedPct =
    host && host.host_mem_total_mb > 0
      ? ((host.host_mem_total_mb - host.host_mem_avail_mb) / host.host_mem_total_mb) * 100
      : 0;
  const netMax = Math.max(64, ...hist.netRx, ...hist.netTx);

  const doFindingAction = (f: SlowFinding) => {
    if (f.action === "windows-features") {
      toast("Look for “Windows Hypervisor Platform” in the list, tick it, then restart Windows", "info");
      api.openTarget("optionalfeatures.exe").catch(() => {});
    } else if (f.action === "tune") {
      onTune?.();
    } else if (f.action === "processes") {
      setTab("processes");
    } else if (f.action === "storage") {
      setTab("storage");
    }
  };
  const actionLabel = (action: string | null) => {
    switch (action) {
      case "windows-features":
        return "Open Windows features";
      case "tune":
        return "Open Tune";
      case "processes":
        return "See processes";
      case "storage":
        return "Open storage";
      default:
        return "";
    }
  };

  const tabs: { id: InsightTab; label: string; icon: React.ReactNode }[] = [
    { id: "performance", label: "Performance", icon: <Activity size={13} /> },
    { id: "processes", label: "Processes", icon: <ListTree size={13} /> },
    { id: "files", label: "Files", icon: <FolderOpen size={13} /> },
    { id: "sharing", label: "Sharing", icon: <Share2 size={13} /> },
    { id: "storage", label: "Storage & disk", icon: <HardDrive size={13} /> },
    { id: "selftest", label: "Self-test", icon: <ShieldCheck size={13} /> },
  ];

  const diskStatusIcon = (status: DiskCheck["status"]) => {
    if (status === "ok") return <CheckCircle2 size={16} />;
    if (status === "error") return <XCircle size={16} />;
    if (status === "warning") return <AlertTriangle size={16} />;
    return <Info size={16} />;
  };

  return (
    <div className="overlay" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div
        className="modal fade-in insight-modal"
        role="dialog"
        aria-modal="true"
        aria-label={`Insights for ${vm.name}`}
      >
        <div className="modal-head">
          <div style={{ display: "flex", alignItems: "flex-start", justifyContent: "space-between", gap: 12 }}>
            <div style={{ minWidth: 0 }}>
              <div className="modal-title">Machine insights — {vm.name}</div>
              <div className="modal-sub">
                {vm.running
                  ? `Running · ${vm.cpus} vCPU · ${(vm.memory_mb / 1024).toFixed(0)} GB RAM · ${vm.disk_gb} GB disk${
                      vm.safe_mode ? " · Safe mode" : ""
                    }`
                  : "Stopped — live figures and tests run once the machine starts."}
              </div>
            </div>
            <button className="btn sm ghost" onClick={onClose} aria-label="Close insights" title="Close (Esc)">
              <X size={14} />
            </button>
          </div>
          <div className="insight-tabs" role="tablist" aria-label="Insight sections">
            {tabs.map((t) => (
              <button
                key={t.id}
                role="tab"
                aria-selected={tab === t.id}
                className={`insight-tab ${tab === t.id ? "active" : ""}`}
                onClick={() => setTab(t.id)}
              >
                {t.icon}
                {t.label}
              </button>
            ))}
          </div>
        </div>

        <div className="modal-body insight-body">
          {tab === "performance" && (
            <>
              {!vm.running && (
                <div className="insight-note">
                  <Info size={14} /> This machine is stopped. Start it to see live Linux CPU, memory,
                  disk and network figures; the Windows side is live below.
                </div>
              )}
              <div className="insight-stats">
                <div className="insight-stat">
                  <div className="insight-stat-top">
                    <span className="insight-stat-label">
                      <Cpu size={12} /> Linux CPU
                    </span>
                    <b>{guest ? `${guest.cpu_percent.toFixed(0)}%` : "—"}</b>
                  </div>
                  <Sparkline data={hist.guestCpu} color="#6f9cf5" label="Linux CPU usage history" />
                  <div className="insight-stat-sub">
                    {guest
                      ? `load ${guest.load1.toFixed(2)} on ${guest.cpus} vCPU · up ${fmtUptime(guest.uptime)}`
                      : "Waiting for the guest agent…"}
                  </div>
                </div>

                <div className="insight-stat">
                  <div className="insight-stat-top">
                    <span className="insight-stat-label">
                      <MemoryStick size={12} /> Linux memory
                    </span>
                    <b>
                      {guest
                        ? `${((guest.mem_total - guest.mem_avail) / 1024 ** 3).toFixed(1)} / ${(guest.mem_total / 1024 ** 3).toFixed(1)} GB`
                        : "—"}
                    </b>
                  </div>
                  <Sparkline data={hist.memPct} color={toneForPct(memUsedPct, 85, 95)} label="Linux memory usage history" />
                  <div className="insight-stat-sub">
                    {guest
                      ? `${(guest.mem_avail / 1024 ** 3).toFixed(1)} GB available${
                          guest.swap_total > 0 ? ` · swap ${fmtBytes(swapUsed)} of ${fmtBytes(guest.swap_total)}` : ""
                        }`
                      : "Memory inside Linux"}
                  </div>
                </div>

                <div className="insight-stat">
                  <div className="insight-stat-top">
                    <span className="insight-stat-label">
                      <HardDrive size={12} /> Linux disk
                    </span>
                    <b>{guest ? `${(guest.disk_free / 1024 ** 3).toFixed(1)} GB free` : "—"}</b>
                  </div>
                  <div className="insight-barwrap">
                    <Bar pct={100 - diskFreePct} color={toneForPct(diskFreePct, 15, 6, true)} />
                  </div>
                  <div className="insight-stat-sub">
                    {guest
                      ? `${diskFreePct.toFixed(0)}% free of ${(guest.disk_total / 1024 ** 3).toFixed(0)} GB`
                      : "Disk inside Linux"}
                  </div>
                </div>

                <div className="insight-stat">
                  <div className="insight-stat-top">
                    <span className="insight-stat-label">
                      <Activity size={12} /> Linux network
                    </span>
                    <b>{guest ? `${netRxRate.toFixed(0)} KB/s` : "—"}</b>
                  </div>
                  <Sparkline data={hist.netRx} max={netMax} color="#4ade80" label="Linux receive rate history" />
                  <div className="insight-stat-sub">
                    {guest
                      ? `↓ ${netRxRate.toFixed(0)} KB/s · ↑ ${netTxRate.toFixed(0)} KB/s · total ↓ ${fmtBytes(guest.net_rx_bytes)} ↑ ${fmtBytes(guest.net_tx_bytes)}`
                      : "Network inside Linux"}
                  </div>
                </div>

                <div className="insight-stat">
                  <div className="insight-stat-top">
                    <span className="insight-stat-label">
                      <Gauge size={12} /> Windows CPU
                    </span>
                    <b>{host ? `${host.cpu_percent.toFixed(0)}%` : "—"}</b>
                  </div>
                  <Sparkline data={hist.hostCpu} color="#a3a3aa" label="Windows CPU usage history" />
                  <div className="insight-stat-sub">
                    {host
                      ? `${host.host_cpus} threads · RAM ${((host.host_mem_total_mb - host.host_mem_avail_mb) / 1024).toFixed(1)} of ${(host.host_mem_total_mb / 1024).toFixed(0)} GB used`
                      : "Whole-PC processor load"}
                  </div>
                </div>

                <div className="insight-stat">
                  <div className="insight-stat-top">
                    <span className="insight-stat-label">
                      <Cpu size={12} /> Emulator process (QEMU)
                    </span>
                    <b>{host && vm.running ? `${host.qemu_cpu_percent.toFixed(0)}%` : "—"}</b>
                  </div>
                  <Sparkline data={hist.qemuCpu} max={Math.max(100, ...hist.qemuCpu)} color="#fbbf24" label="Emulator CPU usage history" />
                  <div className="insight-stat-sub">
                    {host && vm.running
                      ? `≈ ${(host.qemu_cpu_percent / 100).toFixed(2)} host cores · ${host.qemu_rss_mb} MB RAM · host RAM ${hostMemUsedPct.toFixed(0)}% used`
                      : "Not running"}
                  </div>
                </div>
              </div>

              <div className="insight-section">
                <div className="insight-section-head">
                  <div>
                    <b>Why is this slow?</b>
                    <span>
                      Samples CPU, memory, disk, swap, the display path and Windows pressure, then
                      explains what could be slowing this machine down.
                    </span>
                  </div>
                  <button className="btn sm" onClick={() => void checkSlow()} disabled={slowBusy}>
                    {slowBusy ? <Loader2 size={13} className="spin" /> : <Gauge size={13} />}
                    {slowBusy ? "Checking…" : slow ? "Check again" : "Check for bottlenecks"}
                  </button>
                </div>
                {slow && (
                  <>
                    <div
                      className={`slow-verdict ${
                        slow.verdict === "Looks healthy"
                          ? "good"
                          : slow.verdict === "Bottleneck found"
                            ? "bad"
                            : "warn"
                      }`}
                      role="status"
                      aria-live="polite"
                    >
                      <b>{slow.verdict}</b>
                      <span>{slow.summary}</span>
                    </div>
                    <div className="slow-findings">
                      {slow.findings.map((f, i) => (
                        <div key={`${f.area}-${i}`} className={`slow-finding ${f.severity}`}>
                          <span className="slow-icon">
                            <FindingIcon severity={f.severity} />
                          </span>
                          <div className="slow-text">
                            <b>{f.title}</b>
                            <span>{f.detail}</span>
                          </div>
                          {f.action && (
                            <button className="btn sm ghost" onClick={() => doFindingAction(f)}>
                              {actionLabel(f.action)}
                            </button>
                          )}
                        </div>
                      ))}
                    </div>
                  </>
                )}
              </div>

              <div className="insight-section">
                <div className="insight-section-head">
                  <div>
                    <b>Benchmark</b>
                    <span>
                      Measures one core, all cores, disk write and disk read speed inside Linux, then
                      suggests tuning changes for this PC.
                    </span>
                  </div>
                  <button
                    className="btn sm"
                    onClick={() => void runBench()}
                    disabled={benchBusy || !vm.running}
                    title={vm.running ? "Runs inside Linux for about 5 seconds" : "Start the machine first"}
                  >
                    {benchBusy ? <Loader2 size={13} className="spin" /> : <Play size={13} />}
                    {benchBusy ? "Benchmarking…" : bench ? "Run again" : "Run benchmark"}
                  </button>
                </div>
                {bench && (
                  <>
                    <div className="bench-top">
                      <div className={`bench-score ${bench.total_score >= 65 ? "good" : bench.total_score >= 45 ? "fair" : "slow"}`}>
                        <b>{bench.total_score}</b>
                        <span>/ 100</span>
                      </div>
                      <div>
                        <div className="bench-rating">{bench.rating}</div>
                        <div className="bench-sub">
                          Each of the four measurements is worth up to 25 points. Run it while the
                          machine is idle for the most representative numbers.
                        </div>
                      </div>
                    </div>
                    <div className="bench-grid">
                      {[
                        { label: "Single core", value: `${(bench.cpu_single_ops / 1e6).toFixed(1)}M ops/s`, pts: bench.cpu_single_points },
                        {
                          label: `All cores (${bench.cpu_workers})`,
                          value: `${(bench.cpu_multi_ops / 1e6).toFixed(1)}M ops/s`,
                          pts: bench.cpu_multi_points,
                        },
                        { label: "Disk write", value: `${bench.disk_write_mb_s.toFixed(0)} MB/s`, pts: bench.write_points },
                        { label: "Disk read", value: `${bench.disk_read_mb_s.toFixed(0)} MB/s`, pts: bench.read_points },
                      ].map((item) => (
                        <div className="bench-item" key={item.label}>
                          <span>{item.label}</span>
                          <b>{item.value}</b>
                          <div className="bench-pts">
                            <Bar pct={(item.pts / 25) * 100} color="#6f9cf5" />
                            <em>{item.pts.toFixed(0)}/25</em>
                          </div>
                        </div>
                      ))}
                    </div>
                    <div className="bench-advice">
                      {bench.recommendations.map((rec, i) => (
                        <div className="bench-advice-row" key={i}>
                          <CheckCircle2 size={13} /> <span>{rec}</span>
                        </div>
                      ))}
                      {bench.notes.map((n, i) => (
                        <div className="bench-advice-row note" key={`n-${i}`}>
                          <Info size={13} /> <span>{n}</span>
                        </div>
                      ))}
                    </div>
                  </>
                )}
              </div>
              <div className="insight-footnote">Last sample {new Date(now).toLocaleTimeString()}</div>
            </>
          )}

          {tab === "processes" && (
            <>
              {!vm.running ? (
                <div className="insight-note">
                  <Info size={14} /> Start the machine to see what is running inside Linux.
                </div>
              ) : (
                <>
                  <div className="proc-toolbar">
                    <span>
                      Busiest processes inside Linux, highest CPU first. Stop asks a process to quit
                      (SIGTERM); core desktop services are protected.
                    </span>
                    <button className="btn sm" onClick={() => void loadProcs()} disabled={procBusy}>
                      {procBusy ? <Loader2 size={13} className="spin" /> : <RefreshCw size={13} />}
                      {procBusy ? "Loading…" : "Refresh"}
                    </button>
                  </div>
                  {procError && <div className="insight-error">{procError}</div>}
                  {procs && procs.length === 0 && !procError && (
                    <div className="insight-note">No processes were reported. Try Refresh.</div>
                  )}
                  {procs && procs.length > 0 && (
                    <div className="proc-table-wrap">
                      <table className="proc-table">
                        <thead>
                          <tr>
                            <th>PID</th>
                            <th>Process</th>
                            <th>CPU</th>
                            <th>Mem</th>
                            <th>RAM</th>
                            <th>Running</th>
                            <th aria-label="Actions" />
                          </tr>
                        </thead>
                        <tbody>
                          {procs.map((p) => (
                            <tr key={p.pid}>
                              <td className="mono">{p.pid}</td>
                              <td className="proc-cmd">
                                <b>{p.command}</b>
                                <span title={p.args}>{p.args}</span>
                              </td>
                              <td className="num">{p.cpu_percent.toFixed(1)}%</td>
                              <td className="num">{p.mem_percent.toFixed(1)}%</td>
                              <td className="num">{fmtBytes(p.rss_kb * 1024)}</td>
                              <td className="num">{fmtElapsed(p.elapsed_secs)}</td>
                              <td className="proc-action">
                                {confirmPid === p.pid ? (
                                  <span className="proc-confirm">
                                    <button
                                      className="btn sm danger"
                                      onClick={() => void stopProc(p)}
                                      disabled={killBusy === p.pid}
                                    >
                                      {killBusy === p.pid ? (
                                        <Loader2 size={12} className="spin" />
                                      ) : (
                                        <Square size={11} />
                                      )}
                                      Confirm stop
                                    </button>
                                    <button className="btn sm ghost" onClick={() => setConfirmPid(null)}>
                                      Cancel
                                    </button>
                                  </span>
                                ) : (
                                  <button
                                    className="btn sm ghost"
                                    onClick={() => setConfirmPid(p.pid)}
                                    aria-label={`Stop ${p.command} (PID ${p.pid})`}
                                  >
                                    Stop
                                  </button>
                                )}
                              </td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  )}
                </>
              )}
            </>
          )}

          {tab === "files" && <FilesTab vm={vm} />}

          {tab === "sharing" && <SharingTab vm={vm} />}

          {tab === "storage" && (
            <>
              <div className="insight-section">
                <div className="insight-section-head">
                  <div>
                    <b>Storage dashboard</b>
                    <span>Actual disk use on Windows versus each virtual disk's size, plus images, caches and backups.</span>
                  </div>
                  <button className="btn sm" onClick={() => void refreshStorageTab()} disabled={dashBusy || diskBusy}>
                    {dashBusy || diskBusy ? <Loader2 size={13} className="spin" /> : <RefreshCw size={13} />}
                    Refresh
                  </button>
                </div>
                {dash && (
                  <>
                    <div className="storage-host">
                      <div className="storage-host-top">
                        <span>Windows drive holding AnyOS</span>
                        <b>
                          {fmtBytes(dash.host_total_bytes - dash.host_free_bytes)} used of{" "}
                          {fmtBytes(dash.host_total_bytes)} · {fmtBytes(dash.host_free_bytes)} free
                        </b>
                      </div>
                      <Bar
                        pct={
                          dash.host_total_bytes > 0
                            ? ((dash.host_total_bytes - dash.host_free_bytes) / dash.host_total_bytes) * 100
                            : 0
                        }
                        color={toneForPct(
                          dash.host_total_bytes > 0 ? (dash.host_free_bytes / dash.host_total_bytes) * 100 : 0,
                          15,
                          6,
                          true,
                        )}
                      />
                      <div className="storage-summary">
                        AnyOS uses <b>{fmtBytes(dash.total_used_bytes)}</b> in {dash.data_dir}
                      </div>
                    </div>

                    <div className="storage-group-title">
                      <HardDrive size={12} /> Machines
                    </div>
                    <div className="storage-list">
                      {dash.machines.map((m) => (
                        <div key={m.id} className={`storage-row ${m.id === vm.id ? "current" : ""}`}>
                          <div className="storage-row-text">
                            <b>
                              {m.name}
                              {m.id === vm.id && <span className="badge">this machine</span>}
                            </b>
                            <span>
                              {fmtBytes(m.actual_bytes)} on disk · {fmtBytes(m.virtual_bytes)} virtual · shared
                              folder {fmtBytes(m.share_bytes)}
                              {m.backing_file ? ` · backed by ${m.backing_file}` : ""}
                            </span>
                          </div>
                          <span className={`badge ${m.backing_ok ? "verified" : ""}`}>
                            {m.running ? "running" : "stopped"}
                            {!m.backing_ok ? " · backing missing" : ""}
                          </span>
                        </div>
                      ))}
                      {dash.machines.length === 0 && <div className="storage-empty">No machines yet.</div>}
                    </div>

                    <div className="storage-group-title">Images</div>
                    <div className="storage-list">
                      {dash.images.map((img) => (
                        <div key={img.path} className="storage-row">
                          <div className="storage-row-text">
                            <b>{img.name}</b>
                            <span>
                              {fmtBytes(img.bytes)}
                              {img.virtual_bytes > 0 ? ` · ${fmtBytes(img.virtual_bytes)} virtual` : ""}
                              {img.referenced_by.length > 0 ? ` · used by ${img.referenced_by.join(", ")}` : ""}
                            </span>
                          </div>
                          <span className="storage-badges">
                            {img.current && <span className="badge verified">current base</span>}
                            {img.referenced && !img.current && <span className="badge">in use</span>}
                            {!img.referenced && !img.current && <span className="badge">unused</span>}
                          </span>
                        </div>
                      ))}
                    </div>

                    <div className="storage-group-title">Caches, engine &amp; backups</div>
                    <div className="storage-list">
                      {dash.caches.map((c) => (
                        <div key={c.id} className="storage-row">
                          <div className="storage-row-text">
                            <b>{c.label}</b>
                            <span>{c.detail}</span>
                          </div>
                          <span className="storage-size">{fmtBytes(c.bytes)}</span>
                        </div>
                      ))}
                    </div>
                  </>
                )}
              </div>

              <div className="insight-section">
                <div className="insight-section-head">
                  <div>
                    <b>Virtual disk health — {vm.name}</b>
                    <span>
                      Runs <code>qemu-img check</code> on the stopped disk, reports leaked clusters
                      and corruption, and can repair them safely.
                    </span>
                  </div>
                  <button className="btn sm" onClick={() => void loadDisk()} disabled={diskBusy || repairBusy}>
                    {diskBusy ? <Loader2 size={13} className="spin" /> : <RefreshCw size={13} />}
                    {diskBusy ? "Checking…" : "Check disk"}
                  </button>
                </div>
                {disk && (
                  <>
                    <div className={`disk-result ${disk.status}`}>
                      <span className="disk-icon">{diskStatusIcon(disk.status)}</span>
                      <div className="disk-text">
                        <b>
                          {disk.summary}
                          {disk.repaired && <span className="badge verified">repaired</span>}
                        </b>
                        <span>
                          {fmtBytes(disk.actual_bytes)} on disk · {fmtBytes(disk.virtual_bytes)} virtual ·{" "}
                          {disk.backing_file ? (
                            disk.backing_ok ? (
                              <>backing image {disk.backing_file} is present</>
                            ) : (
                              <>backing image {disk.backing_file} is MISSING</>
                            )
                          ) : (
                            "standalone disk (no backing image)"
                          )}
                        </span>
                      </div>
                    </div>
                    {disk.issues.length > 0 && (
                      <ul className="disk-issues">
                        {disk.issues.map((issue, i) => (
                          <li key={i}>{issue}</li>
                        ))}
                      </ul>
                    )}
                    {disk.running && disk.status === "info" && (
                      <div className="insight-note">
                        <Info size={14} /> Stop the machine, then press Check disk again for a full
                        scan and repair options.
                      </div>
                    )}
                    {disk.can_repair && (
                      <div className="disk-repair">
                        {confirmDisk ? (
                          <>
                            <span className="confirm-q">
                              Repair this disk? <code>qemu-img check -r all</code> rewrites damaged or
                              leaked metadata. Save a restore point first if the machine still boots.
                            </span>
                            <button className="btn sm ghost" onClick={() => setConfirmDisk(false)} disabled={repairBusy}>
                              Cancel
                            </button>
                            <button className="btn sm primary" onClick={() => void repairDisk()} disabled={repairBusy}>
                              {repairBusy ? <Loader2 size={13} className="spin" /> : <Wrench size={13} />}
                              {repairBusy ? "Repairing…" : "Confirm disk repair"}
                            </button>
                          </>
                        ) : (
                          <button className="btn sm primary" onClick={() => setConfirmDisk(true)}>
                            <Wrench size={13} /> Repair disk
                          </button>
                        )}
                      </div>
                    )}
                  </>
                )}
              </div>
            </>
          )}

          {tab === "selftest" && (
            <SelfTestPanel vmId={vm.id} vmName={vm.name} running={vm.running} onChanged={() => void loadDisk()} />
          )}
        </div>

        <div className="modal-foot">
          <button className="btn ghost" onClick={onClose}>
            Close
          </button>
        </div>
      </div>
    </div>
  );
}
