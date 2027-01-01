/**
 * Best-effort metadata suggestions for a custom Linux ISO link. It only reads
 * the URL / file name locally; the person can edit every field before saving.
 */
export interface DistroSuggestion {
  name: string;
  version: string;
  family: string;
  desktop: string;
  note: string;
}

function pickDesktop(text: string, fallback: string): string {
  const t = text.toLowerCase();
  if (/kde|plasma/.test(t)) return "KDE Plasma";
  if (/xfce/.test(t)) return "XFCE";
  if (/cinnamon/.test(t)) return "Cinnamon";
  if (/mate/.test(t)) return "MATE";
  if (/lxqt/.test(t)) return "LXQt";
  if (/netinst|server|cloud|generic|minimal/.test(t)) return "Server (terminal)";
  if (/gnome|workstation|desktop|live|dvd/.test(t)) return "Live desktop";
  return fallback;
}

function versionMatch(text: string, re: RegExp): string {
  const m = text.match(re);
  return m ? m[1].replace(/_/g, ".") : "";
}

export function detectDistroFromUrl(input: string): DistroSuggestion | null {
  const raw = input.trim();
  if (!raw) return null;
  let filename = raw;
  try {
    const u = new URL(raw);
    filename = decodeURIComponent(u.pathname.split("/").filter(Boolean).pop() || "");
  } catch {
    filename = raw.split(/[\\/]/).pop() || raw;
  }
  const hay = `${filename} ${raw}`.toLowerCase();
  const base = filename.replace(/\.(iso|img|qcow2|raw|xz|zst|gz)$/i, "");

  const make = (name: string, version: string, family: string, fallbackDesktop: string, note: string): DistroSuggestion => ({
    name,
    version,
    family,
    desktop: pickDesktop(base, fallbackDesktop),
    note,
  });

  if (/ubuntu/.test(hay)) {
    const version = versionMatch(hay, /ubuntu[-_ ]?(\d{2}\.\d{2}(?:\.\d+)?)/);
    return make("Ubuntu", version, "Debian", "Live desktop", "Matched the Ubuntu file name");
  }
  if (/linux[-_ ]?mint|mint/.test(hay)) {
    const version = versionMatch(hay, /mint[-_ ]?(\d+(?:\.\d+)?)/);
    return make("Linux Mint", version, "Debian", "Cinnamon", "Matched the Linux Mint file name");
  }
  if (/pop[_-]?os|pop!_os/.test(hay)) {
    const version = versionMatch(hay, /pop[-_!]?os[-_ ]?(\d+(?:\.\d+)?)/);
    return make("Pop!_OS", version, "Debian", "GNOME", "Matched the Pop!_OS file name");
  }
  if (/debian/.test(hay)) {
    const version = versionMatch(hay, /debian[-_ ]?(?:trixie|bookworm|forky|sid|\d+(?:\.\d+)?)/);
    return make("Debian", version, "Debian", "Live desktop", "Matched the Debian file name");
  }
  if (/fedora/.test(hay)) {
    const version = versionMatch(hay, /fedora[-_ ]?(?:workstation[-_ ]?)?(\d+)/);
    return make("Fedora", version, "Red Hat", "Live desktop", "Matched the Fedora file name");
  }
  if (/nobara/.test(hay)) {
    const version = versionMatch(hay, /nobara[-_ ]?(\d+)/);
    return make("Nobara", version, "Red Hat", "KDE Plasma", "Matched the Nobara file name");
  }
  if (/bazzite/.test(hay)) {
    return make("Bazzite", "", "Fedora", "KDE Plasma", "Bazzite is Fedora-based; check the edition");
  }
  if (/alpine/.test(hay)) {
    const version = versionMatch(hay, /alpine[-_ ]?(?:standard[-_ ]?|virt[-_ ]?|extended[-_ ]?)?v?(\d+\.\d+(?:\.\d+)?)/);
    return make("Alpine", version, "Independent", "Server (terminal)", "Matched the Alpine file name");
  }
  if (/rocky/.test(hay)) {
    const version = versionMatch(hay, /rocky[-_ ]?(\d+(?:\.\d+)?)/);
    return make("Rocky Linux", version, "Red Hat", "Server (terminal)", "Matched the Rocky Linux file name");
  }
  if (/alma/.test(hay)) {
    const version = versionMatch(hay, /alma(?:linux)?[-_ ]?(\d+(?:\.\d+)?)/);
    return make("AlmaLinux", version, "Red Hat", "Server (terminal)", "Matched the AlmaLinux file name");
  }
  if (/cachyos/.test(hay)) {
    return make("CachyOS", "Rolling", "Independent", "Live desktop", "CachyOS is Arch-based and rolling");
  }
  if (/arch(linux)?/.test(hay)) {
    const version = versionMatch(hay, /archlinux[-_ ]?(\d{4}\.\d{2}\.\d{2})/);
    return make("Arch Linux", version || "Rolling", "Independent", "Live desktop", "Matched the Arch Linux file name");
  }
  if (/kali/.test(hay)) {
    const version = versionMatch(hay, /kali[-_ ]?(?:linux[-_ ]?)?(\d{4}\.\d+|\d+(?:\.\d+)?)/);
    return make("Kali Linux", version, "Debian", "XFCE", "Matched the Kali Linux file name");
  }
  if (/opensuse|tumbleweed|leap/.test(hay)) {
    const version = /tumbleweed/.test(hay)
      ? "Tumbleweed"
      : versionMatch(hay, /leap[-_ ]?(\d+\.\d+)/);
    return make("openSUSE", version, "SUSE", "Live desktop", "Matched the openSUSE file name");
  }
  if (/manjaro/.test(hay)) {
    const version = versionMatch(hay, /manjaro[-_ ]?(?:kde|gnome|xfce)?[-_ ]?(\d{2}\.\d+(?:\.\d+)?)/);
    return make("Manjaro", version, "Independent", "Live desktop", "Matched the Manjaro file name");
  }
  if (/mx[-_ ]?linux|mxlinux/.test(hay)) {
    const version = versionMatch(hay, /mx[-_ ]?(?:linux[-_ ]?)?(\d+(?:\.\d+)?)/);
    return make("MX Linux", version, "Debian", "XFCE", "Matched the MX Linux file name");
  }
  // A generic Linux ISO: suggest only what the file name proves.
  const version = versionMatch(base, /[-_.](\d+(?:\.\d+){1,2})[-_.]/);
  return {
    name: "",
    version,
    family: "",
    desktop: pickDesktop(base, "Live desktop"),
    note: "No known distro name in the link - fill in the name and family from its website",
  };
}
