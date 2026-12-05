// Scrape distro logos and screenshots into public/distros and write
// src/data/distro-media.json.
//
// Sources are Wikipedia (article summary + lead image) and Wikimedia Commons
// (freely licensed screenshots, with license and author recorded so the UI can
// credit them). Nothing is hot-linked: every file is downloaded once and
// bundled, so the app works offline.
//
//   node scripts/scrape-distros.mjs [--only ubuntu-2404] [--force]
import { mkdir, writeFile, readFile } from "node:fs/promises";
import { existsSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const outDir = path.join(root, "public", "distros");
const mediaFile = path.join(root, "src", "data", "distro-media.json");
const catalog = JSON.parse(
  await readFile(path.join(root, "src-tauri", "catalog.json"), "utf8")
);

const UA =
  "AnyOS/0.1 (open-source Linux VM app; https://github.com/anyos) node-fetch";

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function get(url, attempt = 0) {
  const res = await fetch(url, { headers: { "User-Agent": UA } });
  if (res.status === 429 && attempt < 6) {
    const retry = Number(res.headers.get("retry-after"));
    const wait = Number.isFinite(retry) && retry > 0 ? retry * 1000 : 1500 * 2 ** attempt;
    console.log(`   429, waiting ${Math.round(wait / 1000)}s`);
    await sleep(wait);
    return get(url, attempt + 1);
  }
  if (!res.ok) throw new Error(`${res.status} ${res.statusText} for ${url}`);
  return res;
}
const json = (url) => get(url).then((r) => r.json());

/** Wikipedia article + a Commons search that tends to find real screenshots. */
const SOURCES = {
  "ubuntu-2404": { wiki: "Ubuntu", search: "Ubuntu 24.04 screenshot" },
  "ubuntu-2510": { wiki: "Ubuntu", search: "Ubuntu 25.10 screenshot" },
  "debian-13": { wiki: "Debian", search: "Debian 12 screenshot" },
  "fedora-42": { wiki: "Fedora Linux", search: "Fedora Linux screenshot" },
  "alpine-321": { wiki: "Alpine Linux", search: "Alpine Linux screenshot" },
  "rocky-9": { wiki: "Rocky Linux", search: "Rocky Linux screenshot" },
  "almalinux-9": { wiki: "AlmaLinux", search: "AlmaLinux screenshot" },
  "opensuse-leap": { wiki: "OpenSUSE", search: "openSUSE Leap screenshot" },
  "ubuntu-desktop-2404": { wiki: "Ubuntu", search: "Ubuntu 24.04 desktop screenshot" },
  "linux-mint-22": { wiki: "Linux Mint", search: "Linux Mint Cinnamon screenshot" },
  "popos-2404": { wiki: "Pop!_OS", search: "Pop OS screenshot" },
  "zorin-17": { wiki: "Zorin OS", search: "Zorin OS screenshot" },
  arch: { wiki: "Arch Linux", search: "Arch Linux screenshot" },
  manjaro: { wiki: "Manjaro", search: "Manjaro screenshot" },
  kali: { wiki: "Kali Linux", search: "Kali Linux screenshot" },
  nixos: { wiki: "NixOS", search: "NixOS screenshot" },
  void: { wiki: "Void Linux", search: "Void Linux screenshot" },
  tinycore: { wiki: "Tiny Core Linux", search: "Tiny Core Linux screenshot" },
  tails: { wiki: "Tails (operating system)", search: "Tails OS screenshot" },
};

const args = process.argv.slice(2);
const onlyArg = args.includes("--only") ? args[args.indexOf("--only") + 1] : null;
const only = onlyArg ? new Set(onlyArg.split(",").map((s) => s.trim())) : null;
const force = args.includes("--force");
const logosOnly = args.includes("--logos");

/**
 * Simple Icons ships one monochrome path per brand, which we tint with the
 * distro's own accent. That gives a consistent icon grid instead of whatever
 * image the Wikipedia infobox happened to use (often a screenshot).
 */
const ICONS = {
  "ubuntu-2404": "ubuntu",
  "ubuntu-2510": "ubuntu",
  "ubuntu-desktop-2404": "ubuntu",
  "debian-13": "debian",
  "fedora-42": "fedora",
  "alpine-321": "alpinelinux",
  "rocky-9": "rockylinux",
  "almalinux-9": "almalinux",
  "opensuse-leap": "opensuse",
  "linux-mint-22": "linuxmint",
  "popos-2404": "popos",
  arch: "archlinux",
  manjaro: "manjaro",
  kali: "kalilinux",
  nixos: "nixos",
  void: "voidlinux",
  tails: "tails",
};

async function fetchIcon(distro, dir) {
  const slug = ICONS[distro.id];
  if (!slug) return null;
  const color = distro.accent.replace("#", "");
  try {
    const res = await get(`https://cdn.simpleicons.org/${slug}/${color}`);
    const svg = await res.text();
    if (!svg.includes("<svg")) return null;
    await writeFile(path.join(dir, "logo.svg"), svg);
    return `/distros/${distro.id}/logo.svg`;
  } catch {
    return null;
  }
}

function stripHtml(html = "") {
  return html
    .replace(/<[^>]*>/g, " ")
    .replace(/&amp;/g, "&")
    .replace(/&quot;/g, '"')
    .replace(/&#0?39;/g, "'")
    .replace(/&nbsp;/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

function extFor(mime = "", url = "") {
  const m = mime.toLowerCase();
  if (m.includes("png")) return "png";
  if (m.includes("jpeg") || m.includes("jpg")) return "jpg";
  if (m.includes("webp")) return "webp";
  if (m.includes("svg")) return "svg";
  const hit = url.split("?")[0].match(/\.([a-z0-9]{2,4})$/i);
  return hit ? hit[1].toLowerCase() : "jpg";
}

async function download(url, dir, base) {
  const res = await get(url);
  const buf = Buffer.from(await res.arrayBuffer());
  if (buf.length < 2048) throw new Error(`suspiciously small (${buf.length} bytes)`);
  const file = `${base}.${extFor(res.headers.get("content-type") ?? "", url)}`;
  await writeFile(path.join(dir, file), buf);
  return { file, bytes: buf.length };
}

/** Lead image at 512px: the thumbnail service rasterises SVGs for us. */
async function fetchLogo(title, id, dir) {
  const summary = await json(
    `https://en.wikipedia.org/api/rest_v1/page/summary/${encodeURIComponent(
      title
    )}?redirect=true`
  );

  let logo = null;
  try {
    const page = await json(
      `https://en.wikipedia.org/w/api.php?action=query&format=json&prop=pageimages` +
        `&piprop=thumbnail&pithumbsize=512&redirects=1&titles=${encodeURIComponent(title)}`
    );
    const thumb = Object.values(page.query?.pages ?? {})[0]?.thumbnail;
    // The article's lead image is often a desktop screenshot, not a mark.
    // Only take it when it is roughly square.
    if (thumb?.source && (thumb.width ?? 1) / (thumb.height ?? 1) <= 1.6) {
      const dl = await download(thumb.source, dir, "logo");
      logo = `/distros/${id}/${dl.file}`;
    }
  } catch {
    /* no lead image is fine */
  }

  // Some articles have no infobox image at all. Commons does: pull the first
  // logo-looking file and render it on the same rounded tile.
  if (!logo) {
    try {
      const data = await json(
        `https://commons.wikimedia.org/w/api.php?action=query&format=json&generator=search` +
          `&gsrsearch=${encodeURIComponent(title + " logo")}&gsrnamespace=6&gsrlimit=6` +
          `&prop=imageinfo&iiprop=url|mime&iiurlwidth=512`
      );
      for (const p of Object.values(data.query?.pages ?? {})) {
        const info = p.imageinfo?.[0];
        if (!info) continue;
        if (!/^image\/(png|jpeg|svg\+xml|webp)$/.test(info.mime ?? "")) continue;
        if (!/logo/i.test(p.title ?? "")) continue;
        const dl = await download(info.thumburl ?? info.url, dir, "logo");
        logo = `/distros/${id}/${dl.file}`;
        break;
      }
    } catch {
      /* keep the letter fallback */
    }
  }

  return {
    logo,
    summary: summary.extract ?? "",
    wikiUrl: summary.content_urls?.desktop?.page ?? null,
  };
}

/** Reject obvious non-screenshots and rank the rest. */
function scoreShot(title, version = "", desk = "") {
  const t = title.toLowerCase();
  if (
    /wallpaper|background|artwork|banner|\blogo\b|icon|badge|wordmark|symbol|poster|sticker|cd cover|dvd/.test(
      t
    )
  )
    return -1;
  let score = 0;
  if (/screenshot|screen shot/.test(t)) score += 6;
  if (/desktop/.test(t)) score += 3;
  if (/gnome|kde|plasma|xfce|cinnamon|mate|cosmic|budgie|lxqt|lxde|fluxbox|i3|sway/.test(t))
    score += 3;
  if (/installer|installation|boot|grub/.test(t)) score -= 2;
  if (/terminal|console|tty/.test(t)) score -= 1;

  // Prefer a screenshot of the version and desktop we actually ship.
  const v = String(version).match(/\d+(?:\.\d+)?/)?.[0];
  if (v) {
    const escaped = v.replace(/\./g, "\\.");
    if (new RegExp(`(^|[^0-9])${escaped}([^0-9]|$)`).test(t)) score += 4;
  }
  if (desk && t.includes(desk)) score += 4;
  return score;
}

/** Which desktop a distro page should show first. */
function desktopHint(distro) {
  const d = (distro.desktop || "").toLowerCase();
  if (d.includes("cinnamon")) return "cinnamon";
  if (d.includes("cosmic")) return "cosmic";
  if (d.includes("xfce")) return "xfce";
  if (d.includes("fluxbox")) return "fluxbox";
  if (d.includes("kde") || d.includes("plasma")) return "plasma";
  // Cloud images list "Server (terminal)"; the desktop people actually install
  // on them is GNOME.
  return "gnome";
}

async function fetchShots(queries, id, dir, max = 4, version = "", desk = "") {
  const seen = new Set();
  const candidates = [];

  for (const query of queries) {
    const api =
      `https://commons.wikimedia.org/w/api.php?action=query&format=json` +
      `&generator=search&gsrsearch=${encodeURIComponent(query)}&gsrnamespace=6` +
      `&gsrlimit=20&prop=imageinfo&iiprop=url|mime|size|extmetadata&iiurlwidth=1400`;
    try {
      const data = await json(api);
      for (const page of Object.values(data.query?.pages ?? {})) {
        const title = page.title ?? "";
        if (seen.has(title)) continue;
        seen.add(title);
        const info = page.imageinfo?.[0];
        if (!info) continue;
        if (!/^image\/(png|jpeg|webp)$/.test(info.mime ?? "")) continue;
        const w = info.width ?? 0;
        const h = info.height ?? 0;
        if (w < 900 || h < 450) continue;
        if (w / h < 1.25) continue;
        const score = scoreShot(title, version, desk);
        if (score < 0) continue;
        candidates.push({ page, info, score });
      }
    } catch {
      /* try the next query */
    }
    await sleep(200);
  }

  candidates.sort((a, b) => b.score - a.score || (b.info.width ?? 0) - (a.info.width ?? 0));

  const shots = [];
  for (const { page, info } of candidates) {
    if (shots.length >= max) break;
    const url = info.thumburl ?? info.url;
    try {
      const dl = await download(url, dir, `shot-${shots.length + 1}`);
      const meta = info.extmetadata ?? {};
      shots.push({
        src: `/distros/${id}/${dl.file}`,
        width: info.thumbwidth ?? info.width ?? 0,
        height: info.thumbheight ?? info.height ?? 0,
        title: stripHtml(page.title ?? "").replace(/^File:/, ""),
        author: stripHtml(meta.Artist?.value ?? "") || "Unknown",
        license: stripHtml(meta.LicenseShortName?.value ?? "") || "See source",
        source: `https://commons.wikimedia.org/wiki/${encodeURIComponent(page.title ?? "")}`,
      });
    } catch {
      /* skip unfetchable files */
    }
    await sleep(120);
  }
  return shots;
}

/**
 * Fallback: images used by the Wikipedia article itself. The infobox often
 * holds a current screenshot that never shows up in a Commons text search.
 */
async function fetchArticleImages(wikiTitle, id, dir, want, version = "", desk = "") {
  if (want <= 0) return [];
  let files = [];
  try {
    const data = await json(
      `https://en.wikipedia.org/w/api.php?action=query&format=json&prop=images&imlimit=80&redirects=1&titles=${encodeURIComponent(
        wikiTitle
      )}`
    );
    files = (Object.values(data.query?.pages ?? {})[0]?.images ?? [])
      .map((f) => f.title)
      .filter(
        (t) =>
          /\.(png|jpe?g|webp)$/i.test(t) &&
          !/(logo|icon|symbol|commons-|wiki|flag|map|seal|banner|wordmark)/i.test(t)
      );
  } catch {
    return [];
  }
  if (!files.length) return [];

  const batch = files.slice(0, 20);
  let pages = {};
  try {
    const data = await json(
      `https://en.wikipedia.org/w/api.php?action=query&format=json&prop=imageinfo` +
        `&iiprop=url|mime|size|extmetadata&iiurlwidth=1400&titles=${encodeURIComponent(
          batch.join("|")
        )}`
    );
    pages = data.query?.pages ?? {};
  } catch {
    return [];
  }

  const ranked = Object.values(pages)
    .map((page) => {
      const info = page.imageinfo?.[0];
      if (!info) return null;
      if (!/^image\/(png|jpeg|webp)$/.test(info.mime ?? "")) return null;
      const w = info.width ?? 0;
      const h = info.height ?? 0;
      if (w < 900 || h < 450 || w / h < 1.25) return null;
      const score = scoreShot(page.title ?? "", version, desk);
      return score < 0 ? null : { page, info, score };
    })
    .filter(Boolean)
    .sort((a, b) => b.score - a.score || (b.info.width ?? 0) - (a.info.width ?? 0));

  const shots = [];
  for (const { page, info } of ranked) {
    if (shots.length >= want) break;
    const url = info.thumburl ?? info.url;
    try {
      const dl = await download(url, dir, `shot-${id}-${shots.length + 1}`);
      const meta = info.extmetadata ?? {};
      shots.push({
        src: `/distros/${id}/${dl.file}`,
        width: info.thumbwidth ?? info.width ?? 0,
        height: info.thumbheight ?? info.height ?? 0,
        title: stripHtml(page.title ?? "").replace(/^File:/, ""),
        author: stripHtml(meta.Artist?.value ?? "") || "Unknown",
        license: stripHtml(meta.LicenseShortName?.value ?? "") || "See source",
        source: `https://commons.wikimedia.org/wiki/${encodeURIComponent(page.title ?? "")}`,
      });
    } catch {
      /* skip */
    }
    await sleep(150);
  }
  return shots;
}

await mkdir(outDir, { recursive: true });
await mkdir(path.dirname(mediaFile), { recursive: true });

const media = existsSync(mediaFile)
  ? JSON.parse(await readFile(mediaFile, "utf8"))
  : {};

const save = () => writeFile(mediaFile, JSON.stringify(media, null, 2) + "\n");

for (const distro of catalog.filter((d) => !only || only.has(d.id))) {
  const dir = path.join(outDir, distro.id);
  await mkdir(dir, { recursive: true });

  const cached = media[distro.id];
  if (cached && !force && !logosOnly && cached.logo && cached.screenshots?.length) {
    console.log(`= ${distro.id} (cached)`);
    continue;
  }

  // Logo-only pass: refresh the brand mark, leave screenshots alone.
  if (logosOnly) {
    const icon = await fetchIcon(distro, dir);
    const info = icon ? { logo: icon } : await fetchLogo(SOURCES[distro.id]?.wiki ?? distro.name, distro.id, dir);
    media[distro.id] = {
      ...(media[distro.id] ?? { summary: "", wikiUrl: null, screenshots: [] }),
      logo: info.logo,
    };
    console.log(`= ${distro.id} logo=${info.logo ? "yes" : "no"}`);
    await save();
    continue;
  }

  const source =
    SOURCES[distro.id] ?? { wiki: distro.name, search: `${distro.name} screenshot` };
  console.log(`â†’ ${distro.id}  (${source.wiki})`);

  try {
    const icon = await fetchIcon(distro, dir);
    const wikiLogo = await fetchLogo(source.wiki, distro.id, dir);
    const info = { ...wikiLogo, logo: icon ?? wikiLogo.logo };
    await sleep(250);
    const desk = desktopHint(distro);
    const screenshots = await fetchShots(
      [source.search, `${distro.name} desktop`, `${source.wiki} desktop screenshot`],
      distro.id,
      dir,
      4,
      distro.version,
      desk
    );
    let shots = screenshots;
    if (shots.length < 3) {
      const extra = await fetchArticleImages(
        source.wiki,
        distro.id,
        dir,
        4 - shots.length,
        distro.version,
        desk
      );
      const seen = new Set(shots.map((s) => s.title));
      shots = [...shots, ...extra.filter((s) => !seen.has(s.title))];
    }
    media[distro.id] = { ...info, screenshots: shots, fetchedAt: new Date().toISOString() };
    console.log(`   logo=${info.logo ? "yes" : "no"} shots=${shots.length}`);
  } catch (e) {
    console.log(`   failed: ${e.message}`);
  }
  await save();
  await sleep(500);
}

await save();
const counts = Object.values(media);
console.log(
  `\nwrote ${mediaFile} â€” ${counts.length} distros, ` +
    `${counts.reduce((n, m) => n + (m.logo ? 1 : 0), 0)} logos, ` +
    `${counts.reduce((n, m) => n + (m.screenshots?.length ?? 0), 0)} screenshots`
);

