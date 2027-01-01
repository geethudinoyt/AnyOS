#!/usr/bin/env python3
"""AnyOS guided first-steps checklist for Workbench.

Runs on the Linux desktop (Tkinter, fully offline). Progress is saved in
~/.config/anyos/checklist.json, so closing the window or rebooting keeps ticks.
Pass --once for first-login autostart: it shows the checklist only once ever;
the Desktop / Applications launcher runs without --once and always opens it.
"""

import json
import os
import subprocess
import sys
import tkinter as tk
from tkinter import messagebox

HOME = os.path.expanduser("~")
STATE_DIR = os.path.join(HOME, ".config", "anyos")
STATE_FILE = os.path.join(STATE_DIR, "checklist.json")
TOUR_STATE_FILE = os.path.join(STATE_DIR, "tour.json")
SHARE = os.path.join(HOME, "AnyOS")
RESTORE_MARKER = os.path.join(SHARE, ".anyos-onboarding", "restore-point")
ONCE = "--once" in sys.argv

BG = "#111114"
CARD = "#1a1a1f"
CARD_DONE = "#162019"
BORDER = "#2c2c35"
TEXT = "#ececf1"
MUTED = "#9c9ca8"
ACCENT = "#79a6ff"
GREEN = "#4ade80"
AMBER = "#fbbf24"

ITEMS = [
    {
        "id": "browser",
        "title": "Open the web browser",
        "body": "Firefox ESR is installed for web pages, email attachments and research.",
    },
    {
        "id": "terminal",
        "title": "Open the terminal",
        "body": "Click Open, then type  ls  and press Enter to see your files.",
    },
    {
        "id": "files",
        "title": "Open your files",
        "body": "See your Home folder, Desktop, Documents and the shared AnyOS folder.",
    },
    {
        "id": "share",
        "title": "Share a file with Windows",
        "body": "Anything saved in ~/AnyOS appears in your Windows AnyOS folder automatically.",
    },
    {
        "id": "restore",
        "title": "Save a restore point",
        "body": "In AnyOS, click Backups on this machine's card and save a restore point. This ticks itself when done.",
    },
]


def load_state():
    try:
        with open(STATE_FILE, "r", encoding="utf-8") as fh:
            data = json.load(fh)
            if isinstance(data, dict):
                return data
    except Exception:
        pass
    return {}


def save_state(state):
    try:
        os.makedirs(STATE_DIR, exist_ok=True)
        tmp = STATE_FILE + ".tmp"
        with open(tmp, "w", encoding="utf-8") as fh:
            json.dump(state, fh, indent=2)
        os.replace(tmp, STATE_FILE)
    except Exception:
        pass


def share_has_file():
    try:
        for name in os.listdir(SHARE):
            if name.startswith("."):
                continue
            return True
    except OSError:
        return False
    return False


def run_command(candidates):
    for cmd in candidates:
        if not cmd:
            continue
        try:
            subprocess.Popen(
                cmd,
                cwd=HOME,
                stdin=subprocess.DEVNULL,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                start_new_session=True,
            )
            return True
        except OSError:
            continue
    return False


class ChecklistApp:
    def __init__(self, root):
        self.root = root
        self.state = load_state()
        self.completed = self.state.setdefault("completed", {})
        self.rows = {}

        root.title("AnyOS - Your first steps in Linux")
        # Sit just right of the desktop icon column so the guided tour can
        # still point at the Applications menu and Start Here beside us.
        sw = root.winfo_screenwidth()
        sh = root.winfo_screenheight()
        wx = 120 if sw >= 1180 else 20
        wy = 56 if sh >= 760 else 10
        root.geometry(f"680x660+{wx}+{wy}")
        root.minsize(620, 600)
        root.configure(bg=BG)
        try:
            root.tk.call("tk", "scaling", 1.15)
        except Exception:
            pass

        shell = tk.Frame(root, bg=BG, padx=24, pady=20)
        shell.pack(fill="both", expand=True)

        head = tk.Frame(shell, bg=BG)
        head.pack(fill="x")
        tk.Label(
            head, text="ANYOS WORKBENCH", bg=BG, fg=ACCENT,
            font=("DejaVu Sans", 9, "bold"),
        ).pack(anchor="w")
        self.title_label = tk.Label(
            head, text="Your first steps in Linux", bg=BG, fg=TEXT,
            font=("DejaVu Sans", 20, "bold"),
        )
        self.title_label.pack(anchor="w", pady=(4, 2))
        self.sub_label = tk.Label(
            head,
            text="Five small tasks to get comfortable. Progress is saved on this machine.",
            bg=BG, fg=MUTED, font=("DejaVu Sans", 10), justify="left", wraplength=620,
        )
        self.sub_label.pack(anchor="w")

        progress_row = tk.Frame(shell, bg=BG)
        progress_row.pack(fill="x", pady=(14, 12))
        self.progress_label = tk.Label(
            progress_row, text="", bg=BG, fg=MUTED, font=("DejaVu Sans", 9),
        )
        self.progress_label.pack(side="right")
        self.bar = tk.Canvas(
            progress_row, height=6, bg="#24242c", highlightthickness=0, bd=0,
        )
        self.bar.pack(side="left", fill="x", expand=True, padx=(0, 12))
        self.bar.bind("<Configure>", lambda _e: self.draw_bar())

        self.list_frame = tk.Frame(shell, bg=BG)
        self.list_frame.pack(fill="both", expand=True)

        self.hint = tk.Label(shell, text="", bg=BG, fg=AMBER, font=("DejaVu Sans", 9), anchor="w")
        self.hint.pack(fill="x", pady=(6, 0))

        foot = tk.Frame(shell, bg=BG)
        foot.pack(fill="x", pady=(10, 0))
        tk.Button(
            foot, text="Take the desktop tour", command=self.open_tour,
            bg="#262630", fg=TEXT, activebackground="#343440", activeforeground=TEXT,
            relief="flat", padx=12, pady=5, cursor="hand2", highlightthickness=0,
            font=("DejaVu Sans", 8),
        ).pack(side="left")
        tk.Button(
            foot, text="Close", command=self.close, bg="#2a2a33", fg=TEXT,
            activebackground="#3a3a46", activeforeground=TEXT, relief="flat",
            padx=18, pady=6, cursor="hand2", highlightthickness=0,
        ).pack(side="right")

        self.auto_check(initial=True)
        self.refresh()
        root.protocol("WM_DELETE_WINDOW", self.close)
        root.after(1500, self.auto_check_loop)
        if ONCE:
            # First Xfce login: follow the checklist with the dismissible
            # four-step desktop tour (item #12). The tour keeps its own state
            # in tour.json, so it never repeats after it has been finished or
            # skipped.
            root.after(650, self.maybe_start_tour)

    def maybe_start_tour(self):
        try:
            with open(TOUR_STATE_FILE, "r", encoding="utf-8") as fh:
                tour = json.load(fh)
            if tour.get("started") or tour.get("done"):
                return
        except Exception:
            pass
        self.launch_tour(once=True)

    def open_tour(self):
        self.launch_tour(once=False)

    def launch_tour(self, once=False):
        binary = "/usr/local/bin/anyos-tour"
        if not os.path.exists(binary):
            return
        args = [binary, "--once"] if once else [binary, "--reset"]
        try:
            subprocess.Popen(
                args,
                cwd=HOME,
                stdin=subprocess.DEVNULL,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                start_new_session=True,
            )
        except OSError:
            pass

    def draw_bar(self):
        total = len(ITEMS)
        done = sum(1 for item in ITEMS if self.completed.get(item["id"]))
        w = max(self.bar.winfo_width(), 1)
        self.bar.delete("all")
        self.bar.create_rectangle(0, 0, w, 6, fill="#24242c", outline="")
        if total:
            self.bar.create_rectangle(0, 0, int(w * done / total), 6, fill=ACCENT, outline="")
        self.progress_label.configure(text=f"{done} of {total} done")

    def auto_check(self, initial=False):
        changed = False
        for item_id, check in (
            ("share", share_has_file),
            ("restore", lambda: os.path.exists(RESTORE_MARKER)),
        ):
            if not self.completed.get(item_id) and check():
                self.completed[item_id] = True
                changed = True
        if changed:
            save_state(self.state)
        elif initial:
            pass
        return changed

    def auto_check_loop(self):
        if self.auto_check():
            self.refresh()
        self.root.after(1500, self.auto_check_loop)

    def mark(self, item_id, value=True):
        if value:
            self.completed[item_id] = True
        else:
            self.completed.pop(item_id, None)
        save_state(self.state)
        self.refresh()

    def open_item(self, item_id):
        if item_id == "browser":
            ok = run_command([["firefox-esr"], ["firefox"]])
            if ok:
                self.mark("browser")
            else:
                messagebox.showinfo(
                    "AnyOS", "No web browser command was found in this machine.", parent=self.root,
                )
        elif item_id == "terminal":
            if run_command([["xfce4-terminal"], ["x-terminal-emulator"], ["gnome-terminal"]]):
                self.mark("terminal")
            else:
                messagebox.showinfo(
                    "AnyOS", "No terminal application was found in this machine.", parent=self.root,
                )
        elif item_id == "files":
            if run_command([["thunar", HOME], ["xdg-open", HOME]]):
                self.mark("files")
            else:
                messagebox.showinfo(
                    "AnyOS", "No file manager was found in this machine.", parent=self.root,
                )
        elif item_id == "share":
            self.create_share_sample()

    def open_share_folder(self):
        try:
            os.makedirs(SHARE, exist_ok=True)
        except OSError:
            pass
        run_command([["thunar", SHARE], ["xdg-open", SHARE]])

    def create_share_sample(self):
        try:
            os.makedirs(SHARE, exist_ok=True)
            path = os.path.join(SHARE, "hello-from-linux.txt")
            if not os.path.exists(path):
                with open(path, "w", encoding="utf-8") as fh:
                    fh.write(
                        "Hello from Linux!\n\n"
                        "This file was created inside Linux in ~/AnyOS.\n"
                        "It should appear in the Windows AnyOS folder within a few seconds.\n"
                    )
            self.completed["share"] = True
            save_state(self.state)
            self.refresh()
        except OSError as exc:
            messagebox.showerror("AnyOS", f"Could not create the sample file: {exc}", parent=self.root)

    def refresh(self):
        for child in self.list_frame.winfo_children():
            child.destroy()
        self.rows = {}
        total = len(ITEMS)
        done = sum(1 for item in ITEMS if self.completed.get(item["id"]))
        all_done = done == total
        self.title_label.configure(text="All set - you know your way around!" if all_done else "Your first steps in Linux")
        self.sub_label.configure(
            text=(
                "You opened the browser, terminal and files, shared a file and saved a restore point. "
                "You can close this window now."
                if all_done else
                "Five small tasks to get comfortable. Progress is saved on this machine."
            )
        )
        self.hint.configure(text="")
        self.draw_bar()

        for item in ITEMS:
            item_id = item["id"]
            is_done = bool(self.completed.get(item_id))
            card = tk.Frame(
                self.list_frame, bg=CARD_DONE if is_done else CARD,
                highlightbackground=BORDER, highlightthickness=1, padx=14, pady=11,
            )
            card.pack(fill="x", pady=5)
            left = tk.Frame(card, bg=CARD_DONE if is_done else CARD)
            left.pack(side="left", fill="both", expand=True)
            marker = tk.Label(
                left, text="\u2713" if is_done else "\u25cb",
                bg=CARD_DONE if is_done else CARD,
                fg=GREEN if is_done else MUTED,
                font=("DejaVu Sans", 14, "bold"), width=2, anchor="n",
            )
            marker.grid(row=0, column=0, rowspan=2, sticky="n", padx=(0, 8))
            tk.Label(
                left, text=item["title"],
                bg=CARD_DONE if is_done else CARD,
                fg=GREEN if is_done else TEXT,
                font=("DejaVu Sans", 11, "bold"), anchor="w",
            ).grid(row=0, column=1, sticky="w")
            tk.Label(
                left, text=item["body"],
                bg=CARD_DONE if is_done else CARD,
                fg=MUTED, font=("DejaVu Sans", 9), anchor="w",
                justify="left", wraplength=370,
            ).grid(row=1, column=1, sticky="w", pady=(2, 0))

            actions = tk.Frame(card, bg=CARD_DONE if is_done else CARD)
            actions.pack(side="right", padx=(8, 0))
            if item_id == "browser":
                self._action_button(actions, "Open Firefox", lambda: self.open_item("browser"))
            elif item_id == "terminal":
                self._action_button(actions, "Open Terminal", lambda: self.open_item("terminal"))
            elif item_id == "files":
                self._action_button(actions, "Open Files", lambda: self.open_item("files"))
            elif item_id == "share":
                self._action_button(actions, "Open folder", self.open_share_folder, secondary=True)
                if not is_done:
                    self._action_button(actions, "Create sample file", self.create_share_sample)
            elif item_id == "restore":
                self._action_button(
                    actions, "Check again",
                    lambda: (self.auto_check(), self.refresh()),
                    secondary=is_done,
                )
            self.rows[item_id] = card

    def _action_button(self, parent, text, command, secondary=False):
        tk.Button(
            parent, text=text, command=command,
            bg="#262630" if secondary else ACCENT,
            fg=TEXT if secondary else "#0b0d12",
            activebackground="#343440" if secondary else "#96b8ff",
            activeforeground=TEXT if secondary else "#0b0d12",
            relief="flat", padx=12, pady=5, cursor="hand2",
            highlightthickness=0, font=("DejaVu Sans", 9, "bold" if not secondary else "normal"),
        ).pack(side="right", padx=(6, 0))

    def close(self):
        self.state["closed"] = True
        save_state(self.state)
        self.root.destroy()


def main():
    try:
        root = tk.Tk()
    except Exception:
        # No display yet (for example launched too early): do not mark --once
        # as started so the next login can still show it.
        return 1
    if ONCE:
        state = load_state()
        if state.get("started"):
            root.destroy()
            return 0
        state["started"] = True
        save_state(state)
    ChecklistApp(root)
    root.mainloop()
    return 0


if __name__ == "__main__":
    sys.exit(main())
