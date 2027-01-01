/**
 * Curated "switching from Windows" guide for the Apps screen.
 *
 * Each entry names a Windows app people look for and the practical Linux
 * option (an app already in AnyOS's catalog, a Flatpak app, a Workbench Pack,
 * something built into Workbench, or a web app). It is plain local data.
 */
export interface LinuxOption {
  name: string;
  kind: "Apps catalog" | "Flatpak" | "Pack" | "Built in" | "Web";
  detail: string;
  /** Filter the Apps catalog to this app when present. */
  appId?: string;
  /** Search term to put in the Apps search box when clicking "Show in Apps". */
  appName?: string;
}

export interface WindowsApp {
  id: string;
  name: string;
  aliases: string[];
  replaces: string;
  options: LinuxOption[];
}

export const WINDOWS_ALTERNATIVES: WindowsApp[] = [
  {
    id: "office",
    name: "Microsoft Office (Word, Excel, PowerPoint)",
    aliases: ["word", "excel", "powerpoint", "office 365", "microsoft 365", "docx", "xlsx"],
    replaces: "Documents, spreadsheets and slides",
    options: [
      { name: "LibreOffice", kind: "Apps catalog", detail: "Writer, Calc and Impress. Opens and saves Word, Excel and PowerPoint files.", appId: "libreoffice", appName: "LibreOffice" },
      { name: "OnlyOffice", kind: "Flatpak", detail: "Very close to the Office ribbon layout; install with Flatpak: org.onlyoffice.desktopeditors" },
      { name: "Microsoft 365 web", kind: "Web", detail: "Open office.com in Firefox or Chromium for the browser versions." },
    ],
  },
  {
    id: "photoshop",
    name: "Adobe Photoshop",
    aliases: ["photoshop", "psd", "photo editing", "image editor"],
    replaces: "Photo editing and layered images",
    options: [
      { name: "GIMP", kind: "Apps catalog", detail: "Layers, masks, filters, PSD import and export, and scripts.", appId: "gimp", appName: "GIMP" },
      { name: "Krita", kind: "Apps catalog", detail: "Painting and illustration with strong brush engines and PSD support.", appId: "krita", appName: "Krita" },
      { name: "Photopea", kind: "Web", detail: "A browser PSD editor at photopea.com if you need a familiar layout." },
    ],
  },
  {
    id: "illustrator",
    name: "Adobe Illustrator",
    aliases: ["illustrator", "ai file", "vector", "svg", "graphic design"],
    replaces: "Vector logos and illustrations",
    options: [
      { name: "Inkscape", kind: "Apps catalog", detail: "Full vector editor for SVG, PDF, EPS and logos.", appId: "inkscape", appName: "Inkscape" },
      { name: "Krita", kind: "Apps catalog", detail: "Good for illustration and vector layers alongside painting.", appId: "krita", appName: "Krita" },
      { name: "VectorCraft", kind: "Pack", detail: "Import SVG/PDF/EPS; LibreOffice Draw also opens simple vector files (built into Write/Draw tools)." },
    ],
  },
  {
    id: "notepad",
    name: "Notepad / Notepad++",
    aliases: ["notepad", "notepad++", "text editor", "txt", "code editor"],
    replaces: "Quick text and code editing",
    options: [
      { name: "Vim", kind: "Apps catalog", detail: "In the terminal, or gVim; powerful after the first ten minutes.", appId: "vim", appName: "Vim" },
      { name: "nano", kind: "Built in", detail: "Simple terminal editor preinstalled in Workbench: type nano file.txt" },
      { name: "Kate / GNOME Text Editor", kind: "Flatpak", detail: "Kate (org.kde.kate) or GNOME Text Editor (org.gnome.TextEditor) from Flathub." },
    ],
  },
  {
    id: "winrar",
    name: "WinRAR / 7-Zip",
    aliases: ["winrar", "7zip", "7-zip", "zip", "rar", "extract"],
    replaces: "Archives and compressed files",
    options: [
      { name: "Xfce Archive Manager / File Roller", kind: "Built in", detail: "Right-click an archive and extract it. Handles zip, tar, gz and more." },
      { name: "7-Zip / unrar", kind: "Pack", detail: "In a terminal: sudo apt install 7zip unrar (or use the Starter essentials pack tools)." },
    ],
  },
  {
    id: "mediaplayer",
    name: "Windows Media Player",
    aliases: ["media player", "wmp", "music", "video player", "movies"],
    replaces: "Playing music and video files",
    options: [
      { name: "VLC", kind: "Apps catalog", detail: "Plays almost every audio and video format without extra codecs.", appId: "vlc", appName: "VLC" },
      { name: "Rhythmbox / Strawberry", kind: "Flatpak", detail: "Music library players: org.gnome.Rhythmbox3 or org.strawberrymusicplayer.strawberry." },
    ],
  },
  {
    id: "itunes",
    name: "iTunes",
    aliases: ["itunes", "apple music", "iphone", "ipod"],
    replaces: "Music library and device sync",
    options: [
      { name: "Rhythmbox", kind: "Flatpak", detail: "Music library and playlists: org.gnome.Rhythmbox3" },
      { name: "Strawberry", kind: "Flatpak", detail: "Music player and library manager: org.strawberrymusicplayer.strawberry" },
      { name: "Web", kind: "Web", detail: "Apple Music is available in the browser; Linux cannot sync a local iTunes library." },
    ],
  },
  {
    id: "outlook",
    name: "Microsoft Outlook",
    aliases: ["outlook", "mail", "email", "calendar", "exchange"],
    replaces: "Email, calendar and contacts",
    options: [
      { name: "Thunderbird", kind: "Apps catalog", detail: "Email, calendar and contacts with add-ons and Exchange support.", appId: "thunderbird", appName: "Thunderbird" },
      { name: "Evolution", kind: "Flatpak", detail: "GNOME's mail and calendar client: org.gnome.Evolution" },
      { name: "Outlook on the web", kind: "Web", detail: "Open Outlook in the browser inside Linux." },
    ],
  },
  {
    id: "onenote",
    name: "Microsoft OneNote",
    aliases: ["onenote", "notes", "notebook"],
    replaces: "Notes and notebooks",
    options: [
      { name: "Joplin", kind: "Flatpak", detail: "Markdown notebooks that sync to Nextcloud, Dropbox or a folder: net.cozic.joplin_desktop" },
      { name: "Obsidian", kind: "Flatpak", detail: "Local Markdown note vaults: md.obsidian.Obsidian" },
      { name: "Zim", kind: "Pack", detail: "Part of the Study & notes pack (and Lite variant); desktop wiki-style notes." },
    ],
  },
  {
    id: "chrome-edge",
    name: "Google Chrome / Microsoft Edge",
    aliases: ["chrome", "edge", "browser", "google"],
    replaces: "Web browsing",
    options: [
      { name: "Firefox", kind: "Apps catalog", detail: "Private by default and preinstalled in Workbench.", appId: "firefox", appName: "Firefox" },
      { name: "Chromium", kind: "Apps catalog", detail: "The open-source base of Chrome without Google extras.", appId: "chromium", appName: "Chromium" },
      { name: "GNOME Web", kind: "Apps catalog", detail: "A light native browser for GNOME.", appId: "epiphany", appName: "GNOME Web" },
      { name: "Google Chrome", kind: "Flatpak", detail: "Available from Flathub as com.google.Chrome after Flatpak setup." },
    ],
  },
  {
    id: "teams",
    name: "Microsoft Teams / Slack",
    aliases: ["teams", "slack", "zoom", "discord", "meeting", "call"],
    replaces: "Chat and video meetings",
    options: [
      { name: "Teams for Linux", kind: "Flatpak", detail: "Unofficial desktop wrapper: com.github.IsmaelMartinez.teams_for_linux" },
      { name: "Slack", kind: "Flatpak", detail: "com.slack.Slack" },
      { name: "Zoom", kind: "Flatpak", detail: "us.zoom.Zoom" },
      { name: "Discord", kind: "Flatpak", detail: "com.discordapp.Discord" },
      { name: "Web", kind: "Web", detail: "All of these also work in the browser inside Linux." },
    ],
  },
  {
    id: "vscode",
    name: "Visual Studio Code",
    aliases: ["vs code", "vscode", "visual studio code", "cursor", "zed", "ide"],
    replaces: "Code editing and remote development",
    options: [
      { name: "VS Code", kind: "Flatpak", detail: "com.visualstudio.code from Flathub; Remote-SSH can connect to localhost." },
      { name: "VSCodium", kind: "Flatpak", detail: "Telemetry-free VS Code build: com.vscodium.codium" },
      { name: "Zed", kind: "Flatpak", detail: "Fast native editor: dev.zed.Zed" },
      { name: "AnyOS Build", kind: "Built in", detail: "Your agent can build Rust/Node/Go/Python in the headless builder - see docs/AGENT_BUILD.md." },
    ],
  },
  {
    id: "visualstudio",
    name: "Visual Studio (full IDE)",
    aliases: ["visual studio", "c#", ".net", "dotnet", "vb.net"],
    replaces: "Full IDE and compilers",
    options: [
      { name: "VS Code / Cursor / Zed", kind: "Flatpak", detail: "For C, C++, Python, Go, Rust and web work; install in Linux, or edit on Windows and build in AnyOS Build." },
      { name: ".NET SDK", kind: "Pack", detail: "Install from Microsoft's packages in a terminal or use VS Code with the C# extension." },
      { name: "Windows", kind: "Built in", detail: "Full Visual Studio stays on Windows; AnyOS is still fine for Linux-side services and builds." },
    ],
  },
  {
    id: "terminal",
    name: "Windows Terminal / PowerShell",
    aliases: ["terminal", "powershell", "cmd", "command prompt", "shell", "bash"],
    replaces: "Command line and scripting",
    options: [
      { name: "AnyOS terminal", kind: "Built in", detail: "Press the terminal button on a machine card - tabs, splits, themes and search included." },
      { name: "Xfce Terminal / bash", kind: "Built in", detail: "Inside Workbench, Ctrl+Alt+T opens a real bash shell." },
      { name: "zsh / fish", kind: "Pack", detail: "Install with sudo apt install zsh or fish in a terminal." },
    ],
  },
  {
    id: "docker",
    name: "Docker Desktop",
    aliases: ["docker", "container", "compose", "desktop docker"],
    replaces: "Containers and Compose",
    options: [
      { name: "Containers (Podman + Compose)", kind: "Pack", detail: "Rootless Podman engine with Compose support and the docker command wrapper." },
      { name: "Docker Engine & Compose", kind: "Pack", detail: "The real Docker daemon and Compose v2 inside Linux." },
    ],
  },
  {
    id: "wsl",
    name: "WSL (Windows Subsystem for Linux)",
    aliases: ["wsl", "wsl2", "ubuntu on windows", "linux"],
    replaces: "Running Linux on Windows",
    options: [
      { name: "AnyOS Workbench", kind: "Built in", detail: "A full Linux desktop with a terminal, shared folders and Xfce; pick it in the Library." },
      { name: "Ubuntu 24.04", kind: "Built in", detail: "A lightweight cloud image to start in seconds from the Distros page." },
      { name: "WSL2", kind: "Built in", detail: "Still the right tool for CUDA inside Linux on NVIDIA laptops; AnyOS explains it on the GPU & CUDA page." },
    ],
  },
  {
    id: "taskmanager",
    name: "Task Manager",
    aliases: ["task manager", "process monitor", "kill process", "performance"],
    replaces: "Seeing and stopping processes",
    options: [
      { name: "Machine insights", kind: "Built in", detail: "On any running machine: live CPU/RAM graphs, Processes tab, benchmark and 'Why is this slow?'." },
      { name: "htop", kind: "Pack", detail: "Interactive process viewer in the terminal; included in Starter essentials." },
      { name: "GNOME System Monitor", kind: "Flatpak", detail: "GUI process list: org.gnome.SystemMonitor" },
    ],
  },
  {
    id: "explorer",
    name: "File Explorer",
    aliases: ["file explorer", "explorer", "files", "folders"],
    replaces: "Browsing files",
    options: [
      { name: "Thunar", kind: "Built in", detail: "Workbench's file manager. ~/AnyOS is the shared folder with Windows." },
      { name: "Machine insights → Files", kind: "Built in", detail: "Browse, preview, upload, download, rename and delete files inside Linux from AnyOS." },
      { name: "Files (Nautilus)", kind: "Flatpak", detail: "org.gnome.Nautilus if you prefer the GNOME file manager." },
    ],
  },
  {
    id: "steam",
    name: "Steam / PC games",
    aliases: ["steam", "games", "gaming", "lutris", "proton"],
    replaces: "Games and game launchers",
    options: [
      { name: "Steam", kind: "Apps catalog", detail: "Steam for Linux with Proton; install it inside Workbench.", appId: "steam", appName: "Steam" },
      { name: "Lutris", kind: "Flatpak", detail: "Launcher for GOG, Epic and emulators: net.lutris.Lutris" },
      { name: "Windows", kind: "Built in", detail: "AnyOS has no GPU passthrough, so demanding Windows games run better natively on Windows." },
    ],
  },
  {
    id: "security",
    name: "Windows Security / antivirus",
    aliases: ["antivirus", "defender", "security", "firewall", "virus"],
    replaces: "Firewall and malware checks",
    options: [
      { name: "Firewall (ufw) + Gufw", kind: "Apps catalog", detail: "Simple firewall with a graphical front end.", appId: "gufw", appName: "Firewall" },
      { name: "ClamTk", kind: "Apps catalog", detail: "Desktop front end for the ClamAV antivirus scanner.", appId: "clamtk", appName: "ClamTk" },
      { name: "Offline practice mode", kind: "Built in", detail: "Tune → Practice & privacy blocks internet and LAN inside a machine while you learn." },
    ],
  },
  {
    id: "keepass",
    name: "KeePass / password manager",
    aliases: ["keepass", "password manager", "passwords", "keepassxc"],
    replaces: "Local password database",
    options: [
      { name: "KeePassXC", kind: "Apps catalog", detail: "Opens KeePass .kdbx databases and has browser integration.", appId: "keepassxc", appName: "KeePassXC" },
    ],
  },
  {
    id: "store",
    name: "Microsoft Store",
    aliases: ["store", "install apps", "software", "apps"],
    replaces: "Finding and installing software",
    options: [
      { name: "Apps + Packs", kind: "Built in", detail: "The Apps and Packs pages install software inside a running machine with one click." },
      { name: "Flatpak + Flathub", kind: "Flatpak", detail: "Set it up in one click on the Apps page, then browse thousands of apps." },
      { name: "GNOME Software", kind: "Flatpak", detail: "A graphical app store available after Flatpak setup (gnome-software)." },
    ],
  },
];

export function searchAlternatives(query: string): WindowsApp[] {
  const q = query.trim().toLowerCase();
  if (!q) return WINDOWS_ALTERNATIVES;
  const tokens = q.split(/\s+/).filter(Boolean);
  return WINDOWS_ALTERNATIVES.map((item) => {
    const haystack = `${item.name} ${item.aliases.join(" ")} ${item.replaces} ${item.options
      .map((o) => o.name)
      .join(" ")}`.toLowerCase();
    const score = tokens.reduce((sum, t) => sum + (haystack.includes(t) ? 1 : 0), 0);
    return { item, score, exact: item.name.toLowerCase().includes(q) ? 1 : 0 };
  })
    .filter((x) => x.score === tokens.length || x.exact > 0)
    .sort((a, b) => b.exact - a.exact || b.score - a.score)
    .map((x) => x.item);
}
