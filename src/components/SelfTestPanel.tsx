import { useCallback, useEffect, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Loader2,
  MinusCircle,
  Play,
  Wrench,
  XCircle,
} from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import type { SelfTestReport, SelfTestStep } from "../types";

function StepIcon({ status }: { status: SelfTestStep["status"] }) {
  if (status === "pass") return <CheckCircle2 size={15} />;
  if (status === "warn") return <AlertTriangle size={15} />;
  if (status === "fail") return <XCircle size={15} />;
  return <MinusCircle size={15} />;
}

interface RepairOption {
  component: string;
  label: string;
  detail: string;
  needsRunning: boolean;
}

const REPAIRS: RepairOption[] = [
  {
    component: "engine",
    label: "Engine",
    detail: "Download, verify and reinstall the portable Linux engine. Stop machines first.",
    needsRunning: false,
  },
  {
    component: "workbench",
    label: "Workbench image",
    detail: "Download, verify and reinstall the AnyOS Workbench base image (~1.8 GB).",
    needsRunning: false,
  },
  {
    component: "agent",
    label: "Guest agent",
    detail: "Reinstall the agent inside the running machine and restart shared-folder sync.",
    needsRunning: true,
  },
  {
    component: "share",
    label: "Shared folders",
    detail: "Recreate the Windows folder, fix permissions inside Linux and write a probe file.",
    needsRunning: true,
  },
];

/**
 * End-to-end self-test (item 103) and per-component repair actions (item 105).
 * Shared by the machine insights dialog and the Settings self-check card.
 */
export function SelfTestPanel({
  vmId,
  vmName,
  running,
  onChanged,
}: {
  vmId: string | null;
  vmName: string | null;
  running?: boolean;
  onChanged?: () => void;
}) {
  const toast = useStore((s) => s.toast);
  const [report, setReport] = useState<SelfTestReport | null>(null);
  const [testing, setTesting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [confirmRepair, setConfirmRepair] = useState<string | null>(null);
  const [repairing, setRepairing] = useState<string | null>(null);
  const [repairNote, setRepairNote] = useState<string | null>(null);

  const runTest = useCallback(async () => {
    setTesting(true);
    setError(null);
    try {
      const result = await api.runSelfTest(vmId);
      setReport(result);
    } catch (e) {
      setError(String(e));
      toast(String(e), "error");
    } finally {
      setTesting(false);
    }
  }, [vmId, toast]);

  // A different machine selected in Settings starts with a clean slate.
  useEffect(() => {
    setReport(null);
    setError(null);
    setRepairNote(null);
    setConfirmRepair(null);
  }, [vmId]);

  const repair = async (option: RepairOption) => {
    setRepairing(option.component);
    setRepairNote(null);
    try {
      const message = await api.repairComponent(
        option.component,
        option.needsRunning ? vmId : null,
        option.needsRunning ? vmName : null,
      );
      setRepairNote(message);
      toast(message, "success");
      onChanged?.();
      // Show whether the repair really fixed things.
      setTesting(true);
      try {
        setReport(await api.runSelfTest(vmId));
      } catch {
        /* the repair message already told the person what happened */
      } finally {
        setTesting(false);
      }
    } catch (e) {
      setRepairNote(String(e));
      toast(String(e), "error");
    } finally {
      setRepairing(null);
      setConfirmRepair(null);
    }
  };

  return (
    <div className="selftest">
      <div className="selftest-head">
        <div style={{ minWidth: 0 }}>
          <b>Run self-test</b>
          <span>
            Checks the engine, Workbench content, acceleration, the machine disk, the display
            stream, the guest agent, a shared-folder round-trip and Linux networking end to end
            {vmName ? ` on ${vmName}` : ""}.
          </span>
        </div>
        <button className="btn sm primary" onClick={() => void runTest()} disabled={testing}>
          {testing ? <Loader2 size={13} className="spin" /> : <Play size={13} />}
          {testing ? "Testing…" : report ? "Run again" : "Run self-test"}
        </button>
      </div>

      {error && <div className="selftest-error">{error}</div>}

      {report && (
        <>
          <div className={`selftest-summary ${report.overall}`} role="status" aria-live="polite">
            <b>
              {report.overall === "pass"
                ? "Self-test passed"
                : report.overall === "attention"
                  ? "Self-test passed with notes"
                  : "Self-test found problems"}
            </b>
            <span>{report.summary}</span>
          </div>
          <div className="selftest-steps">
            {report.steps.map((s) => (
              <div key={s.id} className={`selftest-step ${s.status}`}>
                <span className="selftest-icon">
                  <StepIcon status={s.status} />
                </span>
                <div className="selftest-text">
                  <b>{s.title}</b>
                  <span>{s.detail}</span>
                </div>
                <span className="selftest-ms">{s.ms > 0 ? `${s.ms} ms` : ""}</span>
              </div>
            ))}
          </div>
        </>
      )}

      <div className="selftest-repairs">
        <div className="selftest-repairs-title">
          <Wrench size={13} /> Repair a component
        </div>
        <div className="selftest-repair-grid">
          {REPAIRS.map((option) => {
            const blocked = option.needsRunning && !running;
            const busy = repairing === option.component;
            const confirming = confirmRepair === option.component;
            return (
              <div className="selftest-repair" key={option.component}>
                <div className="selftest-repair-text">
                  <b>{option.label}</b>
                  <span>{option.detail}</span>
                </div>
                {confirming ? (
                  <div className="selftest-repair-confirm">
                    <button
                      className="btn sm"
                      onClick={() => setConfirmRepair(null)}
                      disabled={busy}
                    >
                      Cancel
                    </button>
                    <button
                      className="btn sm primary"
                      onClick={() => void repair(option)}
                      disabled={busy}
                    >
                      {busy ? <Loader2 size={12} className="spin" /> : <Wrench size={12} />}
                      {busy ? "Repairing…" : "Confirm repair"}
                    </button>
                  </div>
                ) : (
                  <button
                    className="btn sm"
                    onClick={() => setConfirmRepair(option.component)}
                    disabled={blocked || repairing !== null}
                    title={
                      blocked
                        ? "Start the machine first — this repair runs inside the running Linux system."
                        : option.detail
                    }
                  >
                    Repair
                  </button>
                )}
              </div>
            );
          })}
        </div>
        {repairNote && <div className="selftest-repair-note">{repairNote}</div>}
      </div>
    </div>
  );
}
