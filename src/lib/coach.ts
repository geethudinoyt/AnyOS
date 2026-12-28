/**
 * Offline Linux Coach knowledge base.
 *
 * Everything here is local text: nothing is sent anywhere. Topics match on
 * common error messages (regex patterns) and everyday questions (keywords),
 * and each one explains the message in plain language with safe next steps.
 */

export interface CoachCommand {
  cmd: string;
  note?: string;
}

export interface CoachTopic {
  id: string;
  title: string;
  group: "errors" | "howto";
  /** Case-insensitive patterns that count as a strong match. */
  patterns?: RegExp[];
  keywords: string[];
  meaning: string;
  steps: string[];
  commands?: CoachCommand[];
  learn?: string;
  warning?: string;
}

export const COACH_TOPICS: CoachTopic[] = [
  {
    id: "permission-denied",
    title: "\"Permission denied\"",
    group: "errors",
    patterns: [/permission denied/i, /operation not permitted/i, /eacces/i],
    keywords: ["permission denied", "access denied", "cannot execute", "sudo", "not permitted"],
    meaning:
      "Linux said no because your user does not have permission to read, write or run that file or folder. Your personal files live under /home, and root-owned system files need sudo.",
    steps: [
      "Check who owns the item and what permissions it has with ls -l.",
      "If it is a script you want to run, it may simply need the execute bit: chmod +x file.sh.",
      "If it is a system file or folder (for example under /etc, /usr or /var), run the command with sudo.",
      "If it is a file in a folder you own, make sure the folder is yours: chmod u+rw file (or chown $USER file).",
      "Avoid copying commands that use chmod 777 or chmod -R 777 on anything you care about.",
    ],
    commands: [
      { cmd: "ls -l file", note: "See the owner and permissions of a file" },
      { cmd: "chmod +x script.sh", note: "Allow a script to run" },
      { cmd: "sudo apt update", note: "Run a system command with administrator rights" },
      { cmd: "ls -ld folder", note: "Check a folder's permissions" },
      { cmd: "chown $USER:$USER file", note: "Give your user ownership of a personal file" },
    ],
    learn: "Everyday Linux",
    warning:
      "If the error happens on a folder that came with Linux (like /etc or /usr), use sudo instead of changing its ownership.",
  },
  {
    id: "command-not-found",
    title: "\"command not found\"",
    group: "errors",
    patterns: [/command not found/i, /no such file or directory: .*not found/i, /not found: command/i, /is not recognized as an internal/i],
    keywords: ["command not found", "not found", "install command", "bash", "which"],
    meaning:
      "The shell looked for a program with that name and could not find it. Either it is not installed yet, the name is spelled differently, or the program lives in a folder that is not on your PATH.",
    steps: [
      "Check the spelling and case: Linux commands are case-sensitive (ls, not LS).",
      "Search the package catalog for the program: apt search name.",
      "Install it with sudo apt install package-name (on Workbench and other Debian/Ubuntu machines).",
      "If you just built or downloaded a program in the current folder, run it as ./program.",
      "AnyOS Packs in the sidebar can install whole toolkits (Rust, Data & AI, Controllers...).",
    ],
    commands: [
      { cmd: "sudo apt update", note: "Refresh package lists first" },
      { cmd: "apt search name", note: "Find a package" },
      { cmd: "sudo apt install name", note: "Install a package" },
      { cmd: "which name", note: "See where a command lives" },
    ],
    learn: "Everyday Linux",
  },
  {
    id: "apt-lock",
    title: "apt lock / \"Could not get lock\"",
    group: "errors",
    patterns: [/could not get lock/i, /unable to acquire the dpkg frontend lock/i, /dpkg.*lock/i, /apt.*lock/i, /another process is using/i],
    keywords: ["apt lock", "dpkg lock", "could not get lock", "unable to acquire", "lock frontend", "unattended"],
    meaning:
      "Another program is updating software in the background (often the automatic updater). Only one package manager may run at a time, so apt waits or refuses.",
    steps: [
      "Wait a minute or two, then run your command again. Do not delete the lock file.",
      "See whether an updater is running with ps aux | grep -E 'apt|dpkg'.",
      "If you just started the machine, it may still be checking for updates on first boot; wait for that to finish.",
      "If a previous install was interrupted and nothing is running, run sudo dpkg --configure -a and then try again.",
      "If AnyOS shows a restore prompt or you cannot recover, take a fresh restore point and ask the Coach again with the exact output.",
    ],
    commands: [
      { cmd: "ps aux | grep -E 'apt|dpkg'", note: "See if an installer is still running" },
      { cmd: "sudo dpkg --configure -a", note: "Finish an interrupted package setup" },
      { cmd: "sudo apt install name", note: "Try the install again after it finishes" },
    ],
    warning: "Never run rm on files in /var/lib/dpkg or /var/lib/apt/lists/lock; that can corrupt the package database.",
    learn: "Everyday Linux",
  },
  {
    id: "apt-unable-to-locate",
    title: "\"Unable to locate package\"",
    group: "errors",
    patterns: [/unable to locate package/i, /has no installation candidate/i, /cannot locate package/i],
    keywords: ["unable to locate package", "no installation candidate", "apt update", "package name"],
    meaning:
      "The package lists on this machine do not know a package with that exact name, usually because the lists are old or the name is slightly different.",
    steps: [
      "Refresh the package lists first with sudo apt update.",
      "Search for the real package name with apt search word-from-the-name.",
      "On Debian/Ubuntu the package may be called python3-something, node-something, or something-dev.",
      "Check that the program is not already available under another command name (try which or tab completion).",
    ],
    commands: [
      { cmd: "sudo apt update" },
      { cmd: "apt search word" },
      { cmd: "apt show package-name", note: "Read what a package provides" },
    ],
    learn: "Everyday Linux",
  },
  {
    id: "disk-full",
    title: "\"No space left on device\"",
    group: "errors",
    patterns: [/no space left on device/i, /enospc/i, /disk (is )?full/i, /insufficient disk space/i],
    keywords: ["no space left", "disk full", "out of space", "enospc", "storage full"],
    meaning:
      "The Linux disk is full. This can stop installs, builds and even saving files. AnyOS can grow the virtual disk while the machine runs.",
    steps: [
      "See which filesystem is full with df -h.",
      "Clear package download caches: sudo apt clean and pip cache purge (or sudo apt autoremove -y for unused packages).",
      "Look for large files in your home folder with du -sh * | sort -h | tail.",
      "In AnyOS, click Backups or watch for the storage alert — Extend adds space to the running machine. You can also open Tune on the machine card and grow the disk while it is stopped.",
      "Big project folders belong in ~/projects. The shared ~/AnyOS folder is only for files you want on Windows too.",
    ],
    commands: [
      { cmd: "df -h", note: "Show free space on every filesystem" },
      { cmd: "sudo apt clean", note: "Delete downloaded package archives" },
      { cmd: "sudo apt autoremove -y", note: "Remove unused packages" },
      { cmd: "du -sh ~/* 2>/dev/null | sort -h | tail", note: "Find the biggest items in your home folder" },
    ],
    learn: "Everyday Linux",
  },
  {
    id: "port-in-use",
    title: "\"Address already in use\" / port in use",
    group: "errors",
    patterns: [/address already in use/i, /eaddrinuse/i, /port .* (is )?(already )?in use/i, /bind.*failed/i],
    keywords: ["address already in use", "port in use", "eaddrinuse", "bind failed", "server"],
    meaning:
      "A program tried to listen on a network port that another program is already using on this machine. Two servers cannot share the same port.",
    steps: [
      "Find out which program holds the port with ss -ltnp (look at the local address ending in :port).",
      "Stop the old program if it is a leftover copy of your own server (Ctrl+C in its terminal, or kill PID).",
      "Or start your program on a different port (for example port 3001 instead of 3000).",
      "Inside AnyOS, a port on the Linux side is separate from the Windows side. To reach a Linux server from Windows, add a port forward in Ports on the machine card and use 127.0.0.1 on Windows.",
    ],
    commands: [
      { cmd: "ss -ltnp", note: "List listening TCP ports and their programs" },
      { cmd: "sudo lsof -i :3000", note: "Show which process is using port 3000" },
      { cmd: "kill PID", note: "Stop a process you started (replace PID with the number)" },
    ],
  },
  {
    id: "connection-refused",
    title: "\"Connection refused\"",
    group: "errors",
    patterns: [/connection refused/i, /econnrefused/i, /failed to connect/i, /could not connect to server/i],
    keywords: ["connection refused", "econnrefused", "cannot connect", "server not running", "localhost"],
    meaning:
      "Something tried to connect to a server on this machine and nothing was listening on that address and port.",
    steps: [
      "Make sure the server program is actually running in another terminal.",
      "Check that the port number and address match (127.0.0.1, localhost and 0.0.0.0 are not always interchangeable).",
      "Listen on 127.0.0.1 or 0.0.0.0 while testing; some servers bind only to one of them.",
      "Use ss -ltnp to confirm which port the server really opened.",
      "For services managed by systemd, check its status and recent messages with systemctl status name and journalctl -u name -n 30.",
    ],
    commands: [
      { cmd: "ss -ltnp", note: "See which ports are open" },
      { cmd: "systemctl status service-name" },
      { cmd: "journalctl -u service-name -n 30 --no-pager", note: "Read the last 30 log lines" },
    ],
  },
  {
    id: "no-such-file",
    title: "\"No such file or directory\"",
    group: "errors",
    patterns: [/no such file or directory/i, /enoent/i, /cannot open .* no such file/i],
    keywords: ["no such file", "enoent", "missing file", "wrong folder", "path"],
    meaning:
      "A command or program was given a path that does not exist from the folder where the terminal currently is.",
    steps: [
      "Check where the terminal is with pwd, then list the folder with ls -la.",
      "Paths are case-sensitive: Pictures and pictures are different folders.",
      "For a script that says this on its first line (the #! line), the interpreter may be missing or the line ending may be Windows-style (CRLF). Run dos2unix script.sh or file script.sh.",
      "In a Python error, the file name was probably typed slightly differently from the real one.",
      "Use Tab completion to let the shell finish file names for you.",
    ],
    commands: [
      { cmd: "pwd" },
      { cmd: "ls -la" },
      { cmd: "file script.sh", note: "Check for Windows line endings or a missing interpreter" },
    ],
  },
  {
    id: "killed-oom",
    title: "\"Killed\" (out of memory)",
    group: "errors",
    patterns: [/\bkilled\b/i, /out of memory/i, /\boom\b/i, /oom[- ]killer/i, /cannot allocate memory/i, /memoryerror/i, /exit code 137/],
    keywords: ["killed", "out of memory", "oom", "memoryerror", "exit code 137", "freeze", "crash"],
    meaning:
      "Linux stopped the program because the machine ran out of memory. It usually shows only the word Killed or exit code 137.",
    steps: [
      "Check memory and swap with free -h. Workbench includes a swap file so short spikes are handled; a program that constantly grows still hits the limit.",
      "Close heavy programs (extra browser tabs, big editors, other builds) and try again.",
      "Make the job smaller (fewer parallel workers, smaller batch or image size, shorter test run).",
      "If this is a real workload, give the machine more memory in AnyOS: Tune on the machine card, then stop and start it.",
      "For Python data work, process data in chunks instead of loading everything at once.",
    ],
    commands: [
      { cmd: "free -h", note: "See RAM and swap use" },
      { cmd: "ps aux --sort=-%mem | head", note: "See the biggest memory users" },
      { cmd: "dmesg | tail -n 20", note: "Look for an out-of-memory message" },
    ],
  },
  {
    id: "module-not-found",
    title: "\"ModuleNotFoundError\" / No module named",
    group: "errors",
    patterns: [/modulenotfounderror/i, /no module named/i, /importerror/i, /cannot import name/i],
    keywords: ["modulenotfounderror", "no module named", "python", "pip", "import error", "venv"],
    meaning:
      "Python could not find the library your code imports. Either it is not installed in the Python you are running, or it is installed for a different Python.",
    steps: [
      "Check which Python you are using: which python3 and python3 --version.",
      "Look at the exact module name in the message. Package names and import names sometimes differ (Pillow imports as PIL, python3-pandas provides pandas).",
      "On Debian/Ubuntu, install the system package (for example python3-numpy) or use a virtual environment for pip packages: python3 -m venv .venv then source .venv/bin/activate.",
      "Then install into that environment with python -m pip install package-name.",
      "AnyOS Packs has a Data & AI pack with Jupyter, pandas and friends preinstalled.",
    ],
    commands: [
      { cmd: "which python3" },
      { cmd: "python3 -m venv .venv && source .venv/bin/activate", note: "Create and enter a private Python environment" },
      { cmd: "python -m pip install package-name", note: "Install into the active environment" },
      { cmd: "sudo apt install python3-pandas", note: "System-wide alternative on Debian/Ubuntu" },
    ],
    warning:
      "If pip says \"externally-managed-environment\", use a virtual environment (venv) instead of forcing pip with --break-system-packages.",
  },
  {
    id: "network-dns",
    title: "Network or \"Temporary failure resolving\"",
    group: "errors",
    patterns: [/temporary failure resolving/i, /could not resolve/i, /failed to fetch/i, /network is unreachable/i, /name or service not known/i, /eai_again/i, /no internet/i],
    keywords: ["network", "internet", "dns", "failed to fetch", "resolve", "offline", "wifi", "connection"],
    meaning:
      "The machine could not reach the internet or translate a website name to an address. It may be offline, or the network connection needs a moment.",
    steps: [
      "A quick test: ping -c 2 1.1.1.1. Ctrl+C stops ping if it keeps going.",
      "If that works but ping debian.org fails, DNS is the problem; wait a few seconds and try again, or check the network icon in the guest desktop's top panel.",
      "In AnyOS the virtual network needs no setup; if nothing works, try restarting the machine from AnyOS.",
      "Refresh package lists only after the network works: sudo apt update.",
      "Some AnyOS features (Packs, Apps, cloud downloads) need internet; the built-in Learn and Linux Coach pages are completely offline.",
    ],
    commands: [
      { cmd: "ping -c 2 1.1.1.1", note: "Test a numeric address" },
      { cmd: "ping -c 2 debian.org", note: "Test DNS by name" },
      { cmd: "ip address", note: "See this machine's network addresses" },
    ],
  },
  {
    id: "docker-permission",
    title: "Docker / Podman permission denied on socket",
    group: "errors",
    patterns: [/permission denied.*docker/i, /docker.*permission denied/i, /cannot connect to the docker daemon/i, /var\/run\/docker\.sock/i, /permission denied.*podman/i],
    keywords: ["docker", "podman", "docker.sock", "docker daemon", "permission denied socket", "container"],
    meaning:
      "Your user is not allowed to talk to the container service's socket. The Docker group membership or the service itself is missing.",
    steps: [
      "Podman (already in Workbench) usually works without extra setup: podman run --rm hello-world. Try that first.",
      "For Docker: make sure the service is running with sudo systemctl status docker.",
      "Add yourself to the docker group: sudo usermod -aG docker $USER, then log out and back in (restart the machine) so it takes effect.",
      "Or install the Docker Pack from AnyOS > Packs, which sets up the group and service.",
      "Never chmod 666 /var/run/docker.sock as a fix; it gives every user root-equivalent access.",
    ],
    commands: [
      { cmd: "podman run --rm hello-world", note: "Test containers without any setup" },
      { cmd: "sudo systemctl status docker" },
      { cmd: "sudo usermod -aG docker $USER", note: "Join the docker group; log out and back in afterwards" },
    ],
    warning: "Avoid chmod on /var/run/docker.sock. Add the user to the docker group instead.",
  },
  {
    id: "read-only-filesystem",
    title: "\"Read-only file system\"",
    group: "errors",
    patterns: [/read-only file system/i, /erofs/i, /filesystem is read-only/i],
    keywords: ["read-only", "read only file system", "erofs", "cannot write", "remount"],
    meaning:
      "The filesystem was mounted read-only, usually because a disk error was detected, or because a device was mounted with the read-only option.",
    steps: [
      "If you were writing to a USB stick or other disk, mount it read-write instead (or check its physical write-protect switch).",
      "Check recent disk errors with dmesg | tail -n 30.",
      "Save your work elsewhere if possible and reboot the machine. A filesystem check on boot often clears a transient error.",
      "If the root filesystem stays read-only after a restart, use the system's disk check tools (for example fsck from a recovery session).",
      "Before recovery work on AnyOS, save a restore point from the machine's Backups panel if the machine is still usable.",
    ],
    commands: [
      { cmd: "mount | grep ro,", note: "List filesystems mounted read-only" },
      { cmd: "dmesg | tail -n 30", note: "Look for disk errors" },
      { cmd: "df -h", note: "Check whether the disk is also full" },
    ],
  },
  {
    id: "cannot-open-display",
    title: "\"Cannot open display\"",
    group: "errors",
    patterns: [/cannot open display/i, /can't open display/i, /display.*not set/i, /qt\.qpa\.xcb|could not connect to display/i, /wayland display/i],
    keywords: ["cannot open display", "display", "x11", "gui", "headless", "xrandr"],
    meaning:
      "A graphical program was started in a terminal that is not connected to the desktop's display. Terminal sessions in AnyOS SSH are text-only unless you point them at the desktop display.",
    steps: [
      "Open a terminal inside the Linux desktop itself (or use the desktop's application menu) for GUI apps.",
      "From an AnyOS Terminal pane, the desktop display is usually :0. Try DISPLAY=:0 program-name.",
      "If that still fails, check the desktop session is logged in and running.",
      "Headless tools (builds, compilers, Python scripts) should not need a display; use their non-GUI flags instead.",
      "In AnyOS, Windows apps use Windows' display; the Linux desktop is shown through the display window.",
    ],
    commands: [
      { cmd: "echo $DISPLAY", note: "See whether a display is set" },
      { cmd: "DISPLAY=:0 xrandr --query", note: "Ask the desktop display for its screens" },
    ],
  },
  {
    id: "syntax-error",
    title: "Shell syntax error near unexpected token",
    group: "errors",
    patterns: [/syntax error near unexpected token/i, /unexpected (end of file|eof)/i, /syntax error: unexpected/i, /bash:.*unexpected/i],
    keywords: ["syntax error", "unexpected token", "unexpected eof", "bash script", "missing quote", "fi", "done"],
    meaning:
      "The shell could not parse the command or script. The most common causes are a missing quote, parenthesis, fi/done, or Windows line endings.",
    steps: [
      "Retype the command from the error line; if you pasted it, paste again carefully and watch the quote marks.",
      "For a script, check that every if ends with fi and every for/while ends with done.",
      "Run bash -n script.sh to check a script without running it.",
      "If the script came from Windows, convert line endings: dos2unix script.sh (or sed -i 's/\\r$//' script.sh).",
      "Start with a tiny script and add one line at a time to find the broken line.",
    ],
    commands: [
      { cmd: "bash -n script.sh", note: "Syntax-check a shell script" },
      { cmd: "file script.sh", note: "Look for CRLF line endings" },
    ],
  },
  {
    id: "segfault",
    title: "\"Segmentation fault\" / core dumped",
    group: "errors",
    patterns: [/segmentation fault/i, /sigsegv/i, /core dumped/i, /memory access error/i],
    keywords: ["segmentation fault", "segfault", "core dumped", "sigsegv", "crash"],
    meaning:
      "A program tried to access memory it does not own, so Linux stopped it. This is a bug in that program or a driver, not something you typed wrong.",
    steps: [
      "Update the program or package and try again: sudo apt update && sudo apt upgrade.",
      "Note exactly which command triggers it and whether it happens at startup or after some action.",
      "If it happens in a virtual machine or with your own compiled code, run it under gdb (install gdb first) to get a backtrace.",
      "Try an older or newer version of the program, or an alternative tool, and report the crash to the program's bug tracker.",
    ],
    commands: [
      { cmd: "sudo apt update && sudo apt upgrade" },
      { cmd: "dmesg | tail -n 20", note: "Check for a hardware or driver message" },
    ],
  },
  {
    id: "text-file-busy",
    title: "\"Text file busy\"",
    group: "errors",
    patterns: [/text file busy/i, /etxtbsy/i],
    keywords: ["text file busy", "etxtbsy", "compile", "running program"],
    meaning:
      "You tried to overwrite or rebuild a program while that program is still running.",
    steps: [
      "Stop the running copy first (Ctrl+C in the terminal where it is running, or close the program).",
      "Then build or copy again.",
      "If you do not see it running, find it with ps aux | grep program-name.",
    ],
    commands: [{ cmd: "ps aux | grep program-name" }, { cmd: "kill PID" }],
  },
  {
    id: "how-install-software",
    title: "How do I install software?",
    group: "howto",
    keywords: ["install software", "install app", "how to install", "apt install", "packs", "apps"],
    meaning:
      "There are two friendly ways in AnyOS and one terminal way. All of them install inside the Linux machine, never on Windows.",
    steps: [
      "Open Apps in the AnyOS sidebar: a curated list of common programs with one Install button. It uses the machine's own signed package repositories.",
      "Open Packs for bigger toolkits (Data & AI, Rust & native builds, Containers, 3D & CAD, and more). Larger packs offer a Lite variant for smaller disks.",
      "In a terminal on Debian/Ubuntu/Workbench use sudo apt update then sudo apt install package-name.",
      "You can also update or uninstall apps that were installed from the Apps page later.",
    ],
    commands: [
      { cmd: "sudo apt update" },
      { cmd: "sudo apt install firefox-esr", note: "Example on Workbench" },
    ],
  },
  {
    id: "how-share-files",
    title: "How do I share files with Windows?",
    group: "howto",
    keywords: ["share files", "shared folder", "windows", "anyos folder", "copy file", "transfer"],
    meaning:
      "Each machine has a live shared folder. Inside Linux it is ~/AnyOS; on Windows it is the machine's folder in your AnyOS folder.",
    steps: [
      "Save a file in ~/AnyOS inside Linux. It appears in the Windows AnyOS folder within a few seconds.",
      "Save or edit a file in the Windows folder and it shows up in ~/AnyOS inside Linux.",
      "Open the Windows folder from the folder button on the machine card, or from Settings > Shared folders.",
      "Keep big repositories and build folders (node_modules, target, .venv) in ~/projects; the shared folder skips those folders by design.",
      "The sync arrows on the machine card push everything now or pull everything back.",
    ],
    commands: [
      { cmd: "ls ~/AnyOS", note: "List the shared folder from a Linux terminal" },
    ],
  },
  {
    id: "how-update",
    title: "How do I update Linux?",
    group: "howto",
    keywords: ["update linux", "apt upgrade", "updates", "upgrade system", "patch"],
    meaning:
      "On Debian, Ubuntu and Workbench, updates come from the distribution's own signed repositories.",
    steps: [
      "Open a terminal, or use the update program in the guest desktop menu.",
      "Refresh package lists: sudo apt update.",
      "Install available upgrades: sudo apt upgrade -y.",
      "Apps installed from AnyOS > Apps can be updated from the Apps page.",
      "Save a restore point before a big upgrade if you want an easy way back.",
    ],
    commands: [
      { cmd: "sudo apt update" },
      { cmd: "sudo apt upgrade -y" },
      { cmd: "sudo apt full-upgrade -y", note: "Also handles kernel and package replacements" },
    ],
  },
  {
    id: "how-sudo",
    title: "What is sudo and why is it asking for a password?",
    group: "howto",
    keywords: ["sudo", "password", "root", "administrator", "permission"],
    meaning:
      "sudo runs one command with administrator (root) rights. On AnyOS machines your account can use sudo but still needs to prove it is you when a terminal asks.",
    steps: [
      "When a terminal asks for [sudo] password for anyos, type your Linux password. Nothing appears while you type; that is normal. Press Enter.",
      "In AnyOS you can see the machine's password by hovering its name in the Library, or set your own in Settings before creating machines.",
      "If you are in the desktop and a window asks to authenticate, enter the same password.",
      "Only use sudo for system changes. Everyday files in your home folder do not need it.",
    ],
    commands: [{ cmd: "whoami", note: "Show which user you are" }, { cmd: "id", note: "Show your groups" }],
  },
  {
    id: "how-edit-files",
    title: "How do I edit a text file?",
    group: "howto",
    keywords: ["edit file", "nano", "vim", "text editor", "mousepad", "save file"],
    meaning:
      "Linux has terminal editors and graphical editors. Beginners usually get on best with nano in a terminal or Mousepad in the desktop menu.",
    steps: [
      "In a terminal type nano filename, type your text, then press Ctrl+O, Enter to save and Ctrl+X to exit.",
      "In the desktop, open Mousepad or a similar editor from the Applications menu and use File > Save.",
      "For coding, install VS Code or another editor from AnyOS > Apps.",
      "Read a file without editing: less filename (press q to quit) or cat filename for short files.",
    ],
    commands: [
      { cmd: "nano notes.txt", note: "Ctrl+O then Enter saves; Ctrl+X exits" },
      { cmd: "less notes.txt", note: "Page through a file; q quits" },
      { cmd: "cat notes.txt", note: "Print a short file" },
    ],
  },
  {
    id: "how-free-space",
    title: "How do I free up disk space?",
    group: "howto",
    keywords: ["free space", "disk space", "clean disk", "storage", "grow disk", "space"],
    meaning:
      "Package caches, old kernels and build folders are the usual space hogs. AnyOS can also grow the virtual disk safely.",
    steps: [
      "Check free space with df -h.",
      "Clear apt caches and unused packages: sudo apt clean && sudo apt autoremove -y.",
      "Clear pip, npm and cargo caches if you use them (they recreate automatically): pip cache purge, npm cache clean --force, cargo clean in a project.",
      "Find large folders in your home with du -sh ~/* | sort -h | tail.",
      "In AnyOS open Tune on the machine card to grow the disk (after stopping the machine) or accept the storage alert to extend it live.",
    ],
    commands: [
      { cmd: "df -h" },
      { cmd: "sudo apt clean" },
      { cmd: "du -sh ~/* 2>/dev/null | sort -h | tail" },
    ],
  },
];

export function normalizeCoachQuery(query: string): string {
  return query.toLowerCase().replace(/\s+/g, " ").trim();
}

export interface CoachMatch {
  topic: CoachTopic;
  score: number;
}

function fuzzyIncludes(haystack: string, needle: string): boolean {
  if (haystack.includes(needle)) return true;
  let i = 0;
  for (const ch of haystack) {
    if (ch === needle[i]) i += 1;
    if (i === needle.length) return true;
  }
  return false;
}

export function coachSearch(query: string, topics: CoachTopic[] = COACH_TOPICS): CoachMatch[] {
  const q = normalizeCoachQuery(query);
  if (!q) return [];
  const words = q.split(/[^a-z0-9_.+/-]+/).filter((w) => w.length >= 2);
  const matches: CoachMatch[] = [];
  for (const topic of topics) {
    let score = 0;
    if (topic.patterns) {
      for (const pattern of topic.patterns) {
        if (pattern.test(q)) score += 12;
      }
    }
    const title = topic.title.toLowerCase();
    for (const keyword of topic.keywords) {
      const k = keyword.toLowerCase();
      if (q.includes(k)) score += k.includes(" ") || k.length >= 6 ? 6 : 3;
      else if (fuzzyIncludes(q, k) && k.length >= 5) score += 2;
    }
    for (const word of words) {
      if (word.length < 3) continue;
      if (title.includes(word)) score += 3;
      else if (topic.meaning.toLowerCase().includes(word)) score += 1;
      else if (topic.steps.some((step) => step.toLowerCase().includes(word))) score += 1;
    }
    if (score >= 4) matches.push({ topic, score });
  }
  matches.sort((a, b) => b.score - a.score || a.topic.title.localeCompare(b.topic.title));
  return matches.slice(0, 5);
}

export const COACH_QUICK_PROMPTS = [
  "Permission denied",
  "command not found",
  "Could not get lock /var/lib/dpkg/lock-frontend",
  "No space left on device",
  "Address already in use",
  "ModuleNotFoundError: No module named requests",
  "Read-only file system",
  "Killed",
  "docker: permission denied while trying to connect to the Docker daemon socket",
  "Temporary failure resolving debian.org",
  "How do I share files with Windows?",
  "How do I install software?",
];
