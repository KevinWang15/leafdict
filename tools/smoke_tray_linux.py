"""Run on an isolated X display and session bus. Never changes the user's login settings."""

import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

WATCHER = "org.kde.StatusNotifierWatcher"


class Watcher(dbus.service.Object):
    @dbus.service.method(WATCHER, in_signature="s", out_signature="")
    def RegisterStatusNotifierItem(self, name):
        Path(sys.argv[2]).write_text(str(name))


def wait(get, message):
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline:
        result = get()
        if result:
            return result
        time.sleep(0.1)
    raise RuntimeError(message)


if sys.argv[1] == "--watcher":
    DBusGMainLoop(set_as_default=True)
    watcher = Watcher(dbus.service.BusName(WATCHER, dbus.SessionBus()), "/StatusNotifierWatcher")
    GLib.MainLoop().run()
    sys.exit()

binary = Path(sys.argv[1]).resolve()
bus = dbus.SessionBus()
assert not bus.name_has_owner(WATCHER), "Use dbus-run-session on an isolated X display"
with tempfile.TemporaryDirectory() as directory:
    root = Path(directory)
    runtime = root / "runtime"
    runtime.mkdir(mode=0o700)
    env = dict(os.environ, XDG_RUNTIME_DIR=str(runtime), XDG_CONFIG_HOME=str(root), XDG_DATA_HOME=str(root))
    registration = root / "registered"
    entry = root / "autostart" / "Leafdict.desktop"
    host = subprocess.Popen([sys.executable, __file__, "--watcher", registration], env=env)
    app = None
    try:
        wait(lambda: bus.name_has_owner(WATCHER), "No test tray host")
        app = subprocess.Popen([binary, "--background"], env=env)
        wait(registration.exists, "No tray registered")
        name = registration.read_text()
        menu = dbus.Interface(bus.get_object(name, "/MenuBar"), "com.canonical.dbusmenu")

        def items():
            _, (_, _, rows) = menu.GetLayout(0, 1, [])
            return {str(props["label"]): (index, props) for index, props, _ in rows if "label" in props}

        def click(label):
            menu.Event(items()[label][0], "clicked", dbus.Int32(0), dbus.UInt32(0))

        def windows():
            return subprocess.run(["xdotool", "search", "--onlyvisible", "--pid", str(app.pid),
                                  "--name", "^Leafdict$"], capture_output=True, text=True).stdout.splitlines()

        def xdo(*args):
            subprocess.run(["xdotool", *args], check=True, timeout=10)

        assert not windows() and not entry.exists()
        assert items()["Launch at login"][1].get("toggle-state", 0) == 0
        click("Launch at login")
        wait(entry.exists, "Login entry not written")
        assert str(binary) in entry.read_text() and "--background" in entry.read_text()
        wait(lambda: items()["Launch at login"][1]["toggle-state"] == 1, "Menu not checked")
        subprocess.run([binary, "--background"], check=True, env=env, timeout=10)
        assert not windows()
        click("Open Leafdict")
        window = wait(windows, "Open failed")[0]
        xdo("windowfocus", "--sync", window, "key", "ctrl+comma")
        time.sleep(0.4)
        if len(sys.argv) > 2:
            from PIL import ImageGrab
            geom = subprocess.check_output(["xdotool", "getwindowgeometry", "--shell", window], text=True)
            bounds = dict(line.split("=") for line in geom.splitlines())
            left, top, width, height = (int(bounds[key]) for key in ("X", "Y", "WIDTH", "HEIGHT"))
            ImageGrab.grab(bbox=(left, top, left + width, top + height)).save(sys.argv[2])
        xdo("key", "space")
        wait(lambda: not entry.exists(), "Settings did not disable login")
        wait(lambda: items()["Launch at login"][1].get("toggle-state", 0) == 0, "Menu stayed checked")
        geom = subprocess.check_output(["xdotool", "getwindowgeometry", "--shell", window], text=True)
        width = int(dict(line.split("=") for line in geom.splitlines())["WIDTH"])
        xdo("mousemove", "--window", window, str(width - 18), "22", "click", "1")
        wait(lambda: not windows(), "Window did not close")
        assert app.poll() is None
        subprocess.run([binary, "--lookup", "tea"], env=env, check=True, timeout=10)
        assert len(wait(windows, "Forwarded lookup did not reopen dictionary")) == 1
        click("Quit Leafdict")
        assert app.wait(timeout=10) == 0
        print("Quiet launch, tray menu, login registration, Settings, close, reopen and quit passed.")
    finally:
        if app and app.poll() is None:
            app.terminate()
            app.wait(timeout=10)
        host.terminate()
        host.wait(timeout=10)
