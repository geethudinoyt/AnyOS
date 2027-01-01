import { CircleHelp } from "lucide-react";
import { navigate } from "../lib/router";

/**
 * Contextual help button for a screen header. Opens the matching section of
 * the offline Learn page and briefly highlights it.
 */
export function HelpButton({ topic, label = "Help" }: { topic: string; label?: string }) {
  return (
    <button
      type="button"
      className="btn sm ghost help-btn"
      title="Open the matching Learn section"
      aria-label={`Help for this screen: open Learn`}
      onClick={() => navigate({ name: "learn", topic })}
    >
      <CircleHelp size={14} />
      {label}
    </button>
  );
}
