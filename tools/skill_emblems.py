#!/usr/bin/env python3
"""Unique skill button emblems built on the pack's round gold frame.

Every skill gets its own pictogram drawn inside the pack's template_circle
frame, in the element colour family. All drawing is done at 1024 px, then
downsampled to 512 px for the atlas.

Run directly to render a review sheet:  python3 tools/skill_emblems.py
"""
import math
import os
from PIL import Image, ImageDraw, ImageFilter

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "assets", "buttons", "buttons")

FS = 1024
CX, CY = 512.0, 480.0
R = 262.0
DISC_R = 292.0

TAU = math.tau


def _mix(a, b, t):
    return (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t)


def _c(col, a=1.0):
    return (
        int(max(0, min(255, col[0] * 255))),
        int(max(0, min(255, col[1] * 255))),
        int(max(0, min(255, col[2] * 255))),
        int(max(0, min(255, a * 255))),
    )


PALETTES = {
    "fire": dict(core=(1.0, 0.95, 0.72), hot=(1.0, 0.80, 0.36), main=(1.0, 0.46, 0.14), deep=(0.72, 0.18, 0.05), dark=(0.24, 0.06, 0.02), bg=(0.36, 0.105, 0.03), bgo=(0.085, 0.025, 0.012)),
    "crimson": dict(core=(1.0, 0.92, 0.74), hot=(1.0, 0.68, 0.34), main=(1.0, 0.34, 0.14), deep=(0.62, 0.09, 0.07), dark=(0.22, 0.03, 0.03), bg=(0.34, 0.07, 0.05), bgo=(0.08, 0.018, 0.016)),
    "earth": dict(core=(1.0, 0.94, 0.72), hot=(0.95, 0.77, 0.44), main=(0.76, 0.54, 0.28), deep=(0.42, 0.27, 0.12), dark=(0.16, 0.095, 0.045), bg=(0.28, 0.18, 0.09), bgo=(0.075, 0.05, 0.03)),
    "frost": dict(core=(0.94, 1.0, 1.0), hot=(0.70, 0.92, 1.0), main=(0.36, 0.72, 1.0), deep=(0.15, 0.42, 0.82), dark=(0.04, 0.13, 0.30), bg=(0.07, 0.25, 0.46), bgo=(0.016, 0.055, 0.14)),
    "storm": dict(core=(0.96, 0.93, 1.0), hot=(0.82, 0.74, 1.0), main=(0.58, 0.44, 1.0), deep=(0.35, 0.22, 0.80), dark=(0.10, 0.06, 0.26), bg=(0.20, 0.12, 0.44), bgo=(0.045, 0.028, 0.12)),
    "strength": dict(core=(1.0, 0.96, 0.74), hot=(1.0, 0.83, 0.42), main=(1.0, 0.66, 0.20), deep=(0.72, 0.38, 0.08), dark=(0.22, 0.11, 0.025), bg=(0.36, 0.22, 0.06), bgo=(0.085, 0.05, 0.015)),
    "doom": dict(core=(0.92, 0.84, 1.0), hot=(0.74, 0.54, 1.0), main=(0.50, 0.26, 0.92), deep=(0.28, 0.10, 0.62), dark=(0.06, 0.02, 0.14), bg=(0.20, 0.10, 0.36), bgo=(0.038, 0.014, 0.085)),
}


class Em:
    """Small vector drawing helper in [-1, 1] emblem space."""

    def __init__(self, pal):
        self.art = Image.new("RGBA", (FS, FS), (0, 0, 0, 0))
        self.d = ImageDraw.Draw(self.art)
        for k, v in pal.items():
            setattr(self, k, v)
        self.main2 = _mix(pal["main"], pal["hot"], 0.45)
        self.deep2 = _mix(pal["deep"], pal["main"], 0.35)

    def _p(self, x, y):
        return (CX + x * R, CY + y * R)

    def poly(self, pts, col, outline=None, w=0.0):
        p = [self._p(*q) for q in pts]
        self.d.polygon(p, fill=_c(col))
        if outline is not None and w > 0.0:
            self.line(list(pts) + [pts[0]], outline, w)

    def circ(self, x, y, r, col, outline=None, w=0.0):
        x0, y0 = self._p(x - r, y - r)
        x1, y1 = self._p(x + r, y + r)
        self.d.ellipse([x0, y0, x1, y1], fill=_c(col))
        if outline is not None and w > 0.0:
            self.d.ellipse([x0, y0, x1, y1], outline=_c(outline), width=max(1, int(w * R)))

    def ring(self, x, y, rx, ry, col, w):
        x0, y0 = self._p(x - rx, y - ry)
        x1, y1 = self._p(x + rx, y + ry)
        self.d.ellipse([x0, y0, x1, y1], outline=_c(col), width=max(1, int(w * R)))

    def arc(self, x, y, rx, ry, a0, a1, col, w):
        x0, y0 = self._p(x - rx, y - ry)
        x1, y1 = self._p(x + rx, y + ry)
        self.d.arc([x0, y0, x1, y1], a0, a1, fill=_c(col), width=max(1, int(w * R)))

    def pie(self, x, y, rx, ry, a0, a1, col):
        x0, y0 = self._p(x - rx, y - ry)
        x1, y1 = self._p(x + rx, y + ry)
        self.d.pieslice([x0, y0, x1, y1], a0, a1, fill=_c(col))

    def line(self, pts, col, w):
        p = [self._p(*q) for q in pts]
        width = max(1, int(w * R))
        self.d.line(p, fill=_c(col), width=width, joint="curve")
        r = width / 2.0
        for (x, y) in p:
            self.d.ellipse([x - r, y - r, x + r, y + r], fill=_c(col))

    def star(self, x, y, ro, ri, n, rot, col, outline=None, w=0.0):
        pts = []
        for k in range(n * 2):
            a = rot + k * math.pi / n
            rr = ro if k % 2 == 0 else ri
            pts.append((x + math.cos(a) * rr, y + math.sin(a) * rr))
        self.poly(pts, col, outline, w)

    def star4(self, x, y, r, col, rot=0.0):
        self.star(x, y, r, r * 0.26, 4, rot, col)

    def bolt(self, pts, col, edge, w=0.055):
        self.poly(pts, col, edge, w)


def dirv(deg):
    a = math.radians(deg)
    return (math.cos(a), math.sin(a))


# ---------------------------------------------------------------- fire ----
def em_meteor(e):
    u = (-0.60, -0.80)
    n = (0.80, -0.60)
    cx, cy = 0.20, 0.22
    for lat, ln, w, col in [(0.30, 1.00, 0.20, e.main), (-0.30, 0.90, 0.17, e.main), (0.02, 1.42, 0.27, e.hot)]:
        bx, by = cx + n[0] * lat + u[0] * 0.30, cy + n[1] * lat + u[1] * 0.30
        tip = (bx + u[0] * ln, by + u[1] * ln)
        e.poly([(bx + n[0] * w, by + n[1] * w), (bx - n[0] * w, by - n[1] * w), tip], col)
    e.circ(cx, cy, 0.52, e.deep)
    e.circ(cx, cy, 0.46, e.main)
    e.circ(cx - 0.04, cy - 0.05, 0.35, e.hot)
    e.circ(cx - 0.09, cy - 0.10, 0.21, e.core)
    for x, y, r in [(0.70, -0.40, 0.055), (-0.50, 0.46, 0.05), (0.36, 0.74, 0.045), (0.78, 0.18, 0.04), (-0.74, -0.50, 0.055)]:
        e.circ(x, y, r, e.hot)


def em_nova(e):
    pts = []
    for k in range(32):
        a = -math.pi / 2 + k * math.pi / 16
        if k % 2 == 0:
            rr = 0.98 if (k // 2) % 2 == 0 else 0.66
        else:
            rr = 0.30
        pts.append((math.cos(a) * rr, 0.04 + math.sin(a) * rr))
    e.poly(pts, e.main)
    inner = []
    for k in range(32):
        a = -math.pi / 2 + k * math.pi / 16
        rr = (0.62 if (k // 2) % 2 == 0 else 0.42) if k % 2 == 0 else 0.22
        inner.append((math.cos(a) * rr, 0.04 + math.sin(a) * rr))
    e.poly(inner, e.hot)
    e.circ(0.0, 0.04, 0.24, e.core)
    e.arc(0.0, 0.04, 0.86, 0.86, 205, 245, e.hot, 0.055)
    e.arc(0.0, 0.04, 0.86, 0.86, 25, 65, e.hot, 0.055)
    e.arc(0.0, 0.04, 0.86, 0.86, 115, 150, e.hot, 0.055)
    for x, y, r in [(-0.62, -0.58, 0.06), (0.64, -0.54, 0.05), (0.66, 0.62, 0.055), (-0.64, 0.60, 0.05)]:
        e.star4(x, y, r, e.core, 0.3)


def em_apoc(e):
    u = (-0.58, -0.815)
    n = (0.815, -0.58)
    for cx, cy, rad, ln in [(0.42, 0.10, 0.30, 1.05), (-0.16, -0.24, 0.25, 1.10), (0.18, 0.56, 0.22, 0.95)]:
        for lat, l2, w, col in [(0.24, 0.72, 0.15, e.main), (-0.22, 0.66, 0.13, e.main), (0.0, ln, 0.22, e.hot)]:
            bx, by = cx + n[0] * lat + u[0] * 0.20, cy + n[1] * lat + u[1] * 0.20
            tip = (bx + u[0] * l2, by + u[1] * l2)
            e.poly([(bx + n[0] * w, by + n[1] * w), (bx - n[0] * w, by - n[1] * w), tip], col)
        e.circ(cx, cy, rad, e.deep)
        e.circ(cx, cy, rad * 0.88, e.main)
        e.circ(cx - 0.03, cy - 0.04, rad * 0.64, e.hot)
        e.circ(cx - 0.06, cy - 0.07, rad * 0.36, e.core)
    e.arc(0.0, 0.86, 0.74, 0.34, 200, 340, e.hot, 0.07)
    e.arc(0.0, 0.92, 0.56, 0.24, 205, 335, e.main, 0.055)
    for x, y, r in [(-0.62, 0.10, 0.045), (0.74, 0.52, 0.05), (-0.52, 0.56, 0.05), (0.68, -0.22, 0.04)]:
        e.circ(x, y, r, e.hot)


def em_doom(e):
    for x, y, r in [(-0.72, -0.60, 0.035), (0.70, -0.66, 0.045), (-0.64, 0.62, 0.04), (0.72, 0.58, 0.035), (0.02, -0.82, 0.04), (-0.06, 0.80, 0.03)]:
        e.star4(x, y, r * 2.2, e.hot, 0.4)
    e.arc(0.0, 0.02, 0.74, 0.60, 120, 250, e.main, 0.09)
    e.arc(0.0, 0.02, 0.74, 0.60, 300, 420, e.deep, 0.09)
    e.ring(0.0, 0.04, 0.88, 0.36, e.main, 0.13)
    e.arc(0.0, 0.04, 0.88, 0.36, 195, 345, e.core, 0.085)
    e.arc(0.0, 0.04, 0.88, 0.36, 10, 80, e.hot, 0.085)
    e.circ(0.0, 0.04, 0.44, (0.01, 0.005, 0.03), outline=e.hot, w=0.045)
    e.arc(0.0, 0.10, 0.60, 0.23, 25, 155, e.hot, 0.075)
    e.arc(0.0, 0.10, 0.60, 0.23, 30, 90, e.core, 0.045)
    e.arc(0.0, -0.02, 0.52, 0.17, 205, 335, e.main, 0.055)


# --------------------------------------------------------------- earth ----
def em_boulder(e):
    outer = [(-0.28, -0.64), (0.24, -0.72), (0.66, -0.36), (0.74, 0.12), (0.44, 0.58), (-0.06, 0.66), (-0.56, 0.42), (-0.74, -0.06), (-0.58, -0.42)]
    e.poly(outer, e.main)
    e.poly([(-0.28, -0.64), (0.24, -0.72), (0.02, -0.22), (-0.50, -0.14), (-0.58, -0.42)], e.hot)
    e.poly([(0.24, -0.72), (0.66, -0.36), (0.26, -0.10), (0.02, -0.22)], e.main2)
    e.poly([(-0.74, -0.06), (-0.50, -0.14), (0.02, -0.22), (-0.06, 0.66), (-0.56, 0.42)], e.deep)
    e.poly([(0.02, -0.22), (0.26, -0.10), (0.74, 0.12), (0.44, 0.58), (-0.06, 0.66)], e.deep2)
    e.line([(-0.44, -0.32), (-0.20, -0.10), (-0.38, 0.22)], e.dark, 0.035)
    e.line([(0.26, -0.10), (0.30, 0.24), (0.52, 0.36)], e.dark, 0.035)
    e.poly(outer, e.main, outline=e.dark, w=0.045)
    # small rocks + motion dashes
    e.poly([(-0.70, 0.54), (-0.50, 0.48), (-0.42, 0.66), (-0.56, 0.78), (-0.74, 0.70)], e.main, e.dark, 0.035)
    e.poly([(-0.66, 0.56), (-0.52, 0.52), (-0.56, 0.66)], e.hot)
    e.poly([(0.58, 0.52), (0.76, 0.44), (0.82, 0.62), (0.66, 0.72)], e.main2, e.dark, 0.03)
    e.line([(-0.86, -0.72), (-0.62, -0.80)], e.hot, 0.055)
    e.line([(-0.90, -0.52), (-0.70, -0.58)], e.main, 0.05)


def em_spikes(e):
    e.poly([(-0.90, 0.66), (-0.54, 0.54), (-0.20, 0.62), (0.10, 0.54), (0.48, 0.62), (0.90, 0.66), (0.90, 0.86), (-0.90, 0.86)], e.deep, e.dark, 0.035)
    spikes = [(-0.54, 0.62, -0.64, -0.26, 0.17), (0.58, 0.62, 0.66, -0.18, 0.15), (-0.26, 0.62, -0.36, -0.54, 0.20), (0.30, 0.62, 0.40, -0.44, 0.19), (0.02, 0.62, 0.02, -0.90, 0.24)]
    for bx, by, tx, ty, w in spikes:
        l = bx - w
        r = bx + w
        e.poly([(l, by), (tx, ty), (r, by)], e.main, e.dark, 0.04)
        e.poly([(l, by), (tx, ty), (bx + w * 0.10, by)], e.hot)
        e.poly([(bx + w * 0.10, by), (tx, ty), (r, by)], e.deep)
        e.line([(tx, ty + 0.05), (bx + w * 0.10, by - 0.02)], e.core, 0.028)
    e.arc(0.0, 0.70, 0.78, 0.16, 20, 160, e.dark, 0.04)
    e.line([(-0.82, 0.76), (-0.62, 0.68), (-0.46, 0.78)], e.dark, 0.035)
    e.line([(0.44, 0.78), (0.62, 0.68), (0.82, 0.76)], e.dark, 0.035)
    for x, y, r in [(-0.78, 0.46, 0.045), (0.80, 0.42, 0.04), (-0.12, 0.82, 0.04)]:
        e.circ(x, y, r, e.hot)


def em_quake(e):
    main = [(-0.90, 0.02), (-0.66, -0.20), (-0.46, 0.12), (-0.22, -0.24), (0.02, 0.08), (0.24, -0.22), (0.48, 0.14), (0.68, -0.14), (0.90, 0.04)]
    e.line(main, e.dark, 0.26)
    e.line(main, e.main, 0.19)
    e.line(main, e.hot, 0.11)
    e.line(main, e.core, 0.045)
    for br in [
        [(-0.46, 0.12), (-0.58, 0.38), (-0.48, 0.62)],
        [(-0.22, -0.24), (-0.36, -0.50), (-0.24, -0.68)],
        [(0.24, -0.22), (0.34, -0.46), (0.22, -0.64)],
        [(0.48, 0.14), (0.60, 0.40), (0.50, 0.60)],
        [(0.02, 0.08), (-0.06, 0.36), (0.06, 0.52)],
    ]:
        e.line(br, e.dark, 0.10)
        e.line(br, e.deep, 0.065)
        e.line(br[:2], e.main, 0.045)
    # rock chunks thrown up
    for x, y, s in [(-0.70, -0.52, 0.11), (0.64, -0.56, 0.12), (0.76, 0.42, 0.09), (-0.76, 0.52, 0.08)]:
        e.poly([(x - s, y + s * 0.4), (x - s * 0.3, y - s), (x + s, y - s * 0.4), (x + s * 0.7, y + s * 0.7), (x - s * 0.4, y + s)], e.main, e.dark, 0.03)
        e.poly([(x - s * 0.3, y - s), (x + s, y - s * 0.4), (x + s * 0.1, y - s * 0.1)], e.hot)


def em_titan(e):
    # colossus: crown, head, shoulders, arms and a glowing core
    e.poly([(-0.66, 0.62), (-0.80, 0.10), (-0.66, -0.10), (-0.48, 0.06), (-0.40, 0.62)], e.deep, e.dark, 0.04)
    e.poly([(0.66, 0.62), (0.80, 0.10), (0.66, -0.10), (0.48, 0.06), (0.40, 0.62)], e.deep, e.dark, 0.04)
    torso = [(-0.52, 0.62), (-0.60, 0.06), (-0.36, -0.20), (-0.20, -0.34), (0.20, -0.34), (0.36, -0.20), (0.60, 0.06), (0.52, 0.62)]
    e.poly(torso, e.main, e.dark, 0.05)
    e.poly([(-0.52, 0.62), (-0.60, 0.06), (-0.36, -0.20), (-0.20, -0.34), (-0.06, -0.34), (-0.16, 0.10), (-0.10, 0.62)], e.hot)
    e.poly([(0.20, -0.34), (0.36, -0.20), (0.60, 0.06), (0.52, 0.62), (0.10, 0.62), (0.10, 0.10)], e.deep2)
    # shoulders
    e.circ(-0.56, -0.04, 0.20, e.main, e.dark, 0.04)
    e.circ(-0.60, -0.10, 0.11, e.hot)
    e.circ(0.56, -0.04, 0.20, e.main, e.dark, 0.04)
    e.circ(0.52, -0.10, 0.11, e.main2)
    # head + crown
    e.poly([(-0.12, -0.66), (0.0, -0.96), (0.12, -0.66)], e.hot, e.dark, 0.035)
    e.poly([(-0.30, -0.62), (-0.26, -0.86), (-0.12, -0.68)], e.main, e.dark, 0.035)
    e.poly([(0.30, -0.62), (0.26, -0.86), (0.12, -0.68)], e.main, e.dark, 0.035)
    e.poly([(-0.22, -0.66), (-0.24, -0.42), (-0.14, -0.30), (0.14, -0.30), (0.24, -0.42), (0.22, -0.66)], e.main, e.dark, 0.045)
    e.poly([(-0.22, -0.66), (-0.24, -0.42), (-0.14, -0.30), (-0.04, -0.30), (-0.08, -0.66)], e.hot)
    e.line([(-0.12, -0.50), (-0.04, -0.50)], e.core, 0.06)
    e.line([(0.06, -0.50), (0.14, -0.50)], e.core, 0.06)
    # chest core + cracks
    e.poly([(0.0, -0.02), (0.16, 0.20), (0.0, 0.42), (-0.16, 0.20)], e.core)
    e.poly([(0.0, 0.06), (0.09, 0.20), (0.0, 0.34), (-0.09, 0.20)], e.hot)
    e.line([(0.0, 0.42), (0.06, 0.58)], e.core, 0.045)
    e.line([(-0.16, 0.20), (-0.32, 0.28)], e.hot, 0.045)
    e.line([(0.16, 0.20), (0.34, 0.14), (0.42, 0.30)], e.hot, 0.045)


# --------------------------------------------------------------- frost ----
def em_glacier(e):
    e.poly([(0.34, -0.32), (0.74, -0.04), (0.56, 0.68), (0.24, 0.34)], e.deep, e.dark, 0.035)
    e.poly([(0.34, -0.32), (0.74, -0.04), (0.54, 0.06)], e.main)
    t, l, r, b, m = (0.0, -0.90), (-0.46, -0.16), (0.42, -0.16), (0.04, 0.88), (0.06, -0.10)
    e.poly([t, l, m], e.hot)
    e.poly([t, r, m], e.hot)
    e.poly([t, l, m], e.hot)
    e.poly([t, m, r], e.main2)
    e.poly([l, m, b], e.deep)
    e.poly([m, r, b], e.main)
    e.poly([m, r, (0.24, 0.34), b], e.deep2)
    e.line([t, m, b], e.core, 0.05)
    e.line([l, (0.06, 0.10)], e.hot, 0.035)
    e.line([r, (0.06, 0.10)], e.hot, 0.035)
    e.line([(0.06, 0.10), (0.04, 0.88)], e.hot, 0.03)
    e.poly([t, l, b, r], e.main, outline=e.dark, w=0.04)
    e.star4(0.66, -0.58, 0.16, e.core, 0.0)
    e.star4(-0.66, 0.50, 0.13, e.core, 0.0)
    e.star4(-0.70, -0.50, 0.08, e.hot, 0.0)


def em_frostnova(e):
    for k in range(6):
        a = k * math.pi / 3 - math.pi / 2
        dx, dy = math.cos(a), math.sin(a)
        e.line([(dx * 0.16, dy * 0.16), (dx * 0.86, dy * 0.86)], e.core, 0.105)
        for f, bl, col in [(0.44, 0.28, e.hot), (0.68, 0.21, e.core)]:
            bx, by = dx * f, dy * f
            for s in (-1, 1):
                ba = a + s * math.pi / 3
                e.line([(bx, by), (bx + math.cos(ba) * bl, by + math.sin(ba) * bl)], col, 0.08)
    e.star(0.0, 0.0, 0.26, 0.22, 6, -math.pi / 2, e.hot)
    e.circ(0.0, 0.0, 0.14, e.core)
    for k in range(6):
        a = k * math.pi / 3 + math.pi / 6
        e.circ(math.cos(a) * 0.93, math.sin(a) * 0.93, 0.055, e.main)
    e.ring(0.0, 0.0, 0.80, 0.80, e.main, 0.035)


def em_zero(e):
    # frozen ring with hanging icicles around a glowing zero
    e.ring(0.0, -0.02, 0.80, 0.80, e.main, 0.11)
    e.arc(0.0, -0.02, 0.80, 0.80, 190, 330, e.hot, 0.06)
    e.arc(0.0, -0.02, 0.80, 0.80, 20, 80, e.core, 0.05)
    for deg, ln, w in [(48, 0.26, 0.10), (66, 0.38, 0.11), (90, 0.46, 0.12), (114, 0.38, 0.11), (132, 0.26, 0.10)]:
        dx, dy = dirv(deg)
        bx, by = dx * 0.74, -0.02 + dy * 0.74
        tx, ty = dx * (0.74 + ln), -0.02 + dy * (0.74 + ln)
        e.poly([(bx - dy * w, by + dx * w), (tx, ty), (bx + dy * w, by - dx * w)], e.hot, e.dark, 0.03)
        e.line([(bx, by), (tx, ty)], e.core, 0.035)
    e.ring(0.0, -0.06, 0.28, 0.42, e.core, 0.135)
    e.ring(0.0, -0.06, 0.28, 0.42, e.hot, 0.05)
    e.star4(0.62, -0.62, 0.12, e.core, 0.0)
    e.star4(-0.64, -0.56, 0.09, e.hot, 0.0)
    for x, y, r in [(-0.74, 0.30, 0.04), (0.76, 0.26, 0.045), (0.0, 0.84, 0.035)]:
        e.circ(x, y, r, e.hot)


# --------------------------------------------------------------- storm ----
def em_thunder(e):
    e.arc(0.0, 0.0, 0.82, 0.82, 150, 250, e.main, 0.06)
    e.arc(0.0, 0.0, 0.82, 0.82, -50, 40, e.deep, 0.06)
    e.arc(0.0, 0.0, 0.64, 0.64, 30, 110, e.deep, 0.045)
    bolt = [(0.24, -0.94), (-0.36, -0.08), (-0.02, -0.08), (-0.24, 0.94), (0.38, 0.06), (0.04, 0.06), (0.50, -0.40)]
    e.poly(bolt, e.core, e.hot, 0.075)
    e.line([(0.24, -0.94), (-0.36, -0.08)], e.hot, 0.04)
    fork = [(0.36, 0.02), (0.64, 0.34), (0.54, 0.10), (0.78, 0.30), (0.66, 0.22), (0.56, 0.42), (0.30, 0.20)]
    e.poly(fork, e.hot, e.main, 0.04)
    for x, y, r in [(-0.66, -0.34, 0.06), (0.70, -0.46, 0.055), (-0.60, 0.62, 0.05), (0.68, 0.70, 0.04)]:
        e.star4(x, y, r * 1.6, e.core, 0.3)


def em_cyclone(e):
    rows = [(-0.58, 0.66, 0.17), (-0.32, 0.58, 0.16), (-0.06, 0.46, 0.14), (0.18, 0.33, 0.12), (0.40, 0.20, 0.10)]
    for y, rx, ry in rows:
        x0, y0 = CX + (0 - rx) * R, CY + (y - ry) * R
        x1, y1 = CX + (rx) * R, CY + (y + ry) * R
        e.d.ellipse([x0, y0, x1, y1], fill=_c(e.deep))
        e.ring(0.0, y, rx, ry, e.hot, 0.095)
        e.arc(0.0, y, rx, ry, 150, 290, e.core, 0.055)
        e.arc(0.0, y, rx, ry, 10, 70, e.main, 0.055)
    # funnel tail
    e.poly([(-0.16, 0.44), (0.16, 0.44), (0.08, 0.66), (0.16, 0.80), (0.0, 0.92), (-0.10, 0.76), (-0.04, 0.62)], e.hot, e.main, 0.04)
    e.line([(0.0, 0.50), (0.02, 0.74), (-0.06, 0.86)], e.core, 0.04)
    # wind swooshes and debris
    e.arc(-0.04, -0.42, 0.86, 0.52, 160, 220, e.main, 0.055)
    e.arc(0.06, 0.14, 0.78, 0.48, 20, 78, e.main, 0.055)
    e.arc(0.0, -0.08, 0.70, 0.44, 190, 232, e.core, 0.04)
    for x, y, r in [(-0.74, -0.60, 0.05), (0.76, -0.48, 0.045), (-0.60, 0.52, 0.05), (0.70, 0.44, 0.045), (0.46, 0.76, 0.04)]:
        e.poly([(x - r, y), (x, y - r), (x + r, y), (x, y + r)], e.hot)


def em_wrath(e):
    # storm cloud
    cloud = [(-0.46, -0.52, 0.22), (-0.18, -0.64, 0.27), (0.16, -0.58, 0.25), (0.46, -0.50, 0.21)]
    for x, y, r in cloud:
        e.circ(x, y - 0.02, r, e.hot)
    e.poly([(-0.64, -0.52), (0.66, -0.52), (0.62, -0.22), (-0.60, -0.22)], e.main)
    for x, y, r in cloud:
        e.circ(x, y - 0.06, r * 0.82, e.deep)
    e.poly([(-0.56, -0.56), (0.58, -0.56), (0.52, -0.30), (-0.50, -0.30)], e.deep)
    e.circ(-0.44, -0.34, 0.18, e.deep)
    e.circ(-0.16, -0.30, 0.20, e.deep)
    e.circ(0.16, -0.32, 0.19, e.deep)
    e.circ(0.44, -0.36, 0.16, e.deep)
    # main bolt
    b1 = [(0.04, -0.26), (-0.16, 0.08), (0.00, 0.08), (-0.14, 0.62), (0.18, 0.12), (0.02, 0.12), (0.20, -0.26)]
    e.poly(b1, e.core, e.hot, 0.06)
    # side bolts
    b2 = [(-0.38, -0.24), (-0.56, -0.02), (-0.44, -0.02), (-0.60, 0.32), (-0.34, 0.02), (-0.46, 0.02), (-0.28, -0.24)]
    e.poly(b2, e.hot, e.main, 0.045)
    b3 = [(0.40, -0.24), (0.26, 0.00), (0.38, 0.00), (0.26, 0.36), (0.50, 0.04), (0.38, 0.04), (0.56, -0.24)]
    e.poly(b3, e.hot, e.main, 0.045)
    for x, y, r in [(-0.14, 0.66, 0.15), (-0.60, 0.40, 0.10), (0.26, 0.42, 0.10)]:
        e.star4(x, y, r, e.core, 0.0)
    e.line([(-0.74, 0.74), (-0.52, 0.68)], e.hot, 0.04)
    e.line([(0.52, 0.70), (0.76, 0.76)], e.hot, 0.04)


# ------------------------------------------------------------ strength ----
def em_slam(e):
    for x in (-0.50, 0.50):
        e.line([(x, -0.94), (x, -0.58)], e.hot, 0.06)
    e.poly([(-0.26, -0.90), (0.26, -0.90), (0.34, -0.34), (-0.34, -0.34)], e.main, e.dark, 0.045)
    e.poly([(-0.26, -0.90), (-0.04, -0.90), (-0.08, -0.34), (-0.34, -0.34)], e.hot)
    e.poly([(-0.48, -0.36), (0.48, -0.36), (0.50, 0.16), (-0.50, 0.16)], e.main, e.dark, 0.045)
    e.poly([(-0.48, -0.36), (-0.14, -0.36), (-0.22, 0.16), (-0.50, 0.16)], e.hot)
    e.circ(-0.54, -0.06, 0.15, e.main, e.dark, 0.04)
    e.circ(-0.56, -0.10, 0.08, e.hot)
    for x, r in [(-0.36, 0.135), (-0.12, 0.14), (0.12, 0.14), (0.36, 0.135)]:
        e.circ(x, 0.22, r, e.hot, e.dark, 0.04)
        e.circ(x - 0.02, 0.15, r * 0.38, e.core)
    e.star(0.0, 0.62, 0.42, 0.15, 8, 0.0, e.core, e.hot, 0.035)
    e.circ(0.0, 0.62, 0.15, e.hot)
    e.arc(0.0, 0.50, 0.66, 0.50, 30, 150, e.hot, 0.07)
    e.arc(0.0, 0.54, 0.86, 0.58, 35, 145, e.main, 0.055)
    for x, y, r in [(-0.80, 0.40, 0.05), (0.80, 0.40, 0.05), (-0.70, 0.70, 0.04), (0.70, 0.70, 0.04)]:
        e.circ(x, y, r, e.hot)


def em_charge(e):
    for y, x1 in [(-0.50, -0.60), (-0.25, -0.74), (0.0, -0.80), (0.25, -0.74), (0.50, -0.60)]:
        e.line([(-0.92, y), (x1, y)], e.main, 0.065)
        e.line([(-0.92, y), (x1 - 0.16, y)], e.hot, 0.04)
    for i, col in enumerate([e.main, e.hot, e.core]):
        x0 = -0.54 + i * 0.36
        pts = [(x0 - 0.06, -0.66), (x0 + 0.28, 0.0), (x0 - 0.06, 0.66), (x0 + 0.12, 0.66), (x0 + 0.46, 0.0), (x0 + 0.12, -0.66)]
        e.poly(pts, col, e.dark if i == 0 else None, 0.04)
    e.line([(-0.06, -0.66), (0.28, 0.0), (-0.06, 0.66)], e.core, 0.055)
    # dust puffs behind
    for x, y, r in [(-0.78, 0.66, 0.12), (-0.56, 0.74, 0.09), (-0.86, 0.46, 0.07)]:
        e.circ(x, y, r, e.deep2, e.dark, 0.035)
    e.poly([(-0.86, 0.84), (0.80, 0.84), (0.92, 0.94), (-0.96, 0.94)], e.deep)


def em_skyfall(e):
    # three falling streaks
    for x, w, col in [(-0.34, 0.075, e.main), (0.34, 0.075, e.main), (0.0, 0.13, e.hot)]:
        e.poly([(x - w, -0.94), (x + w, -0.94), (x + w * 1.9, 0.06), (x - w * 1.9, 0.06)], col)
    e.line([(0.0, -0.90), (0.0, 0.04)], e.core, 0.04)
    # impact star
    e.star(0.0, 0.30, 0.56, 0.19, 8, -math.pi / 2, e.hot, e.dark, 0.04)
    e.star(0.0, 0.30, 0.40, 0.14, 4, -math.pi / 2, e.core)
    e.circ(0.0, 0.30, 0.17, e.core)
    e.arc(0.0, 0.36, 0.68, 0.44, 28, 152, e.hot, 0.07)
    e.arc(0.0, 0.42, 0.88, 0.52, 32, 148, e.main, 0.055)
    for x, y, r in [(-0.66, 0.10, 0.05), (0.66, 0.10, 0.05), (-0.36, -0.58, 0.045), (0.36, -0.58, 0.045)]:
        e.star4(x, y, r * 1.5, e.hot, 0.2)


EMBLEMS = {
    "meteor": ("fire", em_meteor),
    "nova": ("fire", em_nova),
    "apoc": ("crimson", em_apoc),
    "doom": ("doom", em_doom),
    "boulder": ("earth", em_boulder),
    "spikes": ("earth", em_spikes),
    "quake": ("earth", em_quake),
    "glacier": ("frost", em_glacier),
    "frostnova": ("frost", em_frostnova),
    "zero": ("frost", em_zero),
    "thunder": ("storm", em_thunder),
    "cyclone": ("storm", em_cyclone),
    "wrath": ("storm", em_wrath),
    "slam": ("strength", em_slam),
    "charge": ("strength", em_charge),
    "skyfall": ("strength", em_skyfall),
    "titan": ("strength", em_titan),
}

_cache = {}


def _frame():
    if "frame" not in _cache:
        _cache["frame"] = Image.open(os.path.join(SRC, "template_circle.png")).convert("RGBA").resize((FS, FS), Image.LANCZOS)
    return _cache["frame"]


def _mask():
    if "mask" not in _cache:
        m = Image.new("L", (FS, FS), 0)
        ImageDraw.Draw(m).ellipse([CX - DISC_R, CY - DISC_R, CX + DISC_R, CY + DISC_R], fill=255)
        _cache["mask"] = m
    return _cache["mask"]


def _backdrop(pal):
    """Dark radial gradient disc in the element colour family."""
    im = Image.new("RGBA", (FS, FS), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    steps = 80
    for i in range(steps, 0, -1):
        t = i / steps
        col = _mix(pal["bg"], pal["bgo"], t ** 1.25)
        r = DISC_R * t
        d.ellipse([CX - r, CY - r, CX + r, CY + r], fill=_c(col))
    return im


def make(name):
    """Return the 512 px RGBA skill button (pack frame + unique emblem)."""
    pname, fn = EMBLEMS[name]
    pal = PALETTES[pname]
    e = Em(pal)
    fn(e)
    base = _frame().copy()
    mask = _mask()
    # Backdrop inside the frame disc.
    bd = _backdrop(pal)
    bd.putalpha(mask)
    base = Image.alpha_composite(base, bd)
    # Soft neon halo derived from the emblem art.
    glow = e.art.filter(ImageFilter.GaussianBlur(34))
    ga = glow.split()[3].point(lambda v: min(255, int(v * 1.55)))
    glow.putalpha(ga)
    tight = e.art.filter(ImageFilter.GaussianBlur(9))
    for layer in (glow, glow, tight, e.art):
        cl = Image.new("RGBA", (FS, FS), (0, 0, 0, 0))
        cl.paste(layer, (0, 0), mask)
        base = Image.alpha_composite(base, cl)
    return base.resize((512, 512), Image.LANCZOS)


def review_sheet(path=None):
    names = list(EMBLEMS.keys())
    cols = 6
    rows = (len(names) + cols - 1) // cols
    cell = 256
    sheet = Image.new("RGBA", (cols * cell, rows * cell), (32, 30, 38, 255))
    dr = ImageDraw.Draw(sheet)
    for i, name in enumerate(names):
        im = make(name).resize((cell, cell), Image.LANCZOS)
        x, y = (i % cols) * cell, (i // cols) * cell
        sheet.alpha_composite(im, (x, y))
        dr.rectangle([x, y + cell - 22, x + cell, y + cell], fill=(0, 0, 0, 160))
        dr.text((x + 8, y + cell - 18), name.upper(), fill=(255, 240, 200, 255))
    out = path or os.path.join(ROOT, "dist", "skill_emblems_review.png")
    sheet.convert("RGB").save(out)
    return out


if __name__ == "__main__":
    print(review_sheet())
