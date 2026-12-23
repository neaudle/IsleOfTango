#!/usr/bin/env python3
"""Draw the cast GLBs to PNG contact sheets with no Blender and no GPU.

    python scripts/cast-sheet.py [--out docs/visual/cast]

A small software rasteriser (standard library only) that reads the files the
game loads, places each part at its joint the way crates/sim_preview/src/cast.rs
does, and writes for each design: front, side, three-quarter and raised
game-angle views in colour and as plain black silhouettes, plus the legs at
the two extremes the game's walk swings them to and the seated pose. It also
writes a line-up of all designs in side view at one scale, and the same
line-up at about the size a resident has at street zoom. Use it to compare
whole outlines against the references (privately) at matched views and scale.
"""
import json, math, struct, sys, zlib, pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
CAST = ROOT / "crates/sim_preview/assets/models/tango/cast"
OUT = pathlib.Path(sys.argv[sys.argv.index("--out") + 1]) if "--out" in sys.argv else ROOT / "docs/visual/cast"
ORDER = ["wolf", "fox", "lynx", "bear", "otter", "seal", "dragon", "dragon-swept", "tanny"]
# One resident's colours for the slots the game dresses per resident.
SLOTS = {
    "wolf": {"body": 0x89877f, "pale": 0xcdc5b5, "coat": 0x2f5d62, "cloth": 0x4a443d, "ink": 0x191619},
    "fox": {"body": 0xb65d32, "pale": 0xe9d7b7, "coat": 0x6d7a58, "cloth": 0x4a443d, "ink": 0x191619},
    "lynx": {"body": 0xab8059, "pale": 0xd6be99, "coat": 0x7a4f6a, "cloth": 0x4a443d, "ink": 0x403832},
    "bear": {"body": 0x75503a, "pale": 0xaf8863, "coat": 0x56665a, "cloth": 0x4a443d, "ink": 0x291d1a},
    "otter": {"body": 0x896347, "pale": 0xd3b993, "coat": 0x526969, "cloth": 0x4a443d, "ink": 0x2d221d},
    "seal": {"body": 0x80898a, "pale": 0xbbc1bd, "coat": 0x626488, "cloth": 0x4a443d, "ink": 0x212831},
    "dragon": {"body": 0x426d66, "pale": 0xe1cbaa, "coat": 0xb0503c, "cloth": 0x4a443d, "ink": 0x191619},
    "dragon-swept": {"body": 0x80616e, "pale": 0xe1cbaa, "coat": 0x56665a, "cloth": 0x4a443d, "ink": 0x191619},
    "tanny": {"ink": 0x191619},
}
VIEWS = {"front": (0, 0, 1), "side": (-1, 0, 0), "quarter": (-0.7, 0.25, 0.7), "game": (-0.5, 0.9, 0.6)}
WALK, SIT = 0.62, -1.32  # crates/sim_preview/src/main.rs::animate


def load(name):
    data = (CAST / f"{name}.glb").read_bytes()
    n = struct.unpack_from("<I", data, 12)[0]
    doc, blob = json.loads(data[20:20 + n]), data[20 + n + 8:]

    def acc(i, fmt, size):
        a = doc["accessors"][i]
        v = doc["bufferViews"][a["bufferView"]]
        start = v.get("byteOffset", 0) + a.get("byteOffset", 0)
        step = v.get("byteStride", size)
        return [struct.unpack_from(fmt, blob, start + k * step) for k in range(a["count"])]

    parts = {}
    for node in doc["nodes"]:
        part = node["name"].rsplit("-", 1)[1]
        tris = []
        for prim in doc["meshes"][node["mesh"]]["primitives"]:
            m = doc["materials"][prim["material"]]["name"].split("/")[-1]
            kind, value = m.split(":")
            rgb = int(value, 16) if kind == "hex" else SLOTS[name].get(value.split(".")[0], 0x888888)
            pts = acc(prim["attributes"]["POSITION"], "<3f", 12)
            a = doc["accessors"][prim["indices"]]
            fmt, size = {5123: ("<H", 2), 5125: ("<I", 4), 5121: ("<B", 1)}[a["componentType"]]
            idx = [i[0] for i in acc(prim["indices"], fmt, size)]
            tris += [(pts[idx[k]], pts[idx[k + 1]], pts[idx[k + 2]], rgb) for k in range(0, len(idx), 3)]
        parts[part] = (node.get("translation", [0, 0, 0]), tris)
    return parts


def posed(parts, legs=(0., 0.)):
    """World triangles, with the two legs turned about their hips (radians,
    the game's convention: positive swings the foot back)."""
    out = []
    for part, (pivot, tris) in parts.items():
        a = legs[0] if part == "leg_n" else legs[1] if part == "leg_p" else 0.
        c, s = math.cos(a), math.sin(a)
        for *pts, rgb in tris:
            out.append(([(x + pivot[0], y * c - z * s + pivot[1], y * s + z * c + pivot[2]) for x, y, z in pts], rgb))
    return out


class Canvas:
    def __init__(self, w, h, bg):
        self.w, self.h = w, h
        self.px = [bg] * (w * h)
        self.z = [-1e9] * (w * h)

    def draw(self, tris, eye, centre, span, box, flat):
        """Orthographic view from direction `eye` into box (x0, y0, w, h)."""
        n = math.sqrt(sum(v * v for v in eye))
        f = [v / n for v in eye]
        r = [f[2], 0, -f[0]]
        rn = math.hypot(r[0], r[2]) or 1
        r = [v / rn for v in r]
        u = [f[1] * r[2] - f[2] * r[1], f[2] * r[0] - f[0] * r[2], f[0] * r[1] - f[1] * r[0]]
        x0, y0, bw, bh = box
        k = bw / span
        light = [0.35, 0.8, 0.5]
        ln = math.sqrt(sum(v * v for v in light))
        for pts, rgb in tris:
            q = []
            for p in pts:
                d = [p[i] - centre[i] for i in range(3)]
                q.append((x0 + bw / 2 + k * sum(d[i] * r[i] for i in range(3)),
                          y0 + bh / 2 - k * sum(d[i] * u[i] for i in range(3)),
                          sum(d[i] * f[i] for i in range(3))))
            e1 = [pts[1][i] - pts[0][i] for i in range(3)]
            e2 = [pts[2][i] - pts[0][i] for i in range(3)]
            nm = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]]
            nl = math.sqrt(sum(v * v for v in nm)) or 1
            if sum(nm[i] * f[i] for i in range(3)) < 0:
                nm = [-v for v in nm]
            shade = 0.55 + 0.45 * max(0., sum(nm[i] * light[i] for i in range(3)) / nl / ln)
            col = (0, 0, 0) if flat else tuple(min(255, int(((rgb >> s) & 255) * shade)) for s in (16, 8, 0))
            (ax, ay, az), (bx, by, bz), (cx, cy, cz) = q
            area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
            if abs(area) < 1e-9:
                continue
            for py in range(max(y0, int(min(ay, by, cy))), min(y0 + bh - 1, int(max(ay, by, cy)) + 1) + 1):
                for px in range(max(x0, int(min(ax, bx, cx))), min(x0 + bw - 1, int(max(ax, bx, cx)) + 1) + 1):
                    sx, sy = px + 0.5, py + 0.5
                    w0 = ((bx - sx) * (cy - sy) - (by - sy) * (cx - sx)) / area
                    w1 = ((cx - sx) * (ay - sy) - (cy - sy) * (ax - sx)) / area
                    w2 = 1 - w0 - w1
                    if w0 < 0 or w1 < 0 or w2 < 0:
                        continue
                    depth = w0 * az + w1 * bz + w2 * cz
                    i = py * self.w + px
                    if depth > self.z[i]:
                        self.z[i], self.px[i] = depth, col

    def ground(self, box, y):
        x0, y0, bw, bh = box
        for px in range(x0, x0 + bw):
            i = int(y) * self.w + px
            if self.z[i] == -1e9:
                self.px[i] = (150, 150, 150)

    def save(self, path):
        raw = b"".join(b"\x00" + bytes(c for p in self.px[r * self.w:(r + 1) * self.w] for c in p) for r in range(self.h))
        def chunk(tag, body):
            return struct.pack(">I", len(body)) + tag + body + struct.pack(">I", zlib.crc32(tag + body))
        path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", self.w, self.h, 8, 2, 0, 0, 0))
                         + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    only = sys.argv[sys.argv.index("--only") + 1].split(",") if "--only" in sys.argv else ORDER
    cast = {name: load(name) for name in ORDER}
    T, span, centre = 230, 4.4, (0, 1.25, -0.35)
    for name in only:
        parts = cast[name]
        cols = [(posed(parts), VIEWS[v]) for v in ("front", "side", "quarter", "game")]
        cols += [(posed(parts, (WALK, -WALK)), VIEWS["side"]), (posed(parts, (SIT, SIT)), VIEWS["side"])]
        c = Canvas(T * len(cols), T * 2, (255, 255, 255))
        for row, flat in enumerate((False, True)):
            for k, (tris, eye) in enumerate(cols):
                box = (k * T, row * T, T, T)
                if not flat:
                    for py in range(row * T, row * T + T):
                        for px in range(k * T, k * T + T):
                            c.px[py * c.w + px] = (128, 146, 140)
                c.draw(tris, eye, centre, span, box, flat)
                if eye[1] == 0:
                    c.ground(box, row * T + T / 2 + T / span * centre[1])
        c.save(OUT / f"sheet-{name}.png")
        print("wrote", f"sheet-{name}.png")
    # Line-ups: side view at one scale, then at street zoom (about 13 px per metre).
    gap = 3.4
    for label, k in (("lineup-side", 62), ("lineup-zoom", 13)):
        w, h = int(gap * len(ORDER) * k), int(3.3 * k)
        c = Canvas(w, h * 2, (255, 255, 255))
        for row, flat in enumerate((False, True)):
            if not flat:
                for i in range(w * h):
                    c.px[i] = (128, 146, 140)
            for n, name in enumerate(ORDER):
                box = (int(n * gap * k), row * h, int(gap * k), h)
                c.draw(posed(cast[name]), VIEWS["side"], (0, 1.5, -0.45), gap, box, flat)
        c.save(OUT / f"{label}.png")
        print("wrote", f"{label}.png")


main()
