/**
 * Hand-written facts for every distro in the catalog.
 *
 * Wikipedia gives us prose; it does not give us "which package manager" in a
 * shape you can put in a table. These are the things a person choosing an OS
 * actually wants to compare.
 */
export interface DistroFacts {
  tagline: string;
  highlights: string[];
  packageManager: string;
  releaseModel: string;
  architecture: string;
  installer: string;
  init: string;
}

const DEFAULT: DistroFacts = {
  tagline: "",
  highlights: [],
  packageManager: "—",
  releaseModel: "—",
  architecture: "x86_64",
  installer: "—",
  init: "—",
};

export const FACTS: Record<string, DistroFacts> = {
  "ubuntu-2404": {
    tagline: "The safest place to start.",
    highlights: [
      "Ten years of security updates on the LTS track",
      "The largest documentation and tutorial footprint of any distro",
      "Runs the same base as Ubuntu Desktop, so tools carry over",
    ],
    packageManager: "apt · deb, snap",
    releaseModel: "LTS · 5 years, 10 with ESM",
    architecture: "x86_64 · ARM64",
    installer: "Cloud image · no installer",
    init: "systemd",
  },
  "ubuntu-2604": {
    tagline: "The newest Ubuntu long-term support release.",
    highlights: [
      "Newer kernel and toolchain than 24.04 LTS",
      "Long-term security updates, like 24.04",
      "A good choice for fresh hardware and new projects",
    ],
    packageManager: "apt · deb, snap",
    releaseModel: "LTS · 5 years, 10 with ESM",
    architecture: "x86_64 · ARM64",
    installer: "Cloud image · no installer",
    init: "systemd",
  },
  "debian-13": {
    tagline: "The universal operating system.",
    highlights: [
      "The base that Ubuntu, Mint and Kali are built on",
      "Famously conservative: releases are late and stable",
      "Runs on almost every architecture ever made",
    ],
    packageManager: "apt · deb",
    releaseModel: "~2 years, plus LTS",
    architecture: "x86_64 · ARM64 · more",
    installer: "Cloud image · no installer",
    init: "systemd",
  },
  "fedora-45": {
    tagline: "Bleeding edge that still ships on time.",
    highlights: [
      "Often the first distro to adopt new upstream technology",
      "Wayland, PipeWire and early kernel features land here first",
      "Each release is supported for about a year",
    ],
    packageManager: "dnf · rpm",
    releaseModel: "~13 months · 6-month cadence",
    architecture: "x86_64 · ARM64",
    installer: "Anaconda · cloud image",
    init: "systemd",
  },
  "alpine-323": {
    tagline: "Five megabytes of Linux, all muscle.",
    highlights: [
      "The default base image for a huge share of containers",
      "musl libc and BusyBox keep the footprint tiny",
      "Boots in seconds and idles in a few megabytes of RAM",
    ],
    packageManager: "apk",
    releaseModel: "~2 years per branch",
    architecture: "x86_64 · ARM64 · more",
    installer: "setup-alpine · cloud image",
    init: "OpenRC",
  },
  "rocky-9": {
    tagline: "RHEL, rebuilt in the open.",
    highlights: [
      "Binary-compatible with Red Hat Enterprise Linux 9",
      "Ten years of support on a community governed build",
      "The drop-in choice for production servers",
    ],
    packageManager: "dnf · rpm",
    releaseModel: "10 years",
    architecture: "x86_64 · ARM64",
    installer: "Anaconda · cloud image",
    init: "systemd",
  },
  "almalinux-9": {
    tagline: "A community RHEL you can bet on.",
    highlights: [
      "Another enterprise-grade RHEL rebuild, with a foundation behind it",
      "Long support windows and predictable ABI",
      "Migration tooling from other EL clones",
    ],
    packageManager: "dnf · rpm",
    releaseModel: "10 years",
    architecture: "x86_64 · ARM64",
    installer: "Anaconda · cloud image",
    init: "systemd",
  },
  "opensuse-leap": {
    tagline: "Enterprise polish, with YaST.",
    highlights: [
      "Built from the same code base as SUSE Linux Enterprise",
      "YaST still does things no other installer can",
      "Snapshots via Btrfs and rollback when updates go wrong",
    ],
    packageManager: "zypper · rpm",
    releaseModel: "~18 months",
    architecture: "x86_64 · ARM64",
    installer: "YaST · cloud image",
    init: "systemd",
  },
  "ubuntu-desktop-2404": {
    tagline: "Ubuntu with the desktop already on.",
    highlights: [
      "GNOME 46, ready the moment it boots",
      "The same LTS base, with a full application set",
      "Best first experience if you have never run Linux",
    ],
    packageManager: "apt · deb, snap",
    releaseModel: "LTS · 5 years",
    architecture: "x86_64",
    installer: "Ubuntu desktop installer",
    init: "systemd",
  },
  "linux-mint-22": {
    tagline: "Familiar, friendly, finished.",
    highlights: [
      "Cinnamon keeps a classic taskbar-and-menu layout",
      "Mint's own tools handle updates and drivers cleanly",
      "Built on Ubuntu LTS, so the ecosystem is enormous",
    ],
    packageManager: "apt · deb, flatpak",
    releaseModel: "LTS-based · ~3 years",
    architecture: "x86_64",
    installer: "Linux Mint installer",
    init: "systemd",
  },
  "popos-2404": {
    tagline: "For people who make things.",
    highlights: [
      "COSMIC desktop, written from scratch in Rust",
      "Ships with the right GPU drivers out of the box",
      "Tiling and workspace shortcuts built in",
    ],
    packageManager: "apt · deb, flatpak",
    releaseModel: "LTS-based",
    architecture: "x86_64 · ARM64",
    installer: "Pop!_OS installer",
    init: "systemd",
  },
  "zorin-18": {
    tagline: "Windows switchers feel at home.",
    highlights: [
      "Taskbar layouts that mimic Windows 10 and 11",
      "Zorin Appearance re-themes the whole desktop in one click",
      "Ubuntu LTS underneath, so nothing is exotic",
    ],
    packageManager: "apt - deb, flatpak",
    releaseModel: "LTS-based",
    architecture: "x86_64",
    installer: "Zorin installer",
    init: "systemd",
  },
  arch: {
    tagline: "Keep it simple. Read the wiki.",
    highlights: [
      "Rolling release: no upgrades, ever, just updates",
      "You build the system you want, package by package",
      "The Arch Wiki is the best Linux documentation there is",
    ],
    packageManager: "pacman · AUR",
    releaseModel: "Rolling",
    architecture: "x86_64",
    installer: "archinstall",
    init: "systemd",
  },
  manjaro: {
    tagline: "Arch, with a safety net.",
    highlights: [
      "Arch packages, held back and tested before they reach you",
      "Hardware detection and drivers handled at install time",
      "Easy kernel and driver switching from a GUI",
    ],
    packageManager: "pacman · pamac, AUR",
    releaseModel: "Rolling",
    architecture: "x86_64 · ARM64",
    installer: "Calamares",
    init: "systemd",
  },
  kali: {
    tagline: "The security toolkit.",
    highlights: [
      "Hundreds of pentesting tools preinstalled and maintained",
      "Live mode that leaves no trace on the machine",
      "Rolling base, so tools never go stale",
    ],
    packageManager: "apt · deb",
    releaseModel: "Rolling · quarterly images",
    architecture: "x86_64 · ARM64",
    installer: "Calamares · live image",
    init: "systemd",
  },
  nixos: {
    tagline: "Your whole system is one file.",
    highlights: [
      "Declare the machine, rebuild it, roll back if you dislike it",
      "Upgrades are atomic: the old generation stays bootable",
      "Two users with the same config get byte-identical systems",
    ],
    packageManager: "nix",
    releaseModel: "6 months · 7 months support",
    architecture: "x86_64 · ARM64",
    installer: "NixOS installer",
    init: "systemd",
  },
  void: {
    tagline: "Independent, fast, runit.",
    highlights: [
      "No systemd: a small init that starts services in parallel",
      "musl and glibc variants of every package",
      "Rolling release without the churn of a big distro",
    ],
    packageManager: "xbps",
    releaseModel: "Rolling",
    architecture: "x86_64 · ARM64",
    installer: "void-installer",
    init: "runit",
  },
  tinycore: {
    tagline: "A desktop in about 25 MB.",
    highlights: [
      "Runs entirely from RAM once loaded",
      "Bring only the extensions you actually need",
      "Ideal for old hardware and tiny appliances",
    ],
    packageManager: "tce · extensions",
    releaseModel: "Rolling",
    architecture: "x86_64 · x86",
    installer: "Manual · appends to boot",
    init: "BusyBox init",
  },
  tails: {
    tagline: "Amnesic by design.",
    highlights: [
      "Forgets everything when you unplug it",
      "All traffic is routed through Tor by default",
      "The standard for journalists and activists for a reason",
    ],
    packageManager: "apt · read-only system",
    releaseModel: "~yearly · 1 year support",
    architecture: "x86_64",
    installer: "Live image · USB",
    init: "systemd",
  },
  "opensuse-tumbleweed": {
    tagline: "Rolling release, snapshotted and safe.",
    highlights: [
      "Rolling packages tested together as one snapshot",
      "Btrfs snapshots let you roll back a bad update",
      "YaST still handles system setup in one place",
    ],
    packageManager: "zypper · rpm",
    releaseModel: "Rolling",
    architecture: "x86_64 · ARM64",
    installer: "Calamares · live image",
    init: "systemd",
  },
  "fedora-workstation-45": {
    tagline: "Fresh Linux, ready to use.",
    highlights: [
      "New GNOME on Wayland with PipeWire audio",
      "Often the first place new Linux technology lands",
      "About a year of updates per release, then a clean upgrade",
    ],
    packageManager: "dnf · rpm, Flatpak",
    releaseModel: "~13 months · 6-month cadence",
    architecture: "x86_64 · ARM64",
    installer: "Anaconda · live image",
    init: "systemd",
  },
  cachyos: {
    tagline: "Arch, tuned for speed.",
    highlights: [
      "Performance-tuned kernel and scheduler options",
      "Easy kernel and graphics driver switching",
      "Btrfs snapshots and a guided Calamares installer",
    ],
    packageManager: "pacman · AUR",
    releaseModel: "Rolling",
    architecture: "x86_64",
    installer: "Calamares · live image",
    init: "systemd",
  },
  bazzite: {
    tagline: "A gaming PC in a Linux box.",
    highlights: [
      "Atomic Fedora image that can roll back cleanly",
      "Steam, Proton and GPU drivers ready after install",
      "Flatpak and Distrobox for everyday desktop apps",
    ],
    packageManager: "rpm-ostree · Flatpak, Distrobox",
    releaseModel: "Rolling · atomic image",
    architecture: "x86_64",
    installer: "Live image · install to disk",
    init: "systemd",
  },
};

export function factsFor(id: string): DistroFacts {
  return FACTS[id] ?? DEFAULT;
}
