#!/usr/bin/env python3
"""Reproducible README demo recorder for Leafdict.

Runs the real release binary on a private Xvfb display with its own D-Bus
session, xfwm4 window manager and XDG desktop portal (for the native file
picker). Everything the app or the portal reads or writes lives under
demo/out/, so your own dictionaries, settings and files are never touched.
Input is driven with xdotool, the window is captured with Pillow, and
demo/compose.py turns each scene's frames into a GIF under docs/demo/.

Usage:
  ./demo/record.sh [scene ...]
"""

import json
import math
import os
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path

from PIL import Image, ImageGrab

ROOT = Path(__file__).resolve().parents[1]
WORK = ROOT / "demo" / "out"
OUT = ROOT / "docs" / "demo"
BINARY = ROOT / "target" / "release" / "leafdict"
SCREEN_W, SCREEN_H = 1600, 1050
WINDOW_W, WINDOW_H = 960, 670  # Leafdict's default window size


def ease(t: float) -> float:
    return 0.5 - math.cos(math.pi * t) / 2


class Session:
    """A private X display with D-Bus, xfwm4 and the GTK file-chooser portal."""

    def __init__(self):
        self.procs = []
        self.clipboard = None
        # The file picker shows this home, so it holds only the sample books.
        self.home = WORK / "home"
        self.runtime = WORK / "session-run"
        for path in (self.home, self.runtime):
            shutil.rmtree(path, ignore_errors=True)
        for sub in (".config/glib-2.0/settings", ".local/share", ".cache", "Dictionaries"):
            (self.home / sub).mkdir(parents=True, exist_ok=True)
        self.runtime.mkdir(mode=0o700)
        # Show the file chooser's location field (scenes size and place the dialog).
        (self.home / ".config/glib-2.0/settings/keyfile").write_text(
            "[org/gtk/settings/file-chooser]\n"
            "location-mode='filename-entry'\n"
            "sort-directories-first=true\n"
            "show-hidden=false\n"
            "sidebar-width=150\n",
            encoding="utf-8",
        )
        for name in ("Field Guide.mdx", "Field Guide.mdd", "Travel.tsv"):
            shutil.copy2(ROOT / "docs" / name, self.home / "Dictionaries" / name)
        self.env = {
            "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
            "LANG": "C.UTF-8",
            "HOME": str(self.home),
            "XDG_CONFIG_HOME": str(self.home / ".config"),
            "XDG_DATA_HOME": str(self.home / ".local/share"),
            "XDG_CACHE_HOME": str(self.home / ".cache"),
            "XDG_RUNTIME_DIR": str(self.runtime),
            "GSETTINGS_BACKEND": "keyfile",
            "NO_AT_BRIDGE": "1",
            "GTK_A11Y": "none",
        }

    def start(self):
        number = next(n for n in range(90, 200) if not Path(f"/tmp/.X{n}-lock").exists())
        self.env["DISPLAY"] = f":{number}"
        self.procs.append(subprocess.Popen(
            ["Xvfb", self.env["DISPLAY"], "-screen", "0", f"{SCREEN_W}x{SCREEN_H}x24", "-nolisten", "tcp"],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True,
        ))
        deadline = time.monotonic() + 15
        while self.run(["xprop", "-root", "_NET_SUPPORTED"], check=False) is None:
            if time.monotonic() > deadline:
                raise RuntimeError("Xvfb did not start")
            time.sleep(0.1)

        bus = subprocess.Popen(
            ["dbus-daemon", "--session", "--nofork", "--print-address=1"],
            env=self.env, cwd=self.home, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True,
            start_new_session=True,
        )
        self.procs.append(bus)
        self.env["DBUS_SESSION_BUS_ADDRESS"] = bus.stdout.readline().strip()

        self.run(["xsetroot", "-solid", "#7f8a7d"])
        self.procs.append(subprocess.Popen(
            ["xfwm4", "--compositor=on"], env=self.env,
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True,
        ))
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline:
            supported = self.run(["xprop", "-root", "_NET_SUPPORTED"], check=False) or ""
            if "_GTK_FRAME_EXTENTS" in supported:
                return
            time.sleep(0.1)
        raise RuntimeError("xfwm4 did not start")

    def run(self, args, check=True, env=None):
        """The command's output; None if it failed and check is off."""
        result = subprocess.run(args, env=env or self.env, capture_output=True, text=True, timeout=30)
        if result.returncode != 0:
            if check:
                raise RuntimeError(f"{args[0]} failed: {result.stderr.strip()}")
            return None
        return result.stdout

    def xdo(self, *args):
        return self.run(["xdotool", *map(str, args)])

    def set_clipboard(self, text):
        """Own the clipboard with xclip until the next call or stop()."""
        self.clear_clipboard()
        self.clipboard = subprocess.Popen(
            ["xclip", "-selection", "clipboard", "-quiet"], env=self.env, stdin=subprocess.PIPE,
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
        self.clipboard.stdin.write(text.encode("utf-8"))
        self.clipboard.stdin.close()
        time.sleep(0.2)

    def clear_clipboard(self):
        if self.clipboard and self.clipboard.poll() is None:
            self.clipboard.terminate()
            self.clipboard.wait(timeout=5)
        self.clipboard = None

    def windows(self, name):
        out = self.run(["xdotool", "search", "--onlyvisible", "--name", name], check=False)
        return (out or "").split()

    def stop(self):
        self.clear_clipboard()
        # Activated portal services live in the bus's process group.
        for proc in reversed(self.procs):
            try:
                os.killpg(proc.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
        for proc in self.procs:
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                os.killpg(proc.pid, signal.SIGKILL)


class App:
    """One Leafdict instance with its own data folder."""

    def __init__(self, session: Session, name: str, library: dict | None = None):
        self.session = session
        self.profile = WORK / "profiles" / name
        shutil.rmtree(self.profile, ignore_errors=True)
        (self.profile / "data" / "Leafdict").mkdir(parents=True)
        (self.profile / "config").mkdir()
        (self.profile / "run").mkdir(mode=0o700)
        if library is not None:
            (self.profile / "data" / "Leafdict" / "library.json").write_text(
                json.dumps(library, ensure_ascii=False), encoding="utf-8")
        self.env = dict(
            session.env,
            XDG_DATA_HOME=str(self.profile / "data"),
            XDG_CONFIG_HOME=str(self.profile / "config"),
            XDG_RUNTIME_DIR=str(self.profile / "run"),
        )
        self.proc = None
        self.window = None
        self.origin = (0, 0)

    def launch(self, *args):
        self.proc = subprocess.Popen(
            [str(BINARY), *args], env=self.env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            start_new_session=True,
        )
        deadline = time.monotonic() + 30
        while time.monotonic() < deadline and not self.window:
            if self.proc.poll() is not None:
                raise RuntimeError(f"Leafdict exited with {self.proc.returncode}")
            found = self.session.run(
                ["xdotool", "search", "--onlyvisible", "--pid", str(self.proc.pid), "--name", "^Leafdict$"],
                check=False)
            self.window = found.split()[0] if found else None
            time.sleep(0.1)
        if not self.window:
            raise RuntimeError("Leafdict window did not appear")
        x, y = (SCREEN_W - WINDOW_W) // 2, (SCREEN_H - WINDOW_H) // 2
        self.session.xdo("windowsize", self.window, WINDOW_W, WINDOW_H)
        self.session.xdo("windowmove", "--sync", self.window, x, y)
        self.session.xdo("windowactivate", "--sync", self.window)
        self.origin = (x, y)
        time.sleep(1.2)

    def forward(self, *args):
        """A second launch, as another app or a desktop shortcut would run it."""
        subprocess.run([str(BINARY), *args], env=self.env, check=True, timeout=15,
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

    def capture(self) -> Image.Image:
        x, y = self.origin
        return ImageGrab.grab(bbox=(x, y, x + WINDOW_W, y + WINDOW_H), xdisplay=self.session.env["DISPLAY"])

    def close(self):
        if self.proc and self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.proc.kill()


class Recorder:
    """Captures frames with a composited cursor, click ripples and captions."""

    def __init__(self, app: App, name: str, settle_ms: int = 45):
        self.app = app
        self.session = app.session
        self.name = name
        self.dir = WORK / "frames" / name
        shutil.rmtree(self.dir, ignore_errors=True)
        self.dir.mkdir(parents=True)
        self.frames = []
        self.pos = (WINDOW_W * 0.72, WINDOW_H * 0.68)
        self.show_cursor = False
        self.current_caption = None
        self.settle = settle_ms / 1000

    def caption(self, text):
        self.current_caption = text

    def frame(self, ms, ripple=None):
        time.sleep(self.settle)
        path = self.dir / f"{len(self.frames):04d}.png"
        self.app.capture().save(path)
        self.frames.append({
            "path": str(path), "ms": int(ms), "showCursor": self.show_cursor,
            "cursor": [self.pos[0], self.pos[1]], "ripple": ripple, "caption": self.current_caption,
        })

    def pause(self, ms):
        self.frame(ms)

    def wait(self, seconds):
        time.sleep(seconds)

    def _move(self, pt):
        self.pos = (pt[0], pt[1])
        ox, oy = self.app.origin
        self.session.xdo("mousemove", "--sync", round(ox + pt[0]), round(oy + pt[1]))

    def goto(self, pt, ms=420):
        self.show_cursor = True
        sx, sy = self.pos
        steps = max(3, round(ms / 50))
        for i in range(1, steps + 1):
            t = ease(i / steps)
            self._move((sx + (pt[0] - sx) * t, sy + (pt[1] - sy) * t))
            self.frame(ms / steps)

    def click(self, pt=None, move_ms=360, after_ms=240, button=1):
        self.show_cursor = True
        if pt:
            self.goto(pt, move_ms)
        self.session.xdo("mousedown", button)
        self.frame(90, ripple="right" if button == 3 else "left")
        self.session.xdo("mouseup", button)
        time.sleep(0.08)
        self.frame(after_ms)

    def key(self, *keys, after_ms=280):
        """Keys go to the focused window (the app, or its file picker)."""
        self.session.xdo("key", "--delay", 40, *keys)
        time.sleep(0.08)
        self.frame(after_ms)

    def type_text(self, text, per_char_ms=85):
        for ch in text:
            self.session.xdo("type", "--delay", 0, "--", ch)
            self.frame(per_char_ms)

    def paste(self, text, after_ms=300):
        """Paste text into the focused field, the way characters usually arrive."""
        self.session.set_clipboard(text)
        self.key("ctrl+v", after_ms=after_ms)

    def hide_cursor(self):
        self.show_cursor = False

    def save(self, width=900):
        manifest = self.dir / "manifest.json"
        manifest.write_text(json.dumps({
            "name": self.name, "outputGif": str(OUT / f"{self.name}.gif"), "width": width,
            "frames": self.frames,
        }, indent=2), encoding="utf-8")
        subprocess.run([sys.executable, str(ROOT / "demo" / "compose.py"), str(manifest)], check=True)

    def still(self, output: Path):
        """A full-size screenshot of the window as it is now, on the demo backdrop."""
        path = self.dir / "still.png"
        self.app.capture().save(path)
        subprocess.run([sys.executable, str(ROOT / "demo" / "compose.py"), "--still", str(path), str(output)],
                       check=True)


def main():
    import scenes

    requested = sys.argv[1:]
    names = requested or list(scenes.ALL)
    unknown = [name for name in names if name not in scenes.ALL]
    if unknown:
        raise SystemExit(f"Unknown scene(s) {', '.join(unknown)}. Available: {', '.join(scenes.ALL)}")
    if not BINARY.exists():
        raise SystemExit(f"Build Leafdict first: {BINARY} is missing")
    WORK.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    session = Session()
    # Stop the display, bus and app on Ctrl+C or a kill, not just on errors.
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    try:
        session.start()
        for name in names:
            print(f"\n▶ Recording scene: {name}", flush=True)
            scenes.ALL[name](session=session, App=App, Recorder=Recorder, root=ROOT)
    finally:
        session.stop()
    print(f"\n✓ Recorded {len(names)} scene{'s' if len(names) != 1 else ''} into docs/")


if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    main()
