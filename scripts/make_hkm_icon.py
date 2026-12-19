"""Generate the unified HKM DISPLAY CONSOLE & HKM Display Viewer brand icon set.

Outputs:
  - app/assets/hkm_icon.png          (512x512 master PNG)
  - app/assets/hkm_icon.ico          (multi-res 16..256 Windows EXE icon)
  - app/assets/hkm_icon_64.rgba      (64x64 raw RGBA for egui window icon)
  - app/assets/hkm_icon_128.rgba     (128x128 raw RGBA for desktop header logo)
  - app/assets/hkm_app.rc            (Windows resource script referencing hkm_icon.ico)
  - app/android/.../mipmap-*/ic_launcher.png
  - app/android/.../drawable-xhdpi/hkm_brand_mark.png
  - app/android/.../drawable-xhdpi/tv_banner.png
  - app/android/docs/icon.png, tv_banner.png
"""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

APP_ROOT = Path(__file__).resolve().parent.parent
ASSETS_DIR = APP_ROOT / "assets"
ANDROID_ROOT = APP_ROOT / "android"
ANDROID_RES = ANDROID_ROOT / "app" / "src" / "main" / "res"
ANDROID_DOCS = ANDROID_ROOT / "docs"

DENSITIES = {
    "mdpi": 48,
    "hdpi": 72,
    "xhdpi": 96,
    "xxhdpi": 144,
    "xxxhdpi": 192,
}


def lerp(a, b, t):
    return tuple(int(round(a[i] + (b[i] - a[i]) * t)) for i in range(3))


def load_font(candidates, size):
    for p in candidates:
        fp = Path(p)
        if fp.exists():
            try:
                return ImageFont.truetype(str(fp), size)
            except Exception:
                pass
    return ImageFont.load_default()


BOLD_FONTS = [
    r"C:\Windows\Fonts\segoeuib.ttf",
    r"C:\Windows\Fonts\arialbd.ttf",
    r"C:\Windows\Fonts\calibrib.ttf",
]
REG_FONTS = [
    r"C:\Windows\Fonts\segoeui.ttf",
    r"C:\Windows\Fonts\arial.ttf",
]


def render_icon(size: int, round_mask: bool = False, include_wordmark: bool = True) -> Image.Image:
    s = max(size * 4, 256)
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    px = img.load()

    # Diagonal midnight-navy -> cobalt -> electric-blue gradient
    c_tl = (10, 29, 66)      # #0A1D42
    c_mid = (24, 72, 184)    # #1848B8
    c_br = (37, 99, 235)     # #2563EB
    for y in range(s):
        ty = y / max(1, s - 1)
        for x in range(s):
            tx = x / max(1, s - 1)
            t = (tx * 0.45 + ty * 0.55)
            if t < 0.55:
                c = lerp(c_tl, c_mid, t / 0.55)
            else:
                c = lerp(c_mid, c_br, (t - 0.55) / 0.45)
            # Subtle upper-left specular glow
            dx = (tx - 0.22)
            dy = (ty - 0.16)
            glow = max(0.0, 1.0 - (dx * dx + dy * dy) * 3.8)
            r = min(255, int(c[0] + glow * 38))
            g = min(255, int(c[1] + glow * 72))
            b = min(255, int(c[2] + glow * 115))
            px[x, y] = (r, g, b, 255)

    mask = Image.new("L", (s, s), 0)
    md = ImageDraw.Draw(mask)
    if round_mask:
        md.ellipse([0, 0, s - 1, s - 1], fill=255)
    else:
        md.rounded_rectangle([0, 0, s - 1, s - 1], radius=int(s * 0.23), fill=255)
    img.putalpha(mask)

    d = ImageDraw.Draw(img)

    # Luminous outer rim stroke
    pad = max(2, int(s * 0.025))
    rim_w = max(2, int(s * 0.024))
    if round_mask:
        d.ellipse([pad, pad, s - 1 - pad, s - 1 - pad], outline=(56, 189, 248, 225), width=rim_w)
    else:
        d.rounded_rectangle(
            [pad, pad, s - 1 - pad, s - 1 - pad],
            radius=int(s * 0.21),
            outline=(56, 189, 248, 225),
            width=rim_w,
        )

    # Back/extended secondary display (top-right, glowing sky-blue outline)
    s2 = [int(s * 0.36), int(s * 0.17), int(s * 0.82), int(s * 0.49)]
    d.rounded_rectangle(
        s2,
        radius=int(s * 0.045),
        fill=(14, 42, 92, 235),
        outline=(56, 189, 248, 255),
        width=max(2, int(s * 0.032)),
    )
    # Subtle sky-blue diagonal highlight bar inside secondary display
    d.rounded_rectangle(
        [int(s * 0.43), int(s * 0.24), int(s * 0.75), int(s * 0.30)],
        radius=int(s * 0.02),
        fill=(56, 189, 248, 120),
    )

    # Front/primary display (left-center, crisp white frame + dark slate screen)
    s1 = [int(s * 0.16), int(s * 0.30), int(s * 0.66), int(s * 0.64)]
    d.rounded_rectangle(
        s1,
        radius=int(s * 0.05),
        fill=(7, 17, 36, 248),
        outline=(240, 246, 255, 255),
        width=max(3, int(s * 0.036)),
    )

    # Broadcast signal arcs connecting primary -> secondary display inside screen
    ax = s * 0.33
    ay = s * 0.47
    dot_r = s * 0.038
    d.ellipse([ax - dot_r, ay - dot_r, ax + dot_r, ay + dot_r], fill=(56, 189, 248, 255))
    arc_w = max(2, int(s * 0.028))
    for k, rad in enumerate((0.095, 0.165)):
        r = s * rad
        col = (125, 211, 252, 255) if k == 0 else (56, 189, 248, 235)
        d.arc([ax - r, ay - r, ax + r, ay + r], start=-48, end=48, fill=col, width=arc_w)

    # Crisp stand neck under front display when no wordmark (small favicon mode)
    if include_wordmark and size >= 40:
        # HKM monogram badge pill at bottom
        pill = [int(s * 0.19), int(s * 0.70), int(s * 0.81), int(s * 0.89)]
        d.rounded_rectangle(
            pill,
            radius=int(s * 0.055),
            fill=(6, 15, 32, 245),
            outline=(96, 165, 250, 235),
            width=max(2, int(s * 0.020)),
        )
        font = load_font(BOLD_FONTS, int(s * 0.135))
        txt = "HKM"
        bb = d.textbbox((0, 0), txt, font=font)
        tw, th = bb[2] - bb[0], bb[3] - bb[1]
        tx = (pill[0] + pill[2] - tw) / 2 - bb[0]
        ty = (pill[1] + pill[3] - th) / 2 - bb[1]
        d.text((tx, ty), txt, font=font, fill=(240, 246, 255, 255))
    else:
        # Minimal display stand bar for tiny 16px-32px icons
        d.rounded_rectangle(
            [int(s * 0.34), int(s * 0.69), int(s * 0.48), int(s * 0.77)],
            radius=int(s * 0.015),
            fill=(226, 238, 255, 255),
        )
        d.rounded_rectangle(
            [int(s * 0.25), int(s * 0.76), int(s * 0.57), int(s * 0.82)],
            radius=int(s * 0.025),
            fill=(56, 189, 248, 255),
        )

    return img.resize((size, size), Image.LANCZOS)


def render_tv_banner(width: int = 320, height: int = 180) -> Image.Image:
    w, h = width * 2, height * 2
    img = Image.new("RGBA", (w, h), (9, 17, 31, 255))
    px = img.load()
    left = (7, 16, 33)
    right = (18, 52, 118)
    for x in range(w):
        t = x / max(1, w - 1)
        c = lerp(left, right, t)
        for y in range(h):
            px[x, y] = (c[0], c[1], c[2], 255)

    d = ImageDraw.Draw(img)
    d.rectangle([0, 0, w - 1, 8], fill=(37, 99, 235, 255))
    d.rectangle([0, 0, w - 1, 4], fill=(56, 189, 248, 255))
    d.rectangle([2, 2, w - 3, h - 3], outline=(37, 99, 235, 210), width=4)

    icon_sz = 184
    icon = render_icon(256, include_wordmark=True).resize((icon_sz, icon_sz), Image.LANCZOS)
    img.alpha_composite(icon, (40, (h - icon_sz) // 2))

    title_font = load_font(BOLD_FONTS, 36)
    sub_font = load_font(REG_FONTS, 21)
    badge_font = load_font(BOLD_FONTS, 17)

    tx = 248
    d.text((tx, 110), "HKM Display Viewer", font=title_font, fill=(238, 244, 255, 255))
    d.text((tx + 2, 164), "HKM DISPLAY CONSOLE", font=sub_font, fill=(56, 189, 248, 255))
    badge_text = "ANDROID / SMART TV"
    bbox = d.textbbox((0, 0), badge_text, font=badge_font)
    tw, th = bbox[2] - bbox[0], bbox[3] - bbox[1]
    px_pad, py_pad = 16, 9
    x1, y1 = tx + 2, 212
    x2, y2 = x1 + tw + px_pad * 2, y1 + th + py_pad * 2
    d.rounded_rectangle(
        [x1, y1, x2, y2],
        radius=10,
        fill=(29, 78, 216, 230),
        outline=(56, 189, 248, 230),
        width=2,
    )
    d.text(
        (x1 + px_pad - bbox[0], y1 + py_pad - bbox[1]),
        badge_text,
        font=badge_font,
        fill=(255, 255, 255, 255),
    )
    return img.resize((width, height), Image.LANCZOS)


def main():
    ASSETS_DIR.mkdir(parents=True, exist_ok=True)
    ANDROID_DOCS.mkdir(parents=True, exist_ok=True)

    import sys
    if "--banner-only" in sys.argv:
        xhdpi = ANDROID_RES / "drawable-xhdpi"
        xhdpi.mkdir(parents=True, exist_ok=True)
        banner = render_tv_banner(320, 180)
        banner.save(xhdpi / "tv_banner.png")
        banner.save(ANDROID_DOCS / "tv_banner.png")
        print("TV banner regenerated.")
        return

    master = render_icon(512, include_wordmark=True)
    master.save(ASSETS_DIR / "hkm_icon.png")

    # Raw RGBA blobs for zero-dependency Rust window/header icons
    icon64 = render_icon(64, include_wordmark=True)
    (ASSETS_DIR / "hkm_icon_64.rgba").write_bytes(icon64.tobytes())
    icon128 = render_icon(128, include_wordmark=True)
    (ASSETS_DIR / "hkm_icon_128.rgba").write_bytes(icon128.tobytes())

    # Multi-resolution Windows ICO (minimal stand art for tiny 16/24/32 sizes, HKM wordmark for 48+)
    ico_sizes = [16, 24, 32, 48, 64, 128, 256]
    ico_images = [
        render_icon(sz, include_wordmark=(sz >= 48)) for sz in ico_sizes
    ]
    ico_images[-1].save(
        ASSETS_DIR / "hkm_icon.ico",
        format="ICO",
        sizes=[(sz, sz) for sz in ico_sizes],
        append_images=ico_images[:-1],
    )

    # Windows RC file linking the icon into both EXEs
    (ASSETS_DIR / "hkm_app.rc").write_text(
        '1 ICON "hkm_icon.ico"\n',
        encoding="ascii",
    )

    # Android mipmaps (square + round)
    for density, sz in DENSITIES.items():
        d = ANDROID_RES / f"mipmap-{density}"
        d.mkdir(parents=True, exist_ok=True)
        render_icon(sz, round_mask=False, include_wordmark=(sz >= 48)).save(d / "ic_launcher.png")
        render_icon(sz, round_mask=True, include_wordmark=(sz >= 48)).save(d / "ic_launcher_round.png")

    # Android header mark & TV banner
    xhdpi = ANDROID_RES / "drawable-xhdpi"
    xhdpi.mkdir(parents=True, exist_ok=True)
    render_icon(192, include_wordmark=True).save(xhdpi / "hkm_brand_mark.png")
    banner = render_tv_banner(320, 180)
    banner.save(xhdpi / "tv_banner.png")

    master.save(ANDROID_DOCS / "icon.png")
    banner.save(ANDROID_DOCS / "tv_banner.png")
    print("HKM unified brand icons, ICO, RGBA blobs, RC file, and TV banner written.")


if __name__ == "__main__":
    main()
