import { useEffect, useState } from "react";
import {
  ArrowLeft,
  ArrowRight,
  CheckCircle2,
  Cpu,
  HardDrive,
  Loader2,
  MemoryStick,
  ShieldCheck,
} from "lucide-react";
import { api } from "../lib/api";
import { useEscapeKey } from "../lib/useEscape";
import type { HostCapacity, RecommendedResources } from "../types";

function gb(mb: number): string {
  if (!mb || mb <= 0) return "-";
  const value = mb / 1024;
  return value >= 10 ? `${value.toFixed(0)} GB` : `${value.toFixed(1)} GB`;
}

/**
 * First-run hardware check: a short four-step wizard that explains this PC's
 * RAM, processor and free disk in plain words and recommends safe defaults
 * for the first Linux machine. It changes nothing by itself.
 */
export function HardwareCheckModal({ onClose }: { onClose: () => void }) {
  const [step, setStep] = useState(0);
  const [cap, setCap] = useState<HostCapacity | null>(null);
  const [rec, setRec] = useState<RecommendedResources | null>(null);
  const [failed, setFailed] = useState(false);
  useEscapeKey(onClose, true);

  useEffect(() => {
    let alive = true;
    Promise.all([api.hostCapacity(), api.recommendedResources()])
      .then(([c, r]) => {
        if (!alive) return;
        setCap(c);
        setRec(r);
      })
      .catch(() => {
        if (alive) setFailed(true);
      });
    return () => {
      alive = false;
    };
  }, []);

  const loading = !cap || !rec;
  const steps = [
    { key: "memory", title: "Memory", icon: MemoryStick },
    { key: "processor", title: "Processor", icon: Cpu },
    { key: "disk", title: "Disk space", icon: HardDrive },
    { key: "summary", title: "Recommended", icon: CheckCircle2 },
  ];
  const last = step === steps.length - 1;

  return (
    <div
      className="overlay"
      style={{ zIndex: 640 }}
      onMouseDown={(e) => e.target === e.currentTarget && onClose()}
    >
      <div
        className="modal fade-in hw-wizard"
        role="dialog"
        aria-modal="true"
        aria-labelledby="hw-check-title"
        style={{ maxWidth: 580 }}
      >
        <div className="modal-head">
          <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
            <div className="hw-orb">
              <ShieldCheck size={20} />
            </div>
            <div>
              <div className="modal-title" id="hw-check-title">
                First, a quick check of this PC
              </div>
              <div className="modal-sub">
                What your computer can comfortably give a Linux machine. Nothing is installed or
                changed by this check.
              </div>
            </div>
          </div>
          <div className="hw-steps" aria-label={`Step ${step + 1} of ${steps.length}`}>
            {steps.map((s, i) => (
              <button
                key={s.key}
                type="button"
                className={`hw-step-dot ${i === step ? "active" : ""} ${i < step ? "done" : ""}`}
                onClick={() => setStep(i)}
                aria-label={`Go to step ${i + 1}: ${s.title}`}
                aria-current={i === step ? "step" : undefined}
              >
                <s.icon size={13} /> {s.title}
              </button>
            ))}
          </div>
        </div>

        <div className="modal-body">
          {failed ? (
            <div className="apps-note" role="alert">
              <Cpu size={16} />
              <div>
                <b>Could not read this PC&apos;s hardware.</b>
                <span>AnyOS will still pick safe defaults from Windows when you create a machine.</span>
              </div>
            </div>
          ) : loading ? (
            <div className="hw-loading" role="status">
              <Loader2 size={18} className="spin" /> Reading this PC&apos;s memory, CPU and free disk...
            </div>
          ) : step === 0 ? (
            <div className="hw-panel">
              <div className="hw-metric">
                <MemoryStick size={18} />
                <b>{gb(cap.memory_mb)}</b>
                <span>RAM on this PC</span>
              </div>
              <p>
                Linux and Windows share this memory. AnyOS leaves most of it for Windows, this
                app and your browser, and recommends <b>{gb(rec.memory_mb)}</b> for a Linux
                machine.
              </p>
              <div className="hw-tip">
                In the next screen, <b>Light</b> gives a machine less memory, <b>Balanced</b> uses
                the recommendation and <b>Performance</b> gives it more for compilers and CAD.
              </div>
            </div>
          ) : step === 1 ? (
            <div className="hw-panel">
              <div className="hw-metric">
                <Cpu size={18} />
                <b>{cap.cpus}</b>
                <span>processor threads</span>
              </div>
              <p>
                A virtual machine gets <b>{rec.cpus} vCPU</b> by default. The remaining threads
                stay free for Windows, this app and background work, so the PC stays responsive.
              </p>
              <div className="hw-tip">
                More vCPUs help software rendering and big builds, but too many can make Windows
                feel sluggish. You can change the count per machine in Tune.
              </div>
            </div>
          ) : step === 2 ? (
            <div className="hw-panel">
              <div className="hw-metric">
                <HardDrive size={18} />
                <b>{gb(cap.disk_free_mb)}</b>
                <span>free on the AnyOS drive</span>
              </div>
              <p>
                New machines start with a <b>{rec.disk_gb} GB</b> virtual disk. It grows only as
                Linux writes files, so an empty machine uses a few hundred MB of real disk and
                still has plenty of room for apps and projects.
              </p>
              <div className="hw-tip">
                {cap.disk_free_mb > 0 && cap.disk_free_mb < (rec.disk_gb + 8) * 1024
                  ? "Free space is a little tight for the full recommendation. AnyOS keeps at least 4 GB free for Windows and can extend a machine later."
                  : "If a machine runs low on space later, AnyOS warns you and can grow the disk while Linux is running."}
              </div>
            </div>
          ) : (
            <div className="hw-panel">
              <div className="hw-rec-grid">
                <div>
                  <MemoryStick size={16} />
                  <b>{gb(rec.memory_mb)}</b>
                  <span>Memory</span>
                </div>
                <div>
                  <Cpu size={16} />
                  <b>{rec.cpus} vCPU</b>
                  <span>Processors</span>
                </div>
                <div>
                  <HardDrive size={16} />
                  <b>{rec.disk_gb} GB</b>
                  <span>Virtual disk</span>
                </div>
              </div>
              <p>
                This is the <b>Balanced</b> size AnyOS will suggest for your first Linux machine.
                It is a safe starting point for everyday work and leaves headroom for Windows.
              </p>
              <div className="hw-tip">
                You can still choose Light or Performance in the picker, and change RAM, vCPU or
                disk later with Tune on any machine card.
              </div>
            </div>
          )}
        </div>

        <div className="modal-foot">
          {!last && (
            <button
              type="button"
              className="btn ghost"
              onClick={() => setStep((s) => Math.max(0, s - 1))}
              disabled={step === 0}
            >
              <ArrowLeft size={14} /> Back
            </button>
          )}
          <button
            type="button"
            className="btn primary"
            onClick={() => (last ? onClose() : setStep((s) => s + 1))}
            disabled={loading && !failed && !last}
          >
            {last ? (
              <>
                <CheckCircle2 size={14} /> Choose my Linux
              </>
            ) : (
              <>
                Next <ArrowRight size={14} />
              </>
            )}
          </button>
        </div>
      </div>
    </div>
  );
}
