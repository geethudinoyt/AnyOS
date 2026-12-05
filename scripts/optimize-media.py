"""Downscale scraped media so it can be bundled.

Logos stay PNG (small, may need alpha). Screenshots become JPEG at 1400px wide,
flattened onto white, which turns 2-4 MB PNG captures into ~200 KB.

    python scripts/optimize-media.py
"""
from PIL import Image
import glob
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BASE = os.path.join(ROOT, "public", "distros")

MAX_W = 1400
QUALITY = 82
saved = 0
before = 0
after = 0

for path in glob.glob(os.path.join(BASE, "*", "*")):
    name = os.path.basename(path)
    if not name.lower().endswith((".png", ".jpg", ".jpeg", ".webp")):
        continue
    if name.startswith("logo"):
        continue

    before += os.path.getsize(path)
    try:
        im = Image.open(path)
    except Exception:
        continue

    if im.width > MAX_W:
        h = round(im.height * MAX_W / im.width)
        im = im.resize((MAX_W, h), Image.LANCZOS)

    if im.mode in ("RGBA", "LA", "P"):
        im = im.convert("RGBA")
        flat = Image.new("RGB", im.size, (255, 255, 255))
        flat.paste(im, mask=im.split()[-1])
        im = flat
    else:
        im = im.convert("RGB")

    target = os.path.splitext(path)[0] + ".jpg"
    im.save(target, "JPEG", quality=QUALITY, optimize=True, progressive=True)
    if target != path and os.path.exists(path):
        os.remove(path)
    after += os.path.getsize(target)
    saved += 1

    # Remove the scratch thumbnails written while reviewing.
    for junk in glob.glob(path.replace(".png", "") + "-thumb.jpg"):
        os.remove(junk)

print(f"optimized {saved} screenshots: {before/1e6:.1f} MB -> {after/1e6:.1f} MB")

# The scraper records the extension it downloaded; point it at the JPEGs.
import json

media_path = os.path.join(ROOT, "src", "data", "distro-media.json")
if os.path.exists(media_path):
    with open(media_path, "r", encoding="utf-8") as f:
        media = json.load(f)
    changed = 0
    for entry in media.values():
        for shot in entry.get("screenshots", []):
            src = shot.get("src", "")
            if not src:
                continue
            disk = os.path.join(ROOT, "public", src.lstrip("/").replace("/", os.sep))
            if os.path.exists(disk):
                continue
            alt = os.path.splitext(disk)[0] + ".jpg"
            if os.path.exists(alt):
                shot["src"] = os.path.splitext(src)[0] + ".jpg"
                changed += 1
        logo = entry.get("logo") or ""
        if logo and not os.path.exists(
            os.path.join(ROOT, "public", logo.lstrip("/").replace("/", os.sep))
        ):
            entry["logo"] = None
    with open(media_path, "w", encoding="utf-8") as f:
        json.dump(media, f, indent=2)
        f.write("\n")
    print(f"rewrote {changed} screenshot paths")

    # Drop files left behind by earlier runs so the bundle only ships what the
    # app can actually show.
    referenced = set()
    for entry in media.values():
        if entry.get("logo"):
            referenced.add(os.path.normpath(entry["logo"].lstrip("/")))
        for shot in entry.get("screenshots", []):
            referenced.add(os.path.normpath(shot["src"].lstrip("/")))

    removed = 0
    for path in glob.glob(os.path.join(BASE, "*", "*")):
        rel = os.path.normpath(os.path.relpath(path, os.path.join(ROOT, "public")))
        if rel not in referenced:
            os.remove(path)
            removed += 1
    print(f"removed {removed} unused files")

