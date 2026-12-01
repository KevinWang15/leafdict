"""Package a built desktop executable, its offline notices and a sample glossary."""

import argparse
import platform
import plistlib
import sys
import tomllib
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile

root = Path(__file__).resolve().parents[1]
version = tomllib.loads((root / "Cargo.toml").read_text())["package"]["version"]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--target", choices=["linux", "windows", "macos"],
                    default={"linux": "linux", "darwin": "macos", "win32": "windows"}[sys.platform])
parser.add_argument("--binary", type=Path)
parser.add_argument("--arch", default=platform.machine().lower().replace("amd64", "x86_64"))
parser.add_argument("--output", type=Path, default=root / "target" / "packages")
parser.add_argument("--runtime", type=Path, action="append", default=[])
args = parser.parse_args()
executable = "leafdict.exe" if args.target == "windows" else "leafdict"
binary = args.binary or root / "target" / "release" / executable
bundle = "Leafdict.app/Contents/" if args.target == "macos" else "Leafdict/"
resources = bundle + ("Resources/" if args.target == "macos" else "")
args.output.mkdir(parents=True, exist_ok=True)
archive = args.output / f"Leafdict-{version}-{args.target}-{args.arch}.zip"
with ZipFile(archive, "w", ZIP_DEFLATED) as package:
    package.write(binary, bundle + ("MacOS/" if args.target == "macos" else "") + executable)
    for library in args.runtime:
        package.write(library, bundle + library.name)
    if args.target == "macos":
        info = dict(CFBundleName="Leafdict", CFBundleExecutable="leafdict",
                    CFBundleIdentifier="org.leafdict.desktop", CFBundlePackageType="APPL",
                    CFBundleShortVersionString=version, CFBundleVersion=version,
                    NSHighResolutionCapable=True, CFBundleIconFile="leafdict.icns")
        package.writestr(bundle + "Info.plist", plistlib.dumps(info))
        package.write(root / "assets/brand/leafdict.icns", resources + "leafdict.icns")
    elif args.target == "linux":
        package.write(root / "assets/brand/leafdict.svg", resources + "share/icons/hicolor/scalable/apps/org.leafdict.svg")
        package.write(root / "assets/brand/org.leafdict.desktop", resources + "share/applications/org.leafdict.desktop")
    package.write(root / "README.md", resources + "README.md")
    for file in (root / "docs").iterdir():
        if file.is_file():
            package.write(file, resources + "docs/" + file.name)
    for file in ["assets/icons/LICENSE", "data/ECDICT-LICENSE", "data/GPUI-LICENSE-APACHE",
                 "data/spelling/SCOWL-NOTICES", "data/spelling/SPELLBOOK-LICENSE"]:
        package.write(root / file, resources + file)
    with (root / "data/cedict.txt").open(encoding="utf-8") as dictionary:
        header = []
        for line in dictionary:
            if not line.startswith("#"):
                break
            header.append(line)
    package.writestr(resources + "data/CC-CEDICT-notice.txt", "".join(header))
print(archive)
