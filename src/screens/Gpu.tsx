import { useCallback, useEffect, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { Channel } from "@tauri-apps/api/core";
import {
  AlertTriangle,
  CheckCircle2,
  Cpu,
  Download,
  ExternalLink,
  FileText,
  FolderOpen,
  Gauge,
  HardDrive,
  Info,
  Loader2,
  Play,
  RefreshCw,
  Terminal,
} from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import { HelpButton } from "../components/HelpButton";
import type { GpuEvent, GpuGuidance, GpuRunResult, GpuScript, GpuStatus } from "../types";

function formatBytes(bytes: number): string {
  if (!bytes) return "0 MB";
  const units = ["B", "KB", "MB", "GB"];
  let value = bytes;
  let i = 0;
  while (value >= 1024 && i < units.length - 1) {
    value /= 1024;
    i++;
  }
  return `${value.toFixed(value >= 100 || i === 0 ? 0 : 1)} ${units[i]}`;
}

function errorText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  try {
    return JSON.stringify(e);
  } catch {
    return String(e);
  }
}

export function Gpu() {
  const toast = useStore((s) => s.toast);
  const [status, setStatus] = useState<GpuStatus | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [installing, setInstalling] = useState(false);
  const [installLog, setInstallLog] = useState<string[]>([]);
  const [scripts, setScripts] = useState<GpuScript[]>([]);
  const [scriptsLoading, setScriptsLoading] = useState(false);
  const [running, setRunning] = useState<string | null>(null);
  const [result, setResult] = useState<{ label: string; ok: boolean; output: string } | null>(null);
  const [guidance, setGuidance] = useState<GpuGuidance | null>(null);

  const refresh = useCallback(async () => {
    setLoading(true);
    setScriptsLoading(true);
    try {
      const [st, list, guide] = await Promise.all([
        api.gpuStatus().catch(() => null),
        api.gpuListScripts().catch(() => [] as GpuScript[]),
        api.gpuAppGuidance().catch(() => null),
      ]);
      if (st) setStatus(st);
      setScripts(list);
      if (guide) setGuidance(guide);
    } finally {
      setLoading(false);
      setScriptsLoading(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const refreshScripts = async () => {
    setScriptsLoading(true);
    try {
      setScripts(await api.gpuListScripts());
    } catch (e) {
      setError(errorText(e));
    } finally {
      setScriptsLoading(false);
    }
  };

  const install = async (reinstall: boolean) => {
    if (installing) return;
    const yes = await ask(
      `${reinstall ? "Reinstall" : "Install"} AnyOS's CUDA runtime?\n\n` +
        "This downloads and installs into AnyOS's own data folder:\n" +
        "• uv (portable Python runner): about 16 MB\n" +
        "• Python 3.12 if this PC has none (usually about 40–100 MB)\n" +
        "• CuPy and CUDA runtime libraries: about 300 MB download, about 600 MB on disk\n\n" +
        "Nothing is installed system-wide and no administrator rights are needed. " +
        "GPU work runs on this Windows PC's NVIDIA GPU.",
      { title: "Install CUDA runtime", kind: "info" },
    );
    if (!yes) return;
    setError(null);
    setInstallLog([]);
    setInstalling(true);
    setResult(null);
    const channel = new Channel<GpuEvent>();
    channel.onmessage = (ev) => {
      if (ev.line) setInstallLog((prev) => [...prev.slice(-200), ev.line]);
      if (ev.done) {
        setInstalling(false);
        if (!ev.ok) setError(ev.line);
      }
    };
    try {
      await api.gpuInstallRuntime(channel);
      toast("CUDA runtime installed — run the GPU test to verify it", "success");
    } catch (e) {
      setError(errorText(e));
      toast("CUDA runtime installation did not finish", "error");
    } finally {
      setInstalling(false);
      await refresh();
    }
  };

  const runTest = async () => {
    if (running) return;
    setRunning("test");
    setError(null);
    setResult(null);
    try {
      const res = await api.gpuTest();
      setResult({ label: "CUDA device test", ok: res.ok, output: res.output });
      toast(res.ok ? "GPU computation verified on CUDA" : "GPU test reported a problem", res.ok ? "success" : "error");
    } catch (e) {
      const msg = errorText(e);
      setResult({ label: "CUDA device test", ok: false, output: msg });
      toast(msg, "error");
    } finally {
      setRunning(null);
    }
  };

  const runScript = async (script: GpuScript) => {
    const key = `${script.vm_id}:${script.rel}`;
    if (running) return;
    setRunning(key);
    setError(null);
    setResult(null);
    try {
      const res: GpuRunResult = await api.gpuRunScript(script.vm_id, script.rel);
      setResult({ label: `${script.vm_name} · ${script.rel}`, ok: res.ok, output: res.output });
      if (!res.ok) toast("The script exited with an error — read its output below", "error");
    } catch (e) {
      const msg = errorText(e);
      setResult({ label: `${script.vm_name} · ${script.rel}`, ok: false, output: msg });
      toast(msg, "error");
    } finally {
      setRunning(null);
    }
  };

  const addExample = async () => {
    try {
      const list = await api.gpuAddExample();
      setScripts(list);
      toast("Added cuda_demo.py to your first machine's shared folder", "success");
    } catch (e) {
      toast(errorText(e), "error");
    }
  };

  const openFeatures = () => {
    toast(
      "Enable “Virtual Machine Platform” and “Windows Subsystem for Linux”, ensure virtualization is on in firmware, then restart Windows",
      "info",
    );
    api.openTarget("optionalfeatures.exe").catch(() => {});
  };

  const detected = Boolean(status?.detected);
  const installed = Boolean(status?.runtime_installed);

  return (
    <div className="page fade-in">
      <div className="page-head">
        <div>
          <div className="page-title">GPU &amp; CUDA</div>
          <div className="page-sub">
            Run CUDA work on this PC&apos;s NVIDIA GPU — with the scripts kept in your AnyOS
            shared folders.
          </div>
        </div>
        <div style={{ display: "flex", gap: 8 }}>
          <HelpButton topic="anyos" />
          <button className="btn" onClick={() => void refresh()} disabled={loading || installing}>
            <RefreshCw size={14} className={loading ? "spin" : undefined} /> Rescan
          </button>
        </div>
      </div>

      {error && (
        <div
          role="alert"
          className="card"
          style={{
            padding: "12px 15px",
            marginBottom: 16,
            display: "flex",
            gap: 10,
            alignItems: "flex-start",
            borderColor: "rgba(248,113,113,0.35)",
            background: "rgba(248,113,113,0.07)",
          }}
        >
          <AlertTriangle size={16} style={{ color: "var(--red)", flex: "none", marginTop: 1 }} />
          <div style={{ fontSize: 12.5, lineHeight: 1.55, whiteSpace: "pre-wrap" }}>{error}</div>
        </div>
      )}

      <div className="section-label">
        <Cpu size={13} /> GPU on this PC
      </div>
      <div className="card settings-card">
        {loading && !status ? (
          <div className="settings-row">
            <div className="settings-label">
              <div className="k">
                <Loader2 size={13} className="spin" style={{ verticalAlign: -2, marginRight: 6 }} />
                Looking for an NVIDIA GPU…
              </div>
            </div>
          </div>
        ) : detected && status ? (
          <>
            <div className="settings-row" style={{ paddingTop: 14 }}>
              <div className="settings-label">
                <div className="k">{status.name}</div>
                <div className="s">
                  NVIDIA CUDA device detected on Windows. AnyOS runs GPU work here natively.
                </div>
              </div>
              <span className="status-pill running">
                <CheckCircle2 size={13} /> GPU detected
              </span>
            </div>
            <div className="mini-facts" style={{ paddingBottom: 14 }}>
              <div>
                <span>GPU memory</span>
                <b>
                  {status.free_mb != null && status.memory_mb != null
                    ? `${(status.free_mb / 1024).toFixed(1)} / ${(status.memory_mb / 1024).toFixed(1)} GB free`
                    : status.memory_mb != null
                      ? `${(status.memory_mb / 1024).toFixed(1)} GB`
                      : "—"}
                </b>
              </div>
              <div>
                <span>Driver</span>
                <b>{status.driver_version ?? "—"}</b>
              </div>
              <div>
                <span>CUDA (driver)</span>
                <b>{status.cuda_version ?? "—"}</b>
              </div>
              <div>
                <span>CUDA runtime</span>
                <b>{installed ? "Installed" : "Not installed yet"}</b>
              </div>
            </div>
          </>
        ) : (
          <div className="settings-row" style={{ paddingTop: 14 }}>
            <div className="settings-label">
              <div className="k">No NVIDIA GPU detected</div>
              <div className="s">
                CUDA needs an NVIDIA graphics card and driver (nvidia-smi was not found). On
                laptops with hybrid graphics, make sure the NVIDIA driver is installed and that
                the card is not disabled in Device Manager. Intel/AMD integrated graphics cannot
                run CUDA.
              </div>
            </div>
            <AlertTriangle size={17} style={{ color: "var(--amber)", flex: "none" }} />
          </div>
        )}
        <div className="settings-note" style={{ paddingBottom: 16, lineHeight: 1.6 }}>
          <b style={{ color: "var(--text-2)" }}>Why not inside the Linux VM?</b> Windows&apos;
          NVIDIA driver does not allow passing the GPU into AnyOS&apos;s virtual machine (QEMU),
          so the Linux desktop stays software-rendered and has no CUDA. Instead, this page gives
          Windows direct CUDA access and runs Python scripts from{" "}
          <code>~/AnyOS</code> — the same files you see in Linux. For CUDA inside Linux itself,
          use WSL2 (see below).
        </div>
      </div>

      {guidance && guidance.apps.length > 0 && (
        <>
          <div className="section-label">
            <Gauge size={13} /> What can this PC run?
          </div>
          <div className="card settings-card" style={{ padding: "14px 16px", marginBottom: 14 }}>
            <div className="guidance-intro">
              Built from what was actually detected on this PC
              {guidance.gpu_detected && guidance.gpu_name ? ` — ${guidance.gpu_name}` : " — no NVIDIA GPU found"}.
              Inside AnyOS Linux there is no GPU passthrough, so GPU-heavy work belongs to Windows or WSL2.
            </div>
            <div className="guidance-list">
              {guidance.apps.map((app) => (
                <div className={`guidance-item ${app.verdict}`} key={app.id}>
                  <div className="guidance-head">
                    <div className="guidance-namebox">
                      <b>{app.name}</b>
                      <span>
                        {app.blurb} · Best place: {app.where_to_run}
                      </span>
                    </div>
                    <span className={`guidance-chip ${app.verdict}`}>{app.verdict_label}</span>
                  </div>
                  <div className="guidance-detail">{app.detail}</div>
                  {app.steps.length > 0 && (
                    <ol className="guidance-steps">
                      {app.steps.map((step, i) => (
                        <li key={i}>{step}</li>
                      ))}
                    </ol>
                  )}
                </div>
              ))}
            </div>
          </div>
        </>
      )}

      {detected && (
        <>
          <div className="section-label">
            <Download size={13} /> Managed CUDA runtime
          </div>
          <div className="card settings-card">
            <div className="settings-row" style={{ paddingTop: 14 }}>
              <div className="settings-label">
                <div className="k">
                  {installed ? "CUDA runtime is installed" : "Set up CUDA once"}
                </div>
                <div className="s">
                  {installed
                    ? `CuPy + CUDA runtime libraries live in ${status?.cuda_dir || "the AnyOS data folder"} (${formatBytes(status?.runtime_size_bytes ?? 0)}).`
                    : "Installs uv, a private Python 3.12 environment, CuPy and the CUDA runtime libraries into AnyOS's data folder. About 300 MB download, about 600 MB on disk; no admin rights."}
                </div>
              </div>
              {installed ? (
                <div style={{ display: "flex", gap: 8, flexWrap: "wrap", justifyContent: "flex-end" }}>
                  <button className="btn primary" onClick={() => void runTest()} disabled={!!running || installing}>
                    {running === "test" ? <Loader2 size={14} className="spin" /> : <Play size={14} />}
                    {running === "test" ? "Running on GPU…" : "Run CUDA test"}
                  </button>
                  <button className="btn sm" onClick={() => void install(true)} disabled={installing || !!running}>
                    <RefreshCw size={13} /> Reinstall
                  </button>
                </div>
              ) : (
                <button className="btn primary" onClick={() => void install(false)} disabled={installing}>
                  {installing ? <Loader2 size={14} className="spin" /> : <Download size={14} />}
                  {installing ? "Installing…" : "Install CUDA runtime"}
                </button>
              )}
            </div>
            {(installing || installLog.length > 0) && (
              <div style={{ paddingBottom: 16 }}>
                <div className="block-title" style={{ marginBottom: 8 }}>
                  <Terminal size={13} style={{ verticalAlign: -2, marginRight: 6 }} />
                  Installation log
                </div>
                <pre className="gpu-output" aria-live="polite">
                  {installLog.length > 0 ? installLog.join("\n") : "Starting…"}
                  {installing ? "\n…" : ""}
                </pre>
              </div>
            )}
            {installed && !installing && installLog.length === 0 && (
              <div className="settings-note" style={{ paddingBottom: 16 }}>
                The test creates arrays on the GPU and checks a numeric result against the exact
                answer. You can reinstall at any time if the environment gets damaged.
              </div>
            )}
          </div>

          <div className="section-label">
            <FileText size={13} /> Run a Python script on the GPU
          </div>
          <div className="card settings-card">
            <div className="settings-row" style={{ paddingTop: 14 }}>
              <div className="settings-label">
                <div className="k">Scripts from your AnyOS shared folders</div>
                <div className="s">
                  Put any <code>.py</code> file in a machine&apos;s <code>~/AnyOS</code> folder
                  (inside Linux or on Windows). It appears here within a few seconds and runs
                  with the CUDA Python environment; <code>import cupy</code> uses the GPU and the
                  script&apos;s folder is its working directory.
                </div>
              </div>
              <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
                <button className="btn sm" onClick={() => void refreshScripts()} disabled={scriptsLoading}>
                  <RefreshCw size={13} className={scriptsLoading ? "spin" : undefined} /> Refresh
                </button>
                <button className="btn sm" onClick={() => void addExample()}>
                  <FolderOpen size={13} /> Add example script
                </button>
              </div>
            </div>
            <div style={{ paddingBottom: 14 }}>
              {scripts.length === 0 ? (
                <div style={{ fontSize: 12.5, color: "var(--text-3)", lineHeight: 1.6 }}>
                  No <code>.py</code> scripts are in your shared folders yet. Press{" "}
                  <b>Add example script</b> to drop <code>cuda_demo.py</code> into your first
                  machine&apos;s folder — it also appears in Linux at <code>~/AnyOS/cuda_demo.py</code>.
                </div>
              ) : (
                <div style={{ display: "flex", flexDirection: "column", gap: 7 }}>
                  {scripts.map((script) => {
                    const key = `${script.vm_id}:${script.rel}`;
                    const busy = running === key;
                    return (
                      <div
                        key={key}
                        style={{
                          display: "flex",
                          alignItems: "center",
                          gap: 10,
                          padding: "9px 11px",
                          border: "1px solid var(--border)",
                          borderRadius: 10,
                          background: "var(--surface)",
                        }}
                      >
                        <FileText size={15} style={{ color: "var(--text-3)", flex: "none" }} />
                        <div style={{ flex: 1, minWidth: 0 }}>
                          <div style={{ fontSize: 13, fontWeight: 550, wordBreak: "break-all" }}>
                            {script.rel}
                          </div>
                          <div style={{ fontSize: 11.5, color: "var(--text-3)" }}>
                            {script.vm_name} · ~/AnyOS/{script.rel} · {formatBytes(script.size_bytes)}
                          </div>
                        </div>
                        <button
                          className="btn sm"
                          aria-label={`Run ${script.rel} on the GPU`}
                          onClick={() => void runScript(script)}
                          disabled={!installed || !!running || installing}
                          title={installed ? "Run on the GPU" : "Install the CUDA runtime first"}
                        >
                          {busy ? <Loader2 size={13} className="spin" /> : <Play size={13} />}
                          {busy ? "Running…" : "Run"}
                        </button>
                      </div>
                    );
                  })}
                </div>
              )}
              {!installed && scripts.length > 0 && (
                <div className="settings-note" style={{ paddingBottom: 0, paddingTop: 10 }}>
                  Install the CUDA runtime above to run these scripts on the GPU.
                </div>
              )}
            </div>
          </div>
        </>
      )}

      {result && (
        <>
          <div className="section-label">
            <Terminal size={13} /> Output
          </div>
          <div className="card settings-card" style={{ padding: "14px 16px" }}>
            <div style={{ display: "flex", alignItems: "center", gap: 10, marginBottom: 10 }}>
              <span className={`status-pill ${result.ok ? "running" : ""}`} style={result.ok ? undefined : { color: "var(--red)" }}>
                {result.ok ? <CheckCircle2 size={13} /> : <AlertTriangle size={13} />}
                {result.ok ? "Passed" : "Failed"}
              </span>
              <span style={{ fontSize: 13, fontWeight: 550 }}>{result.label}</span>
            </div>
            <pre className="gpu-output">{result.output || "(no output)"}</pre>
          </div>
        </>
      )}

      <div className="section-label">
        <Info size={13} /> Want CUDA inside Linux itself?
      </div>
      <div className="card settings-card">
        <div className="settings-row" style={{ paddingTop: 14 }}>
          <div className="settings-label">
            <div className="k">Use WSL2 for Linux + CUDA</div>
            <div className="s" style={{ lineHeight: 1.6 }}>
              Microsoft and NVIDIA support GPU compute in Linux through <b>WSL2</b>, not through
              a virtual machine like AnyOS&apos;s Workbench. To use it: 1) enable{" "}
              <b>Virtual Machine Platform</b> and <b>Windows Subsystem for Linux</b> in Windows
              features; 2) make sure virtualization (Intel VT-x / AMD-V) is on in firmware;
              3) restart Windows; 4) open PowerShell and run <code>wsl --install -d Ubuntu</code>
              . Your existing NVIDIA driver is shared with WSL automatically, so{" "}
              <code>nvidia-smi</code> and CUDA Python packages work inside that Ubuntu.
            </div>
          </div>
          <button className="btn sm" onClick={openFeatures}>
            <ExternalLink size={13} /> Open Windows features
          </button>
        </div>
        <div className="settings-note" style={{ paddingBottom: 16 }}>
          WSL2 is separate from your AnyOS machines and needs a Windows restart plus
          virtualization support. Inside AnyOS Workbench, CPU, RAM, containers, ports and
          backups all work without it.
        </div>
      </div>

      {status && (
        <div style={{ marginTop: 18, fontSize: 11.5, color: "var(--text-3)", display: "flex", gap: 8, alignItems: "center" }}>
          <HardDrive size={12} /> AnyOS GPU files: <code>{status.cuda_dir}</code>
        </div>
      )}
    </div>
  );
}
