#!/usr/bin/env python3
"""Regenerate the MD Viewer logo.

Outputs:
    assets/logo.png        — 512×512 RGBA (исходник, просмотр/документация)
    assets/logo.ico        — многоразмерный (16…256) для ярлыка Windows
    assets/logo_128.rgba   — 128×128 сырые RGBA, вшиваются в бинарь (иконка окна + About)

Требуется Pillow.
"""
import os
from PIL import Image, ImageDraw, ImageFont

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ASSETS = os.path.join(ROOT, "assets")

# ------------------------------------------------------------------ дизайн
# Скруглённый квадрат, тёмный вертикальный градиент (GitHub-палитра),
# белая монограмма «MD» и маркдаун-акценты: зелёная полоса с «**» и «_».
SUP = 4  # supersample для гладких краёв
S = 512 * SUP
BG_TOP = (31, 35, 40, 255)      # #1f2328
BG_BOTTOM = (48, 54, 61, 255)   # #30363d
ACCENT = (45, 164, 78, 255)     # #2da44e


def font(size: int):
    for name in ("arialbd.ttf", "segoeuib.ttf", "DejaVuSans-Bold.ttf"):
        try:
            return ImageFont.truetype(os.path.join(os.environ.get("WINDIR", r"C:\Windows"), "Fonts", name), size)
        except Exception:
            continue
    return ImageFont.load_default()


def draw_flat() -> Image.Image:
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    for y in range(S):
        t = y / (S - 1)
        col = tuple(int(BG_TOP[i] + (BG_BOTTOM[i] - BG_TOP[i]) * t) for i in range(4))
        d.line([(0, y), (S, y)], fill=col)
    mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, S - 1, S - 1], radius=int(S * 0.20), fill=255)
    img.putalpha(mask)
    return img


def compose() -> Image.Image:
    f = 0.62
    img = draw_flat()
    d = ImageDraw.Draw(img)

    # «MD»
    fnt = font(int(S * f))
    txt = "MD"
    bb = d.textbbox((0, 0), txt, font=fnt)
    tw, th = bb[2] - bb[0], bb[3] - bb[1]
    d.text(((S - tw) / 2 - bb[0], (S - th) / 2 - bb[1] + int(S * 0.02)), txt, font=fnt, fill=(255, 255, 255, 255))

    # зелёная полоса → «_» и «**» (маркдаун-жирный/курсив)
    fnt2 = font(int(S * 0.34))
    ax, ay = int(S * 0.335), int(S * 0.70)
    bar_w = int(S * 0.62 * f * 0.62)
    bar_h = int(S * 0.10 * f)
    d.rounded_rectangle([ax, ay, ax + bar_w, ay + bar_h], radius=bar_h // 2, fill=ACCENT)
    for ch in ("**", "_"):
        bb2 = d.textbbox((0, 0), ch, font=fnt2)
        cw = bb2[2] - bb2[0]
        color = (255, 255, 255, 255) if ch == "**" else ACCENT
        y = ay - int(S * 0.34) if ch == "**" else ay + bar_h + int(S * 0.06)
        d.text(((S - cw) / 2 - bb2[0], y), ch, font=fnt2, fill=color)
    return img


def main() -> None:
    im = compose()
    png = im.resize((512, 512), Image.LANCZOS)
    png.save(os.path.join(ASSETS, "logo.png"))
    open(os.path.join(ASSETS, "logo_128.rgba"), "wb").write(
        im.resize((128, 128), Image.LANCZOS).convert("RGBA").tobytes()
    )
    png.save(os.path.join(ASSETS, "logo.ico"), sizes=[(256, 256), (128, 128), (64, 64), (48, 48), (32, 32), (16, 16)])
    print("logo regenerated in", ASSETS)


if __name__ == "__main__":
    main()
