import { useEffect, useState } from "react";
import {
  Briefcase,
  Code2,
  GraduationCap,
  Loader2,
  Palette,
  Wrench,
} from "lucide-react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import type { RolePresetInfo, RoleResult } from "../types";

const ICONS: Record<string, typeof Code2> = {
  student: GraduationCap,
  developer: Code2,
  creator: Palette,
  tinkerer: Wrench,
  office: Briefcase,
};

/**
 * The five role presets (item 3): starter files, a desktop wallpaper and a
 * curated set of recommended Workbench packs. Used both by the first-open
 * welcome dialog and by "Change role & starter kit" in Machine tools.
 */
export function RolePresetGrid({
  vmId,
  onApplied,
  disabled = false,
}: {
  vmId: string;
  onApplied?: (res: RoleResult) => void | Promise<void>;
  disabled?: boolean;
}) {
  const toast = useStore((s) => s.toast);
  const refreshVms = useStore((s) => s.refreshVms);
  const [presets, setPresets] = useState<RolePresetInfo[]>([]);
  const [busy, setBusy] = useState<string | null>(null);

  useEffect(() => {
    api
      .listRolePresets()
      .then(setPresets)
      .catch(() => {});
  }, []);

  const choose = async (preset: RolePresetInfo) => {
    if (busy || disabled) return;
    setBusy(preset.id);
    try {
      const res = await api.applyRolePreset(vmId, preset.id);
      await refreshVms();
      toast(res.message, "success");
      await onApplied?.(res);
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setBusy(null);
    }
  };

  if (presets.length === 0) {
    return (
      <div className="settings-note" style={{ paddingTop: 0 }}>
        <Loader2 size={14} className="spin" /> Loading role presets...
      </div>
    );
  }

  return (
    <div className="role-grid">
      {presets.map((preset) => {
        const Icon = ICONS[preset.id] ?? Code2;
        const working = busy === preset.id;
        return (
          <button
            key={preset.id}
            type="button"
            className="role-card"
            onClick={() => void choose(preset)}
            disabled={!!busy || disabled}
            aria-label={`${preset.name}: ${preset.tagline}`}
            data-role={preset.id}
          >
            <span className="role-icon">
              {working ? <Loader2 size={18} className="spin" /> : <Icon size={18} />}
            </span>
            <span className="role-copy">
              <b>{preset.name}</b>
              <span>{preset.tagline}</span>
              <em>{preset.files.join(", ")}, wallpaper.svg</em>
              {preset.pack_names.length > 0 && (
                <em style={{ color: "var(--accent-2)" }}>
                  Packs: {preset.pack_names.join(" · ")}
                </em>
              )}
            </span>
          </button>
        );
      })}
    </div>
  );
}
