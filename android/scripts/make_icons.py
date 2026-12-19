"""Generate the Display Viewer launcher icons and Android TV Leanback banner (HKM Cobalt Blue).

Run from app/android:  python scripts/make_icons.py
Requires Pillow. Draws at 4x and downsamples for clean edges.
"""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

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


def load_font(path_candidates, size):
    for p in path_candidates:
        fp = Path(p)
        if fp.exists():
            try:
                return ImageFont.truetype(str(fp), size)
            except Exception:
                pass
    return ImageFont.load_default()


def render(size: int) -> Image.Image:
    s = size * 4
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    px = img.load()
    top = (37, 99, 235)      # #2563EB
    bottom = (15, 39, 82)    # #0F2752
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
    d.rounded_rectangle(
        [int(s * 0.02), int(s * 0.02), s - int(s * 0.02), s - int(s * 0.02)],
        radius=int(s * 0.21),
        outline=(56, 189, 248, 225),
        width=max(2, int(s * 0.02)),
    )
    cx, cy = s * 0.5, s * 0.5
    rx, ry = s * 0.30, s * 0.18
    lw = max(2, int(s * 0.045))
    white = (255, 255, 255, 255)
    sky = (56, 189, 248, 255)
    d.arc([cx - rx, cy - ry, cx + rx, cy + ry], start=200, end=340, fill=white, width=lw)
    d.arc([cx - rx, cy - ry, cx + rx, cy + ry], start=20, end=160, fill=white, width=lw)
    pr = s * 0.08
    d.ellipse([cx - pr, cy - pr, cx + pr, cy + pr], fill=sky)
    ir = s * 0.036
    d.ellipse([cx - ir, cy - ir, cx + ir, cy + ir], fill=white)
    return img.resize((size, size), Image.LANCZOS)


def render_tv_banner(width: int = 320, height: int = 180) -> Image.Image:
    w, h = width * 2, height * 2
    img = Image.new("RGBA", (w, h), (9, 17, 31, 255))
    px = img.load()
    left = (9, 17, 31)       # #09111F
    right = (15, 39, 82)     # #0F2752
    for x in range(w):
        t = x / max(1, w - 1)
        c = lerp(left, right, t)
        for y in range(h):
            px[x, y] = (c[0], c[1], c[2], 255)

    d = ImageDraw.Draw(img)
    # Subtle cobalt accent border and top stripe
    d.rectangle([0, 0, w - 1, 8], fill=(37, 99, 235, 255))
    d.rectangle([0, 0, w - 1, 4], fill=(56, 189, 248, 255))
    d.rectangle([2, 2, w - 3, h - 3], outline=(37, 99, 235, 190), width=4)

    # Paste rounded HKM eye badge on the left
    icon_sz = 176
    icon = render(112).resize((icon_sz, icon_sz), Image.LANCZOS)
    img.alpha_composite(icon, (44, (h - icon_sz) // 2))

    # Crisp title, subtitle, and auto-sized pill
    bold_font = load_font(
        [
            r"C:\Windows\Fonts\segoeuib.ttf",
            r"C:\Windows\Fonts\arialbd.ttf",
        ],
        48,
    )
    sub_font = load_font(
        [
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\arial.ttf",
        ],
        22,
    )
    badge_font = load_font(
        [
            r"C:\Windows\Fonts\segoeuib.ttf",
            r"C:\Windows\Fonts\arialbd.ttf",
        ],
        18,
    )
    tx = 248
    d.text((tx, 106), "Display Viewer", font=bold_font, fill=(232, 240, 254, 255))
    d.text((tx + 2, 168), "HKM DISPLAY CONSOLE", font=sub_font, fill=(56, 189, 248, 255))
    badge_text = "ANDROID / SMART TV"
    bbox = d.textbbox((0, 0), badge_text, font=badge_font)
    tw = bbox[2] - bbox[0]
    th = bbox[3] - bbox[1]
    px_pad, py_pad = 18, 9
    pill_x1, pill_y1 = tx + 2, 214
    pill_x2 = pill_x1 + tw + px_pad * 2
    pill_y2 = pill_y1 + th + py_pad * 2
    d.rounded_rectangle(
        [pill_x1, pill_y1, pill_x2, pill_y2],
        radius=10,
        fill=(29, 78, 216, 225),
        outline=(56, 189, 248, 225),
        width=2,
    )
    d.text(
        (pill_x1 + px_pad - bbox[0], pill_y1 + py_pad - bbox[1]),
        badge_text,
        font=badge_font,
        fill=(255, 255, 255, 255),
    )
    return img.resize((width, height), Image.LANCZOS)


def main():
    for density, size in SIZES.items():
        out_dir = ROOT / "app" / "src" / "main" / "res" / f"mipmap-{density}"
        out_dir.mkdir(parents=True, exist_ok=True)
        render(size).save(out_dir / "ic_launcher.png")
    banner_dir = ROOT / "app" / "src" / "main" / "res" / "drawable-xhdpi"
    banner_dir.mkdir(parents=True, exist_ok=True)
    banner = render_tv_banner(320, 180)
    banner.save(banner_dir / "tv_banner.png")
    assets = ROOT / "docs"
    assets.mkdir(parents=True, exist_ok=True)
    render(512).save(assets / "icon.png")
    banner.save(assets / "tv_banner.png")
    print("icons and tv banner written")


if __name__ == "__main__":
    main()
