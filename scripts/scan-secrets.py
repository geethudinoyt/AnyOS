"""Pre-publication scan: secrets, keys and machine data in tracked files."""
import re
import subprocess

tracked = subprocess.run(
    ["git", "ls-files"], capture_output=True, text=True, check=True
).stdout.splitlines()

bad_names = re.compile(
    r"(\.key$|\.pem$|\.p12$|\.pfx$|secret|token|passwd|\.env|id_rsa|id_ed25519|\.qcow2$|\.img$|\.iso$)",
    re.IGNORECASE,
)
for name in tracked:
    if bad_names.search(name):
        print("NAME:", name)

patterns = {
    "github token": re.compile(r"gh[opsu]_[A-Za-z0-9]{30,}"),
    "openai key": re.compile(r"sk-[A-Za-z0-9]{20,}"),
    "private key": re.compile(r"BEGIN (RSA|OPENSSH|EC|PRIVATE) KEY"),
    "agent token": re.compile(r"ANYOS_TOKEN=\S{16,}"),
    "long secret assignment": re.compile(
        r"(?i)(api[_-]?key|secret|password|passwd)\s*[:=]\s*[\"'][^\"']{12,}[\"']"
    ),
}

for name in tracked:
    try:
        with open(name, "r", encoding="utf-8", errors="ignore") as fh:
            text = fh.read()
    except OSError:
        continue
    for label, pattern in patterns.items():
        for match in pattern.finditer(text):
            line = text[: match.start()].count("\n") + 1
            print(f"CONTENT: {name}:{line}: {label}: {match.group(0)[:40]}...")

print("scanned", len(tracked), "tracked files")
