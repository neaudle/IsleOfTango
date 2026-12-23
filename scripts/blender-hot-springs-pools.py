"""Build Tango's original Hot Springs pool set: thermal pool, overflow basin,
spill channel, entry steps, dry approach and a sod-roofed changing shelter.

Run from BlenderMCP with OUT set to the target directory, or use:
blender -b --factory-startup -P scripts/blender-hot-springs-pools.py -- OUTPUT_DIRECTORY

It writes hot_springs/pools.glb under OUTPUT_DIRECTORY. Then run
python scripts/glb-trim-scenes.py OUTPUT_DIRECTORY/hot_springs/pools.glb
so Preview finds the set at scene index 1 (`hot_springs::SPRINGS_SCENE`) and
no scene lacks a `nodes` list, which Bevy's glTF loader rejects. Everything is built
from primitives here: no imported, generated, paid or textured parts.

Footprint (glTF/Bevy axes, metres, Y up) is the one `src/hot_springs.rs` draws
today, so the model drops in at the same spot:
- origin: the ground under the thermal pool's centre (`pool()` minus 0.7 m);
- thermal pool: radius 6 m, water surface at y = 0.7, rim stones up to ~1.2;
- entry gap and steps on -X (`pose()` walks bank -> bank + 4X -> pool - 3X);
- submerged seat ledge around x = -3, top at y = -0.2 (soakers sit at -0.15);
- spill notch on +X, lip at the waterline, into the overflow basin centred at
  x = +8 (radius 2.7, water at y = 0.35), which drains on along +X;
- dry approach: flagstones from the bank (x = -10, the room position) to the
  steps along the X axis;
- dry shelter beside the bank on +Z (behind the stool at bank + 2Z), its open
  front facing -Z onto the path, roof sloping away from the path.
Foundations, berm and posts run down to y = -0.7 so the set sits into uneven
terrain instead of floating.
"""
import math
import random
from pathlib import Path
import sys

import bmesh
import bpy

POOL_R = 6.0
WATER_Y = 0.7
BASIN = (8.0, 2.7, 0.35)  # centre x, radius, water surface
BANK_X = -10.0
FOOT = -0.7

COLOURS = {
    "basalt": (0x4F4F49, 0.95),
    "basalt_wet": (0x3A3C38, 0.7),
    "pool_floor": (0x2C3833, 0.8),
    "moss": (0x5C6A3D, 0.95),
    "iron_stain": (0xA6612E, 0.9),
    "sinter": (0xD8D0B9, 0.85),
    "flagstone": (0x8F8574, 0.95),
    "earth_berm": (0x5A5041, 0.98),
    "pool_water": (0x478980, 0.24),
    "driftwood": (0x8C8374, 0.92),
    "plank_dark": (0x5D5145, 0.92),
    "sod_roof": (0x55653A, 0.98),
    "towel_red": (0xA3473A, 0.95),
    "towel_teal": (0x4F7F7C, 0.95),
    "rope": (0xD4C4A1, 0.95),
    "boot_rubber": (0x2A2927, 0.8),
    "sign_paint": (0xE7D6A9, 0.9),
}


def srgb(hex_value):
    out = []
    for shift in (16, 8, 0):
        c = ((hex_value >> shift) & 0xFF) / 255.0
        out.append(c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4)
    return tuple(out)


def paint(name, hex_value, roughness):
    material = bpy.data.materials.new("hot_springs_" + name)
    material.diffuse_color = (*srgb(hex_value), 1.0)
    material.use_nodes = True
    bsdf = next(n for n in material.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Base Color"].default_value = material.diffuse_color
    bsdf.inputs["Roughness"].default_value = roughness
    # Project convention: props stay non-metallic (tango_models checks it).
    bsdf.inputs["Metallic"].default_value = 0.0
    return material


def b(x, y, z):
    """Bevy/glTF (x, y up, z toward viewer) -> Blender (x, y, z up)."""
    return (x, -z, y)


class Part:
    """One exported object: a bmesh plus the material names its faces use."""

    def __init__(self, name):
        self.name = name
        self.bm = bmesh.new()
        self.slots = []

    def slot(self, material):
        if material not in self.slots:
            self.slots.append(material)
        return self.slots.index(material)

    def faces(self, verts, quads, material):
        index = self.slot(material)
        vs = [self.bm.verts.new(b(*v)) for v in verts]
        for quad in quads:
            face = self.bm.faces.new([vs[i] for i in quad])
            face.material_index = index

    def box(self, centre, size, material, yaw=0.0, tilt=0.0):
        """Box in Bevy axes: yaw about Y, then tilt about its local X."""
        hx, hy, hz = (s / 2 for s in size)
        cy, sy = math.cos(yaw), math.sin(yaw)
        ct, st = math.cos(tilt), math.sin(tilt)
        verts = []
        for x in (-hx, hx):
            for y in (-hy, hy):
                for z in (-hz, hz):
                    y2, z2 = y * ct - z * st, y * st + z * ct
                    x3, z3 = x * cy + z2 * sy, -x * sy + z2 * cy
                    verts.append((centre[0] + x3, centre[1] + y2, centre[2] + z3))
        quads = [
            (0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1),
            (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3),
        ]
        self.faces(verts, quads, material)

    def plank(self, a, c, width, thick, material, up=(0.0, 1.0, 0.0)):
        """A beam from point a to point c (Bevy axes)."""
        d = [c[i] - a[i] for i in range(3)]
        length = math.sqrt(sum(v * v for v in d))
        t = [v / length for v in d]
        side = cross(t, up)
        if sum(v * v for v in side) < 1e-6:
            side = cross(t, (1.0, 0.0, 0.0))
        side = norm(side)
        n = cross(side, t)
        verts = []
        for end in (a, c):
            for sx, sy in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                verts.append(tuple(
                    end[i] + side[i] * sx * width / 2 + n[i] * sy * thick / 2
                    for i in range(3)
                ))
        quads = [(0, 1, 2, 3), (7, 6, 5, 4)] + [
            (k, 4 + k, 4 + (k + 1) % 4, (k + 1) % 4) for k in range(4)
        ]
        self.faces(verts, quads, material)

    def rock(self, centre, radii, top, bottom, material, rng, yaw=0.0, cap=None):
        """A faceted stone: a jittered icosphere squashed flat on top at `top`
        and sunk to `bottom`. `cap` paints its top faces another colour."""
        index = self.slot(material)
        cap_index = self.slot(cap) if cap else index
        geom = bmesh.ops.create_icosphere(self.bm, subdivisions=1, radius=1.0)
        verts = geom["verts"]
        cy, sy = math.cos(yaw), math.sin(yaw)
        for v in verts:
            x, y, z = v.co.x, v.co.z, -v.co.y  # icosphere in Blender axes -> Bevy
            j = rng.uniform(0.86, 1.12)
            x, z = x * radii[0] * j, z * radii[2] * j
            x, z = x * cy + z * sy, -x * sy + z * cy
            mid = (top + bottom) / 2
            yy = mid + y * (top - bottom) / 2 * 1.7
            yy = max(bottom, min(top - rng.uniform(0.0, 0.04), yy))
            v.co = b(centre[0] + x, yy, centre[2] + z)
        faces = list({f for v in verts for f in v.link_faces})
        bmesh.ops.recalc_face_normals(self.bm, faces=faces)
        for f in faces:
            f.normal_update()
            f.material_index = index
            if cap and f.calc_center_median().z > top - 0.08 and f.normal.z > 0.6:
                f.material_index = cap_index

    def loft_ring(self, rings, material, closed=True, segments=40, start=0.0, sweep=math.tau):
        """Concentric rings [(radius, y, cx, cz)] joined into a surface of revolution."""
        index = self.slot(material)
        count = segments if closed else segments + 1
        grid = []
        for radius, y, cx, cz in rings:
            row = []
            for k in range(count):
                a = start + sweep * k / segments
                row.append(self.bm.verts.new(b(cx + radius * math.cos(a), y, cz + radius * math.sin(a))))
            grid.append(row)
        for r0, r1 in zip(grid, grid[1:]):
            for k in range(segments):
                k2 = (k + 1) % count
                f = self.bm.faces.new((r0[k], r0[k2], r1[k2], r1[k]))
                f.material_index = index

    def disc(self, points, y, material):
        index = self.slot(material)
        vs = [self.bm.verts.new(b(x, y, z)) for x, z in points]
        f = self.bm.faces.new(vs)
        f.material_index = index
        if f.normal.z < 0:
            f.normal_flip()


def cross(a, c):
    return (a[1] * c[2] - a[2] * c[1], a[2] * c[0] - a[0] * c[2], a[0] * c[1] - a[1] * c[0])


def norm(v):
    length = math.sqrt(sum(x * x for x in v))
    return tuple(x / length for x in v)


def circle(cx, cz, radius, segments, clip=None):
    pts = []
    for k in range(segments):
        a = math.tau * k / segments
        x, z = cx + radius * math.cos(a), cz + radius * math.sin(a)
        if clip is not None:
            x = max(x, clip)
        pts.append((x, z))
    # Drop duplicates the clip made.
    out = []
    for p in pts:
        if not out or abs(out[-1][0] - p[0]) + abs(out[-1][1] - p[1]) > 1e-4:
            out.append(p)
    return out


def stonework(rng):
    part = Part("hot_springs_stonework")
    # Earth-and-rubble berm the pool is built up in, shelving into the ground.
    # It stops short of +X, where the overflow basin is dug lower beside it.
    gap = math.radians(28)
    part.loft_ring(
        [(6.2, 0.85, 0, 0), (6.9, 0.55, 0, 0), (7.5, 0.0, 0, 0), (7.9, FOOT, 0, 0)],
        "earth_berm", closed=False, segments=36, start=gap, sweep=math.tau - 2 * gap,
    )
    # On that side a dry-laid retaining wall drops straight to the basin floor.
    part.loft_ring(
        [(6.2, 0.85, 0, 0), (6.45, 0.55, 0, 0), (6.6, FOOT, 0, 0)],
        "basalt", closed=False, segments=8, start=-gap, sweep=2 * gap,
    )
    for sign in (-1, 1):
        a = sign * (gap + 0.04)
        part.rock((7.1 * math.cos(a), 0, 7.1 * math.sin(a)), (0.75, 0, 0.6), 0.75, FOOT * 0.5,
                  "basalt", rng, yaw=-a, cap="moss")
    # Inner lining and floor, dark with mineral film.
    part.loft_ring(
        [(5.75, WATER_Y + 0.08, 0, 0), (5.5, 0.1, 0, 0), (4.8, -0.55, 0, 0)],
        "basalt_wet", segments=40,
    )
    part.disc(circle(0, 0, 4.8, 40), -0.55, "pool_floor")

    # Rim stones, skipping the entry gap on -X and the spill notch on +X.
    count = 30
    for i in range(count):
        a = math.tau * i / count
        deg = math.degrees(a)
        if abs(deg - 180) < 9:
            continue  # entry threshold slab goes here
        x, z = POOL_R * math.cos(a), POOL_R * math.sin(a)
        if deg < 7 or deg > 353:
            continue  # spill lip
        near_spill = deg < 40 or deg > 320
        top = WATER_Y + 0.28 + 0.07 * (i % 4) + rng.uniform(0, 0.08)
        cap = "iron_stain" if near_spill else ("moss" if 100 < deg < 260 and i % 3 else None)
        part.rock(
            (x, 0, z), (0.78, 0, 0.62), top, 0.05, "basalt", rng,
            yaw=-a + rng.uniform(-0.2, 0.2), cap=cap,
        )
    # Spill lip: a long flat stone worn to the waterline, crusted pale.
    part.box((6.0, WATER_Y - 0.12, 0.0), (0.9, 0.24, 0.85), "sinter")
    for zz in (-0.62, 0.62):
        part.rock((6.15, 0, zz), (0.42, 0, 0.32), WATER_Y + 0.12, 0.0, "basalt", rng, cap="iron_stain")
    # Spill channel: a sloped chute from the lip into the basin, stained orange.
    part.plank((5.9, WATER_Y - 0.12, 0.0), (7.15, BASIN[2] - 0.1, 0.0), 0.75, 0.16, "iron_stain")
    part.plank((5.95, WATER_Y - 0.02, 0.0), (7.05, BASIN[2] + 0.02, 0.0), 0.55, 0.06, "pool_water")

    # Overflow basin: lower stone-lined bowl, east of the pool.
    bx, br, by = BASIN
    part.loft_ring(
        [(br + 0.15, by + 0.05, bx, 0), (br + 0.6, -0.1, bx, 0), (br + 1.1, FOOT, bx, 0)],
        "earth_berm", closed=False, segments=20, start=-math.radians(125), sweep=math.radians(250),
    )
    part.loft_ring(
        [(br - 0.15, by + 0.05, bx, 0), (br - 0.5, -0.05, bx, 0)],
        "basalt_wet", closed=False, segments=20, start=-math.radians(100), sweep=math.radians(200),
    )
    part.disc(circle(bx, 0, br - 0.5, 24, clip=6.7), -0.05, "iron_stain")
    for i in range(12):
        a = math.tau * i / 12
        x, z = bx + br * math.cos(a), br * math.sin(a)
        if x < 6.7 or i == 0:
            continue  # inside the pool wall, or the outflow notch
        part.rock(
            (x, 0, z), (0.6, 0, 0.5), by + 0.22 + 0.06 * (i % 3), FOOT * 0.6, "basalt", rng,
            yaw=-a, cap="sinter" if i in (1, 11) else ("moss" if i in (4, 8) else None),
        )
    # Outflow runnel draining on +X, rust and pale crust where it has run for years.
    part.box((11.6, -0.12, 0.0), (2.0, 0.2, 0.7), "iron_stain")
    part.plank((10.5, by - 0.02, 0.0), (12.6, -0.02, 0.0), 0.4, 0.04, "pool_water")
    for zz in (-0.5, 0.5):
        for x in (11.0, 12.0):
            part.rock((x, 0, zz), (0.45, 0, 0.3), 0.2, FOOT * 0.5, "basalt", rng, yaw=0.3 * zz, cap="sinter")

    # Submerged seat ledge on the -X side where soakers sit (spot x = -3).
    for k in range(5):
        a = math.radians(152 + 14 * k)
        x, z = 3.4 * math.cos(a), 3.4 * math.sin(a)
        part.box((x, -0.38, z), (1.1, 0.36, 1.5), "basalt_wet", yaw=-a)

    # Entry: steps up the berm, a threshold slab across the rim, steps down in.
    steps = [
        (-8.0, 0.14), (-7.4, 0.38), (-6.85, 0.62),  # dry side, up
        (-6.2, 0.86),  # threshold on the rim
        (-5.5, 0.42), (-4.9, 0.12), (-4.3, -0.18),  # wet side, down
    ]
    for k, (x, top) in enumerate(steps):
        material = "flagstone" if x < -6.5 else ("moss" if k == 3 else "basalt_wet")
        depth = 0.62
        part.box((x, (top + FOOT) / 2, rng.uniform(-0.04, 0.04)), (depth, top - FOOT, 1.6 - 0.05 * k), material,
                 yaw=rng.uniform(-0.04, 0.04))
    # Cheek stones flanking the threshold.
    for zz in (-1.05, 1.05):
        part.rock((-6.0, 0, zz), (0.55, 0, 0.42), WATER_Y + 0.5, 0.0, "basalt", rng, cap="moss")

    # Dry approach: flagstones from the bank along the path.
    for k, x in enumerate([-12.0, -11.0, -10.0, -9.05]):
        w = 0.85 + rng.uniform(0, 0.15)
        part.box((x + rng.uniform(-0.05, 0.05), -0.1, rng.uniform(-0.12, 0.12)),
                 (w, 0.34, 1.45 + rng.uniform(0, 0.25)), "flagstone", yaw=rng.uniform(-0.18, 0.18))
    return part


def shelter(rng):
    part = Part("hot_springs_shelter")
    # Lean-to on +Z of the bank: x -12.1..-8.9, z 2.5..4.3, open to -Z.
    x0, x1, z0, z1 = -12.1, -8.9, 2.5, 4.3
    front_h, back_h = 2.35, 1.9
    # Stone footings and driftwood posts.
    for x in (x0 + 0.1, x1 - 0.1):
        for z, h in ((z0 + 0.1, front_h), (z1 - 0.1, back_h)):
            part.box((x, -0.25, z), (0.42, 0.9, 0.42), "basalt")
            part.box((x, h / 2 + 0.1, z), (0.16, h, 0.16), "driftwood", yaw=rng.uniform(-0.1, 0.1))
    # Back wall: vertical weathered planks, alternating tones.
    n = 11
    for k in range(n):
        x = x0 + 0.15 + (x1 - x0 - 0.3) * (k + 0.5) / n
        part.box((x, back_h / 2 + 0.05, z1 - 0.05), ((x1 - x0 - 0.3) / n - 0.02, back_h - 0.1, 0.05),
                 "plank_dark" if k % 3 == 1 else "driftwood")
    # Side walls (wind screens), half height at the front.
    for x in (x0 + 0.05, x1 - 0.05):
        for k in range(4):
            z = z0 + 0.25 + (z1 - z0 - 0.4) * (k + 0.5) / 4
            h = back_h - 0.1 + (front_h - back_h) * (1 - (k + 0.5) / 4) * 0.2
            part.box((x, h / 2 + 0.05, z), (0.05, h, (z1 - z0 - 0.4) / 4 - 0.02),
                     "driftwood" if k % 2 else "plank_dark")
    # Roof: rafters, plank deck and turf, falling away from the path.
    slope = math.atan2(front_h - back_h, z1 - z0)
    for x in (x0, (x0 + x1) / 2, x1):
        part.plank((x, front_h + 0.12, z0 - 0.3), (x, back_h + 0.12, z1 + 0.3), 0.12, 0.14, "driftwood")
    cz, cy = (z0 + z1) / 2, (front_h + back_h) / 2 + 0.24
    part.box((( x0 + x1) / 2, cy, cz), (x1 - x0 + 0.5, 0.08, z1 - z0 + 0.7), "plank_dark", tilt=slope)
    part.box(((x0 + x1) / 2, cy + 0.15, cz), (x1 - x0 + 0.3, 0.22, z1 - z0 + 0.5), "sod_roof", tilt=slope)
    # Bench along the back wall.
    part.box(((x0 + x1) / 2, 0.45, z1 - 0.4), (x1 - x0 - 0.5, 0.07, 0.42), "driftwood")
    for x in (x0 + 0.5, (x0 + x1) / 2, x1 - 0.5):
        part.box((x, 0.21, z1 - 0.4), (0.1, 0.42, 0.36), "plank_dark")
    # Peg rail with two towels drying, and a third folded on the bench.
    part.box(((x0 + x1) / 2, 1.55, z1 - 0.1), (x1 - x0 - 0.4, 0.08, 0.05), "plank_dark")
    for x, colour in ((-11.3, "towel_red"), (-10.6, "towel_teal")):
        part.box((x, 1.53, z1 - 0.15), (0.05, 0.05, 0.12), "driftwood")
        part.box((x, 1.2, z1 - 0.19), (0.46, 0.66, 0.03), colour, tilt=0.05)
    part.box((-9.6, 0.52, z1 - 0.42), (0.42, 0.08, 0.3), "towel_teal")
    # Boots left under the bench, toes out.
    for x in (-11.55, -11.3):
        part.box((x, 0.1, z1 - 0.65), (0.13, 0.2, 0.3), "boot_rubber")
        part.box((x, 0.26, z1 - 0.58), (0.12, 0.2, 0.14), "boot_rubber")
    # Plank floor so feet stay out of the mud.
    for k in range(5):
        x = x0 + 0.3 + (x1 - x0 - 0.6) * (k + 0.5) / 5
        part.box((x, 0.03, (z0 + z1) / 2), ((x1 - x0 - 0.6) / 5 - 0.03, 0.06, z1 - z0 - 0.3), "driftwood")
    # Wooden bucket and dipper by the door, for rinsing before going in.
    part.loft_ring([(0.2, 0.0, -9.4, 2.85), (0.23, 0.38, -9.4, 2.85), (0.2, 0.38, -9.4, 2.85),
                    (0.18, 0.05, -9.4, 2.85)], "plank_dark", segments=10)
    part.disc(circle(-9.4, 2.85, 0.18, 10), 0.3, "pool_water")
    part.plank((-9.4, 0.38, 2.85), (-9.05, 0.6, 2.6), 0.04, 0.03, "driftwood")

    # Hand-lettered notice board with a soak thermometer, by the steps.
    sx, sz = -7.9, -1.35
    part.box((sx, 0.6, sz), (0.1, 1.5, 0.1), "driftwood")
    part.box((sx, 1.25, sz + 0.06), (0.7, 0.45, 0.04), "sign_paint", yaw=math.pi / 2 - 0.25)
    for k in range(3):
        part.box((sx + 0.01, 1.36 - 0.1 * k, sz + 0.085), (0.5 - 0.12 * k, 0.03, 0.01), "plank_dark",
                 yaw=math.pi / 2 - 0.25)
    part.box((sx - 0.25, 1.24, sz + 0.09), (0.04, 0.32, 0.015), "towel_red", yaw=math.pi / 2 - 0.25)

    # Rope handrail on the steps, between driftwood stakes.
    stakes = [(-8.2, 0.9), (-6.6, 0.95), (-5.0, 0.95)]
    tops = []
    for x, z in stakes:
        ground = -0.2 if x < -7 else (0.6 if x < -5.5 else -0.1)
        top = ground + 1.05 if x < -5.5 else 1.35
        part.box((x, (top + FOOT) / 2, z), (0.1, top - FOOT, 0.1), "driftwood")
        tops.append((x, top - 0.08, z))
    for a, c in zip(tops, tops[1:]):
        mid = ((a[0] + c[0]) / 2, (a[1] + c[1]) / 2 - 0.12, (a[2] + c[2]) / 2)
        part.plank(a, mid, 0.035, 0.035, "rope")
        part.plank(mid, c, 0.035, 0.035, "rope")
    return part


def water(rng):
    part = Part("hot_springs_water")
    part.disc(circle(0, 0, 5.78, 40), WATER_Y, "pool_water")
    bx, br, by = BASIN
    part.disc(circle(bx, 0, br - 0.15, 24, clip=6.6), by, "pool_water")
    return part


def build(out):
    if bpy.context.mode != "OBJECT":
        raise RuntimeError("Exit Blender's current edit operation before exporting.")
    target = Path(out) / "hot_springs" / "pools.glb"
    target.parent.mkdir(parents=True, exist_ok=True)
    selected = list(bpy.context.selected_objects)
    active = bpy.context.view_layer.objects.active
    collection = bpy.data.collections.new("Tango hot springs pools export")
    bpy.context.scene.collection.children.link(collection)
    materials = {name: paint(name, *spec) for name, spec in COLOURS.items()}

    rng = random.Random(1907)  # fixed so the export is repeatable
    objects, meshes = [], []
    for part in (stonework(rng), water(rng), shelter(rng)):
        bm = part.bm
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
        bm.normal_update()
        mesh = bpy.data.meshes.new(part.name)
        bm.to_mesh(mesh)
        bm.free()
        for name in part.slots:
            mesh.materials.append(materials[name])
        for poly in mesh.polygons:
            poly.use_smooth = False
        obj = bpy.data.objects.new(part.name, mesh)
        collection.objects.link(obj)
        objects.append(obj)
        meshes.append(mesh)

    for other in bpy.context.selected_objects:
        other.select_set(False)
    for obj in objects:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = objects[0]
    keep = globals().get("KEEP")
    try:
        bpy.ops.export_scene.gltf(
            filepath=str(target),
            export_format="GLB",
            use_selection=True,
            use_active_scene=True,
            export_yup=True,
            export_apply=True,
            export_materials="EXPORT",
            export_animations=False,
        )
    finally:
        if not keep:
            for obj in objects:
                bpy.data.objects.remove(obj)
            for mesh in meshes:
                bpy.data.meshes.remove(mesh)
            for material in materials.values():
                bpy.data.materials.remove(material)
            bpy.data.collections.remove(collection)
        for other in selected:
            if other.name in bpy.data.objects:
                other.select_set(True)
        if active and active.name in bpy.data.objects:
            bpy.context.view_layer.objects.active = active
    return target


if __name__ == "__main__":
    out = globals().get("OUT")
    if out is None and "--" in sys.argv:
        out = sys.argv[sys.argv.index("--") + 1]
    if out is None:
        raise SystemExit("set OUT or pass an output directory after --")
    print(build(out))
