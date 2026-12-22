"""Original Lantern Bay service vehicles for Isle of Tango, authored with Blender MCP.

Set OUT_DIR (a directory) in BlenderMCP, or run
    blender -b -P scripts/blender-service-vehicles.py -- OUT_DIR
Append --rides for the shared motorcycle and ATV, or --plane for the island freighter.
By default writes three GLBs in the depot truck's scale and style
(scripts/blender-depot-truck.py): metres, origin on the road under the middle
of the vehicle, forward +Z and up +Y in the exported glTF, eight-sided tyres
with flat faces on the road.

- bay_shuttle.glb: the long blue ridge shuttle, cream waist and roof lip, an
  amber destination board, tinted glass all round and a dark seat back behind
  each of the seven head positions in src/services.rs.
- works_van.glb: the orange works van, a crew cab with tinted side glass and
  an amber beacon, a steel-decked flatbed (deck top 0.85 m) with low rails and
  a headache rack. The bed is left clear for the preview's pole and toolbox.
- care_van.glb: the white care van, a tall body with a green band, a green
  cross on each side and the back doors, tinted glass over the driver and the
  two rear seats.

The preview (src/services.rs) adds the heads and the works van's load at its
own anchors; the glass is translucent so the heads read from outside.
Every part is written in Bevy axes (x right, y up, z forward) and converted to
Blender's Z-up, -Y-forward frame on the way in.
"""
import math
import sys
from pathlib import Path

import bpy


def srgb(hex_rgb):
    def lin(c):
        c /= 255.0
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4

    return tuple(lin((hex_rgb >> s) & 0xFF) for s in (16, 8, 0))


# (name, colour, alpha). Glass is the only translucent paint.
PAINTS = [
    ("Shuttle blue", 0x2F6FB3, 1.0),
    ("Works orange", 0xE0782A, 1.0),
    ("Care white", 0xEEEEEA, 1.0),
    ("Care green", 0x2F9E5A, 1.0),
    ("Cream trim", 0xE7D6A9, 1.0),
    ("Tinted glass", 0x2C3B45, 0.28),
    ("Tyre rubber", 0x262928, 1.0),
    ("Chassis and trim", 0x3B3F3E, 1.0),
    ("Cabin dark", 0x24282A, 1.0),
    ("Steel deck", 0x6D7377, 1.0),
    ("Lamp glass", 0xF4EAD0, 1.0),
    ("Tail lamp", 0xA8432F, 1.0),
    ("Amber lamp", 0xFFB52E, 1.0),
]
(BLUE, ORANGE, WHITE, GREEN, CREAM, GLASS, RUBBER, DARK, CABIN, STEEL, LAMP,
 TAIL, AMBER) = range(len(PAINTS))


class Soup:
    def __init__(self):
        self.v, self.f, self.m = [], [], []

    def add(self, verts, faces, mat, inside=None):
        """Every part is convex, so each face is turned to point away from the
        part's centre (or from `inside` for single panels)."""
        base = len(self.v)
        if inside is None:
            inside = [sum(c) / len(verts) for c in zip(*verts)]
        for face in faces:
            pts = [verts[i] for i in face]
            normal = [0.0, 0.0, 0.0]
            for k, a in enumerate(pts):
                b = pts[(k + 1) % len(pts)]
                normal[0] += (a[1] - b[1]) * (a[2] + b[2])
                normal[1] += (a[2] - b[2]) * (a[0] + b[0])
                normal[2] += (a[0] - b[0]) * (a[1] + b[1])
            mid = [sum(c) / len(pts) for c in zip(*pts)]
            if sum(n * (m - c) for n, m, c in zip(normal, mid, inside)) < 0:
                face = tuple(reversed(face))
            self.f.append(tuple(base + i for i in face))
            self.m.append(mat)
        # Bevy (x, y up, z forward) -> Blender (x, -z, y), a proper rotation.
        self.v += [(x, -z, y) for x, y, z in verts]

    def box(self, lo, hi, mat, skip=()):
        (x0, y0, z0), (x1, y1, z1) = lo, hi
        verts = [
            (x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0),
            (x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1),
        ]
        faces = {
            "back": (0, 3, 2, 1), "front": (4, 5, 6, 7),
            "bottom": (0, 1, 5, 4), "top": (3, 7, 6, 2),
            "left": (0, 4, 7, 3), "right": (1, 2, 6, 5),
        }
        self.add(verts, [f for k, f in faces.items() if k not in skip], mat)

    def mirror(self, lo, hi, mat):
        """A box on the right side (+x) and its twin on the left."""
        self.box(lo, hi, mat)
        self.box((-hi[0], lo[1], lo[2]), (-lo[0], hi[1], hi[2]), mat)

    def prism_x(self, x0, x1, profile, mat):
        """Extrude a convex side profile [(z, y), ...] across x0..x1."""
        n = len(profile)
        verts = [(x0, y, z) for z, y in profile] + [(x1, y, z) for z, y in profile]
        sides = [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)]
        self.add(verts, sides, mat)
        self.add(verts, [tuple(reversed(range(n))), tuple(range(n, 2 * n))], mat)

    def slab(self, x0, x1, a, b, t, mat):
        """A thin panel across x0..x1 between side points a=(z, y) and
        b=(z, y), `t` thick towards -z: a raked windscreen."""
        (za, ya), (zb, yb) = a, b
        self.prism_x(x0, x1, [(za, ya), (zb, yb), (zb - t, yb), (za - t, ya)], mat)

    def wheel(self, cx, cz, side, radius=0.42, width=0.28, sides=8):
        """An eight-sided tyre with a flat face on the road, plus a cream hub."""
        x_out = cx + side * width / 2
        x_in = cx - side * width / 2
        r = radius / math.cos(math.pi / sides)  # apothem = radius: flat on y = 0
        ring = [
            (cz + r * math.sin(math.tau * (i + 0.5) / sides),
             radius - r * math.cos(math.tau * (i + 0.5) / sides))
            for i in range(sides)
        ]
        self.prism_x(min(x_in, x_out), max(x_in, x_out), ring, RUBBER)
        hub = 0.13
        h = 0.03 * side
        self.box(
            (min(x_out, x_out + h), radius - hub, cz - hub),
            (max(x_out, x_out + h), radius + hub, cz + hub),
            CREAM,
        )

    def wheels(self, front, rear):
        for side in (-1, 1):
            for cz in (front, rear):
                self.wheel(side * 0.84, cz, side)

    def seat_back(self, x, z_head, y0, y1=1.85, width=0.6):
        """A dark seat back just behind a head at (x, 1.75, z_head)."""
        z = z_head - 0.26
        self.box((x - width / 2, y0, z - 0.08), (x + width / 2, y1, z), CABIN)
        self.box((x - width / 2, y0, z + 0.0), (x + width / 2, y0 + 0.08, z + 0.42), CABIN)


def shuttle(s):
    """5.4 m long, 2.0 m wide at the mirrors, 2.5 m to the destination board.
    Heads (src/services.rs) at x = +/-0.5, y = 1.75 and z = 1.7, 0.7, -0.4,
    -1.5 sit in the glass band between the 1.42 m sill and the 2.08 m roof."""
    L = 2.7
    s.box((-0.6, 0.34, -2.55), (0.6, 0.56, 2.55), DARK)
    s.wheels(1.95, -1.95)
    # Lower body: full width above the tyres, narrower between them.
    s.box((-0.95, 0.88, -L), (0.95, 1.42, L), BLUE)
    s.box((-0.68, 0.54, -L + 0.05), (0.68, 0.88, L - 0.05), BLUE)
    s.mirror((0.68, 0.84, -2.5), (0.98, 0.90, -1.4), DARK)
    s.mirror((0.68, 0.84, 1.4), (0.98, 0.90, 2.5), DARK)
    # Cream waist stripe and sill rail.
    s.mirror((0.95, 1.06, -L), (0.965, 1.14, L), CREAM)
    s.box((-0.98, 1.06, L), (0.98, 1.14, L + 0.015), CREAM)
    s.mirror((0.9, 1.40, -L), (0.97, 1.46, L), CREAM)
    # Dark cabin floor and a seat back behind every head.
    s.box((-0.9, 1.42, -2.62), (0.9, 1.44, 2.62), CABIN)
    s.seat_back(-0.5, 1.7, 1.44)
    for z in (0.7, -0.4, -1.5):
        for x in (-0.5, 0.5):
            s.seat_back(x, z, 1.44)
    # A low dash in front of the driver.
    s.box((-0.88, 1.44, 2.3), (0.88, 1.62, 2.6), CABIN)
    # Window pillars, clear of every head row.
    for z0, z1 in ((2.56, 2.7), (1.16, 1.26), (0.08, 0.18), (-1.0, -0.9),
                   (-2.12, -2.02), (-2.7, -2.56)):
        s.mirror((0.9, 1.46, z0), (0.97, 2.08, z1), BLUE)
    # Tinted glass: two thin sides, the windscreen and the back.
    s.mirror((0.92, 1.46, -2.56), (0.95, 2.08, 2.56), GLASS)
    s.box((-0.9, 1.46, 2.64), (0.9, 2.08, 2.68), GLASS)
    s.box((-0.9, 1.46, -2.68), (0.9, 2.08, -2.64), GLASS)
    # Roof with a cream lip and the amber destination board up front.
    s.box((-0.97, 2.08, -2.72), (0.97, 2.22, 2.72), BLUE)
    s.mirror((0.96, 2.06, -2.72), (0.985, 2.11, 2.72), CREAM)
    s.box((-0.62, 2.22, 2.38), (0.62, 2.26, 2.6), DARK)
    s.box((-0.6, 2.26, 2.48), (0.6, 2.5, 2.56), AMBER)
    # Front: bumper, grille and lamps; mirrors out to 2.0 m.
    s.box((-0.98, 0.44, L - 0.04), (0.98, 0.64, L + 0.02), DARK)
    s.box((-0.4, 0.92, L), (0.4, 1.1, L + 0.02), DARK)
    s.mirror((0.55, 0.92, L), (0.85, 1.06, L + 0.02), LAMP)
    s.mirror((0.97, 1.7, 2.5), (1.0, 2.0, 2.58), DARK)
    # Rear: bumper and tail lamps.
    s.box((-0.98, 0.44, -L - 0.02), (0.98, 0.64, -L + 0.04), DARK)
    s.mirror((0.6, 0.98, -L - 0.02), (0.85, 1.12, -L), TAIL)


def works(s):
    """4.5 m long, 2.0 m wide at the mirrors, 2.16 m to the beacon. Crew
    heads at x = +/-0.45, y = 1.65, z = 1.35 in the cab; the bed deck top is
    0.85 m and |x| < 0.9, -2.2 < z < 0.4 is left clear for the load."""
    L = 2.25
    s.box((-0.55, 0.34, -2.1), (0.55, 0.56, 2.1), DARK)
    s.wheels(1.55, -1.55)
    # Cab lower body with a short raked nose.
    s.prism_x(-0.95, 0.95, [(0.48, 0.88), (L - 0.05, 0.88), (L, 1.1),
                            (L - 0.12, 1.32), (0.48, 1.32)], ORANGE)
    s.box((-0.68, 0.54, 0.5), (0.68, 0.88, L - 0.1), ORANGE)
    s.mirror((0.68, 0.84, 0.95), (0.98, 0.9, 2.15), DARK)
    s.mirror((0.95, 1.04, 0.5), (0.965, 1.1, L - 0.08), CREAM)
    # Cab inside: floor, dash, seat backs behind both crew.
    s.box((-0.9, 1.32, 0.56), (0.9, 1.34, 2.0), CABIN)
    s.box((-0.88, 1.34, 1.8), (0.88, 1.5, 2.02), CABIN)
    for x in (-0.45, 0.45):
        s.seat_back(x, 1.35, 1.34, 1.78, 0.55)
    # Cab back wall, pillars, tinted glass and roof.
    s.box((-0.95, 1.32, 0.48), (0.95, 1.92, 0.58), ORANGE)
    s.mirror((0.88, 1.32, 0.58), (0.95, 1.92, 0.7), ORANGE)
    s.mirror((0.88, 1.32, 2.0), (0.95, 1.92, 2.12), ORANGE)
    s.mirror((0.9, 1.32, 0.7), (0.93, 1.92, 2.0), GLASS)
    s.slab(-0.88, 0.88, (2.13, 1.32), (2.02, 1.92), 0.04, GLASS)
    s.box((-0.97, 1.92, 0.46), (0.97, 2.0, 2.12), ORANGE)
    # Amber beacon on a dark base.
    s.box((-0.18, 2.0, 1.12), (0.18, 2.04, 1.48), DARK)
    s.box((-0.14, 2.04, 1.16), (0.14, 2.16, 1.44), AMBER)
    # Front bumper (out as far as the tail stripes, so the van stays
    # centred), grille, lamps and mirrors.
    s.box((-0.98, 0.44, L - 0.08), (0.98, 0.64, L + 0.015), DARK)
    s.box((-0.4, 0.92, L - 0.04), (0.4, 1.06, L - 0.02), DARK)
    s.mirror((0.55, 0.92, L - 0.06), (0.85, 1.04, L - 0.01), LAMP)
    s.mirror((0.95, 1.5, 1.9), (1.0, 1.8, 1.98), DARK)
    # Flatbed: orange sides, steel deck, low rails, headache rack.
    s.box((-0.98, 0.6, -L), (0.98, 0.83, 0.42), ORANGE)
    s.box((-0.96, 0.83, -L + 0.02), (0.96, 0.85, 0.4), STEEL)
    s.mirror((0.9, 0.85, -L), (0.98, 1.0, 0.42), DARK)
    s.box((-0.98, 0.85, -L), (0.98, 1.0, -L + 0.08), DARK)
    s.mirror((0.8, 0.85, 0.36), (0.88, 1.98, 0.44), DARK)
    s.box((-0.88, 1.9, 0.36), (0.88, 1.98, 0.44), DARK)
    s.box((-0.88, 1.4, 0.36), (0.88, 1.46, 0.44), DARK)
    # Hazard stripes on the tail and tail lamps.
    for k in range(4):
        x = -0.92 + k * 0.48
        s.box((x, 0.64, -L - 0.015), (x + 0.24, 0.8, -L), CREAM)
    s.mirror((0.6, 0.86, -L - 0.015), (0.85, 0.98, -L), TAIL)


def care(s):
    """4.4 m long, 2.0 m wide at the mirrors, 2.4 m to the roof lamp. The
    driver's head at (-0.45, 1.75, 1.3) and the two rear heads at (+/-0.45,
    1.75, 0.2) sit behind tinted glass between the 1.45 m sill and 2.05 m."""
    L = 2.2
    s.box((-0.55, 0.34, -2.05), (0.55, 0.56, 2.05), DARK)
    s.wheels(1.5, -1.5)
    # Lower body with a short bonnet, the green band along it.
    s.prism_x(-0.95, 0.95, [(-L, 0.88), (L - 0.04, 0.88), (L, 1.18),
                            (L - 0.25, 1.45), (-L, 1.45)], WHITE)
    s.box((-0.68, 0.54, -L + 0.05), (0.68, 0.88, L - 0.1), WHITE)
    s.mirror((0.68, 0.84, 0.9), (0.98, 0.9, 2.1), DARK)
    s.mirror((0.68, 0.84, -2.1), (0.98, 0.9, -0.9), DARK)
    s.mirror((0.95, 0.96, -L), (0.97, 1.2, L - 0.06), GREEN)
    s.box((-0.96, 0.96, -L - 0.02), (0.96, 1.2, -L), GREEN)
    # Inside: floor, dash, seat backs.
    s.box((-0.9, 1.45, -2.1), (0.9, 1.47, 1.9), CABIN)
    s.box((-0.88, 1.47, 1.62), (0.88, 1.62, 1.86), CABIN)
    s.seat_back(-0.45, 1.3, 1.47, width=0.55)
    s.seat_back(0.45, 1.3, 1.47, width=0.55)
    for x in (-0.45, 0.45):
        s.seat_back(x, 0.2, 1.47, width=0.55)
    # Side walls around the windows: the rear wall carries the cross.
    s.mirror((0.9, 1.45, -L), (0.95, 2.05, -0.3), WHITE)
    s.mirror((0.9, 1.45, 0.66), (0.95, 2.05, 0.86), WHITE)
    s.mirror((0.9, 1.45, 1.72), (0.95, 2.05, 1.9), WHITE)
    s.mirror((0.91, 1.45, -0.3), (0.94, 2.05, 1.72), GLASS)
    s.box((-0.95, 1.45, -L), (0.95, 2.05, -L + 0.06), WHITE)
    s.slab(-0.88, 0.88, (1.97, 1.45), (1.8, 2.05), 0.04, GLASS)
    # Upper body and roof, with a small amber roof lamp.
    s.box((-0.96, 2.05, -L), (0.96, 2.32, 1.88), WHITE)
    s.mirror((0.95, 2.05, -L), (0.97, 2.12, 1.88), GREEN)
    s.box((-0.16, 2.32, 1.5), (0.16, 2.4, 1.76), AMBER)
    # Green crosses on both sides and the back doors.
    for side in (-1, 1):
        x0, x1 = (0.95, 0.965) if side > 0 else (-0.965, -0.95)
        s.box((x0, 1.25, -1.03), (x1, 1.95, -0.77), GREEN)
        s.box((x0, 1.47, -1.25), (x1, 1.73, -0.55), GREEN)
    s.box((-0.12, 1.45, -L - 0.015), (0.12, 1.95, -L), GREEN)
    s.box((-0.25, 1.58, -L - 0.015), (0.25, 1.82, -L), GREEN)
    s.box((-0.005, 0.9, -L - 0.02), (0.005, 2.3, -L - 0.015), DARK)
    # Front bumper (as proud as the back-door seam), grille, lamps and
    # mirrors; rear bumper and lamps.
    s.box((-0.98, 0.44, L - 0.08), (0.98, 0.64, L + 0.02), DARK)
    s.box((-0.4, 0.9, L - 0.06), (0.4, 1.06, L - 0.02), DARK)
    s.mirror((0.55, 0.9, L - 0.08), (0.85, 1.04, L - 0.02), LAMP)
    s.mirror((0.95, 1.55, 1.7), (1.0, 1.85, 1.78), DARK)
    s.box((-0.98, 0.44, -L), (0.98, 0.64, -L + 0.06), DARK)
    s.mirror((0.6, 1.24, -L - 0.015), (0.85, 1.4, -L), TAIL)


def shared_ride(s, quad):
    """Bay fire-orange cargo quad and blue trail bike. The quad rack clears RackLoad."""
    paint = ORANGE if quad else BLUE
    for z in (-.77, .77):
        if quad:
            for side in (-1, 1):
                s.wheel(side * .64, z, side, .34, .36, 12)
            s.box((-.64, .29, z - .06), (.64, .39, z + .06), DARK)
            # Flared mudguards and cream wheel arch lips
            for x in (-.61, .61):
                s.prism_x(x - .23, x + .23, [(z - .37, .70), (z + .37, .70),
                                             (z + .24, .80), (z - .24, .80)], paint)
                s.box((x - .235, .70, z - .31), (x + .235, .73, z + .31), CREAM)
        else:
            s.wheel(0, z, 1, .35, .16, 12)
            s.box((-.11, .22, z - .13), (-.08, .48, z + .13), CREAM)
            for x in (-.14, .14):
                if z > 0:
                    s.slab(x - .03, x + .03, (.83, .32), (.50, 1.06), .08, STEEL)
                else:
                    s.prism_x(x - .03, x + .03, [(-.82, .30), (.0, .39),
                                                 (.0, .50), (-.82, .39)], DARK)
                    s.slab(x - .035, x + .035, (-.68, .35), (-.27, .81), .08, AMBER)
            s.box((-.115, .725, z - .23), (.115, .77, z + .22), paint)
    width = .43 if quad else .19
    s.prism_x(-width, width, [(-.54, .56), (-.22, .25), (.26, .25), (.55, .59),
                              (.30, .80), (-.42, .80)], DARK)
    # Air-cooled motor and running boards
    for y in (.38, .45, .52):
        s.box((-width - .035, y, -.14), (width + .035, y + .037, .18), STEEL)
    s.mirror((width, .30, -.24), (width + .17, .36, .20), RUBBER)
    s.prism_x(-width, width, [(-.10, .61), (.55, .57), (.54, .85),
                              (.29, .98), (.08, .92)], paint)
    s.mirror((width, .71, .08), (width + .01, .78, .42), CREAM)
    s.box((-.19, .79, -.49), (.19, .91, .08), CABIN)
    s.box((-.065, .82, .42), (.065, 1.12, .52), DARK)
    s.box((-.43, 1.07, .42), (.43, 1.13, .51), STEEL)
    s.mirror((.26, 1.055, .41), (.47, 1.145, .52), RUBBER)
    if quad:
        s.box((-.41, .51, .54), (.41, .77, .96), paint)
        s.mirror((.20, .58, .96), (.36, .73, .99), LAMP)
        for y in (.54, .61, .68):
            s.box((-.16, y, .96), (.16, y + .04, .98), DARK)
        s.box((-.43, .48, -1.), (.43, .75, -.48), paint)
        for z in (-.96, -.80, -.64, -.48):
            s.box((-.47, .75, z), (.47, .80, z + .055), STEEL)
        s.mirror((.26, .58, -1.03), (.40, .70, -1.), TAIL)
    else:
        s.box((-.14, .81, .53), (.14, 1.04, .69), BLUE)
        s.box((-.11, .84, .69), (.11, 1., .72), LAMP)
        s.box((-.16, .72, -.91), (.16, .81, -.44), BLUE)
        s.box((-.11, .73, -.94), (.11, .80, -.91), TAIL)
        s.box((.18, .51, -.91), (.26, .62, -.12), STEEL)
        s.mirror((.13, .58, -.75), (.22, .88, -.45), CREAM)


def island_freighter(s):
    """High-wing cargo plane. The game adds a moving prop at the spinner."""
    # Taper the fuselage in sections. The belly rises toward the tail.
    rings = []
    for z, w, bottom, top in [(-4.85, .13, 1.69, 2.04), (-1.8, .86, .74, 2.37),
                               (1.75, .92, .65, 2.43), (2.85, .83, .79, 1.99),
                               (4.32, .57, 1.06, 1.92), (4.62, .32, 1.21, 1.78)]:
        rings.append([(w * math.sin(i * math.pi / 4), (bottom + top) / 2 +
                       (top - bottom) / 2 * math.cos(i * math.pi / 4), z) for i in range(8)])
    sides = [(i, (i+1)%8, (i+1)%8+8, i+8) for i in range(8)]
    for i, (a, b) in enumerate(zip(rings, rings[1:])):
        faces = sides + ([tuple(range(8))] if i == 0 else [])
        if i == 4:
            faces += [tuple(range(8, 16))]
        s.add(a + b, faces, ORANGE if i >= 3 else CREAM)
    # Cockpit, side glazing, cabin stripe and reinforced freight hatch.
    s.slab(-.62, .62, (1.72, 2.43), (2.91, 1.99), .09, CABIN)
    s.mirror((.61, 1.61, 1.52), (.88, 2.05, 2.45), CABIN)
    s.mirror((.76, 1.28, -1.83), (.928, 1.51, 2.52), ORANGE)
    for z in (-1.42, -.67, .08, .83):
        s.mirror((.77, 1.63, z), (.914, 2.06, z + .52), CABIN)
    s.box((-.95, .98, -1.71), (-.885, 1.61, -.1), BLUE)
    s.box((-.98, 1.39, -.48), (-.94, 1.45, -.23), STEEL)
    # Lift surfaces, struts, contrasting wingtips and navigation lamps.
    profile = [(-1., 2.46), (1.51, 2.42), (1.68, 2.55), (1.31, 2.73), (.1, 2.68)]
    s.prism_x(-6.78, 6.78, profile, CREAM)
    for sign in (-1, 1):
        s.prism_x(*sorted((6.78 * sign, 7.5 * sign)), profile, ORANGE)
        s.box((sign*7.5-.06, 2.5, 1.18), (sign*7.5+.06, 2.68, 1.46), GREEN if sign == 1 else TAIL)
        pts = [(sign*x, y, z) for z in (.6,.71) for x,y in
               ((.7,.95),(4.3,2.45),(4.21,2.52),(.7,1.09))]
        s.add(pts, [(0,1,2,3),(4,5,6,7),(0,4,5,1),(1,5,6,2),(2,6,7,3),(3,7,4,0)], STEEL)
        s.wheel(1.04*sign, .84, sign, .40, .30, 12)
    s.mirror((.89,.36,.68), (1.02,1.25,.95), STEEL)
    s.wheel(0, -3.78, 1, .23, .17, 10)
    s.box((-.07,.22,-3.85),(.07,1.6,-3.70), STEEL)
    s.box((-2.46,1.85,-4.87),(2.46,2.02,-3.41), ORANGE)
    s.prism_x(-.09,.09,[(-4.95,1.78),(-2.77,1.8),(-4.08,3.86),(-4.83,3.94)], ORANGE)
    s.mirror((.09, 2.69,-4.80),(.11,2.97,-3.65), CREAM)
    s.box((-.19,1.31,4.61),(.19,1.69,4.97), DARK)


PLANE = [("island_freighter", island_freighter)]
RIDES = [("trail_bike", lambda s: shared_ride(s, False)),
         ("cargo_quad", lambda s: shared_ride(s, True))]
VEHICLES = [("bay_shuttle", shuttle), ("works_van", works), ("care_van", care)]


def make_materials():
    materials = []
    for name, hex_rgb, alpha in PAINTS:
        mat = bpy.data.materials.new(f"Bay service {name.lower()}")
        mat.diffuse_color = (*srgb(hex_rgb), alpha)
        mat.use_nodes = True
        pbr = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
        pbr.inputs["Base Color"].default_value = (*srgb(hex_rgb), 1.0)
        pbr.inputs["Roughness"].default_value = 0.3 if alpha < 1 else 0.8
        pbr.inputs["Metallic"].default_value = 0.0
        if alpha < 1:
            pbr.inputs["Alpha"].default_value = alpha
            try:
                mat.surface_render_method = "BLENDED"
            except (AttributeError, TypeError):
                mat.blend_method = "BLEND"
        materials.append(mat)
    return materials


def export_vehicles(out_dir, keep=False, vehicles=VEHICLES):
    if bpy.context.mode != "OBJECT":
        raise RuntimeError("The active Blender scene is in edit mode.")
    out_dir = Path(out_dir)
    prior = list(bpy.context.selected_objects)
    active = bpy.context.view_layer.objects.active
    collection = bpy.data.collections.new("Tango service vehicles export")
    bpy.context.scene.collection.children.link(collection)
    materials = make_materials()
    made = []
    try:
        for o in prior:
            o.select_set(False)
        for name, build in vehicles:
            soup = Soup()
            build(soup)
            mesh = bpy.data.meshes.new(name)
            mesh.from_pydata(soup.v, [], soup.f)
            mesh.validate()
            mesh.update()
            used = sorted(set(soup.m))
            for i in used:
                mesh.materials.append(materials[i])
            for face, mid in zip(mesh.polygons, soup.m):
                face.material_index = used.index(mid)
                face.use_smooth = False
            obj = bpy.data.objects.new(name, mesh)
            collection.objects.link(obj)
            made.append(obj)
            obj.select_set(True)
            bpy.context.view_layer.objects.active = obj
            if "FINISHED" not in bpy.ops.export_scene.gltf(
                filepath=str(out_dir / f"{name}.glb"), export_format="GLB",
                use_selection=True, use_active_scene=True, export_yup=True,
            ):
                raise RuntimeError(f"Export failed for {name}")
            obj.select_set(False)
    finally:
        for o in prior:
            o.select_set(True)
        bpy.context.view_layer.objects.active = active
    if not keep:
        for obj in made:
            mesh = obj.data
            bpy.data.objects.remove(obj, do_unlink=True)
            bpy.data.meshes.remove(mesh)
        bpy.data.collections.remove(collection)
        for mat in materials:
            bpy.data.materials.remove(mat)
    return made


if __name__ == "__main__" or "OUT_DIR" in globals():
    export_vehicles(
        globals()["OUT_DIR"] if "OUT_DIR" in globals() else sys.argv[sys.argv.index("--") + 1],
        keep=globals().get("KEEP", False),
        vehicles=PLANE if "--plane" in sys.argv else RIDES if "--rides" in sys.argv else VEHICLES,
    )
