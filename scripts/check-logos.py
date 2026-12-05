from PIL import Image
import json
import os

media = json.load(open(os.path.join("src", "data", "distro-media.json"), encoding="utf-8"))
for distro_id, entry in media.items():
    rel = entry.get("logo")
    if not rel:
        print(f"{distro_id:22} (none)")
        continue
    path = os.path.join("public", rel.lstrip("/"))
    try:
        im = Image.open(path)
        name = rel.split("/")[-1]
        ratio = im.size[0] / im.size[1] if im.size[1] else 0
        flag = "  <-- looks like a screenshot" if ratio > 1.6 else ""
        print(f"{distro_id:22} {im.size[0]}x{im.size[1]:<5} {im.mode:5} {name}{flag}")
    except Exception as exc:
        print(distro_id, "ERR", exc)
