import raw from "../data/distro-media.json";

export interface Screenshot {
  src: string;
  width: number;
  height: number;
  title: string;
  author: string;
  license: string;
  source: string;
}

export interface DistroMedia {
  logo: string | null;
  summary: string;
  wikiUrl: string | null;
  screenshots: Screenshot[];
  fetchedAt?: string;
}

const MEDIA = raw as unknown as Record<string, DistroMedia>;

const EMPTY: DistroMedia = {
  logo: null,
  summary: "",
  wikiUrl: null,
  screenshots: [],
};

export function mediaFor(id: string): DistroMedia {
  return MEDIA[id] ?? EMPTY;
}

/**
 * Zorin ships a wide wordmark rather than a square mark, and it turns to mush
 * in a small tile. It falls back to the letter tile like a distro with no logo.
 */
const WIDE_MARK = new Set(["zorin-17"]);

export function squareLogo(id: string): string | null {
  const logo = MEDIA[id]?.logo ?? null;
  return logo && !WIDE_MARK.has(id) ? logo : null;
}

/** A YouTube search that always resolves, instead of a video id that rots. */
export function watchUrl(query: string): string {
  return `https://www.youtube.com/results?search_query=${encodeURIComponent(query)}`;
}
