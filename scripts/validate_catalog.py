#!/usr/bin/env python3
"""Validate the distro catalog and setup manifest.

Checks:
  * unique ids and filenames
  * every entry has a valid published SHA-256 or SHA-512
  * every URL uses https:// and answers a HEAD (or ranged GET) with 200/206
  * optional: --skip-network for offline schema checks

Run from the repository root:  python scripts/validate_catalog.py
"""
import argparse
import json
import re
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CATALOG = ROOT / "src-tauri" / "catalog.json"
MANIFEST = ROOT / "src-tauri" / "resources" / "bootstrap.json"
HEX = re.compile(r"^[0-9a-f]+$")
UA = "AnyOS-CatalogCheck/1.0 (+https://github.com/geethudinoyt/AnyOS)"


def check_url(url: str) -> tuple[bool, str]:
    last = "no response"
    # Mirrors occasionally time out a TLS handshake (seen on GitHub runners and
    # home connections). Retry network failures before reporting a dead URL;
    # real HTTP errors (404/410/...) fail without retrying.
    for attempt in range(3):
        last = "no response"
        retry = False
        for method in ("HEAD", "GET"):
            headers = {"User-Agent": UA}
            if method == "GET":
                headers["Range"] = "bytes=0-0"
            req = urllib.request.Request(url, method=method, headers=headers)
            try:
                with urllib.request.urlopen(req, timeout=30) as resp:
                    if resp.status in (200, 206):
                        return True, f"HTTP {resp.status}"
                    last = f"HTTP {resp.status}"
            except urllib.error.HTTPError as e:
                last = f"HTTP {e.code}"
                if method == "HEAD" and e.code in (403, 405, 501):
                    continue
            except Exception as e:  # network/DNS/TLS
                last = str(e)[:140]
                retry = True
                break
        if not retry:
            return False, last
        if attempt < 2:
            time.sleep(3)
    return False, last


def validate_catalog(check_network: bool) -> list[str]:
    errors: list[str] = []
    try:
        catalog = json.loads(CATALOG.read_text(encoding="utf-8"))
    except Exception as e:
        return [f"catalog.json is not valid JSON: {e}"]
    if not isinstance(catalog, list) or not catalog:
        return ["catalog.json must contain a non-empty list"]

    seen_ids: set[str] = set()
    seen_files: set[str] = set()
    for i, d in enumerate(catalog):
        label = d.get("id") or f"entry {i}"
        for key in ("id", "name", "version", "kind", "url", "filename", "size_mb"):
            if not d.get(key):
                errors.append(f"{label}: missing {key}")
        if d.get("id") in seen_ids:
            errors.append(f"{label}: duplicate id")
        seen_ids.add(d.get("id", ""))
        if d.get("filename") in seen_files:
            errors.append(f"{label}: duplicate filename {d.get('filename')}")
        seen_files.add(d.get("filename", ""))
        url = d.get("url", "")
        if not url.startswith("https://"):
            errors.append(f"{label}: URL must use https://")
        sha256 = d.get("sha256", "") or ""
        sha512 = d.get("sha512", "") or ""
        if not ((len(sha256) == 64 and HEX.match(sha256)) or (len(sha512) == 128 and HEX.match(sha512))):
            errors.append(f"{label}: needs a valid sha256 (64 hex) or sha512 (128 hex)")
        if not d.get("verified"):
            errors.append(f"{label}: not marked verified")
        if d.get("kind") not in ("cloud", "iso"):
            errors.append(f"{label}: kind must be cloud or iso")
        if check_network and url.startswith("https://"):
            ok, detail = check_url(url)
            print(f"  {'OK ' if ok else 'BAD'} {label}: {detail}")
            if not ok:
                errors.append(f"{label}: {url} -> {detail}")
    return errors


def validate_manifest() -> list[str]:
    if not MANIFEST.exists():
        return [f"missing {MANIFEST}"]
    try:
        m = json.loads(MANIFEST.read_text(encoding="utf-8"))
    except Exception as e:
        return [f"bootstrap.json is not valid JSON: {e}"]
    if m.get("schema") != 1:
        return ["bootstrap.json schema must be 1"]
    comps = m.get("components") or []
    if not comps:
        # The source tree ships an empty template until build-content.ps1 runs.
        print("  NOTE bootstrap.json is the empty template (release builds fill it)")
        return []
    for c in comps:
        cid = c.get("id", "?")
        if not cid or not c.get("name") or not c.get("version"):
            return [f"manifest component {cid}: missing id/name/version"]
        if c.get("kind") not in ("zip", "file"):
            return [f"manifest component {cid}: unsupported kind"]
        sha = c.get("sha256", "")
        if len(sha) != 64 or not HEX.match(sha):
            return [f"manifest component {cid}: invalid sha256"]
        if not c.get("size_bytes") or not c.get("urls"):
            return [f"manifest component {cid}: size/urls missing"]
        for u in c["urls"]:
            if not (u.startswith("https://") or u.startswith("file://")):
                return [f"manifest component {cid}: unsupported URL {u}"]
    return []


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--skip-network", action="store_true")
    ap.add_argument("--catalog-only", action="store_true")
    args = ap.parse_args()

    errors: list[str] = []
    print(f"Checking catalog {CATALOG.relative_to(ROOT)}...")
    errors += validate_catalog(not args.skip_network)
    if not args.catalog_only:
        print(f"Checking manifest {MANIFEST.relative_to(ROOT)}...")
        errors += validate_manifest()
    if errors:
        print("\nFAILED:")
        for e in errors:
            print("  -", e)
        return 1
    print("\nCatalog and manifest are valid.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
