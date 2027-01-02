# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Helpers for building Tango house models in Blender.
# Conventions: metres, Z up, the house's main floor at Z 0, its front door facing -Y.
import bpy, bmesh, math
from mathutils import Vector, Matrix

def srgb(h):
    c = [((h >> 16) & 255) / 255, ((h >> 8) & 255) / 255, (h & 255) / 255]
    return [x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c] + [1.0]

# Tinted per house in game: Paint, Trim, Tin, Door. The rest are fixed.
PALETTE = {
    "Paint": 0xa63b30, "Trim": 0xe9e4d6, "Tin": 0x2c2e31, "Door": 0x243b53,
    "Lining": 0xd9ccb0, "LiningLow": 0x8a6f52, "Floor": 0x8b5e3c, "Joist": 0x6b4a30,
    "Skirting": 0x4a4f50, "Glass": 0x9fb9c4, "Iron": 0x2b2b2d, "Enamel": 0xe8e0cc,
    "Steel": 0x9aa3a6, "Wood": 0xa8774a, "DarkWood": 0x5c3d27, "Counter": 0xc9b48a,
    "Rug": 0xa34a3c, "RugB": 0x2f5f7a, "Quilt": 0xd8a63c, "QuiltB": 0x3b8a5a,
    "Sofa": 0x5d7a6a, "Cushion": 0xc98f5a, "Coat": 0xd26a2c, "CoatB": 0x3e5d4c,
    "Rubber": 0x2a2624, "Mat": 0x6e5a3e, "Lamp": 0xffd9a0, "Paper": 0xe6dcc4,
    "Pot": 0x7b2d35, "Plant": 0x4c7a3a, "Canvas": 0xb8a98a, "Radio": 0x556b5a,
    "Stencil": 0xd8cfb6, "Galv": 0x8f989b, "Awning": 0x2c6a52,
    # The store's goods.
    "Can": 0xb9bfc2, "LabelR": 0xb8412f, "LabelY": 0xe0b339, "LabelB": 0x2f5f8a, "LabelG": 0x3f7a4a,
    "LabelW": 0xece4d0, "Carton": 0xb08a5a, "Bread": 0xc98a45, "Crust": 0x9a5a2a, "Apple": 0xb5332a,
    "Potato": 0x9a7a52, "Cabbage": 0x7fa35a, "Rope": 0xc9b07a, "Float": 0xd8562c, "FloatGlass": 0x5f9a8a,
    "Jar": 0xa9c4c0, "Jam": 0x8a2a3a, "Honey": 0xd09a30, "Bottle": 0x4f6e3a, "BottleB": 0x6a4a2a,
    "Oil": 0xc8a040, "Milk": 0xf2efe6, "Butter": 0xe8d27a, "Sweets": 0xd86a8a, "SweetsB": 0x7ab0d0,
    "Oats": 0xd9c9a0, "Sack": 0xc2b08a,
}

def mat(name):
    m = bpy.data.materials.get(name)
    if m is None:
        m = bpy.data.materials.new(name)
        m.use_nodes = True
        bsdf = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
        bsdf.inputs["Base Color"].default_value = srgb(PALETTE.get(name, 0xff00ff))
        bsdf.inputs["Roughness"].default_value = 0.8 if name not in ("Glass", "Steel", "Enamel") else 0.3
        if name == "Lamp":
            bsdf.inputs["Emission Color"].default_value = srgb(PALETTE["Lamp"])
            bsdf.inputs["Emission Strength"].default_value = 3.0
        if name == "Glass":
            bsdf.inputs["Alpha"].default_value = 0.35
            m.surface_render_method = "BLENDED"
        m.diffuse_color = srgb(PALETTE.get(name, 0xff00ff))
    return m

def coll(name, parent=None):
    c = bpy.data.collections.get(name)
    if c is None:
        c = bpy.data.collections.new(name)
        (parent or bpy.context.scene.collection).children.link(c)
    return c

class Builder:
    """Collects faces into one mesh object per group, each face with a material."""
    def __init__(self):
        self.groups = {}

    def _g(self, group):
        if group not in self.groups:
            self.groups[group] = bmesh.new()
        return self.groups[group]

    def poly(self, group, pts, m):
        bm = self._g(group)
        vs = [bm.verts.new(p) for p in pts]
        f = bm.faces.new(vs)
        f.material_index = self._mi(group, m)
        return f

    def _mi(self, group, m):
        key = (group,)
        self.__dict__.setdefault("mats", {}).setdefault(group, [])
        lst = self.mats[group]
        if m not in lst:
            lst.append(m)
        return lst.index(m)

    def box(self, group, lo, hi, m, skip=(), mats=None):
        """Axis-aligned box. mats: dict face->material for 'x-','x+','y-','y+','z-','z+'."""
        x0, y0, z0 = lo; x1, y1, z1 = hi
        faces = {
            "z-": [(x0, y0, z0), (x0, y1, z0), (x1, y1, z0), (x1, y0, z0)],
            "z+": [(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)],
            "y-": [(x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1)],
            "y+": [(x1, y1, z0), (x0, y1, z0), (x0, y1, z1), (x1, y1, z1)],
            "x-": [(x0, y1, z0), (x0, y0, z0), (x0, y0, z1), (x0, y1, z1)],
            "x+": [(x1, y0, z0), (x1, y1, z0), (x1, y1, z1), (x1, y0, z1)],
        }
        for k, pts in faces.items():
            if k in skip:
                continue
            self.poly(group, pts, (mats or {}).get(k, m))

    def xbox(self, group, centre, half, m, rot=Matrix.Identity(3)):
        """Oriented box about a centre."""
        c = Vector(centre); hx, hy, hz = half
        corner = lambda sx, sy, sz: c + rot @ Vector((sx * hx, sy * hy, sz * hz))
        quads = [
            [(-1,-1,-1), (-1,1,-1), (1,1,-1), (1,-1,-1)], [(-1,-1,1), (1,-1,1), (1,1,1), (-1,1,1)],
            [(-1,-1,-1), (1,-1,-1), (1,-1,1), (-1,-1,1)], [(1,1,-1), (-1,1,-1), (-1,1,1), (1,1,1)],
            [(-1,1,-1), (-1,-1,-1), (-1,-1,1), (-1,1,1)], [(1,-1,-1), (1,1,-1), (1,1,1), (1,-1,1)],
        ]
        for q in quads:
            self.poly(group, [corner(*s) for s in q], m)

    def cyl(self, group, base, axis, r, length, m, n=12, caps=True, r2=None):
        base = Vector(base); axis = Vector(axis).normalized()
        t = axis.orthogonal().normalized(); b = axis.cross(t)
        r2 = r if r2 is None else r2
        ring = lambda rr, off: [base + axis * off + (t * math.cos(2 * math.pi * i / n) + b * math.sin(2 * math.pi * i / n)) * rr for i in range(n)]
        lo, hi = ring(r, 0), ring(r2, length)
        for i in range(n):
            j = (i + 1) % n
            self.poly(group, [lo[i], lo[j], hi[j], hi[i]], m)
        if caps:
            self.poly(group, list(reversed(lo)), m)
            self.poly(group, hi, m)

    def finish(self, collection, parent=None):
        out = {}
        for group, bm in self.groups.items():
            me = bpy.data.meshes.new(group)
            bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
            bm.to_mesh(me); bm.free()
            for m in self.mats[group]:
                me.materials.append(mat(m))
            ob = bpy.data.objects.new(group, me)
            collection.objects.link(ob)
            if parent:
                ob.parent = parent
            out[group] = ob
        self.groups = {}
        return out

def clip(poly, a, b):
    """Keep the part of a 2D polygon left of the directed line a->b."""
    out = []
    side = lambda p: (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
    for i in range(len(poly)):
        p, q = poly[i], poly[(i + 1) % len(poly)]
        sp, sq = side(p), side(q)
        if sp >= 0:
            out.append(p)
        if (sp >= 0) != (sq >= 0):
            t = sp / (sp - sq)
            out.append((p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t))
    return out

def clip_convex(poly, outline):
    for i in range(len(outline)):
        poly = clip(poly, outline[i], outline[(i + 1) % len(outline)])
        if len(poly) < 3:
            return []
    return poly

class Wall:
    """A wall in its own 2D frame (u along, v up), placed by origin/u/normal.
    outline: convex CCW polygon in (u, v). holes: list of (u0, v0, u1, v1)."""
    def __init__(self, origin, u, n, outline, holes=(), thick=0.2):
        self.o = Vector(origin); self.u = Vector(u).normalized(); self.n = Vector(n).normalized()
        self.v = Vector((0, 0, 1)); self.outline = outline; self.holes = list(holes); self.t = thick

    def at(self, u, v, d=0.0):
        """d: 0 on the outer face, positive going inwards (against n)."""
        return self.o + self.u * u + self.v * v - self.n * d

    def cells(self):
        us = sorted({p[0] for p in self.outline} | {h[0] for h in self.holes} | {h[2] for h in self.holes})
        vs = sorted({p[1] for p in self.outline} | {h[1] for h in self.holes} | {h[3] for h in self.holes})
        for i in range(len(us) - 1):
            for j in range(len(vs) - 1):
                u0, u1, v0, v1 = us[i], us[i + 1], vs[j], vs[j + 1]
                cu, cv = (u0 + u1) / 2, (v0 + v1) / 2
                if any(h[0] <= cu <= h[2] and h[1] <= cv <= h[3] for h in self.holes):
                    continue
                poly = clip_convex([(u0, v0), (u1, v0), (u1, v1), (u0, v1)], self.outline)
                if poly:
                    yield (u0, v0, u1, v1), poly

    def build(self, b, group, outer, inner, edge="Trim"):
        for _, poly in self.cells():
            b.poly(group, [self.at(u, v, 0) for u, v in poly], outer)
            b.poly(group, [self.at(u, v, self.t) for u, v in reversed(poly)], inner)
        # Reveals round each hole.
        for (u0, v0, u1, v1) in self.holes:
            for (pa, pb) in [((u0, v0), (u1, v0)), ((u1, v0), (u1, v1)), ((u1, v1), (u0, v1)), ((u0, v1), (u0, v0))]:
                b.poly(group, [self.at(*pa, 0), self.at(*pa, self.t), self.at(*pb, self.t), self.at(*pb, 0)], edge)
        # Outline edges.
        ol = self.outline
        for i in range(len(ol)):
            pa, pb = ol[i], ol[(i + 1) % len(ol)]
            b.poly(group, [self.at(*pb, 0), self.at(*pb, self.t), self.at(*pa, self.t), self.at(*pa, 0)], outer)

    def clad(self, b, group, m, board=0.19, lap=0.022, v_from=None, v_to=None):
        """Lap siding: boards standing proud of the outer face, skipping holes."""
        vmin = min(p[1] for p in self.outline) if v_from is None else v_from
        vmax = max(p[1] for p in self.outline) if v_to is None else v_to
        v = vmin
        while v < vmax - 0.02:
            v1 = min(v + board, vmax)
            us = [min(p[0] for p in self.outline) - 1, max(p[0] for p in self.outline) + 1]
            cuts = sorted([(h[0], h[2]) for h in self.holes if h[1] < v1 and h[3] > v])
            segs, cur = [], us[0]
            for a, c in cuts:
                segs.append((cur, a)); cur = max(cur, c)
            segs.append((cur, us[1]))
            for a, c in segs:
                poly = clip_convex([(a, v), (c, v), (c, v1), (a, v1)], self.outline)
                if len(poly) < 3:
                    continue
                # Lower edge stands out further than the top: a lapped board.
                def p3(uv, front):
                    t = (uv[1] - v) / max(v1 - v, 1e-6)
                    out = lap * (1 - t) + 0.004 if front else 0.0
                    return self.at(uv[0], uv[1], -out)
                b.poly(group, [p3(q, True) for q in poly], m)
                # Bottom lip.
                lo = [q for q in poly if abs(q[1] - v) < 1e-5]
                if len(lo) == 2:
                    a0, a1 = sorted(lo)
                    b.poly(group, [self.at(a0[0], v, 0), self.at(a1[0], v, 0), p3(a1, True), p3(a0, True)], m)
            v = v1

    def window(self, b, group, hole, frame="Trim", glass="Glass", bars=(1, 1), depth=0.08):
        u0, v0, u1, v1 = hole; f = 0.07
        # Outside trim, proud of the cladding.
        for lo, hi in [((u0 - 0.1, v0 - 0.12), (u1 + 0.1, v0)), ((u0 - 0.1, v1), (u1 + 0.1, v1 + 0.1)),
                       ((u0 - 0.1, v0), (u0, v1)), ((u1, v0), (u1 + 0.1, v1))]:
            self.slab(b, group, lo, hi, -0.045, 0.0, frame)
        # Sash frame and glass, set back a little.
        d = depth
        for lo, hi in [((u0, v0), (u1, v0 + f)), ((u0, v1 - f), (u1, v1)), ((u0, v0), (u0 + f, v1)), ((u1 - f, v0), (u1, v1))]:
            self.slab(b, group, lo, hi, d, d + 0.06, frame)
        nu, nv = bars
        for i in range(1, nu + 1):
            uc = u0 + (u1 - u0) * i / (nu + 1)
            self.slab(b, group, (uc - 0.02, v0), (uc + 0.02, v1), d + 0.01, d + 0.05, frame)
        for j in range(1, nv + 1):
            vc = v0 + (v1 - v0) * j / (nv + 1)
            self.slab(b, group, (u0, vc - 0.02), (u1, vc + 0.02), d + 0.01, d + 0.05, frame)
        gq = [self.at(u0, v0, d + 0.03), self.at(u1, v0, d + 0.03), self.at(u1, v1, d + 0.03), self.at(u0, v1, d + 0.03)]
        b.poly("Glass", gq, glass)
        # Inside sill.
        self.slab(b, group, (u0 - 0.05, v0 - 0.04), (u1 + 0.05, v0), self.t - 0.01, self.t + 0.14, frame)

    def slab(self, b, group, lo, hi, d0, d1, m):
        (u0, v0), (u1, v1) = lo, hi
        P = lambda u, v, d: self.at(u, v, d)
        q = [
            [P(u0, v0, d0), P(u1, v0, d0), P(u1, v1, d0), P(u0, v1, d0)],
            [P(u0, v1, d1), P(u1, v1, d1), P(u1, v0, d1), P(u0, v0, d1)],
            [P(u0, v0, d1), P(u1, v0, d1), P(u1, v0, d0), P(u0, v0, d0)],
            [P(u0, v1, d0), P(u1, v1, d0), P(u1, v1, d1), P(u0, v1, d1)],
            [P(u0, v0, d1), P(u0, v0, d0), P(u0, v1, d0), P(u0, v1, d1)],
            [P(u1, v0, d0), P(u1, v0, d1), P(u1, v1, d1), P(u1, v1, d0)],
        ]
        for f in q:
            b.poly(group, f, m)

    def solids(self, prefix, v_top=None):
        """Axis-aligned collision boxes for the wall's cells below v_top."""
        out = []
        for (u0, v0, u1, v1), poly in self.cells():
            top = min(max(p[1] for p in poly), v_top if v_top is not None else 1e9)
            if top <= v0 + 1e-3:
                continue
            a, c = self.at(u0, v0, 0), self.at(u1, top, self.t)
            lo = Vector((min(a.x, c.x), min(a.y, c.y), min(a.z, c.z)))
            hi = Vector((max(a.x, c.x), max(a.y, c.y), max(a.z, c.z)))
            out.append((lo, hi))
        return merge_boxes(out)

def merge_boxes(boxes):
    """Merge boxes stacked in Z with matching footprints."""
    boxes = sorted(boxes, key=lambda b: (round(b[0].x, 3), round(b[0].y, 3), round(b[1].x, 3), round(b[1].y, 3), b[0].z))
    out = []
    for lo, hi in boxes:
        if out:
            plo, phi = out[-1]
            same = all(abs(plo[i] - lo[i]) < 1e-3 and abs(phi[i] - hi[i]) < 1e-3 for i in (0, 1))
            if same and abs(phi.z - lo.z) < 1e-3:
                out[-1] = (plo, Vector((phi.x, phi.y, hi.z)))
                continue
        out.append((lo.copy(), hi.copy()))
    return out

def solid(collection, name, lo, hi, parent=None):
    """An invisible box the game uses for collision. Named Solid.* (walls) or Vault.* (hangs over)."""
    lo, hi = Vector(lo), Vector(hi)
    me = bpy.data.meshes.new(name)
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bm.to_mesh(me); bm.free()
    ob = bpy.data.objects.new(name, me)
    ob.location = (lo + hi) / 2
    ob.scale = hi - lo
    ob.display_type = "WIRE"
    ob.hide_render = True
    collection.objects.link(ob)
    if parent:
        ob.parent = parent
    return ob

def empty(collection, name, loc, rot_z=0.0, size=0.3, kind="ARROWS", parent=None):
    ob = bpy.data.objects.new(name, None)
    ob.empty_display_type = kind
    ob.empty_display_size = size
    ob.location = loc
    ob.rotation_euler = (0, 0, rot_z)
    collection.objects.link(ob)
    if parent:
        ob.parent = parent
    return ob

def fresh_scene(name):
    old = bpy.data.scenes.get(name)
    if old:
        for ob in list(old.objects):
            bpy.data.objects.remove(ob, do_unlink=True)
        for c in list(old.collection.children_recursive):
            bpy.data.collections.remove(c)
        sc = old
    else:
        sc = bpy.data.scenes.new(name)
    if bpy.context.window:
        bpy.context.window.scene = sc
    for me in [m for m in bpy.data.meshes if m.users == 0]:
        bpy.data.meshes.remove(me)
    return sc

def preview_prop(collection, prefix, slot, at, rz):
    """Show the first of a slot's props in a house, as an instance that is not exported."""
    first = slot.split("|")[0]
    sc = bpy.data.scenes.get("prop-" + first.lower())
    if sc is None:
        return
    for ob in sc.objects:
        if ob.type == "MESH" and not ob.name.startswith(("Solid.", "Vault.")):
            inst = bpy.data.objects.new(f"{prefix}.{first}.preview", ob.data)
            inst.location = at; inst.rotation_euler = (0, 0, rz)
            collection.objects.link(inst)
