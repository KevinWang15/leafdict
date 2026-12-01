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
    primary = subprocess.Popen([binary, "--lookup", "dictionary"], env=env)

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
        print("Native window opened; second lookup reached the primary instance.")
    finally:
        primary.terminate()
        primary.wait(timeout=10)
