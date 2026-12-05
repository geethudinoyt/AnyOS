"""Repair text that was double-encoded by a PowerShell round-trip."""
import io

FIXES = {
    "src/styles/global.css": [("\u00e2\u20ac\u201d", "\u2014")],
    "src/screens/Distro.tsx": [("\u00c2\u00b7", "\u00b7")],
    "src/screens/Library.tsx": [("\u00c2\u00b7", "\u00b7")],
}

for path, subs in FIXES.items():
    with io.open(path, encoding="utf-8") as handle:
        text = handle.read()
    original = text
    for bad, good in subs:
        text = text.replace(bad, good)
    if text != original:
        with io.open(path, "w", encoding="utf-8", newline="") as handle:
            handle.write(text)
        print("fixed", path)
    else:
        print("clean", path)
