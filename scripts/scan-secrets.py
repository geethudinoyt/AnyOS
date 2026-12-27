"""Pre-publication scan: secrets, keys and machine data in tracked/untracked files."""
import re
import subprocess

# Scan tracked files plus new files that are about to be committed, while
# respecting .gitignore (so local node_modules / build output is not crawled).
tracked = subprocess.run(
    ["git", "ls-files", "--cached", "--others", "--exclude-standard"],
    capture_output=True,
    text=True,
    check=True,
).stdout.splitlines()

SELF = "scripts/scan-secrets.py"
bad_names = re.compile(
    r"(\.key$|\.pem$|\.p12$|\.pfx$|\.env$|id_rsa|id_ed25519|\.qcow2$|\.img$|\.iso$|\.part$|"
    r"bootstrap\.json\.local$)",
    re.IGNORECASE,
)
for name in tracked:
    if name == SELF:
        continue
    if bad_names.search(name):
        print("NAME:", name)

patterns = {
    "github token": re.compile(r"gh[opsu]_[A-Za-z0-9]{30,}"),
    "openai key": re.compile(r"sk-[A-Za-z0-9]{20,}"),
    "private key": re.compile(r"BEGIN (RSA|OPENSSH|EC|PRIVATE) KEY"),
    "agent token": re.compile(r"ANYOS_TOKEN=[0-9a-f]{16,}"),
    "long secret assignment": re.compile(
        r"(?i)(api[_-]?key|client[_-]?secret|password|passwd)\s*[:=]\s*[\"'][^\"']{12,}[\"']"
    ),
}

problems = 0
for name in tracked:
    if name == SELF:
        continue
    try:
        with open(name, "r", encoding="utf-8", errors="ignore") as fh:
            text = fh.read()
    except OSError:
        continue
    for label, pattern in patterns.items():
        for match in pattern.finditer(text):
            line = text[: match.start()].count("\n") + 1
            print(f"CONTENT: {name}:{line}: {label}: {match.group(0)[:40]}...")
            problems += 1

print("scanned", len(tracked), "files;", "no secret-like content found" if problems == 0 else f"{problems} issue(s)")
