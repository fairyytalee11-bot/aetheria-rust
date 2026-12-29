#!/usr/bin/env python3
"""Pack the fantasy button pack into assets/buttons/atlas.bin for the game UI.

Reads the PNG files in assets/buttons/buttons/ (the original pack) and writes:
  assets/buttons/atlas.bin  - "AAT1", u16 width, u16 height, zlib(RGBA8 rows)
  assets/buttons/atlas.json - sprite names with pixel rects (reference only)

Round pack icons are scaled to 192 px. Every skill button is a unique emblem
drawn on the pack's template_circle frame by tools/skill_emblems.py, so each
skill has its own pictogram in its element colour family. The blank menu
plate is also turned into a warm gold "on" plate for active buttons.
"""
import json
import os
import struct
import zlib

from PIL import Image

import skill_emblems

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "assets", "buttons", "buttons")
OUT_BIN = os.path.join(ROOT, "assets", "buttons", "atlas.bin")
OUT_JSON = os.path.join(ROOT, "assets", "buttons", "atlas.json")

CELL = 192
ATLAS_W = 1504
ATLAS_H = 1560

# Skill order inside the atlas (5 columns from y = 784). Each name is an emblem
# in tools/skill_emblems.py.
SKILL_ORDER = [
    "meteor",
    "nova",
    "apoc",
    "doom",
    "boulder",
    "spikes",
    "quake",
    "glacier",
    "frostnova",
    "zero",
    "thunder",
    "cyclone",
    "wrath",
    "slam",
    "charge",
    "skyfall",
    "titan",
]

CIRCULAR = [
    ("btn_attack", "btn_attack.png"),
    ("btn_jump", "btn_jump.png"),
    ("btn_run", "btn_run.png"),
    ("btn_heal", "btn_heal.png"),
    ("btn_teleport", "btn_teleport.png"),
    ("elem_fire", "skill_fire.png"),
    ("elem_earth", "skill_earth.png"),
    ("elem_ice", "skill_ice.png"),
    ("elem_storm", "skill_lightning.png"),
    ("elem_strength", "skill_light.png"),
    ("skill_air", "skill_air.png"),
    ("skill_dark", "skill_dark.png"),
    ("skill_water", "skill_water.png"),
    ("template_circle", "template_circle.png"),
    ("template_square", "template_square.png"),
]

# Menu plates carry baked text, so the left gem medallion is cropped from each
# one and drawn on the blank template_rect plate with the game's own label.
MINS = [
    ("min_play", "menu_resume.png"),
    ("min_pause", "menu_pause.png"),
    ("min_quit", "menu_quit.png"),
    ("min_settings", "menu_settings.png"),
    ("min_options", "menu_options.png"),
    ("min_restart", "menu_restart.png"),
    ("min_shop", "menu_shop.png"),
    ("min_main", "menu_main_menu.png"),
]


def clamp(v, lo, hi):
    return max(lo, min(hi, v))


def plate_on(im):
    """Turn the dark blank plate body into a warm polished gold plate.

    Caps and bright ornaments keep their original pixels; the dark glass body
    takes a clean gold gradient with the original gloss streaks kept as shade.
    """
    out = im.copy()
    px = out.load()
    w, h = out.size
    for y in range(h):
        t = clamp((y - 26.0) / 204.0, 0.0, 1.0)
        if t < 0.5:
            k = t / 0.5
            gold = (255 + (241 - 255) * k, 228 + (196 - 228) * k, 164 + (108 - 164) * k)
        else:
            k = (t - 0.5) / 0.5
            gold = (241 + (205 - 241) * k, 196 + (144 - 196) * k, 108 + (50 - 108) * k)
        for x in range(w):
            r, g, b, a = px[x, y]
            if a == 0:
                continue
            mx = max(r, g, b)
            mn = min(r, g, b)
            sat = 0.0 if mx == 0 else (mx - mn) / mx
            v = mx / 255.0
            if sat > 0.40 and v > 0.52:
                continue  # gold caps, trim and gems keep their original pixels
            lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0
            shade = clamp(0.74 + lum * 1.05, 0.62, 1.12)
            px[x, y] = (
                int(clamp(gold[0] * shade, 0, 255)),
                int(clamp(gold[1] * shade, 0, 255)),
                int(clamp(gold[2] * shade, 0, 255)),
                a,
            )
    return out


def load(name):
    return Image.open(os.path.join(SRC, name)).convert("RGBA")


def main():
    atlas = Image.new("RGBA", (ATLAS_W, ATLAS_H), (0, 0, 0, 0))
    sprites = {}

    # White texel block: untextured UI geometry samples this and keeps its colour.
    atlas.paste((255, 255, 255, 255), (0, 0, 8, 8))

    def put(name, im, x, y):
        atlas.alpha_composite(im, (x, y))
        sprites[name] = [x, y, im.width, im.height]

    # Round icons: 4 x 4 grid of 192 px cells at (8, 8).
    for i, (name, fname) in enumerate(CIRCULAR):
        im = load(fname).resize((CELL, CELL), Image.LANCZOS)
        put(name, im, 8 + (i % 4) * CELL, 8 + (i // 4) * CELL)

    # Unique skill emblems: 5 columns from y = 784.
    for i, name in enumerate(SKILL_ORDER):
        im = skill_emblems.make(name).resize((CELL, CELL), Image.LANCZOS)
        put("skill_" + name, im, 8 + (i % 5) * CELL, 784 + (i // 5) * CELL)

    # Blank rectangular plates at 512 x 128: normal and lit gold.
    plate = load("template_rect.png").resize((512, 128), Image.LANCZOS)
    put("template_rect", plate, 980, 8)
    put("template_rect_on", plate_on(plate), 980, 144)

    # Mini medallions cropped from the menu plates (132 px crop kept at 128 px).
    for i, (name, fname) in enumerate(MINS):
        im = load(fname).crop((66, 62, 198, 194)).resize((128, 128), Image.LANCZOS)
        put(name, im, 980 + (i % 4) * 128, 280 + (i // 4) * 128)

    raw = atlas.tobytes()
    comp = zlib.compress(raw, 9)
    with open(OUT_BIN, "wb") as f:
        f.write(b"AAT1")
        f.write(struct.pack("<HH", ATLAS_W, ATLAS_H))
        f.write(comp)
    with open(OUT_JSON, "w") as f:
        json.dump({"width": ATLAS_W, "height": ATLAS_H, "sprites": sprites}, f, indent=1)
    print(f"atlas {ATLAS_W}x{ATLAS_H}: raw {len(raw)} bytes, compressed {len(comp)} bytes")
    sheet = Image.new("RGBA", (ATLAS_W, ATLAS_H), (38, 34, 44, 255))
    sheet.alpha_composite(atlas)
    sheet.convert("RGB").save(os.path.join(ROOT, "dist", "button_atlas_review.png"))


if __name__ == "__main__":
    main()
