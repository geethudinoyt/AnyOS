#!/usr/bin/env python3
"""AnyOS guided desktop tour for Workbench.

A small, dismissible four-step tour that points out where things are on the
Xfce desktop: the Applications menu, Terminal, Files and Start Here. It is
pure Tkinter and fully offline. The checklist (`anyos-welcome --once`) starts
it once on the first login; the Desktop/Applications launcher opens it again
at any time with `anyos-tour`.

State lives in ~/.config/anyos/tour.json:
  started - the first-login autostart already ran (do not repeat every login)
  done    - the person finished or skipped the tour
"""

import json
import os
import sys
import tkinter as tk

HOME = os.path.expanduser("~")
STATE_DIR = os.path.join(HOME, ".config", "anyos")
STATE_FILE = os.path.join(STATE_DIR, "tour.json")
ONCE = "--once" in sys.argv
RESET = "--reset" in sys.argv

BG = "#111114"
CARD = "#1a1a1f"
BORDER = "#2c2c35"
TEXT = "#ececf1"
MUTED = "#9ca0ac"
ACCENT = "#79a6ff"
AMBER = "#fbbf24"

# Screen regions pointed out on a standard Xfce Workbench layout (1280x800):
# the panel menu at top-left, then the desktop Start Here icon below it.
STEPS = [
    {
        "title": "The Applications menu",
        "short": "Menu",
        "body": "Everything starts here. Click the AnyOS menu at the top-left of the screen to open applications, Settings and Log Out.",
        "target": (0, 0, 190, 36),
    },
    {
        "title": "Open the Terminal",
        "short": "Terminal",
        "body": "Open the menu at the top-left and choose Terminal. Try typing  ls  and pressing Enter to see your files, or use it for commands from the guides.",
        "target": (0, 0, 190, 36),
    },
    {
        "title": "Open your Files",
        "short": "Files",
        "body": "In the same top-left menu, choose File Manager. It opens your Home folder; the shared AnyOS folder is right beside it in the sidebar.",
        "target": (0, 0, 190, 36),
    },
    {
        "title": "Start Here and the checklist",
        "short": "Start Here",
        "body": "Start Here.txt and the AnyOS Checklist sit on the desktop. Double-click Start Here for the offline guide, or open the checklist for five small first steps.",
        "target": (8, 42, 108, 94),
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


class Highlight:
    """A hollow, click-through-looking frame drawn with four borderless windows.

    Tk on X11 cannot punch a transparent hole in a full-screen overlay, so the
    tour highlights the target with four thin always-on-top strips instead. It
    works with or without a compositor and never steals clicks from the panel.
    """

    def __init__(self, root):
        self.root = root
        self.strips = []
        self.visible = False
        for _ in range(4):
            strip = tk.Toplevel(root)
            strip.overrideredirect(True)
            strip.configure(bg=ACCENT)
            strip.attributes("-topmost", True)
            strip.withdraw()
            self.strips.append(strip)

    def show(self, rect):
        self.hide()
        x, y, w, h = rect
        sw = self.root.winfo_screenwidth()
        sh = self.root.winfo_screenheight()
        x = max(0, min(x, sw - 8))
        y = max(0, min(y, sh - 8))
        w = max(8, min(w, sw - x))
        h = max(8, min(h, sh - y))
        t = 4
        geo = [
            (x, y, w, t),              # top
            (x, y + h - t, w, t),      # bottom
            (x, y, t, h),              # left
            (x + w - t, y, t, h),      # right
        ]
        for strip, (sx, sy, swidth, sheight) in zip(self.strips, geo):
            strip.geometry(f"{swidth}x{sheight}+{sx}+{sy}")
            strip.deiconify()
            strip.lift()
        self.visible = True

    def hide(self):
        for strip in self.strips:
            strip.withdraw()
        self.visible = False

    def destroy(self):
        for strip in self.strips:
            try:
                strip.destroy()
            except Exception:
                pass
        self.strips = []


class TourApp:
    def __init__(self, root):
        self.root = root
        self.state = load_state()
        self.step = 0
        self.closed = False

        root.title("AnyOS - Desktop tour")
        root.configure(bg=BG)
        try:
            root.tk.call("tk", "scaling", 1.15)
        except Exception:
            pass
        width, height = 430, 360
        sw = root.winfo_screenwidth()
        x = max(12, sw - width - 22)
        y = 54
        root.geometry(f"{width}x{height}+{x}+{y}")
        root.resizable(False, False)
        try:
            root.attributes("-topmost", True)
        except Exception:
            pass

        self.highlight = Highlight(root)

        shell = tk.Frame(root, bg=BG, padx=20, pady=16)
        shell.pack(fill="both", expand=True)

        top = tk.Frame(shell, bg=BG)
        top.pack(fill="x")
        tk.Label(
            top, text="DESKTOP TOUR", bg=BG, fg=ACCENT,
            font=("DejaVu Sans", 9, "bold"),
        ).pack(side="left")
        self.counter = tk.Label(
            top, text="", bg=BG, fg=MUTED, font=("DejaVu Sans", 9),
        )
        self.counter.pack(side="right")

        self.title_label = tk.Label(
            shell, text="", bg=BG, fg=TEXT, font=("DejaVu Sans", 16, "bold"),
            anchor="w", justify="left", wraplength=385,
        )
        self.title_label.pack(fill="x", pady=(10, 6))

        self.body_label = tk.Label(
            shell, text="", bg=BG, fg=MUTED, font=("DejaVu Sans", 10),
            anchor="w", justify="left", wraplength=385,
        )
        self.body_label.pack(fill="x")

        self.dots = tk.Canvas(shell, height=18, bg=BG, highlightthickness=0, bd=0)
        self.dots.pack(fill="x", pady=(12, 0))

        self.hint = tk.Label(
            shell, text="Look for the highlighted area on your desktop.",
            bg=BG, fg=AMBER, font=("DejaVu Sans", 8), anchor="w",
        )
        self.hint.pack(fill="x", pady=(8, 0))

        foot = tk.Frame(shell, bg=BG)
        foot.pack(fill="x", side="bottom", pady=(8, 0))
        self.skip_btn = self._button(foot, "Skip tour", self.skip, secondary=True)
        self.skip_btn.pack(side="left")
        self.next_btn = self._button(foot, "Next", self.next, secondary=False)
        self.next_btn.pack(side="right")

        root.protocol("WM_DELETE_WINDOW", self.skip)
        root.bind("<Right>", lambda _e: self.next())
        root.bind("<Return>", lambda _e: self.next())
        root.bind("<Escape>", lambda _e: self.skip())
        self.render()

    def _button(self, parent, text, command, secondary=False):
        return tk.Button(
            parent, text=text, command=command,
            bg="#262630" if secondary else ACCENT,
            fg=TEXT if secondary else "#0b0d12",
            activebackground="#343440" if secondary else "#96b8ff",
            activeforeground=TEXT if secondary else "#0b0d12",
            relief="flat", padx=16, pady=7, cursor="hand2",
            highlightthickness=0,
            font=("DejaVu Sans", 9, "bold" if not secondary else "normal"),
        )

    def render(self):
        item = STEPS[self.step]
        self.counter.configure(text=f"{self.step + 1} of {len(STEPS)}")
        self.title_label.configure(text=item["title"])
        self.body_label.configure(text=item["body"])
        self.hint.configure(
            text=(
                "Look for the blue outline around the bottom-left desktop icon."
                if self.step == 3
                else "Look for the blue outline around the top-left Applications menu."
            )
        )
        self.next_btn.configure(text="Finish" if self.step == len(STEPS) - 1 else "Next")
        self.draw_dots()
        target = item["target"]
        if self.step == len(STEPS) - 1:
            # The Start Here icon sits below the three default icons above
            # it; follow the desktop height so it stays framed after auto-fit.
            sh = self.root.winfo_screenheight()
            target = (10, int(sh * 0.36), 108, 92)
        self.highlight.show(target)

    def draw_dots(self):
        self.dots.delete("all")
        x = 0
        for i in range(len(STEPS)):
            color = ACCENT if i == self.step else ("#4b5a78" if i < self.step else "#2c2c35")
            self.dots.create_oval(x, 5, x + 9, 14, fill=color, outline="")
            x += 17

    def next(self):
        if self.step >= len(STEPS) - 1:
            self.finish("done")
            return
        self.step += 1
        self.state["step"] = self.step
        save_state(self.state)
        self.render()

    def skip(self):
        self.finish("skipped")

    def finish(self, how):
        if self.closed:
            return
        self.closed = True
        self.state["done"] = True
        self.state["finished_as"] = how
        save_state(self.state)
        self.highlight.hide()
        self.highlight.destroy()
        self.root.destroy()


def main():
    try:
        root = tk.Tk()
    except Exception:
        # No display yet (started too early): leave --once state untouched so
        # the next login can show the tour.
        return 1
    state = load_state()
    if RESET:
        state = {}
        save_state(state)
    if ONCE:
        if state.get("started") or state.get("done"):
            root.destroy()
            return 0
        state["started"] = True
        state["step"] = 0
        save_state(state)
    try:
        TourApp(root)
    except Exception:
        root.destroy()
        return 1
    root.mainloop()
    return 0


if __name__ == "__main__":
    sys.exit(main())
