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

// New catalog releases reuse the bundled, licence-attributed media of the
// previous release of the same distribution until new screenshots are fetched.
const MEDIA_ALIASES: Record<string, string> = {
  "ubuntu-2604": "ubuntu-2510",
  "fedora-45": "fedora-42",
  "fedora-workstation-45": "fedora-42",
  "alpine-323": "alpine-321",
  "opensuse-tumbleweed": "opensuse-leap",
  "zorin-18": "zorin-17",
};

export function mediaFor(id: string): DistroMedia {
  return MEDIA[id] ?? MEDIA[MEDIA_ALIASES[id] ?? ""] ?? EMPTY;
}

/**
 * Zorin ships a wide wordmark rather than a square mark, and it turns to mush
 * in a small tile. It falls back to the letter tile like a distro with no logo.
 */
const WIDE_MARK = new Set(["zorin-17", "zorin-18"]);

export function squareLogo(id: string): string | null {
  const logo = MEDIA[id]?.logo ?? MEDIA[MEDIA_ALIASES[id] ?? ""]?.logo ?? null;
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
  "ubuntu-2604": "https://help.ubuntu.com/",
  "ubuntu-desktop-2404": "https://help.ubuntu.com/",
  "debian-13": "https://www.debian.org/doc/",
  "fedora-45": "https://docs.fedoraproject.org/",
  "alpine-323": "https://wiki.alpinelinux.org/",
  "rocky-9": "https://docs.rockylinux.org/",
  "almalinux-9": "https://wiki.almalinux.org/",
  "opensuse-leap": "https://doc.opensuse.org/",
  "opensuse-tumbleweed": "https://en.opensuse.org/Portal:Tumbleweed",
  "fedora-workstation-45": "https://docs.fedoraproject.org/en-US/fedora/latest/",
  "cachyos": "https://wiki.cachyos.org/",
  "bazzite": "https://docs.bazzite.gg/",
  "linux-mint-22": "https://linuxmint.com/documentation.php",
  "popos-2404": "https://support.system76.com/",
  "zorin-17": "https://help.zorin.com/",
  "zorin-18": "https://help.zorin.com/",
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
