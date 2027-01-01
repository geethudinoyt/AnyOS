import { useState } from "react";
import {
  BookOpen,
  FileText,
  GraduationCap,
  Loader2,
  Sparkles,
  TerminalSquare,
  Wrench,
  X,
} from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import { useEscapeKey } from "../lib/useEscape";

const ROLES = [
  {
    id: "learn",
    name: "Learn Linux",
    tagline: "A friendly guide and command cheat sheet",
    icon: BookOpen,
    files: "README.md, linux-cheatsheet.txt",
  },
  {
    id: "code",
    name: "Code",
    tagline: "Python, Bash and HTML starter files",
    icon: TerminalSquare,
    files: "hello.py, hello.sh, web/index.html",
  },
  {
    id: "write",
    name: "Write",
    tagline: "A blank page and a letter template",
    icon: FileText,
    files: "welcome.md, letter-template.txt",
  },
  {
    id: "study",
    name: "Study",
    tagline: "A study plan and flashcard notes",
    icon: GraduationCap,
    files: "study-plan.md, flashcards.md",
  },
  {
    id: "build",
    name: "Build",
    tagline: "C, Make and Arduino starter files",
    icon: Wrench,
    files: "hello.c, Makefile, blink.ino",
  },
  {
    id: "tinker",
    name: "Tinker",
    tagline: "Small things to try and edit",
    icon: Sparkles,
    files: "README.md, hello.py, web/index.html",
  },
] as const;

/**
 * "What do you want to do?" — shown once per machine the first time its
 * desktop opens. Choosing a role writes starter files into the machine's
 * shared folder (they appear in ~/AnyOS/Starter inside Linux).
 */
export function RoleWelcomeModal({ vmId, machineName }: { vmId: string; machineName: string }) {
  const refreshVms = useStore((s) => s.refreshVms);
  const toast = useStore((s) => s.toast);
  const [busy, setBusy] = useState<string | null>(null);

  const choose = async (role: string) => {
    if (busy) return;
    setBusy(role);
    try {
      const res = await api.applyRolePreset(vmId, role);
      await refreshVms();
      toast(res.message, "success");
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  const skip = async () => {
    if (busy) return;
    setBusy("skip");
    try {
      await api.skipWelcome(vmId);
      await refreshVms();
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };
  useEscapeKey(() => void skip(), !busy);

  return (
    <div className="overlay" style={{ zIndex: 650 }}>
      <div
        className="modal fade-in"
        role="dialog"
        aria-modal="true"
        aria-labelledby="role-welcome-title"
        style={{ maxWidth: 720 }}
      >
        <div className="modal-head">
          <div style={{ display: "flex", alignItems: "flex-start", justifyContent: "space-between", gap: 12 }}>
            <div>
              <div className="modal-title" id="role-welcome-title">
                What do you want to do?
              </div>
              <div className="modal-sub">
                Pick a starting point for {machineName}. AnyOS adds a few starter files to{" "}
                <code>~/AnyOS/Starter</code> inside Linux and remembers your choice. You can
                change your mind at any time — nothing is installed yet.
              </div>
            </div>
            <button
              className="btn sm ghost"
              onClick={() => void skip()}
              aria-label="Close without choosing"
              disabled={!!busy}
            >
              <X size={14} />
            </button>
          </div>
        </div>

        <div className="modal-body">
          <div className="role-grid">
            {ROLES.map((r) => {
              const Icon = r.icon;
              const working = busy === r.id;
              return (
                <button
                  key={r.id}
                  type="button"
                  className="role-card"
                  onClick={() => void choose(r.id)}
                  disabled={!!busy}
                  aria-label={`${r.name}: ${r.tagline}`}
                >
                  <span className="role-icon">
                    {working ? <Loader2 size={18} className="spin" /> : <Icon size={18} />}
                  </span>
                  <span className="role-copy">
                    <b>{r.name}</b>
                    <span>{r.tagline}</span>
                    <em>{r.files}</em>
                  </span>
                </button>
              );
            })}
          </div>

          <div className="settings-note" style={{ paddingBottom: 0, marginTop: 12 }}>
            Files are created in your shared folder, so they also show up on Windows in your
            AnyOS folder. You can install toolkits later from <b>Packs</b>, and the desktop
            checklist will open on the next Workbench login (or from{" "}
            <b>AnyOS First Steps Checklist</b> on the desktop).
          </div>
        </div>

        <div className="modal-foot">
          <button className="btn ghost" onClick={() => void skip()} disabled={!!busy}>
            {busy === "skip" ? "Skipping…" : "Skip for now"}
          </button>
        </div>
      </div>
    </div>
  );
}
