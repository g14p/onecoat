#!/usr/bin/env python3
"""Cuts OneCoat's pencil grain (src/pencil_grain.bin) from a photo of pencil strokes.

Usage: pencil_grain.py PHOTO STROKES TRACE GRAIN [ALONG] OUT.bin
  PHOTO    a photo of pencil strokes on paper (the owner's own: strokes on grey recycled paper)
  STROKES  the strokes' traced centre lines, one per line: "width x,y x,y ..." in units of
           TRACE photo pixels
  GRAIN    photo pixels per texel (a texel is drawn one content px across)
  ALONG    smoothing along the stroke, in texels (drag streaks), default 1

Each stroke's core is straightened into a strip 7 texels tall (each texel the average of the
photo pixels it covers), high-passed so only the speckle and the short
drag streaks are left, and the four longest even stretches are stacked into one 110 x 28 tile,
scaled to a spread of 18.8 grey levels (the strength OneCoat's pencil look was tuned with).
Written as width and height (u16 little-endian), then one signed byte per texel, 2 a grey level.
"""
import sys
import numpy as np
from PIL import Image

a = sys.argv[1:]
photo, strokes, trace, scale, out = a[0], a[1], float(a[2]), float(a[3]), a[-1]
along = float(a[4]) if len(a) == 6 else 1.0
W, ROWS, BANDS, PER, SPREAD = 110, 7, 4, 2.0, 18.8

grey = np.asarray(Image.open(photo).convert("L"), dtype=np.float64)
# One content px a pixel: the photo averaged down by SCALE.
h, w = grey.shape
small = np.asarray(Image.fromarray(grey).resize((round(w / scale), round(h / scale)), Image.BOX), dtype=np.float64)


def bilinear(img, x, y):
    x0, y0 = np.floor(x).astype(int), np.floor(y).astype(int)
    fx, fy = x - x0, y - y0
    x0 = np.clip(x0, 0, img.shape[1] - 2)
    y0 = np.clip(y0, 0, img.shape[0] - 2)
    a = img[y0, x0] * (1 - fx) + img[y0, x0 + 1] * fx
    b = img[y0 + 1, x0] * (1 - fx) + img[y0 + 1, x0 + 1] * fx
    return a * (1 - fy) + b * fy


def blur(a, sx, sy):
    def k(s):
        r = int(3 * s) + 1
        t = np.exp(-0.5 * (np.arange(-r, r + 1) / s) ** 2)
        return t / t.sum()
    a = np.apply_along_axis(lambda v: np.convolve(np.pad(v, len(k(sx)) // 2, mode="reflect"), k(sx), "valid"), 1, a)
    return np.apply_along_axis(lambda v: np.convolve(np.pad(v, len(k(sy)) // 2, mode="reflect"), k(sy), "valid"), 0, a)


strips = []
for line in open(strokes):
    parts = line.split()
    if len(parts) < 3:
        continue
    pts = np.array([[float(t) for t in p.split(",")[:2]] for p in parts[1:]]) * trace / scale
    seg = np.diff(pts, axis=0)
    arc = np.concatenate([[0], np.cumsum(np.hypot(seg[:, 0], seg[:, 1]))])
    s = np.arange(0, arc[-1], 1.0)
    cx, cy = np.interp(s, arc, pts[:, 0]), np.interp(s, arc, pts[:, 1])
    tx, ty = np.gradient(cx), np.gradient(cy)
    n = np.hypot(tx, ty) + 1e-9
    nx, ny = -ty / n, tx / n
    offs = np.arange(ROWS) - (ROWS - 1) / 2
    strip = np.stack([bilinear(small, cx + o * nx, cy + o * ny) for o in offs])
    hp = strip - blur(strip, 6.0, 1.5)
    if along > 0:
        hp = blur(hp, along, 0.01)
    strips.append(hp[:, 8:-8])  # not the ends, where the lead is set down and lifted

# The longest stretches, each its own band.
strips.sort(key=lambda a: -a.shape[1])
bands = [a[:, (a.shape[1] - W) // 2:(a.shape[1] - W) // 2 + W] for a in strips if a.shape[1] >= W][:BANDS]
assert len(bands) == BANDS, f"need {BANDS} strokes at least {W + 16} content px long"
tile = np.concatenate(bands)
tile -= tile.mean(axis=1, keepdims=True)
tile *= SPREAD / tile.std()
q = np.clip(np.round(tile * PER), -127, 127).astype(np.int8)
with open(out, "wb") as f:
    f.write(np.array([W, ROWS * BANDS], dtype="<u2").tobytes())
    f.write(q.tobytes())
print(f"{out}: {W} x {ROWS * BANDS}, std {tile.std():.2f} grey levels")
