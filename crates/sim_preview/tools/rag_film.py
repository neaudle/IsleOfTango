"""Draws the jointed body of tumble/rag.rs as strips of stick figures.

    cargo test --offline -p sim_preview tumble::rag::tests::film -- --ignored --nocapture > film.txt
    python3 -I crates/sim_preview/tools/rag_film.py film.txt out_dir

One PNG per fall: each frame seen from the side (across the way they fell)
above the same frame seen from overhead. Left limbs are drawn lighter.
"""
import struct
import sys
import zlib

BONES = [(0, 1), (2, 3), (0, 2), (1, 3), (5, 0), (7, 5), (6, 1), (8, 6), (9, 2), (11, 9), (10, 3), (12, 10)]
LEFT = {(5, 0), (7, 5), (9, 2), (11, 9)}
CELL, HIGH, SCALE, WRAP = 190, 200, 85.0, 9


def png(path, width, height, pixels):
    rows = b"".join(b"\0" + bytes(pixels[y * width * 3:(y + 1) * width * 3]) for y in range(height))

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    head = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    with open(path, "wb") as out:
        out.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


def line(pixels, width, height, a, b, colour):
    steps = int(max(abs(b[0] - a[0]), abs(b[1] - a[1]))) + 1
    for i in range(steps + 1):
        x = a[0] + (b[0] - a[0]) * i / steps
        y = a[1] + (b[1] - a[1]) * i / steps
        for dx in (0, 1):
            for dy in (0, 1):
                px, py = int(x) + dx, int(y) + dy
                if 0 <= px < width and 0 <= py < height:
                    at = (py * width + px) * 3
                    pixels[at:at + 3] = bytes(colour)


def main():
    source, out = sys.argv[1], sys.argv[2]
    films = {}
    for row in open(source):
        if not row.startswith("FILM "):
            continue
        parts = row.split()
        numbers = [float(n) for n in parts[3:]]
        films.setdefault(parts[1], []).append((parts[2], [numbers[i:i + 3] for i in range(0, len(numbers), 3)]))
    for name, frames in films.items():
        rows = (len(frames) + WRAP - 1) // WRAP
        width, height = CELL * WRAP, HIGH * 2 * rows
        pixels = bytearray(b"\xf4" * (width * height * 3))
        # Seen across the way they went: the longer of the two ground axes
        # from where the hips began to where they came to rest.
        first = frames[0][1]
        last = [points for label, points in frames if label.startswith('fall')][-1]
        along = 0 if abs(last[0][0] - first[0][0]) > abs(last[0][2] - first[0][2]) else 2
        other = 2 - along
        for n, (label, points) in enumerate(frames):
            left = (n % WRAP) * CELL
            top = (n // WRAP) * HIGH * 2
            ground = top + HIGH - 20
            line(pixels, width, height, (left, ground), (left + CELL - 1, ground), (170, 170, 170))
            line(pixels, width, height, (left, top), (left, top + HIGH * 2 - 1), (215, 215, 215))
            side = lambda p: (left + 40 + p[along] * SCALE, ground - p[1] * SCALE)
            above = lambda p: (left + 40 + p[along] * SCALE, top + HIGH + HIGH / 2 - p[other] * SCALE)
            for view in (side, above):
                for bone in BONES:
                    colour = (150, 170, 220) if bone in LEFT else (40, 50, 90)
                    line(pixels, width, height, view(points[bone[0]]), view(points[bone[1]]), colour)
                neck = [(points[2][i] + points[3][i]) / 2 for i in range(3)]
                line(pixels, width, height, view(neck), view(points[4]), (200, 60, 50))
                hx, hy = view(points[4])
                for k in range(-4, 5):
                    line(pixels, width, height, (hx - 4, hy + k), (hx + 4, hy + k), (200, 60, 50))
        png(f"{out}/rag_{name}.png", width, height, pixels)
        print(name, [label for label, _ in frames])


main()
