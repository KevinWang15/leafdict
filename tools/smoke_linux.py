"""Exercise two real desktop launches on X11. Run under xvfb-run in CI."""

import json
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

binary = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory() as directory:
    root = Path(directory)
    runtime = root / "runtime"
    runtime.mkdir(mode=0o700)
    env = dict(os.environ, XDG_DATA_HOME=str(root), XDG_RUNTIME_DIR=str(runtime))
    profile = root / "Leafdict" / "library.json"
    card = "en\tECDICT\tleaf"
    profile.parent.mkdir()
    profile.write_text(json.dumps({"saved": [card], "recent": []}), encoding="utf-8")
    primary = subprocess.Popen([binary, "--lookup", "dictionray"], env=env)

    def expect_recent(key):
        deadline = time.monotonic() + 30
        while time.monotonic() < deadline:
            if primary.poll() is not None:
                raise RuntimeError(f"Primary exited with {primary.returncode}")
            if profile.exists():
                recent = json.loads(profile.read_text(encoding="utf-8"))["recent"]
                if recent[:1] == [key]:
                    return
            time.sleep(0.1)
        raise TimeoutError(f"No lookup recorded for {key}")

    try:
        expect_recent("en\tECDICT\tdictionary")
        subprocess.run([binary, "--lookup", "茶"], env=env, check=True, timeout=10)
        expect_recent("茶 茶 [cha2")
        window = subprocess.check_output(
            ["xdotool", "search", "--all", "--onlyvisible", "--pid", str(primary.pid), "--name", "^Leafdict$"],
            env=env, text=True, timeout=10).splitlines()[0]
        subprocess.run(["xdotool", "windowfocus", "--sync", window, "key", "ctrl+k"],
                       env=env, check=True, timeout=10)
        subprocess.run(["xdotool", "type", "write"], env=env, check=True, timeout=10)
        subprocess.run(["xdotool", "key", "Return"], env=env, check=True, timeout=10)
        expect_recent("en\tECDICT\twrite")
        subprocess.run(["xdotool", "key", "ctrl+5", "ctrl+1", "ctrl+a"], env=env, check=True, timeout=10)
        subprocess.run(["xdotool", "type", "leaf"], env=env, check=True, timeout=10)
        subprocess.run(["xdotool", "key", "Return"], env=env, check=True, timeout=10)
        expect_recent("en\tECDICT\tleaf")
        subprocess.run(["xdotool", "key", "ctrl+k", "ctrl+c"], env=env, check=True, timeout=10)
        subprocess.run(["xdotool", "type", "dictionary"], env=env, check=True, timeout=10)
        subprocess.run(["xdotool", "key", "Return"], env=env, check=True, timeout=10)
        expect_recent("en\tECDICT\tdictionary")
        subprocess.run(["xdotool", "key", "ctrl+shift+l"], env=env, check=True, timeout=10)
        expect_recent("en\tECDICT\tleaf")
        subprocess.run(["xdotool", "key", "ctrl+k"], env=env, check=True, timeout=10)
        subprocess.run(["xdotool", "type", "dictionary"], env=env, check=True, timeout=10)
        subprocess.run(["xdotool", "key", "Return"], env=env, check=True, timeout=10)
        expect_recent("en\tECDICT\tdictionary")
        subprocess.run(["xdotool", "key", "ctrl+k", "ctrl+v", "Return"], env=env, check=True, timeout=10)
        expect_recent("en\tECDICT\tleaf")
        print("Normal paste and the clipboard shortcut both look up the copied term.")
        subprocess.run([binary, "--lookup", "tea"], env=env, check=True, timeout=10)
        expect_recent("en\tECDICT\ttea")
        subprocess.run(["xdotool", "key", "Down"], env=env, check=True, timeout=10)
        expect_recent("茶 茶 [cha2")
        subprocess.run(["xdotool", "key", "ctrl+2", "ctrl+1", "Return", "ctrl+3", "Return", "2"],
                       env=env, check=True, timeout=10)
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline:
            library = json.loads(profile.read_text(encoding="utf-8"))
            if library.get("marks", {}).get(card, {}).get("review", {}).get("step") == 1:
                break
            time.sleep(0.05)
        else:
            raise TimeoutError("Keyboard grading did not schedule the revealed flashcard")
        if library["recent"][0] != "茶 茶 [cha2":
            raise RuntimeError("Switching views lost the selected search result")
        print("Result selection survives a shelf visit; keyboard grading schedules the card.")
        print("Native launch, forwarded lookup, keyboard query replacement and source switching passed.")
        if "--caption" in sys.argv:
            def click_caption(offset):
                geometry = subprocess.check_output(
                    ["xdotool", "getwindowgeometry", "--shell", window], env=env, text=True)
                width = int(dict(line.split("=") for line in geometry.splitlines())["WIDTH"])
                subprocess.run(["xdotool", "mousemove", "--window", window, str(width - offset),
                                "22", "click", "1"], env=env, check=True)

            def expect_property(prop, text, present=True):
                deadline = time.monotonic() + 5
                while time.monotonic() < deadline:
                    value = subprocess.check_output(["xprop", "-id", window, prop], env=env, text=True)
                    if (text in value) == present:
                        return
                    time.sleep(0.05)
                raise TimeoutError(f"Unexpected {prop}: {value}")

            click_caption(54)
            expect_property("_NET_WM_STATE", "_NET_WM_STATE_MAXIMIZED_VERT")
            click_caption(54)
            expect_property("_NET_WM_STATE", "_NET_WM_STATE_MAXIMIZED_VERT", False)
            click_caption(90)
            expect_property("WM_STATE", "Iconic")
            subprocess.run(["xdotool", "windowmap", "--sync", window, "windowactivate", "--sync", window],
                           env=env, check=True, timeout=10)
            click_caption(18)
            if primary.wait(timeout=10) != 0:
                raise RuntimeError("Closing the window did not exit cleanly")
            print("Title-bar maximize, restore, minimize and close passed.")
    finally:
        primary.terminate()
        primary.wait(timeout=10)
