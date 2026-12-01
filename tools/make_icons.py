"""Rebuild the checked-in platform icons (requires rsvg-convert and Pillow)."""

from io import BytesIO
from pathlib import Path
import subprocess

from PIL import Image

brand = Path(__file__).resolve().parents[1] / "assets" / "brand"
subprocess.run(["rsvg-convert", "-w", "36", "-h", "36", "-o", brand / "menu-book.png",
                brand.parent / "icons" / "book-open.svg"], check=True)
art = subprocess.check_output(["rsvg-convert", "-w", "1024", "-h", "1024", brand / "leafdict.svg"])
with Image.open(BytesIO(art)) as master:
    master.resize((256, 256), Image.Resampling.LANCZOS).save(brand / "leafdict.png")
    master.resize((64, 64), Image.Resampling.LANCZOS).save(brand / "toolbar.png")
    master.save(brand / "leafdict.icns")
    master.save(brand / "leafdict.ico", sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)])
