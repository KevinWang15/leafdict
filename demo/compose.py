#!/usr/bin/env python3
"""Composites recorded Leafdict window frames onto a soft desktop backdrop with
rounded corners, a drop shadow, a smooth cursor sprite, click ripples and a
caption pill, drops repeated frames and encodes the GIF with ffmpeg.

Usage:
  compose.py <manifest.json>             one GIF from a recorded scene
  compose.py --still <frame.png> <out>   one full-size PNG screenshot
"""

import hashlib
import json
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

FONT_BOLD = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"
PAD_X, PAD_TOP, PAD_BOTTOM, RADIUS = 34, 28, 74, 12
STILL_PAD = 56


def _font(path: str, size: int):
    try:
        return ImageFont.truetype(path, size)
    except OSError:
        return ImageFont.load_default()


def make_backdrop(w: int, h: int) -> Image.Image:
    """A muted sage-and-parchment gradient with soft glows, matching Leafdict's theme."""
    img = Image.new("RGB", (w, h))
    d = ImageDraw.Draw(img)
    for y in range(h):
        t = y / max(1, h - 1)
        d.line([(0, y), (w, y)], fill=(int(62 + 18 * t), int(84 + 10 * t), int(70 + 6 * t)))
    glow = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    gd.ellipse((-int(w * 0.1), -int(h * 0.25), int(w * 0.6), int(h * 0.55)), fill=(176, 196, 150, 90))
    gd.ellipse((int(w * 0.5), int(h * 0.35), int(w * 1.15), int(h * 1.2)), fill=(214, 186, 132, 70))
    gd.ellipse((int(w * 0.05), int(h * 0.55), int(w * 0.5), int(h * 1.2)), fill=(96, 132, 110, 80))
    glow = glow.filter(ImageFilter.GaussianBlur(radius=max(60, w // 14)))
    return Image.alpha_composite(img.convert("RGBA"), glow)


def make_template(canvas_w, canvas_h, win_x, win_y, win_w, win_h, radius):
    """The backdrop with the window's shadow and outline, and a rounded mask for
    the window so each frame pastes in one step. Leafdict draws its own title
    bar and window controls, so no chrome is added."""
    base = make_backdrop(canvas_w, canvas_h)
    shadow = Image.new("RGBA", (canvas_w, canvas_h), (0, 0, 0, 0))
    ImageDraw.Draw(shadow).rounded_rectangle(
        (win_x, win_y + 10, win_x + win_w, win_y + win_h + 10), radius=radius, fill=(20, 28, 22, 150))
    base = Image.alpha_composite(base, shadow.filter(ImageFilter.GaussianBlur(radius=22)))
    outline = Image.new("RGBA", (canvas_w, canvas_h), (0, 0, 0, 0))
    ImageDraw.Draw(outline).rounded_rectangle(
        (win_x - 1, win_y - 1, win_x + win_w, win_y + win_h), radius=radius + 1, outline=(0, 0, 0, 60), width=1)
    base = Image.alpha_composite(base, outline)
    mask = Image.new("L", (win_w, win_h), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, win_w - 1, win_h - 1), radius=radius, fill=255)
    return base.convert("RGB"), mask


def cursor_sprite(scale: float = 1.25):
    pts = [(0, 0), (0, 17), (4, 13), (7, 20), (9.5, 19), (6.5, 12), (12, 12)]
    img = Image.new("RGBA", (int(18 * scale), int(26 * scale)), (0, 0, 0, 0))
    poly = [(2 * scale + x * scale, 2 * scale + y * scale) for x, y in pts]
    shadow = Image.new("RGBA", img.size, (0, 0, 0, 0))
    ImageDraw.Draw(shadow).polygon([(x + 1.5, y + 2) for x, y in poly], fill=(0, 0, 0, 120))
    img = Image.alpha_composite(img, shadow.filter(ImageFilter.GaussianBlur(radius=1.5)))
    ImageDraw.Draw(img).polygon(poly, fill=(24, 28, 24, 255), outline=(255, 255, 255, 255),
                                width=max(1, round(1.5 * scale)))
    return img, (int(2 * scale), int(2 * scale))


def draw_click_ripple(img: Image.Image, x: float, y: float, kind: str = "left"):
    overlay = Image.new("RGBA", img.size, (0, 0, 0, 0))
    od = ImageDraw.Draw(overlay)
    color = (86, 140, 98, 210) if kind != "right" else (200, 140, 70, 210)
    fill = (86, 140, 98, 56) if kind != "right" else (200, 140, 70, 56)
    od.ellipse((x - 16, y - 16, x + 16, y + 16), fill=fill, outline=color, width=2)
    od.ellipse((x - 7, y - 7, x + 7, y + 7), outline=(255, 255, 255, 190), width=1)
    img.paste(Image.alpha_composite(img.convert("RGBA"), overlay).convert("RGB"))


def draw_caption(img: Image.Image, text: str):
    d = ImageDraw.Draw(img)
    font_size = max(14, round(img.width / 56))
    f = _font(FONT_BOLD, font_size)
    tw = d.textlength(text, font=f)
    pad_x, pad_y = font_size * 0.95, font_size * 0.46
    box_w, box_h = tw + 2 * pad_x, font_size + 2 * pad_y
    x = (img.width - box_w) / 2
    y = img.height - box_h - max(10, font_size * 0.65)
    overlay = Image.new("RGBA", img.size, (0, 0, 0, 0))
    ImageDraw.Draw(overlay).rounded_rectangle(
        (x, y, x + box_w, y + box_h), radius=box_h / 2, fill=(30, 42, 33, 232),
        outline=(255, 255, 255, 46), width=1)
    img.paste(Image.alpha_composite(img.convert("RGBA"), overlay).convert("RGB"))
    ImageDraw.Draw(img).text((x + pad_x, y + pad_y - font_size * 0.08), text, font=f, fill=(248, 246, 238))


def compose_still(frame_path: Path, output: Path):
    win = Image.open(frame_path).convert("RGB")
    w, h = win.size
    canvas_w, canvas_h = w + 2 * STILL_PAD, h + 2 * STILL_PAD
    template, mask = make_template(canvas_w, canvas_h, STILL_PAD, STILL_PAD - 8, w, h, RADIUS)
    template.paste(win, (STILL_PAD, STILL_PAD - 8), mask)
    output.parent.mkdir(parents=True, exist_ok=True)
    template.save(output, optimize=True)
    print(f"{output}: {canvas_w}x{canvas_h}")


def compose_gif(manifest_path: Path):
    spec = json.loads(manifest_path.read_text("utf-8"))
    frames = spec["frames"]
    if not frames:
        raise RuntimeError(f"No frames recorded in {manifest_path}")
    with Image.open(frames[0]["path"]) as first:
        win_w, win_h = first.size
    out_gif = Path(spec["outputGif"])
    work_dir = manifest_path.parent / "composed"
    work_dir.mkdir(parents=True, exist_ok=True)

    canvas_w, canvas_h = win_w + 2 * PAD_X, win_h + PAD_TOP + PAD_BOTTOM
    out_w = min(int(spec.get("width", 900)), canvas_w) // 2 * 2
    out_h = round(canvas_h * out_w / canvas_w) // 2 * 2
    template, mask = make_template(canvas_w, canvas_h, PAD_X, PAD_TOP, win_w, win_h, RADIUS)
    arrow, (hx, hy) = cursor_sprite(scale=1.22)

    entries, last_hash = [], None
    for frame in frames:
        canvas = template.copy()
        canvas.paste(Image.open(frame["path"]).convert("RGB"), (PAD_X, PAD_TOP), mask)
        if frame.get("showCursor") and frame.get("cursor"):
            cx, cy = PAD_X + float(frame["cursor"][0]), PAD_TOP + float(frame["cursor"][1])
            if frame.get("ripple"):
                draw_click_ripple(canvas, cx, cy, frame["ripple"])
            canvas.paste(arrow, (int(round(cx - hx)), int(round(cy - hy))), arrow)
        scaled = canvas.resize((out_w, out_h), Image.LANCZOS)
        if frame.get("caption"):
            draw_caption(scaled, frame["caption"])
        digest = hashlib.md5(scaled.tobytes()).hexdigest()
        if digest == last_hash and entries:
            entries[-1][1] += int(frame["ms"])
            continue
        last_hash = digest
        png_path = work_dir / f"{len(entries):04d}.png"
        scaled.save(png_path)
        entries.append([png_path, int(frame["ms"])])

    listing = manifest_path.parent / "frames.txt"
    with listing.open("w", encoding="utf-8") as fh:
        fh.write("ffconcat version 1.0\n")
        for png_path, ms in entries:
            fh.write(f"file '{png_path}'\nduration {max(20, ms) / 1000:.3f}\n")
        fh.write(f"file '{entries[-1][0]}'\n")
    out_gif.parent.mkdir(parents=True, exist_ok=True)
    palette = ("split[a][b];[a]palettegen=stats_mode=diff:max_colors=255[p];"
               "[b][p]paletteuse=dither=sierra2_4a:diff_mode=rectangle")
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i", str(listing),
                    "-vf", palette, "-loop", "0", str(out_gif)], check=True)
    total_s = sum(ms for _, ms in entries) / 1000
    print(f"{out_gif}: {out_w}x{out_h}, {len(entries)} frames, {total_s:.1f}s, "
          f"{out_gif.stat().st_size / 1024:.0f} KB")


if __name__ == "__main__":
    if sys.argv[1:2] == ["--still"]:
        compose_still(Path(sys.argv[2]), Path(sys.argv[3]))
    else:
        compose_gif(Path(sys.argv[1]))
