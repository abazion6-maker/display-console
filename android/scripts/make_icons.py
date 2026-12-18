"""Generate the Display Viewer launcher icon (own design: green rounded tile with a white eye).

Run from app/android:  python scripts/make_icons.py
Requires Pillow. Draws at 4x and downsamples for clean edges.
"""
from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
SIZES = {
    "mdpi": 48,
    "hdpi": 72,
    "xhdpi": 96,
    "xxhdpi": 144,
    "xxxhdpi": 192,
}


def lerp(a, b, t):
    return tuple(int(round(a[i] + (b[i] - a[i]) * t)) for i in range(3))


def render(size: int) -> Image.Image:
    s = size * 4
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    px = img.load()
    # Diagonal green gradient inside a rounded square.
    top = (1, 120, 40)
    bottom = (1, 74, 26)
    for y in range(s):
        t = y / max(1, s - 1)
        c = lerp(top, bottom, t)
        for x in range(s):
            px[x, y] = (c[0], c[1], c[2], 255)
    mask = Image.new("L", (s, s), 0)
    md = ImageDraw.Draw(mask)
    md.rounded_rectangle([0, 0, s - 1, s - 1], radius=int(s * 0.22), fill=255)
    img.putalpha(mask)

    d = ImageDraw.Draw(img)
    # Inner highlight border.
    d.rounded_rectangle(
        [int(s * 0.02), int(s * 0.02), s - int(s * 0.02), s - int(s * 0.02)],
        radius=int(s * 0.21),
        outline=(108, 191, 130, 220),
        width=max(2, int(s * 0.018)),
    )
    # Eye outline (almond) + pupil.
    cx, cy = s * 0.5, s * 0.5
    rx, ry = s * 0.30, s * 0.18
    lw = max(2, int(s * 0.045))
    white = (255, 255, 255, 255)
    # Top and bottom arcs.
    d.arc([cx - rx, cy - ry, cx + rx, cy + ry], start=200, end=340, fill=white, width=lw)
    d.arc([cx - rx, cy - ry, cx + rx, cy + ry], start=20, end=160, fill=white, width=lw)
    # Pupil.
    pr = s * 0.075
    d.ellipse([cx - pr, cy - pr, cx + pr, cy + pr], fill=white)
    return img.resize((size, size), Image.LANCZOS)


def main():
    for density, size in SIZES.items():
        out_dir = ROOT / "app" / "src" / "main" / "res" / f"mipmap-{density}"
        out_dir.mkdir(parents=True, exist_ok=True)
        render(size).save(out_dir / "ic_launcher.png")
    # A large copy for the README preview.
    assets = ROOT / "docs"
    assets.mkdir(parents=True, exist_ok=True)
    render(512).save(assets / "icon.png")
    print("icons written")


if __name__ == "__main__":
    main()
