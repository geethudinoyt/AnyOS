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

/**
 * Official documentation where we know it. Anything else falls back to a
 * search, so custom distros get a working link too.
 */
const DOCS: Record<string, string> = {
  "ubuntu-2404": "https://help.ubuntu.com/",
  "ubuntu-2510": "https://help.ubuntu.com/",
  "ubuntu-desktop-2404": "https://help.ubuntu.com/",
  "debian-13": "https://www.debian.org/doc/",
  "fedora-42": "https://docs.fedoraproject.org/",
  "alpine-321": "https://wiki.alpinelinux.org/",
  "rocky-9": "https://docs.rockylinux.org/",
  "almalinux-9": "https://wiki.almalinux.org/",
  "opensuse-leap": "https://doc.opensuse.org/",
  "linux-mint-22": "https://linuxmint.com/documentation.php",
  "popos-2404": "https://support.system76.com/",
  "zorin-17": "https://help.zorin.com/",
  arch: "https://wiki.archlinux.org/",
  manjaro: "https://wiki.manjaro.org/",
  kali: "https://www.kali.org/docs/",
  nixos: "https://nixos.org/manual/nixos/stable/",
  void: "https://docs.voidlinux.org/",
  tinycore: "http://tinycorelinux.net/",
  tails: "https://tails.net/doc/",
};

export function docsUrl(id: string, name: string): string {
  return DOCS[id] ?? `https://www.google.com/search?q=${encodeURIComponent(`${name} documentation`)}`;
}

export function communityUrl(name: string): string {
  return `https://www.reddit.com/search/?q=${encodeURIComponent(`${name} linux help`)}`;
}
