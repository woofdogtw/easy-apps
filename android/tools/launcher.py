#!/usr/bin/env python3
"""Makes the foreground of the adaptive launcher icons from the white drawing of each app,
`doc/<app>/icons/original.png`, following the adaptive icon guidelines of Android: the layer is
108dp, the launcher shows at most the middle 72dp, and the drawing stays in the middle 66dp circle.
The drawing is 48dp wide and centered, the same for all apps. The same layer is the monochrome one
of themed icons, which uses only its alpha.

    tools/launcher.py easycashaccount easyhealthrecord easyvocabook
"""

import struct
import sys
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DOC = ROOT.parent / "doc"
LAYER = 108  # dp
WIDTH = 48  # dp, the width of the drawing
DENSITIES = {"mdpi": 1, "hdpi": 1.5, "xhdpi": 2, "xxhdpi": 3, "xxxhdpi": 4}


def load(path):
    """Reads an 8-bit RGBA PNG without interlacing into rows of (r, g, b, a)."""
    data = path.read_bytes()
    i, idat = 8, b""
    while i < len(data):
        (n,) = struct.unpack(">I", data[i : i + 4])
        kind, chunk = data[i + 4 : i + 8], data[i + 8 : i + 8 + n]
        i += 12 + n
        if kind == b"IHDR":
            w, h, depth, color, _, _, interlace = struct.unpack(">IIBBBBB", chunk)
            assert depth == 8 and color == 6 and not interlace, path
        elif kind == b"IDAT":
            idat += chunk
    raw, stride, rows, prev, o = zlib.decompress(idat), w * 4, [], bytearray(w * 4), 0
    for _ in range(h):
        kind, line = raw[o], bytearray(raw[o + 1 : o + 1 + stride])
        o += 1 + stride
        for x in range(stride):
            a = line[x - 4] if x >= 4 else 0
            b = prev[x]
            c = prev[x - 4] if x >= 4 else 0
            if kind == 1:
                v = a
            elif kind == 2:
                v = b
            elif kind == 3:
                v = (a + b) >> 1
            elif kind == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                v = a if pa <= pb and pa <= pc else b if pb <= pc else c
            else:
                v = 0
            line[x] = (line[x] + v) & 255
        rows.append([tuple(line[x : x + 4]) for x in range(0, stride, 4)])
        prev = line
    return rows


def coverage(rows):
    """The coverage of the white drawing, cropped to it. Some cut-out parts have a dark hairline,
    which counts as half."""
    cover = [[q[3] / 255 * (1 if min(q[:3]) > 127 else 0.5) for q in r] for r in rows]
    ys = [y for y, r in enumerate(cover) if any(r)]
    xs = [x for x in range(len(cover[0])) if any(r[x] for r in cover)]
    return [r[xs[0] : xs[-1] + 1] for r in cover[ys[0] : ys[-1] + 1]]


def resample(rows, size, offset, scale):
    """Area average along x into `size` pixels, with the source at `offset` scaled by `scale`;
    returns the result transposed."""
    n, spans = len(rows[0]), []
    for i in range(size):
        a, b = (i - offset) / scale, (i + 1 - offset) / scale
        x, span = max(0, int(a)), []
        while x < min(b, n):
            span.append((x, min(b, x + 1) - max(a, x)))
            x += 1
        spans.append(span)
    out = [[sum(r[x] * f for x, f in s) * scale for s in spans] for r in rows]
    return [list(c) for c in zip(*out)]


def save(path, alpha):
    white = lambda a: (255, 255, 255, min(255, round(a * 255)))
    raw = b"".join(b"\0" + bytes(v for a in row for v in white(a)) for row in alpha)

    def chunk(kind, data):
        crc = zlib.crc32(kind + data) & 0xFFFFFFFF
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", crc)

    size = len(alpha)
    path.write_bytes(
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def make(app):
    cover = coverage(load(DOC / app / "icons" / "original.png"))
    h, w = len(cover), len(cover[0])
    res = ROOT / app / "src" / "main" / "res"
    for name, density in DENSITIES.items():
        size, scale = round(LAYER * density), WIDTH * density / w
        left, top = (size - w * scale) / 2, (size - h * scale) / 2
        columns = resample(cover, size, left, scale)
        alpha = resample(columns, size, top, scale)
        folder = res / f"mipmap-{name}"
        for old in folder.glob("ic_launcher*.webp"):
            old.unlink()
        save(folder / "ic_launcher_foreground.png", alpha)
        print(folder / "ic_launcher_foreground.png", size)


def main():
    for app in sys.argv[1:]:
        make(app)


if __name__ == "__main__":
    main()
