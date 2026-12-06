import { squareLogo } from "../lib/media";

/**
 * The distro's real logo when we have one, a brand-coloured letter when we
 * do not. The tile stays the same size so layouts never shift between the two.
 */
export function DistroOrb({
  name,
  accent,
  distroId,
  size = 42,
}: {
  name: string;
  accent: string;
  distroId?: string;
  size?: number;
}) {
  const letter = name.trim().charAt(0).toUpperCase();
  const logo = distroId ? squareLogo(distroId) : null;

  return (
    <div
      className="distro-orb"
      style={{
        width: size,
        height: size,
        borderRadius: size * 0.31,
        fontSize: size * 0.38,
        background: logo
          ? "linear-gradient(150deg, rgba(255,255,255,0.10), rgba(255,255,255,0.03))"
          : `linear-gradient(145deg, ${accent}, ${shade(accent, -22)})`,
        boxShadow: logo
          ? `inset 0 0 0 1px rgba(255,255,255,0.12), 0 6px 16px -8px rgba(0,0,0,0.9)`
          : undefined,
      }}
    >
      {logo ? (
        <img
          src={logo}
          alt={`${name} logo`}
          draggable={false}
          style={{
            width: size * 0.62,
            height: size * 0.62,
            objectFit: "contain",
            // Logos arrive as black-on-transparent, white-on-transparent, or
            // full colour. This keeps the dark ones visible without a filter
            // guessing wrong on the bright ones.
            filter: "drop-shadow(0 1px 1px rgba(0,0,0,0.35))",
          }}
        />
      ) : (
        letter
      )}
    </div>
  );
}

function shade(hex: string, percent: number): string {
  const h = hex.replace("#", "");
  const num = parseInt(h.length === 3 ? h.split("").map((c) => c + c).join("") : h, 16);
  let r = (num >> 16) & 0xff;
  let g = (num >> 8) & 0xff;
  let b = num & 0xff;
  r = Math.max(0, Math.min(255, r + (percent / 100) * 255));
  g = Math.max(0, Math.min(255, g + (percent / 100) * 255));
  b = Math.max(0, Math.min(255, b + (percent / 100) * 255));
  return `#${((1 << 24) + (Math.round(r) << 16) + (Math.round(g) << 8) + Math.round(b))
    .toString(16)
    .slice(1)}`;
}

