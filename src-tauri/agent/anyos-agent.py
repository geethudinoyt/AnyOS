#!/usr/bin/env python3
"""AnyOS guest agent.

A tiny, dependency-free service that runs inside the Linux machine and gives
AnyOS a typed channel instead of scraping SSH output.

Security posture:
  * binds the guest's NAT interface only (QEMU user-mode networking, no route
    from your LAN), and every request needs the per-machine bearer token from
    /etc/anyos/agent.env (root-owned, 0600);
  * runs as the normal user, not root, and has no privileged endpoints;
  * file access is confined to $HOME/AnyOS.

Endpoints:
  GET    /health          machine facts
  GET    /metrics         live CPU, memory, swap, disk and network counters
  GET    /notices         update/reboot/failed-unit summary
  GET    /sync            manifest of ~/AnyOS
  GET    /file?p=<rel>    file bytes
  PUT    /file?p=<rel>    write file (atomic)
  DELETE /file?p=<rel>    remove file

The resizable terminal helper is a separate script (anyos-pty-bridge.py) sent
over SSH when a terminal opens, so it never needs root or an agent restart.
"""

import hmac
import json
import os
import shutil
import socket
import subprocess
import sys
import time
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HOME = os.path.expanduser("~")
ROOT = os.path.join(HOME, "AnyOS")
TOKEN = os.environ.get("ANYOS_TOKEN", "")
PORT = int(os.environ.get("ANYOS_AGENT_PORT", "7788"))
# QEMU user-mode networking gives the guest 10.0.2.15. The service only needs
# that NAT-facing address, not every interface the guest may add later.
BIND = os.environ.get("ANYOS_AGENT_BIND", "10.0.2.15")
VERSION = "3"
MAX_BODY = 256 * 1024 * 1024
TEMP_SUFFIXES = (".anyos-tmp", ".anyos-tmp.tmp")
# Heavy churn folders stay inside Linux where they are fast; they are skipped
# by the mirror in both directions so node_modules, git objects, build trees
# and virtual environments never dominate the sync loop.
IGNORED_DIRS = (
    ".git",
    "node_modules",
    "target",
    "__pycache__",
    ".venv",
    "venv",
    ".cache",
    ".pytest_cache",
)

os.makedirs(ROOT, exist_ok=True)


def safe_path(rel):
    """Resolve a relative path inside ~/AnyOS, refusing anything that escapes."""
    rel = (rel or "").lstrip("/")
    if "\x00" in rel or "\\" in rel:
        raise ValueError("path is not valid across operating systems")
    parts = [part for part in rel.replace(os.sep, "/").split("/") if part]
    if any(part.lower() in IGNORED_DIRS for part in parts):
        raise ValueError("path is inside an ignored folder")
    full = os.path.realpath(os.path.join(ROOT, rel))
    root = os.path.realpath(ROOT)
    if full != root and not full.startswith(root + os.sep):
        raise ValueError("path escapes the shared folder")
    return full


def manifest():
    entries = []
    for base, dirs, files in os.walk(ROOT, followlinks=False):
        # Scratch/cache folders are managed by the guest tools, not the share.
        dirs[:] = [d for d in dirs if d.lower() not in IGNORED_DIRS]
        for name in files:
            if name.endswith(TEMP_SUFFIXES):
                continue
            full = os.path.join(base, name)
            if os.path.islink(full):
                continue
            try:
                st = os.stat(full)
            except OSError:
                continue
            rel = os.path.relpath(full, ROOT).replace(os.sep, "/")
            entries.append({"p": rel, "mtime": st.st_mtime, "size": st.st_size})
    return entries


def health():
    du = shutil.disk_usage("/")
    mem = {}
    try:
        with open("/proc/meminfo", "r", encoding="utf-8") as fh:
            for line in fh:
                parts = line.split()
                if len(parts) >= 2 and parts[0].endswith(":"):
                    mem[parts[0][:-1]] = int(parts[1]) * 1024
    except OSError:
        pass
    load = os.getloadavg() if hasattr(os, "getloadavg") else (0.0, 0.0, 0.0)
    pretty = ""
    try:
        with open("/etc/os-release", "r", encoding="utf-8") as fh:
            for line in fh:
                if line.startswith("PRETTY_NAME="):
                    pretty = line.split("=", 1)[1].strip().strip('"')
    except OSError:
        pass
    return {
        "agent": VERSION,
        "hostname": socket.gethostname(),
        "os": pretty,
        "kernel": os.uname().release,
        "uptime": float(open("/proc/uptime", "r").read().split()[0])
        if os.path.exists("/proc/uptime")
        else 0,
        "load1": load[0],
        "cpus": os.cpu_count() or 1,
        "mem_total": mem.get("MemTotal", 0),
        "mem_avail": mem.get("MemAvailable", mem.get("MemFree", 0)),
        "disk_total": du.total,
        "disk_free": du.free,
        "now": time.time(),
    }


_PREV_CPU = {"at": 0.0, "busy": 0, "total": 0}


def _cpu_times():
    try:
        with open("/proc/stat", "r", encoding="utf-8") as fh:
            first = fh.readline().split()
        # user nice system idle iowait irq softirq steal ...
        values = [int(x) for x in first[1:]]
        idle = values[3] + (values[4] if len(values) > 4 else 0)
        total = sum(values)
        return total - idle, total
    except (OSError, ValueError, IndexError):
        return 0, 0


def _net_bytes():
    rx = tx = 0
    try:
        with open("/proc/net/dev", "r", encoding="utf-8") as fh:
            for line in fh:
                if ":" not in line:
                    continue
                name, data = line.split(":", 1)
                if name.strip() == "lo":
                    continue
                cols = data.split()
                if len(cols) >= 9:
                    rx += int(cols[0])
                    tx += int(cols[8])
    except (OSError, ValueError):
        pass
    return rx, tx


def metrics():
    """Live counters for the AnyOS performance view. Cheap: only /proc reads."""
    now = time.time()
    busy, total = _cpu_times()
    cpu_percent = 0.0
    prev = _PREV_CPU
    dt = total - prev["total"]
    db = busy - prev["busy"]
    if prev["total"] > 0 and total >= prev["total"] and 0 < now - prev["at"] < 120 and dt > 0:
        cpu_percent = max(0.0, min(100.0, db * 100.0 / dt))
    _PREV_CPU.update({"at": now, "busy": busy, "total": total})
    mem = {}
    try:
        with open("/proc/meminfo", "r", encoding="utf-8") as fh:
            for line in fh:
                parts = line.split()
                if len(parts) >= 2 and parts[0].endswith(":"):
                    mem[parts[0][:-1]] = int(parts[1]) * 1024
    except (OSError, ValueError):
        pass
    du = shutil.disk_usage("/")
    load = os.getloadavg() if hasattr(os, "getloadavg") else (0.0, 0.0, 0.0)
    uptime = 0.0
    try:
        with open("/proc/uptime", "r", encoding="utf-8") as fh:
            uptime = float(fh.read().split()[0])
    except (OSError, ValueError, IndexError):
        pass
    rx, tx = _net_bytes()
    return {
        "cpu_percent": round(cpu_percent, 1),
        "load1": load[0],
        "cpus": os.cpu_count() or 1,
        "mem_total": mem.get("MemTotal", 0),
        "mem_avail": mem.get("MemAvailable", mem.get("MemFree", 0)),
        "swap_total": mem.get("SwapTotal", 0),
        "swap_free": mem.get("SwapFree", 0),
        "disk_total": du.total,
        "disk_free": du.free,
        "net_rx_bytes": rx,
        "net_tx_bytes": tx,
        "uptime": uptime,
    }


_NOTICE_CACHE = {"at": 0.0, "data": {}}


def _count_failed_units():
    try:
        out = subprocess.run(
            ["systemctl", "--failed", "--no-legend", "--plain"],
            capture_output=True,
            text=True,
            timeout=5,
        ).stdout
        return sum(1 for line in out.splitlines() if line.strip())
    except Exception:
        return 0


def _count_updates():
    # Ubuntu keeps a plain-text summary; fall back to a simulation elsewhere.
    try:
        with open("/var/lib/update-notifier/updates-available", "r", encoding="utf-8") as fh:
            first = fh.readline()
        digits = "".join(ch if ch.isdigit() else " " for ch in first).split()
        if digits:
            return int(digits[0])
    except OSError:
        pass
    try:
        out = subprocess.run(
            ["apt-get", "-s", "-o", "Debug::NoLocking=1", "upgrade"],
            capture_output=True,
            text=True,
            timeout=15,
        ).stdout
        return sum(1 for line in out.splitlines() if line.startswith("Inst "))
    except Exception:
        return 0


def notices():
    """Things the person should probably know, cheaply and cached."""
    now = time.time()
    if now - _NOTICE_CACHE["at"] < 60 and _NOTICE_CACHE["data"]:
        return _NOTICE_CACHE["data"]
    data = {
        "reboot_required": os.path.exists("/var/run/reboot-required"),
        "updates": _count_updates(),
        "failed_units": _count_failed_units(),
    }
    _NOTICE_CACHE["at"] = now
    _NOTICE_CACHE["data"] = data
    return data


class Handler(BaseHTTPRequestHandler):
    server_version = "AnyOSAgent/" + VERSION
    protocol_version = "HTTP/1.1"
    # Idle or stalled connections are closed instead of pinning a thread for
    # ever. Loopback transfers of 256 MB still finish comfortably in 30 s gaps.
    timeout = 30

    def log_message(self, *_args):
        pass

    def _json(self, code, payload):
        body = json.dumps(payload).encode("utf-8")
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def _auth(self):
        header = self.headers.get("Authorization", "")
        expected = "Bearer " + TOKEN
        if not TOKEN or not hmac.compare_digest(header, expected):
            self._json(401, {"error": "unauthorized"})
            return False
        return True

    def _rel(self):
        query = urllib.parse.urlparse(self.path).query
        return urllib.parse.parse_qs(query).get("p", [""])[0]

    def do_GET(self):
        if not self._auth():
            return
        route = urllib.parse.urlparse(self.path).path
        if route == "/health":
            return self._json(200, health())
        if route == "/metrics":
            return self._json(200, metrics())
        if route == "/notices":
            return self._json(200, notices())
        if route == "/sync":
            return self._json(200, {"files": manifest()})
        if route == "/file":
            try:
                full = safe_path(self._rel())
            except ValueError as exc:
                return self._json(400, {"error": str(exc)})
            if not os.path.isfile(full):
                return self._json(404, {"error": "not found"})
            size = os.path.getsize(full)
            self.send_response(200)
            self.send_header("Content-Type", "application/octet-stream")
            self.send_header("Content-Length", str(size))
            self.end_headers()
            with open(full, "rb") as fh:
                shutil.copyfileobj(fh, self.wfile)
            return
        return self._json(404, {"error": "no such route"})

    def do_PUT(self):
        if not self._auth():
            return
        if urllib.parse.urlparse(self.path).path != "/file":
            return self._json(404, {"error": "no such route"})
        try:
            full = safe_path(self._rel())
        except ValueError as exc:
            return self._json(400, {"error": str(exc)})
        query = urllib.parse.parse_qs(urllib.parse.urlparse(self.path).query)
        mtime = query.get("m", [""])[0]
        if full == os.path.realpath(ROOT) or full.endswith(TEMP_SUFFIXES):
            return self._json(400, {"error": "invalid file name"})
        try:
            length = int(self.headers.get("Content-Length", "0"))
        except ValueError:
            return self._json(400, {"error": "invalid length"})
        if length < 0:
            return self._json(400, {"error": "invalid length"})
        if length > MAX_BODY:
            return self._json(413, {"error": "file too large"})
        os.makedirs(os.path.dirname(full), exist_ok=True)
        tmp = full + ".anyos-tmp"
        with open(tmp, "wb") as fh:
            remaining = length
            while remaining > 0:
                chunk = self.rfile.read(min(65536, remaining))
                if not chunk:
                    break
                fh.write(chunk)
                remaining -= len(chunk)
            fh.flush()
            os.fsync(fh.fileno())
        if remaining != 0:
            try:
                os.remove(tmp)
            except OSError:
                pass
            return self._json(400, {"error": "upload ended early"})
        os.replace(tmp, full)
        # Keep the host's timestamp so the two sides do not ping-pong forever.
        if mtime:
            try:
                stamp = float(mtime)
                os.utime(full, (stamp, stamp))
            except (ValueError, OSError):
                pass
        return self._json(200, {"ok": True, "size": length})

    def do_DELETE(self):
        if not self._auth():
            return
        if urllib.parse.urlparse(self.path).path != "/file":
            return self._json(404, {"error": "no such route"})
        try:
            full = safe_path(self._rel())
        except ValueError as exc:
            return self._json(400, {"error": str(exc)})
        try:
            os.remove(full)
        except FileNotFoundError:
            pass
        return self._json(200, {"ok": True})


def main():
    if not TOKEN:
        print("ANYOS_TOKEN is not set", file=sys.stderr)
        return 2
    server = ThreadingHTTPServer((BIND, PORT), Handler)
    server.daemon_threads = True
    print("anyos-agent listening on %s:%d" % (BIND, PORT), flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    return 0


if __name__ == "__main__":
    sys.exit(main())
