import { useEffect, useMemo, useState } from "react";
import {
  ArrowRight,
  BookOpen,
  Check,
  Clock,
  Cpu,
  ExternalLink,
  GraduationCap,
  Server,
  Shield,
  Terminal,
  Boxes,
  Compass,
  LifeBuoy,
} from "lucide-react";
import { useStore } from "../lib/store";
import { navigate, useRoute } from "../lib/router";
import { DistroOrb } from "../components/DistroOrb";
import { HelpButton } from "../components/HelpButton";
import { ShareDemoCard } from "../components/ShareDemoCard";
import { DidYouKnow } from "../components/DidYouKnow";
import { api } from "../lib/api";
import type { Milestone } from "../types";

type Goal = {
  id: string;
  label: string;
  icon: typeof Compass;
  picks: { id: string; why: string }[];
};

/** "What are you here to do?" — a small, honest chooser, not a quiz. */
const GOALS: Goal[] = [
  {
    id: "start",
    label: "Learn Linux for the first time",
    icon: GraduationCap,
    picks: [
      { id: "ubuntu-2404", why: "AnyOS Workbench is built on Ubuntu LTS: the distro almost every tutorial assumes." },
      { id: "linux-mint-22", why: "Familiar layout, forgiving defaults, huge community." },
      { id: "ubuntu-desktop-2404", why: "The full GNOME desktop, live and ready to try." },
    ],
  },
  {
    id: "code",
    label: "Write software",
    icon: Terminal,
    picks: [
      { id: "ubuntu-2404", why: "Every tool ships for it, and the LTS stays stable for years." },
      { id: "ubuntu-2604", why: "The newest Ubuntu LTS with a newer kernel and toolchain." },
      { id: "fedora-45", why: "Newest compilers and runtimes, six months apart." },
    ],
  },
  {
    id: "server",
    label: "Run servers and services",
    icon: Server,
    picks: [
      { id: "debian-13", why: "The quiet, predictable base behind most of the internet." },
      { id: "rocky-9", why: "RHEL-compatible with a ten-year lifecycle." },
      { id: "alpine-323", why: "Tiny and fast; the default for containers." },
    ],
  },
  {
    id: "robotics",
    label: "Robotics, drones and embedded",
    icon: Cpu,
    picks: [
      { id: "ubuntu-2404", why: "ROS 2 targets Ubuntu LTS first." },
      { id: "ubuntu-2604", why: "Newest Ubuntu LTS kernel and toolchain." },
      { id: "debian-13", why: "Stable toolchains for long-lived hardware projects." },
    ],
  },
  {
    id: "security",
    label: "Security and privacy",
    icon: Shield,
    picks: [
      { id: "debian-13", why: "A conservative base to study and harden yourself." },
      { id: "ubuntu-2404", why: "Largest set of security guides and community answers." },
      { id: "fedora-45", why: "Quick security updates and newer hardening features." },
    ],
  },
  {
    id: "keep",
    label: "Keep an old or small machine useful",
    icon: Boxes,
    picks: [
      { id: "alpine-323", why: "Boots in seconds and idles in megabytes." },
      { id: "debian-13", why: "Runs well on modest machines with no surprises." },
      { id: "ubuntu-2404", why: "The largest software catalogue for older hardware." },
    ],
  },
];

const GLOSSARY = [
  {
    term: "Distribution (distro)",
    what: "A Linux kernel plus the tools, package manager and defaults that make it an operating system you can install.",
  },
  {
    term: "Desktop environment",
    what: "The windows, panels and menus you actually use — GNOME, KDE Plasma, Cinnamon, XFCE.",
  },
  {
    term: "Package manager",
    what: "How software is installed and updated: apt, dnf, pacman, apk, zypper, nix.",
  },
  {
    term: "LTS",
    what: "Long Term Support. A release that gets fixes for years, instead of months.",
  },
  {
    term: "Rolling release",
    what: "There are no versions: packages update continuously. Newer software, more frequent risk.",
  },
  {
    term: "Init system",
    what: "The first process the kernel starts, which then starts everything else. systemd is the common one; Alpine uses OpenRC, Void uses runit.",
  },
  {
    term: "Kernel",
    what: "The part of the OS that talks to hardware. Distros pick a version and patch it.",
  },
  {
    term: "Virtual machine",
    what: "A computer simulated inside your computer. AnyOS runs one with QEMU, accelerated by Windows' hypervisor.",
  },
];

const COMMANDS = [
  { cmd: "pwd", what: "Where am I?" },
  { cmd: "ls -la", what: "List files, including hidden ones." },
  { cmd: "cd folder", what: "Go into a folder. cd .. goes back." },
  { cmd: "mkdir name", what: "Create a folder." },
  { cmd: "cp a b", what: "Copy. mv a b moves or renames." },
  { cmd: "nano file", what: "Edit a text file. Ctrl+O saves, Ctrl+X exits." },
  { cmd: "sudo apt update", what: "Refresh the package list (Debian/Ubuntu)." },
  { cmd: "sudo apt install htop", what: "Install a package in Workbench." },
  { cmd: "df -h", what: "How full is the disk." },
  { cmd: "htop", what: "See what is using the CPU and memory." },
];

/** The five things that make a first session go well, in order. */
const FIRST_HOUR = [
  {
    t: "Open your Linux PC",
    w: "First launch downloads and verifies AnyOS Workbench automatically. Press Open my Linux PC and the desktop appears. No installer, no terminal, no setup questions.",
  },
  {
    t: "Learn three commands",
    w: "pwd shows where you are, ls shows what is there, cd moves. Everything else builds on those.",
  },
  {
    t: "Install something",
    w: "In a terminal: sudo apt update, then sudo apt install htop, then htop. That is the package story on Debian and Ubuntu.",
  },
  {
    t: "Experiment without fear",
    w: "Stop the machine and press the camera button on its card to save a restore point. The history button goes back to it.",
  },
  {
    t: "Move files both ways",
    w: "~/AnyOS inside the machine is C:\\Users\\<you>\\AnyOS on Windows. Copy in either place and the other side catches up.",
  },
];

const READING = [
  {
    title: "Linux Journey",
    url: "https://linuxjourney.com/",
    what: "Short, friendly lessons from 'what is a kernel' to networking.",
  },
  {
    title: "MIT: The Missing Semester",
    url: "https://missing.csail.mit.edu/",
    what: "The shell, git and tooling every CS course assumes you know.",
  },
  {
    title: "The Linux Command Line",
    url: "https://linuxcommand.org/tlcl.php",
    what: "A free book that takes you from zero to comfortable.",
  },
  {
    title: "Arch Wiki",
    url: "https://wiki.archlinux.org/",
    what: "The best Linux documentation anywhere, useful on every distro.",
  },
  {
    title: "Ubuntu tutorials",
    url: "https://ubuntu.com/tutorials",
    what: "Step-by-step guides for common tasks.",
  },
  {
    title: "Explain Shell",
    url: "https://explainshell.com/",
    what: "Paste a command and see what each flag does.",
  },
];

const LESSON_KEY = "anyos.learn.firsthour";

function loadLessonProgress(): number[] {
  try {
    const raw = JSON.parse(localStorage.getItem(LESSON_KEY) || "[]") as unknown;
    if (!Array.isArray(raw)) return [];
    return raw.filter(
      (n): n is number => typeof n === "number" && n >= 0 && n < FIRST_HOUR.length,
    );
  } catch {
    return [];
  }
}

export function Learn() {
  const catalog = useStore((s) => s.catalog);
  const profiles = useStore((s) => s.profiles);
  const vms = useStore((s) => s.vms);
  const route = useRoute();
  const topic = route.name === "learn" ? route.topic : undefined;
  const [goal, setGoal] = useState<string>("start");
  const [milestones, setMilestones] = useState<Milestone[]>([]);
  const [lessonDone, setLessonDone] = useState<number[]>(loadLessonProgress);

  useEffect(() => {
    api
      .learningMilestones()
      .then(setMilestones)
      .catch(() => setMilestones([]));
  }, [vms.length]);

  // Contextual help buttons link to #/learn/<topic>: scroll to that section
  // and highlight it briefly so the person can see where the answer lives.
  useEffect(() => {
    if (!topic) return;
    const timer = window.setTimeout(() => {
      const el = document.getElementById(`learn-${topic}`);
      if (!el) return;
      el.scrollIntoView({ behavior: "smooth", block: "start" });
      el.classList.add("learn-focus");
      window.setTimeout(() => el.classList.remove("learn-focus"), 1800);
    }, 90);
    return () => window.clearTimeout(timer);
  }, [topic]);

  const toggleLesson = (index: number) => {
    setLessonDone((prev) => {
      const next = prev.includes(index)
        ? prev.filter((n) => n !== index)
        : [...prev, index];
      localStorage.setItem(LESSON_KEY, JSON.stringify(next));
      return next;
    });
  };
  const lessonPct = Math.round((lessonDone.length / FIRST_HOUR.length) * 100);

  const active = GOALS.find((g) => g.id === goal) ?? GOALS[0];
  const picks = useMemo(
    () =>
      active.picks
        .map((p) => ({ distro: catalog.find((d) => d.id === p.id), why: p.why }))
        .filter((p): p is { distro: NonNullable<typeof p.distro>; why: string } => !!p.distro),
    [active, catalog]
  );

  return (
    <div className="page fade-in">
      <div className="page-head">
        <div>
          <div className="page-title">Learn</div>
          <div className="page-sub">
            Pick a distro with a reason, then learn the parts that carry over to every one
          </div>
          <div className="apps-note" style={{ marginTop: 14, marginBottom: 0 }}>
            <LifeBuoy size={16} />
            <div>
              <b>Stuck on an error message?</b>
              <span>
                Paste it into Linux Coach for a plain-language explanation and safe next steps.
                It works offline and never sends your text anywhere.
              </span>
            </div>
            <button className="btn sm" onClick={() => navigate({ name: "coach" })}>
              Open Linux Coach
            </button>
          </div>
        </div>
        <HelpButton topic="first-hour" />
      </div>

      {milestones.length > 0 && (
        <>
          <div className="section-label" id="learn-milestones">
            <GraduationCap size={13} /> Your milestones
          </div>
          <div className="milestone-strip" aria-label="Learning milestones">
            {milestones.map((m) => (
              <div
                key={m.id}
                className={`milestone ${m.achieved ? "done" : ""}`}
                title={m.description}
              >
                <span className="milestone-mark">{m.achieved ? "?" : "?"}</span>
                <span className="milestone-copy">
                  <b>{m.label}</b>
                  <small>{m.description}</small>
                </span>
              </div>
            ))}
          </div>
        </>
      )}

      <div className="section-label" id="learn-choose">
        <Compass size={13} /> What are you here to do?
      </div>
      <div className="goal-grid">
        {GOALS.map((g) => {
          const Icon = g.icon;
          return (
            <button
              key={g.id}
              className={`goal-card ${goal === g.id ? "active" : ""}`}
              aria-pressed={goal === g.id}
              onClick={() => setGoal(g.id)}
            >
              <Icon size={17} />
              <span>{g.label}</span>
            </button>
          );
        })}
      </div>

      <div className="pick-list">
        {picks.map(({ distro, why }, i) => (
          <button
            key={distro.id}
            className="pick-card"
            onClick={() => navigate({ name: "distro", id: distro.id })}
          >
            <span className="pick-rank">{i + 1}</span>
            <DistroOrb name={distro.name} accent={distro.accent} distroId={distro.id} size={40} />
            <div className="pick-text">
              <div className="n">
                {distro.name} <span>{distro.version}</span>
              </div>
              <div className="w">{why}</div>
            </div>
            <ArrowRight size={15} style={{ opacity: 0.45, flex: "none" }} />
          </button>
        ))}
      </div>

      <div className="section-label" id="learn-first-hour">
        <Clock size={13} /> Your first hour
        <span className="lesson-count">
          {lessonDone.length}/{FIRST_HOUR.length} done
        </span>
      </div>
      <div className="lesson-progress" aria-label="First hour progress">
        <div
          className="progress"
          role="progressbar"
          aria-label="First hour lesson progress"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={lessonPct}
        >
          <div style={{ width: `${lessonPct}%` }} />
        </div>
        {lessonDone.length === FIRST_HOUR.length && (
          <span className="lesson-badge">
            <Check size={12} /> First hour complete
          </span>
        )}
      </div>
      <div className="welcome-steps" style={{ marginTop: 10 }}>
        {FIRST_HOUR.map((step, i) => {
          const done = lessonDone.includes(i);
          return (
            <div className={`welcome-step ${done ? "lesson-done" : ""}`} key={step.t}>
              <button
                type="button"
                className={`num lesson-toggle ${done ? "done" : ""}`}
                aria-label={`${done ? "Mark as not done" : "Mark as done"}: ${step.t}`}
                aria-pressed={done}
                onClick={() => toggleLesson(i)}
              >
                {done ? <Check size={13} /> : i + 1}
              </button>
              <div>
                <b>{step.t}</b>
                <span>{step.w}</span>
              </div>
            </div>
          );
        })}
      </div>

      <div className="section-label" id="learn-share">
        <Boxes size={13} /> Try the shared folder
      </div>
      <ShareDemoCard />

      <div className="section-label" id="learn-commands">
        <Terminal size={13} /> Ten commands that cover most days
      </div>
      <div className="card command-card">
        {COMMANDS.map((c) => (
          <div className="command" key={c.cmd}>
            <code>{c.cmd}</code>
            <span>{c.what}</span>
          </div>
        ))}
      </div>

      <div className="section-label" id="learn-glossary">
        <BookOpen size={13} /> Words you will keep hearing
      </div>
      <div className="glossary">
        {GLOSSARY.map((g) => (
          <div className="glossary-item" key={g.term}>
            <div className="t">{g.term}</div>
            <div className="w">{g.what}</div>
          </div>
        ))}
      </div>

      <div className="section-label" id="learn-reading">
        <GraduationCap size={13} /> Worth reading, in this order
      </div>
      <div className="reading-grid">
        {READING.map((r) => (
          <a className="reading-card" key={r.url} href={r.url} target="_blank" rel="noreferrer">
            <div className="t">
              {r.title} <ExternalLink size={11} style={{ opacity: 0.45 }} />
            </div>
            <div className="w">{r.what}</div>
          </a>
        ))}
      </div>

      <div className="section-label" id="learn-anyos">
        <Cpu size={13} /> Good to know in AnyOS (and what the VM cannot do)
      </div>
      <div className="glossary">
        {[
          {
            t: "Containers",
            w: "New Workbench images ship Podman + podman-compose for rootless containers. Packs add Docker Engine & Compose or Rust. Containers do not need KVM; running KVM/QEMU nested inside the VM is not supported by Windows WHPX.",
          },
          {
            t: "Ports",
            w: "Servers inside Linux are private by default. Use the Ports button on a machine card in Library to forward a Linux port to http://127.0.0.1:<port> on Windows. Rules work live while running and are saved for the next start; they bind loopback only.",
          },
          {
            t: "Backups",
            w: "The Backups button on a machine card creates named restore points (fast, inside the disk) or full standalone backups under AnyOS\Backups. Full backups survive deleting the machine and can be restored as a new machine.",
          },
          {
            t: "GPU & CUDA",
            w: "The Linux VM cannot take the NVIDIA GPU on Windows. The GPU & CUDA page runs CUDA on the Windows GPU in a managed Python environment and runs .py scripts from ~/AnyOS. For CUDA inside Linux, use WSL2 (needs Windows features and a restart).",
          },
          {
            t: "Resources & swap",
            w: "Use the sliders (Tune) button on a machine card to change RAM, vCPU and grow the disk. Workbench adds a 2 GB swap file automatically so bursts of work are less likely to hit out-of-memory.",
          },
          {
            t: "Shared folder",
            w: "~/AnyOS is a live two-way mirror, not a filesystem mount. Heavy folders such as .git, node_modules, target, .venv and __pycache__ stay in Linux and are not synced; keep big projects in ~/projects and copy deliverables to ~/AnyOS.",
          },
        ].map((item) => (
          <div className="glossary-item" key={item.t}>
            <div className="t">{item.t}</div>
            <div className="w">{item.w}</div>
          </div>
        ))}
      </div>

      {profiles.length > 0 && (
        <>
          <div className="section-label" id="learn-kits">
            <Boxes size={13} /> Starter kits, by project
          </div>
          <div className="glossary">
            {profiles.map((p) => (
              <div className="glossary-item" key={p.id}>
                <div className="t">{p.name}</div>
                <div className="w">{p.blurb}</div>
              </div>
            ))}
          </div>
        </>
      )}

      <div style={{ marginTop: 18 }}>
        <DidYouKnow seed={11} text="You can reopen this Learn page from the Help button on any screen; it always opens the matching section." />
      </div>

      <div className="learn-foot">
        <Check size={14} />
        Every machine you create can install a starter kit for the thing you are
        learning — see the options when you press New virtual machine.
      </div>
    </div>
  );
}
