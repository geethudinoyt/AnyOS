import { useState } from "react";
import { Loader2, X } from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import { useEscapeKey } from "../lib/useEscape";
import { RolePresetGrid } from "./RolePresets";

/**
 * "What do you want to do?" shown once per machine the first time its desktop
 * opens (item 3). Choosing a role creates starter files and a wallpaper in the
 * machine's shared folder, applies the wallpaper on a running Xfce desktop,
 * and recommends a matching set of Workbench packs.
 */
export function RoleWelcomeModal({ vmId, machineName }: { vmId: string; machineName: string }) {
  const refreshVms = useStore((s) => s.refreshVms);
  const toast = useStore((s) => s.toast);
  const [busy, setBusy] = useState<string | null>(null);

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
        style={{ maxWidth: 760 }}
      >
        <div className="modal-head">
          <div style={{ display: "flex", alignItems: "flex-start", justifyContent: "space-between", gap: 12 }}>
            <div>
              <div className="modal-title" id="role-welcome-title">
                What do you want to do?
              </div>
              <div className="modal-sub">
                Pick a role preset for {machineName}: it adds starter files and a wallpaper to{" "}
                <code>~/AnyOS/Starter</code> and recommends matching packs. You can change it
                later from the machine's menu - nothing is installed automatically.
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
          <RolePresetGrid
            vmId={vmId}
            disabled={!!busy}
            onApplied={async () => {
              setBusy("done");
              await refreshVms();
            }}
          />

          <div className="settings-note" style={{ paddingBottom: 0, marginTop: 12 }}>
            Starter files and the wallpaper are saved in your shared folder, so they also show up
            on Windows in your AnyOS folder. Recommended packs are highlighted in <b>Packs</b> -
            install only the ones you want. The desktop checklist opens on the next Workbench
            login (or from <b>AnyOS First Steps Checklist</b> on the desktop).
          </div>
        </div>

        <div className="modal-foot">
          <button className="btn ghost" onClick={() => void skip()} disabled={!!busy}>
            {busy === "skip" ? "Skipping..." : "Skip for now"}
          </button>
        </div>
      </div>
    </div>
  );
}
