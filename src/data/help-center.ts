export interface HelpArticle {
  id: string;
  title: string;
  category: string;
  summary: string;
  keywords: string[];
  intro: string;
  points: string[];
}

/** Offline Help Center content bundled with the app. */
export const HELP_ARTICLES: HelpArticle[] = [
  {
    id: "first-steps",
    title: "Your first 15 minutes",
    category: "Getting started",
    summary: "Pick a Linux, run the PC check and open your first desktop.",
    keywords: ["start", "beginner", "first", "library", "pc check", "workbench"],
    intro:
      "AnyOS starts small: setup installs only the engine, then the Library opens and lets you choose the Linux you want. Nothing large downloads until you pick it.",
    points: [
      "Run Check this PC in the Library picker to see how much RAM, CPU and disk this PC can give a machine.",
      "Pick AnyOS Workbench for a ready-made Xfce desktop, or a smaller cloud image such as Ubuntu 24.04, Debian 13 or Alpine.",
      "Choose Light, Balanced or Performance sizing; Balanced uses the recommendation from the PC check.",
      "Press Start on the machine card. When the desktop appears, press Back to library (or Ctrl+Alt+Shift+Q) to return.",
      "Press the Help button on any screen to jump to the matching Learn section, or open Help Center from the sidebar.",
    ],
  },
  {
    id: "machines",
    title: "Machines, Tune and Safe mode",
    category: "Machines",
    summary: "Change RAM, vCPUs, disk, performance mode and privacy options.",
    keywords: ["tune", "ram", "cpu", "disk", "safe mode", "suspend", "offline", "ephemeral"],
    intro:
      "Every machine card has actions for starting, stopping, opening the desktop and terminal, tuning resources, forwarding ports, backups and deleting it.",
    points: [
      "Tune changes memory, processors and disk. New values apply after a stop and start; a larger disk expands inside Linux on the next boot.",
      "Performance mode Low/Balanced/High picks CPU and RAM presets for this PC; High can use Hardware 3D when Display & 3D is Auto, with automatic VNC fallback.",
      "Safe mode starts without shared-folder sync, port forwards, audio or starter extras, which is useful when troubleshooting.",
      "Offline practice machine blocks internet and LAN inside Linux while SSH, the terminal and folder sync keep working.",
      "Ephemeral machine resets its disk to a clean copy on every shutdown; shared-folder files stay in Windows and are pushed back.",
    ],
  },
  {
    id: "shared-folders",
    title: "Shared folders between Windows and Linux",
    category: "Files",
    summary: "How C:\\Users\\<you>\\AnyOS maps to ~/AnyOS, sync controls and the demo.",
    keywords: ["shared folder", "anyos", "files", "sync", "thunar", "transfer", "share"],
    intro:
      "Each machine has a Windows shared folder (under your user folder, in AnyOS by default) that mirrors ~/AnyOS inside Linux. It is a live two-way sync, not a filesystem mount.",
    points: [
      "Copy a file on either side and the other side catches up within a few seconds. Heavy folders like .git, node_modules, target and .venv stay in Linux and are skipped.",
      "Learn → Try the shared folder can send a test file from Windows into Linux and fetch one back, so you can see the round trip.",
      "Machine insights → Sharing has Pause/Resume, Sync now, interval, a skip list, activity log, health check with Repair, and file transfer to another machine.",
      "Machine insights → Files browses the Linux home over SSH: preview text, upload, download, create folders, rename and delete.",
    ],
  },
  {
    id: "apps",
    title: "Apps, Flatpak and Linux alternatives",
    category: "Apps",
    summary: "Install, update and remove apps inside a running machine.",
    keywords: ["apps", "install", "flatpak", "flathub", "alternative", "windows", "chrome", "office"],
    intro:
      "The Apps page installs software inside a running Linux machine using that machine's own package manager, with one-click install, update and uninstall.",
    points: [
      "Start a machine first; the Apps page shows which running machine it will manage.",
      "After installing a GUI app, click Open in the success toast to launch it on the Linux desktop. Running machine cards in the Library also show app shortcuts.",
      "On apt-based machines, Set up Flatpak + Flathub installs Flatpak and adds the public Flathub remote.",
      "Linux alternatives searches Windows app names (Office, Photoshop, Chrome, Docker, Steam…) and suggests native, Flatpak, Pack or web options.",
      "Installed state is saved inside the machine; uninstall removes only packages added for that app.",
    ],
  },
  {
    id: "packs",
    title: "Workbench Packs",
    category: "Apps",
    summary: "Optional toolkits, Lite/Full variants, updates and cleanup choices.",
    keywords: ["packs", "toolkit", "rust", "docker", "containers", "languages", "libraries"],
    intro:
      "Packs add heavier specialist tools to an Ubuntu/Debian-family machine on demand, after showing the download size, disk size and packages.",
    points: [
      "Starter essentials is a small first toolbox (git, curl, vim, htop, zip tools, jq, build-essential, pip/venv).",
      "Suggestions consider free space inside the machine plus this PC's RAM, CPU threads and host disk; large packs offer a Lite variant when space is tight.",
      "Installed packs have Update (apt --only-upgrade for the pack's packages) and Remove with two options: Keep shared dependencies or Deep clean.",
      "Packages come from the machine's own signed repositories and live only inside Linux.",
    ],
  },
  {
    id: "ports",
    title: "Ports, dev servers and auto-preview",
    category: "Networking",
    summary: "Reach a server inside Linux at 127.0.0.1 on Windows.",
    keywords: ["port", "forward", "localhost", "server", "vite", "flask", "jupyter", "preview"],
    intro:
      "Servers inside Linux listen on the machine's private network. Port forwarding maps a Linux port to 127.0.0.1 on Windows only, never the LAN.",
    points: [
      "Open Ports on a machine card to add a TCP/UDP rule, or pick a preset such as 3000, 5173, 8000 or 8080.",
      "While a machine is running, common dev servers (3000, 3001, 4173, 4321, 5000, 5173, 5500, 8000, 8080, 8888) trigger a toast with Open preview, which forwards the port and opens your browser.",
      "Rules apply live while running and are saved for future starts; remove them from the same Ports dialog.",
      "Use Offline practice machine in Tune when you want to block all internet and LAN access from Linux.",
    ],
  },
  {
    id: "terminal",
    title: "Terminal, clipboard and Linux Coach",
    category: "Everyday use",
    summary: "Tabs, splits, themes, Explain and the offline Coach.",
    keywords: ["terminal", "shell", "clipboard", "coach", "explain", "error", "search", "snippets"],
    intro:
      "The AnyOS terminal is a real bash shell inside Linux with tabs, split panes, scrollback search, themes, font zoom and saved snippets.",
    points: [
      "Select a command or error line in the terminal and press Explain to send it to the offline Linux Coach.",
      "Every error toast also has an Explain button that opens Coach with the message filled in.",
      "Ctrl+F searches scrollback, F3 / Shift+F3 moves between matches, Ctrl+Shift+T opens a tab and Ctrl+Shift+W closes one.",
      "Linux Coach works offline: nothing you paste leaves this computer. It explains 22 common errors and how-to questions with copyable steps.",
    ],
  },
  {
    id: "backups",
    title: "Restore points and full backups",
    category: "Safety",
    summary: "Snapshots inside the disk, standalone backups and secret warnings.",
    keywords: ["backup", "restore", "snapshot", "safety", "recover", "compact", "delete", "shred"],
    intro:
      "Backups on a machine card has two levels: fast restore points inside the machine's disk, and full standalone backups stored under AnyOS\\Backups.",
    points: [
      "Restore points are created while the machine is stopped, can be named, restored or deleted, and retention can keep only the newest few.",
      "Full backups copy the whole disk and settings, survive deleting the machine, and can be restored as a new machine.",
      "Backups are not encrypted and can contain saved passwords, browser logins, SSH/GPG keys and personal files; store them somewhere safe.",
      "Deleting a machine can overwrite its disk files with random data first (securely erase the disk).",
    ],
  },
  {
    id: "gpu",
    title: "GPU and CUDA",
    category: "Performance",
    summary: "What runs on Windows, what runs in Linux and WSL2.",
    keywords: ["gpu", "cuda", "nvidia", "blender", "games", "wsl", "hardware 3d", "3d"],
    intro:
      "Windows does not let AnyOS pass the NVIDIA GPU into a Linux virtual machine, so the GPU & CUDA page runs CUDA work on Windows and explains where each kind of GPU workload runs best.",
    points: [
      "GPU & CUDA detects the GPU, VRAM, driver CUDA version and host CPU, then gives per-app guidance (AI/ML, Blender, CAD, games, video, everyday work).",
      "Install the managed CUDA runtime to run CuPy tests and .py scripts from ~/AnyOS on the Windows GPU; nothing is installed system-wide.",
      "Hardware 3D in Tune is a preview option for Linux desktop rendering; software VNC stays the default with automatic fallback.",
      "For CUDA inside Linux, use WSL2; the GPU page can open Windows features for you.",
    ],
  },
  {
    id: "anyos-build",
    title: "AnyOS Build for agents and scripts",
    category: "Developers",
    summary: "Headless Linux builder CLI and MCP with Rust/Node/Go/Python recipes.",
    keywords: ["build", "agent", "mcp", "cli", "anyos-build", "rust", "node", "python", "go", "recipe"],
    intro:
      "AnyOS Build (`anyos-build`) turns AnyOS into a local Linux build worker. A dedicated headless Builder VM is created from Workbench and runs independently of the desktop window.",
    points: [
      "`anyos-build connect --write` installs the helper and connects supported agents (OpenCode, Antigravity, Gemini CLI, Claude Code/Desktop, Cursor, VS Code, Windsurf, Codex).",
      "`anyos-build build --project <folder> --json` auto-detects Rust, Node, Go or Python, or use anyos.build.yaml for custom steps; artifacts land in `<project>\\dist\\linux`.",
      "MCP tools: anyos_env_status, anyos_env_ensure, anyos_env_stop, anyos_env_reset, anyos_build, anyos_exec.",
      "See docs/AGENT_BUILD.md in the repository for the complete CLI, recipe schema, security model and limits.",
    ],
  },
  {
    id: "troubleshooting",
    title: "Troubleshooting and self-test",
    category: "Help",
    summary: "Doctor, self-test, repairs, Safe mode and diagnostics.",
    keywords: ["problem", "error", "slow", "doctor", "self-test", "repair", "diagnostics", "log"],
    intro:
      "When something is not working, AnyOS has local checks and repairs for the engine, Workbench, guest agent, shared folders and disks.",
    points: [
      "Settings → Self-check (doctor) shows per-check Fix and Re-run buttons; Settings → Self-test runs an end-to-end check of engine, Workbench, shares, network and agent.",
      "Machine insights has Performance, Processes, Storage & disk, Files, Sharing, Self-test and Benchmark tabs; 'Why is this slow?' explains slowdowns in plain words.",
      "If a machine is misbehaving, start it in Safe mode to rule out shares, ports and starter extras.",
      "Diagnostics bundle export creates a local zip with versions and logs; preview it before sharing. A local privacy report proves no telemetry is sent.",
    ],
  },
  {
    id: "privacy",
    title: "Privacy, security and updates",
    category: "Help",
    summary: "No telemetry, signed updates, audit log and signing key.",
    keywords: ["privacy", "security", "update", "signing", "audit", "telemetry", "encryption", "token"],
    intro:
      "AnyOS keeps everything local. There is no telemetry; network requests are limited to downloads you ask for, update checks, and optional Git/agent activity.",
    points: [
      "Settings → Privacy report lists AnyOS network destinations and local files/folders with sizes.",
      "App updates must have a valid signature from the Minisign key shown in Settings → Updates (key ID AD8CB2CB55CC8F1D); anything else is refused.",
      "Settings → Release notes shows app and Engine/Workbench content notes for every version.",
      "The local audit log records VM power actions, installs, updates, backups and shared-folder changes; clear it from Settings → History.",
    ],
  },
];

export function searchHelp(query: string): HelpArticle[] {
  const q = query.trim().toLowerCase();
  if (!q) return HELP_ARTICLES;
  const tokens = q.split(/\s+/).filter(Boolean);
  return HELP_ARTICLES.filter((a) => {
    const hay = `${a.title} ${a.category} ${a.summary} ${a.keywords.join(" ")} ${a.intro} ${a.points.join(" ")}`.toLowerCase();
    return tokens.every((t) => hay.includes(t));
  });
}
