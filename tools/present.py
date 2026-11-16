#!/usr/bin/env python3
"""Met en scène une capture `MainWindow::grab()` pour la documentation.

La capture brute est le rendu réel du backend (avec sa transparence).
Ce script la pose sur un fond d'écran, comme le ferait un compositeur
**sans flou** : coins arrondis + ombre portée. Aucun effet n'est ajouté à
l'intérieur de la fenêtre.

    python3 tools/present.py capture.png sortie.png
"""
import sys
from PIL import Image, ImageDraw, ImageFilter

RADIUS = 14
MARGIN = 90


def wallpaper(w, h):
    bg = Image.new("RGB", (w, h), (14, 16, 30))
    blobs = Image.new("RGB", (w, h), (0, 0, 0))
    d = ImageDraw.Draw(blobs)
    for (cx, cy, r, col) in [
        (0.12, 0.20, 0.38, (66, 84, 214)),
        (0.88, 0.15, 0.30, (150, 64, 190)),
        (0.70, 0.95, 0.42, (24, 150, 160)),
        (0.30, 0.90, 0.26, (210, 96, 120)),
    ]:
        x, y, rr = cx * w, cy * h, r * max(w, h)
        d.ellipse((x - rr, y - rr, x + rr, y + rr), fill=col)
    blobs = blobs.filter(ImageFilter.GaussianBlur(180))
    return Image.blend(bg, blobs, 0.75)


def main(src, dst):
    win = Image.open(src).convert("RGBA")
    w, h = win.size
    W, H = w + 2 * MARGIN, h + 2 * MARGIN
    canvas = wallpaper(W, H).convert("RGBA")

    mask = Image.new("L", (w, h), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, w - 1, h - 1), RADIUS, fill=255)

    shadow = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    ImageDraw.Draw(shadow).rounded_rectangle(
        (MARGIN, MARGIN + 18, MARGIN + w, MARGIN + h + 18), RADIUS, fill=(0, 0, 0, 150)
    )
    canvas = Image.alpha_composite(canvas, shadow.filter(ImageFilter.GaussianBlur(34)))

    alpha = Image.composite(win.getchannel("A"), Image.new("L", (w, h), 0), mask)
    win.putalpha(alpha)
    layer = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    layer.paste(win, (MARGIN, MARGIN))
    canvas = Image.alpha_composite(canvas, layer)

    border = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    ImageDraw.Draw(border).rounded_rectangle(
        (MARGIN, MARGIN, MARGIN + w - 1, MARGIN + h - 1), RADIUS, outline=(255, 255, 255, 40), width=1
    )
    canvas = Image.alpha_composite(canvas, border)
    canvas.convert("RGB").save(dst, optimize=True)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
