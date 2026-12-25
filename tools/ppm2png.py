#!/usr/bin/env python3
"""Convert a binary PPM (P6) to PNG without third-party modules."""
import struct
import sys
import zlib


def read_ppm(path):
    data = open(path, "rb").read()
    parts = data.split(b"\n", 3)
    if parts[0] != b"P6":
        raise SystemExit("not a P6 PPM")
    w, h = map(int, parts[1].split())
    body = parts[3]
    return w, h, body


def write_png(path, w, h, rgb):
    raw = bytearray()
    stride = w * 3
    for y in range(h):
        raw.append(0)
        raw.extend(rgb[y * stride:(y + 1) * stride])

    def chunk(tag, payload):
        c = struct.pack(">I", len(payload)) + tag + payload
        return c + struct.pack(">I", zlib.crc32(tag + payload) & 0xFFFFFFFF)

    png = b"\x89PNG\r\n\x1a\n"
    png += chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(bytes(raw), 9))
    png += chunk(b"IEND", b"")
    open(path, "wb").write(png)


for src in sys.argv[1:]:
    dst = src[:-4] + ".png"
    w, h, rgb = read_ppm(src)
    write_png(dst, w, h, rgb)
    print("wrote", dst, w, h)
