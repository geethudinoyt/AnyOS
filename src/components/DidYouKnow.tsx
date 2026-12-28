import { Lightbulb } from "lucide-react";

export const TIPS = [
  "Press Ctrl+K to jump to any screen or start, open or pause a machine without hunting through the sidebar.",
  "Files in the Linux ~/AnyOS folder appear in your Windows AnyOS folder within a few seconds — and the other way round.",
  "Paste an error message into Linux Coach for a plain-language explanation and copyable next steps; it works offline.",
  "Tune on a machine card lets you change memory, processors, disk size and the display mode; stop the machine to grow the disk.",
  "The Ports dialog now lists servers listening inside Linux so you can forward and open them on Windows in one click.",
  "Right-click a machine or use Backups to save a restore point before trying something risky; Go back returns to it.",
  "Pack Lite editions install just the core tools when free disk space is tight.",
  "Press F1 or Ctrl+? for the full keyboard shortcut sheet.",
];

/**
 * A small "Did you know?" strip for loading, empty and success states.
 * Picks a deterministic tip from the given key so it does not flicker.
 */
export function DidYouKnow({ seed = 0, text }: { seed?: number; text?: string }) {
  const tip = text ?? TIPS[Math.abs(seed) % TIPS.length];
  return (
    <div className="didyouknow" role="note">
      <Lightbulb size={14} />
      <span>
        <b>Did you know?</b> {tip}
      </span>
    </div>
  );
}
