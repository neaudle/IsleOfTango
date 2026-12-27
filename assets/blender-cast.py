# Builds the modelled residents (crates/sim_preview/assets/models/tango/cast/KEY.glb)
# for the designs listed in DESIGNS, and prints the matching `Design` blocks for
# crates/sim_preview/src/cast_data.rs.
#
#   blender --background --python assets/blender-cast.py
#
# Add -- --deck-coats to export deck-coats.glb instead (alternate torsos only).
# Add -- --watch-cap to export watch-cap.glb in units of one skull radius.
# Output goes to $BLENDER_MCP_OUTPUT (or the working directory): KEY.glb per
# design, cast.json (pivots, paints, heights) and cast-sheet.png, a turnaround
# to judge the shapes by. A design is the pieces the preview animates (arm_n,
# arm_p, body, head, leg_n, leg_p, tail), each with its origin at its joint,
# materials named "slot:NAME" (dressed per resident) or "hex:RRGGBB" (the
# design's own colour). Every design is `whole`: its body is one seamless
# skin from collar to claws or boots (`seamless`), with each vertex's joints
# written into two UV layers; its arm and leg pieces are empty and only name
# the joints. Canines and cats stand on a bent digitigrade leg; humans, the
# otter and the seal on a straight one (`human_leg`, `straight`). Only the deck coats still use the old torso. assets/blender-cast-check.py renders such a
# skin bent (stride, seated, reach) before it goes into the game.
#
# The DESIGNS table keeps each design as first drawn; `refit` then gives it a
# grown body (longer legs, a head about a sixth of its height) before anything
# is built, and prints the skull radii that cast/skin/ears.rs and
# cast/watch_cap.rs repeat. After a run, paste the printed Design blocks into
# cast_data.rs and each "// back" figure into cast.rs `back`. CAST_ONLY=a,b
# builds some designs, CAST_TURNS=0,0.7 chooses the sheet's views and
# CAST_HEADS=0 skips the head close-ups (two minutes for the whole cast) and
# CAST_SHEET=0 every render.
#
# Garments have room in them and differ by design: `loose` (how far the
# jumper hangs clear of the waist), `tunic` (how far its hem falls below the
# hips, arched behind over the tail), `bell` (how wide the sleeve opens),
# `collar`, `hood`, `pocket`, and `hand` (the size of the paw). Legs keep the
# thigh's weight down to the knee. Seams from collar to armpit are worked in
# the SEAM yarn.
#
# Each mesh also carries a painted tone in COLOR_0 (`shade`): a grey that
# multiplies whatever colours the resident wears. Garments end in a band of
# the SEAM colour, which the game swaps for the resident's own.
#
# All shapes are written in figure space: metres, x to the figure's left hand
# side as seen from the front (+x is side 1), y up, z forward.
import bpy, bmesh, math, os, json, struct
from mathutils import Vector, Matrix
from mathutils.bvhtree import BVHTree

OUT = os.environ.get("BLENDER_MCP_OUTPUT", ".")
SEG = 16


def to_b(p):
    return Vector((p[0], -p[2], p[1]))


def to_fig(p):
    return Vector((p[0], p[2], -p[1]))


def add(a, b):
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def ball(c, r, sub=2):
    rr = r if isinstance(r, (tuple, list)) else (r, r, r)
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=sub, radius=1.0)
    pts = [(c[0] + v.co.x * rr[0], c[1] + v.co.y * rr[1], c[2] + v.co.z * rr[2]) for v in bm.verts]
    bm.free()
    return pts


def finish(bm):
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    me = bpy.data.meshes.new("frag")
    bm.to_mesh(me)
    bm.free()
    return me


def hull(*balls):
    """The smooth shape stretched over a few balls: a snout, an ear, a lock."""
    bm = bmesh.new()
    for b in balls:
        for p in ball(*b):
            bm.verts.new(to_b(p))
    r = bmesh.ops.convex_hull(bm, input=bm.verts)
    junk = {e for e in r["geom_interior"] + r["geom_unused"] if isinstance(e, bmesh.types.BMVert)}
    bmesh.ops.delete(bm, geom=list(junk), context="VERTS")
    return finish(bm)


def loft(rings):
    """Rings of (y, cx, cz, rx, rz), bottom to top or top to bottom."""
    bm = bmesh.new()
    loops = []
    for y, cx, cz, rx, rz in rings:
        loops.append([
            bm.verts.new(to_b((cx + rx * math.cos(math.tau * k / SEG), y, cz + rz * math.sin(math.tau * k / SEG))))
            for k in range(SEG)
        ])
    for a, b in zip(loops, loops[1:]):
        for k in range(SEG):
            bm.faces.new((a[k], a[(k + 1) % SEG], b[(k + 1) % SEG], b[k]))
    bm.faces.new(loops[0])
    bm.faces.new(loops[-1])
    return finish(bm)


def mirrored(me):
    bm = bmesh.new()
    bm.from_mesh(me)
    for v in bm.verts:
        v.co.x = -v.co.x
    bmesh.ops.reverse_faces(bm, faces=bm.faces)
    out = bpy.data.meshes.new("frag")
    bm.to_mesh(out)
    bm.free()
    return out


def melt(meshes, voxel, tris, smoothing=4):
    """One skin over several overlapping shapes."""
    bm = bmesh.new()
    for me in meshes:
        bm.from_mesh(me)
    me = bpy.data.meshes.new("melt")
    bm.to_mesh(me)
    bm.free()
    ob = bpy.data.objects.new("melt", me)
    bpy.context.scene.collection.objects.link(ob)
    m = ob.modifiers.new("r", "REMESH")
    m.mode = "VOXEL"
    m.voxel_size = voxel
    s = ob.modifiers.new("s", "SMOOTH")
    s.iterations = smoothing
    s.factor = 0.5
    dg = bpy.context.evaluated_depsgraph_get()
    dense = bpy.data.meshes.new_from_object(ob.evaluated_get(dg))
    ob.modifiers.clear()
    ob.data = dense
    d = ob.modifiers.new("d", "DECIMATE")
    d.ratio = min(1.0, tris / max(1, 2 * len(dense.polygons)))
    dg = bpy.context.evaluated_depsgraph_get()
    out = bpy.data.meshes.new_from_object(ob.evaluated_get(dg))
    bpy.data.objects.remove(ob)
    # The few triangles left keep the round surface's own normals, so a
    # sleeve is lit as a sleeve and not as the flats it was cut down to.
    from mathutils import kdtree
    kd = kdtree.KDTree(len(dense.vertices))
    for v in dense.vertices:
        kd.insert(v.co, v.index)
    kd.balance()
    round_n = [0.0] * (3 * len(dense.vertices))
    dense.vertex_normals.foreach_get("vector", round_n)
    layer = out.attributes.new(SMOOTH, "FLOAT_VECTOR", "POINT")
    kept = []
    for v in out.vertices:
        n = Vector()
        for _, i, dist in kd.find_n(v.co, 4):
            n += Vector(round_n[3 * i:3 * i + 3]) / (dist + 0.002)
        kept += n.normalized()[:]
    layer.data.foreach_set("vector", kept)
    return out


SMOOTH = "smooth_n"
# The bands sewn on where a garment ends (collar, cuffs, hems), after the
# coloured yarn worked into the seams of Aleutian parkas. The game gives
# each resident their own colour for this one (cast.rs `SEAM`).
SEAM = "hex:acce57"
BAND = 0.028


def smooth_normals(me):
    """The normals `melt` kept for each vertex of `me`, or None."""
    layer = me.attributes.get(SMOOTH)
    if not layer:
        return [None] * len(me.vertices)
    out = [Vector(item.vector) for item in layer.data]
    return [n.normalized() if n.length > 0.5 else None for n in out]


PREVIEW = {}


def material(name, tint):
    key = (name, tint)
    if key not in PREVIEW:
        m = bpy.data.materials.new(name)
        m.use_nodes = True
        rgb = [((tint >> s) & 255) / 255 for s in (16, 8, 0)]
        b = m.node_tree.nodes["Principled BSDF"]
        b.inputs["Base Color"].default_value = (*[c ** 2.2 for c in rgb], 1)
        b.inputs["Roughness"].default_value = 0.85
        # The painted shading (`shade`) multiplies the flat colour, as it
        # does in the game.
        tree = m.node_tree
        paint = tree.nodes.new("ShaderNodeVertexColor")
        paint.layer_name = "Col"
        mix = tree.nodes.new("ShaderNodeMix")
        mix.data_type, mix.blend_type = "RGBA", "MULTIPLY"
        mix.inputs["Factor"].default_value = 1.0
        mix.inputs["A"].default_value = b.inputs["Base Color"].default_value
        tree.links.new(paint.outputs["Color"], mix.inputs["B"])
        tree.links.new(mix.outputs["Result"], b.inputs["Base Color"])
        PREVIEW[key] = m
    return PREVIEW[key]


class Piece:
    def __init__(self, name, pivot):
        self.name, self.pivot, self.frags = name, pivot, []
        # A seamless body carries its joints: `weigh` gives a point's shares.
        self.weigh = None

    def put(self, me, paint, painter=None, inset=None, skin=None, plain=False):
        """`paint` is a name, or a list of names by the faces' material index;
        `skin` the joint shares of each vertex, where `weigh` would be wrong;
        `plain` keeps a drawn detail (an eye, a lash) out of the painted shading."""
        self.frags.append((me, paint, painter, inset, skin, plain))
        return me

    def build(self, key, tints):
        bm = bmesh.new()
        names, shares = [], []
        self.plain, kept = [], []
        for me, paint, painter, inset, skin, plain in self.frags:
            n0 = len(bm.faces)
            bm.from_mesh(me)
            self.plain += [plain] * len(me.vertices)
            kept += smooth_normals(me)
            bm.faces.ensure_lookup_table()
            if self.weigh:
                shares += skin or [self.weigh(to_fig(v.co)) for v in me.vertices]
            for f in bm.faces[n0:]:
                name = inset if inset and f.material_index else paint
                if isinstance(paint, list):
                    name = paint[f.material_index]
                if painter:
                    name = painter(to_fig(f.calc_center_median())) or name
                if name not in names:
                    names.append(name)
                f.material_index = names.index(name)
                f.smooth = True
        # Primitives are written in the order of the paints' names, so the
        # list below is the piece's `paint` in cast_data.rs.
        order = sorted(names)
        for f in bm.faces:
            f.material_index = order.index(names[f.material_index])
        bmesh.ops.translate(bm, verts=bm.verts, vec=-to_b(self.pivot))
        if self.weigh:
            # Four joints a vertex: each number is a joint index plus a quarter
            # plus half its share (skin.rs `share`), in two UV layers. The
            # exporter flips v, so flip it first.
            layers = [bm.loops.layers.uv.new(n) for n in ("skin0", "skin1")]
            bm.verts.index_update()
            for f in bm.faces:
                for loop in f.loops:
                    code = [j + 0.25 + 0.5 * share for j, share in shares[loop.vert.index]]
                    loop[layers[0]].uv = (code[0], 1 - code[1])
                    loop[layers[1]].uv = (code[2], 1 - code[3])
        me = bpy.data.meshes.new(f"{key}-{self.name}")
        bm.to_mesh(me)
        bm.free()
        me.shade_smooth()
        if any(kept):
            me.normals_split_custom_set_from_vertices(
                [tuple(kept[v.index] or v.normal) for v in me.vertices])
        for name in order:
            tint = int(name[4:], 16) if name.startswith("hex:") else tints[name[5:]]
            if name == SEAM:
                tint = tints.get("seam", 0xe9dfc8)
            me.materials.append(material(name, tint))
        ob = bpy.data.objects.new(f"{key}-{self.name}", me)
        ob.location = to_b(self.pivot)
        bpy.context.scene.collection.objects.link(ob)
        self.paints = order
        self.triangles = sum(len(p.vertices) - 2 for p in me.polygons)
        return ob


def cupped_ear(head, at, side, height, width, lean, lining):
    # Round the corners of a triangular ear. Trace from the back over
    # the rolled rim and down into the bowl, keeping the lining attached.
    bm = bmesh.new()
    outline = [(0.55 - 0.41 * width, 0.34), (0.55 + 0.41 * width, 0.37),
               (0.56 + lean, 0.83 + height)]
    for _ in range(2):
        outline = [tuple(a + (b - a) * t for a, b in zip(p, q))
                   for p, q in zip(outline, outline[1:] + outline[:1]) for t in (0.13, 0.87)]
    prev = None
    rings = ((0.43, -0.27), (0.88, -0.18), (1, -0.05), (0.97, 0.11),
             (0.83, 0.18), (0.71, 0.15), (0.58, 0.05), (0.31, 0.01))
    for ring, (scale, depth) in enumerate(rings):
        loop = []
        for x, y in outline:
            u = 0.71 + scale * (x - 0.71)
            v = 0.87 + scale * (y - 0.87)
            loop.append(bm.verts.new(to_b(at(side * u, v, depth - 0.16 * (v - 0.7)))))
        if prev:
            for i in range(len(loop)):
                face = bm.faces.new((prev[i-1], prev[i], loop[i], loop[i-1]))
                face.material_index = int(ring >= 6)
        else:
            bm.faces.new(loop)
        prev = loop
    bm.faces.new(loop).material_index = 1
    mesh = finish(bm)
    head.put(mesh, "slot:body", inset="hex:%06x" % lining)


def almond_eye(head, tree, d, r, s, centre, fur):
    """An eye drawn on the face at `centre` (Blender space) on side `s`: an
    almond opening that slants up to its outer corner, an iris the upper lid
    cuts across, a thick lash and a soft lid over it. Everything is laid on
    the skin itself, so nothing bulges out of the head. Returns the eye's
    centre, the way it faces and its half width and height."""
    front = Vector((0, -1, 0))
    hits = [tree.ray_cast(centre + Vector((dx, -0.3, dz)), Vector((0, 1, 0)))
            for dx in (-0.02, 0, 0.02) for dz in (-0.015, 0, 0.015)]
    n = sum((h[1] for h in hits if h[0]), Vector()).normalized()
    n = (n + front * 0.7).normalized()
    ux = (Vector((1, 0, 0)) - n * n.x).normalized()
    uz = n.cross(ux)
    if uz.z < 0:
        uz = -uz
    W = d.get("eye", 0.34) * r
    # `lid` is how far the eye is open: 0.3 heavy-lidded, 0.65 wide awake.
    slant, lower = d.get("eye_slant", 0.25), d.get("eye_lower", 0.37)
    upper = d.get("eye_upper", 0.14 + 0.3 * d.get("lid", 0.45))
    iris_r, iris_y = d.get("iris_r", 0.55), d.get("iris_y", 0.03)

    def top(a):
        return slant * a + upper * max(0.0, 1 - a * a) ** 0.7 + 0.05 * (1 - a) * max(0.0, 1 - a * a)

    def bottom(a):
        return slant * a - lower * max(0.0, 1 - a * a) ** 0.85

    def on(a, y, out):
        # The point of the skin under (a, y), in eye widths, lifted off it.
        p = centre + ux * (s * a * W) + uz * (y * W)
        hit = tree.ray_cast(p + n * 0.1, -n)[0]
        return (hit if hit else p) + n * out

    def sheet(rows, paint):
        bm = bmesh.new()
        grid = [[bm.verts.new(p) for p in row] for row in rows]
        for a, b in zip(grid, grid[1:]):
            for i in range(len(a) - 1):
                bm.faces.new((a[i], a[i + 1], b[i + 1], b[i]))
        bm.normal_update()
        if sum((f.normal * f.calc_area() for f in bm.faces), Vector()).dot(n) < 0:
            bmesh.ops.reverse_faces(bm, faces=bm.faces)
        me = bpy.data.meshes.new("frag")
        bm.to_mesh(me)
        bm.free()
        head.put(me, paint, plain=True)

    cols = [-1 + 2 * i / 16 for i in range(17)]
    # The white of the eye.
    sheet([[on(a, bottom(a) + (top(a) - bottom(a)) * t, 0.0022) for a in cols]
           for t in (0, 0.25, 0.5, 0.75, 1)], "hex:fff7e4")

    # The iris is a shallow dome; whatever is drawn on it rides that dome.
    dome = lambda a, y: 0.003 + 0.005 * max(0.0, 1 - ((a + 0.04) ** 2 + (y - iris_y) ** 2) / iris_r ** 2)

    def disc(radius, tall, y0, x0, ride, paint, rings=4, spokes=16, floor=None):
        # A round patch that stops at the lids (and `floor` below the upper lid, if given).
        rows = []
        for i in range(rings + 1):
            rho, row = i / rings, []
            for j in range(spokes + 1):
                t = math.tau * j / spokes
                a = x0 + radius * rho * math.cos(t)
                y = y0 + radius * tall * rho * math.sin(t)
                a = max(-0.97, min(0.97, a))
                y = max(bottom(a) + 0.01, min(top(a) - 0.01, y))
                if floor is not None:
                    y = max(y, top(a) - floor)
                row.append(on(a, y, dome(a, y) + ride))
            rows.append(row)
        sheet(rows, paint)

    # The game makes its closed lids from the iris, 1.7 times as proud of the
    # face: the pupil and the glint have to stay close over the dome.
    pupil = iris_r * d.get("pupil", 0.38)
    disc(iris_r, 1.0, iris_y, -0.04, 0.0, "hex:%06x" % d["iris"])
    # The lid's shadow across the top of the iris.
    shade = "hex:%06x" % sum(int(((d["iris"] >> k) & 255) * 0.62) << k for k in (16, 8, 0))
    disc(iris_r, 1.0, iris_y, -0.04, 0.00025, shade, floor=0.34 * iris_r)
    disc(pupil, d.get("pupil_tall", 1.3), iris_y - 0.03, -0.04, 0.0005, "slot:ink", rings=2)
    glint = iris_r * 0.2
    disc(glint, 1.0, iris_y + iris_r * 0.12, -0.04 - s * iris_r * 0.36, 0.0009, "hex:fff7e4", rings=2, spokes=10)

    def stroke(points, paint):
        for (a, ra), (b, rb) in zip(points, points[1:]):
            head.put(hull((tuple(to_fig(a)), ra, 1), (tuple(to_fig(b)), rb, 1)), paint, plain=True)

    # The upper lash: thick over the middle, drawn out past the outer corner.
    lash = []
    for a in (-1.04, -0.8, -0.5, -0.2, 0.1, 0.4, 0.7, 0.95, 1.14, 1.3):
        y = top(min(a, 1.0)) + max(0.0, a - 1.0) * 0.75
        thick = d.get("lash", 0.062) * W * (0.35 + 0.65 * max(0.0, 1 - ((a - 0.25) / 1.15) ** 2))
        lash.append((on(a, y + 0.03, 0.004), max(0.0012, thick)))
    stroke(lash, "slot:ink")
    # The lower lid: a fine line from corner to corner.
    stroke([(on(a, bottom(a) - 0.01, 0.0026), 0.0016 if abs(a) < 0.9 else 0.0011)
            for a in (-1.02, -0.7, -0.35, 0, 0.35, 0.7, 1.0)], "slot:ink")
    # The lid: a soft roll of the face's own colour resting on the lash.
    roll = d.get("lid_roll", 0.055 if d.get("human") else 0.085) * W
    stroke([(on(a, top(a) + 0.03 + 1.25 * roll / W, 0.001), roll * (0.55 + 0.45 * max(0.0, 1 - a * a)))
            for a in (-0.95, -0.6, -0.25, 0.1, 0.45, 0.8, 1.05)], fur)
    return on(0, slant * 0, 0.0), n, W, W * (upper + 0.36)


def smoothstep(a, b, x):
    t = min(1.0, max(0.0, (x - a) / (b - a)))
    return t * t * (3 - 2 * t)


# How far the arms are held off the sides while the skin is made, so hands
# and hips do not grow together. The finished skin hangs them straight.
SPREAD = math.radians(24)
# The joints of a seamless body, in the order of `Whole` in
# crates/sim_preview/src/cast/skin.rs: pelvis, chest, head, then thigh, knee,
# hock and pad of the left (-x) and the right leg, then upper arm and elbow
# of each arm. The leg's bends are those of skin/paw.rs.
KNEE, HOCK, PAD = 0.41, 0.71, 0.075
# How far the knee stands forward of the hip and the hock behind the pad,
# in hip heights (skin/paw.rs `profile` has the same two numbers). Small:
# someone on their toes stands up over them. At 0.12 and 0.17 the whole
# cast stood in a squat; much under 0.12 behind and the hock has nothing
# left to open with at the end of a running stride.
FORE, AFT = 0.06, 0.12
# A human's knee is halfway down (skin.rs MID); the hock and pad joints of a
# human frame are the knee again and lead nothing.
MID = 0.5


class Rigging:
    def __init__(self, d, prof):
        self.d, self.prof = d, prof

    def girth(self, y):
        prof = self.prof
        if y <= prof[0][0]:
            return prof[0][1:]
        for (y0, *a), (y1, *b) in zip(prof, prof[1:]):
            if y <= y1:
                u = (y - y0) / (y1 - y0)
                return [p + (q - p) * u for p, q in zip(a, b)]
        return prof[-1][1:]

    def arm(self, p, side, spread):
        """How far down the arm and how far off its axis `p` is, hanging."""
        d = self.d
        x, y = p[0] - side * d["shoulder_x"], p[1] - d["shoulder"]
        c, s = math.cos(side * spread), math.sin(side * spread)
        x, y = x * c + y * s, -x * s + y * c
        return -y, math.hypot(x - side * 0.01, p[2] - 0.005)

    def arm_share(self, p, side, spread):
        down, off = self.arm(p, side, spread)
        if down > self.d["arm"] + 0.2 or p[0] * side < 0:
            return 0.0, down
        cz, rx, rz = self.girth(p[1])
        inside = math.hypot(p[0] / rx, (p[2] - cz) / rz)
        share = smoothstep(-0.25, 0.25, inside - off / self.d.get("arm_r", 0.068)) * smoothstep(-0.036, 0.072, down)
        if down > 0.6 * self.d["arm"]:
            # A thumb stands as far off the arm's line as a haunch comes
            # near it: below the elbow, whatever lies outside a line drawn
            # down the inner edge of the hand is the arm's.
            x, y = p[0] - side * self.d["shoulder_x"], p[1] - self.d["shoulder"]
            u = side * (x * math.cos(side * spread) + y * math.sin(side * spread))
            share = max(share, smoothstep(-0.1, -0.085, u))
        return share, down

    def weigh(self, p, spread=None):
        """The joints `p` follows. `spread` is how far the arms are held out
        where `p` was made; None for something worn on the trunk, which
        follows no arm however close a hanging sleeve comes."""
        d = self.d
        hip, ny = d["hip"], d["neck"]
        side = 1 if p[0] > 0 else -1
        s = (p[1] - hip) / (ny - hip)
        chest, head = smoothstep(0.12, 0.65, s), smoothstep(0.86, 1.0, s)
        w = {0: 1 - chest, 1: chest * (1 - head), 2: chest * head}
        arm, down = (0.0, 0.0) if spread is None else self.arm_share(p, side, spread)
        s = (hip - p[1]) / hip
        leg = smoothstep(-0.04, 0.12, s) * max(smoothstep(0.0, 0.05, abs(p[0])), smoothstep(0.13, 0.19, s)) * (1 - arm)
        skirt = getattr(self, "skirt", None)
        if skirt and arm < 1e-6 and s > -0.04 and skirt(p):
            # The skirt of a tunic lies on both thighs: its middle goes
            # halfway with each, so it neither hangs behind as a tongue in
            # a stride nor stays down when its wearer sits.
            both = smoothstep(-0.04, 0.12, s) * (1 - arm)
            right = smoothstep(-0.09, 0.09, p[0])
            w = {j: v * (1 - arm) * (1 - both) for j, v in w.items()}
            w[3], w[7] = both * (1 - right), both * right
            best = sorted(w.items(), key=lambda jv: -jv[1])[:4]
            total = sum(v for _, v in best)
            return [(j, v / total) for j, v in best]
        w = {j: v * (1 - arm) * (1 - leg) for j, v in w.items()}
        elbow = smoothstep(0.41, 0.59, down / d["arm"])
        j = 11 if side < 0 else 13
        w[j], w[j + 1] = arm * (1 - elbow), arm * elbow
        shin, heel = smoothstep(KNEE - 0.09, KNEE + 0.09, s), smoothstep(HOCK - 0.07, HOCK + 0.07, s)
        pad = smoothstep(1 - 0.13 / hip, 1 - 0.06 / hip, s)
        if d.get("human") or d.get("straight"):
            # A straight leg: the shin and the boot follow the knee.
            shin, heel, pad = smoothstep(MID - 0.08, MID + 0.08, s), 0.0, 0.0
        j = 3 if side < 0 else 7
        for k, v in enumerate((1 - shin, shin - heel, heel - pad, pad)):
            w[j + k] = leg * v
        best = sorted(w.items(), key=lambda jv: -jv[1])[:4]
        total = sum(v for _, v in best)
        return [(j, v / total) for j, v in best]

    def rest(self):
        """Where each joint rests, in figure space."""
        d = self.d
        hip, hx, sx, sy = d["hip"], d["hip_x"], d["shoulder_x"], d["shoulder"]
        lean = lambda s: hip * (FORE * smoothstep(0.04, KNEE, s) - (FORE + AFT) * smoothstep(KNEE, HOCK, s)
                                + AFT * smoothstep(HOCK, 1 - PAD / hip, s))
        out = [(0, 0, 0), (0, 0, 0), (0, d["neck"], 0.02)]
        for side in (-1, 1):
            if d.get("human") or d.get("straight"):
                out += [(side * hx, hip, 0)] + [(side * hx, hip * (1 - MID), 0)] * 3
                continue
            out += [(side * hx, hip, 0), (side * hx, hip * (1 - KNEE), lean(KNEE)),
                    (side * hx, hip * (1 - HOCK), lean(HOCK)), (side * hx, PAD, 0)]
        for side in (-1, 1):
            out += [(side * sx, sy, 0), (side * sx, sy - 0.5 * d["arm"], 0.015)]
        return out


def human_leg(d, s, shorts, leg_hem):
    """A straight leg in trousers or shorts, and a round-toed boot."""
    hip, th, x = d["hip"], d["thigh"], s * d["hip_x"]
    f = d.get("foot", 1.0)
    leg = [((x + s * 0.002, hip - 0.04, -0.01), (th * 0.8, th * 0.9, th * 1.06)),
           ((x + s * 0.002, hip * 0.8, 0.0), (th * 0.8, th * 0.8, th * 0.98)),
           ((x, hip * 0.62, 0.004), th * 0.7)]
    lumps = []
    if shorts:
        # A wide hem standing off the thigh, a bare knee and calf below.
        lumps.append(hull(((x, leg_hem + 0.03, 0.004), (th * 0.8, 0.03, th * 0.9)),
                          ((x, leg_hem + 0.008, 0.004), (th * 0.86, 0.012, th * 0.96))))
        leg += [((x, hip * 0.5, 0.01), th * 0.54), ((x, hip * 0.36, -0.014), th * 0.58),
                ((x, 0.26, -0.008), th * 0.47), ((x, 0.2, -0.008), th * 0.47)]
    else:
        leg += [((x, hip * 0.5, 0.01), th * 0.62), ((x, hip * 0.34, -0.006), th * 0.6),
                ((x, 0.2, -0.004), th * 0.6), ((x, 0.166, 0.0), (th * 0.66, 0.02, th * 0.72))]
    lumps += [hull(p, q) for p, q in zip(leg, leg[1:])]
    if d.get("barefoot"):
        # A broad webbed foot flat on the ground: an ankle, a wide pad, three toes.
        g, fx = f * 1.2, x + s * 0.012
        lumps += [hull(((x, 0.21, -0.008), 0.05), ((x, 0.07, -0.012), 0.056)),
                  hull(((x, 0.055, -0.03), 0.058), ((fx, 0.036 * g, 0.105 * g), (0.084 * g, 0.034 * g, 0.088 * g)))]
        for dx in (-0.05, 0.0, 0.05):
            lumps.append(hull(((fx + dx * g, 0.034 * g, 0.11 * g), 0.034 * g),
                              ((fx + dx * 1.3 * g, 0.027 * g, (0.2 - abs(dx) * 0.5) * g), 0.029 * g)))
        return lumps
    # The boot: a shaft, a heel and a round toe cap.
    top = 0.22 if shorts else 0.19
    lumps += [hull(((x, top, -0.008), (0.056, 0.012, 0.06)), ((x, top - 0.02, -0.008), (0.052, 0.02, 0.056)),
                   ((x, 0.07, -0.012), 0.055)),
              hull(((x, 0.052, -0.04), (0.054, 0.052, 0.05)),
                   ((x + s * 0.008, 0.05, 0.11 * f), (0.066, 0.05, 0.078))),
              # A sole a little wider than the upper.
              hull(((x, 0.016, -0.04), (0.057, 0.016, 0.052)),
                   ((x + s * 0.008, 0.016, 0.112 * f), (0.07, 0.016, 0.084)))]
    return lumps


def seamless(key, d, body):
    """One skin from collar to claws: the jumper, its sleeves, the trousers
    and the paws are a single surface, painted by region, with the joints
    each point follows. Returns the jumper's outline by height."""
    hip, hx, sy, sx, ny, arm_len = d["hip"], d["hip_x"], d["shoulder"], d["shoulder_x"], d["neck"], d["arm"]
    b, th, fur = d.get("bulk", 1.0), d["thigh"], "slot:body"
    t = sy - hip
    hw = hx + th * 0.85
    # A slim chest over broad haunches, under a garment with room in it:
    # `loose` is how far the jumper hangs clear of the waist (0 fitted, 1
    # straight down from the chest) and `tunic` how far its hem falls below
    # the hips (0 at the hip, 1 over the seat). In profile the back hollows
    # above the rump and the chest rides forward.
    hs = d.get("head_scale", 1.0)
    human = d.get("human", False)
    straight = human or d.get("straight", False)
    e = d.get("loose", 0.3 if human else 0.6)
    tunic = 0.0 if d.get("bib") else d.get("tunic", 0.35 if human else 0.7)
    top_hem = hip + 0.035
    hem = top_hem - 0.16 * tunic
    prof = [(top_hem, -0.014, hw * (0.9 + 0.16 * e), (0.136 + 0.03 * e) * b),
            (top_hem + 0.03, -0.014, hw * (0.96 + 0.12 * e), (0.146 + 0.026 * e) * b),
            (hip + 0.2 * t, -0.006, hw * (0.84 + 0.16 * e), (0.134 + 0.03 * e) * b),
            (hip + 0.42 * t, 0.008, (0.130 + 0.07 * e) * b, (0.102 + 0.04 * e) * b),
            (hip + 0.64 * t, 0.022, sx * (0.74 + 0.2 * e), (0.124 + 0.026 * e) * b),
            (hip + 0.82 * t, 0.024, sx * (0.84 + 0.14 * e), (0.134 + 0.02 * e) * b),
            (sy - 0.03, 0.012, sx * (0.8 + 0.1 * e), (0.112 + 0.016 * e) * b), (sy + 0.04, 0.0, sx * 0.46, 0.084 * b),
            (ny - 0.045, 0.0, 0.074 * hs, 0.07 * hs)]
    if human:
        # Narrower hips than a beast's haunches, a slender neck.
        prof = [(top_hem, -0.008, hw * (0.8 + 0.2 * e), (0.116 + 0.03 * e) * b),
                (top_hem + 0.03, -0.008, hw * (0.87 + 0.16 * e), (0.126 + 0.026 * e) * b),
                (hip + 0.2 * t, -0.004, hw * (0.82 + 0.18 * e), (0.12 + 0.03 * e) * b),
                (hip + 0.42 * t, 0.004, (0.128 + 0.06 * e) * b, (0.098 + 0.04 * e) * b),
                (hip + 0.64 * t, 0.014, sx * (0.76 + 0.18 * e), (0.114 + 0.026 * e) * b),
                (hip + 0.82 * t, 0.016, sx * (0.85 + 0.12 * e), (0.122 + 0.02 * e) * b),
                (sy - 0.03, 0.008, sx * (0.8 + 0.1 * e), (0.104 + 0.016 * e) * b), (sy + 0.04, 0.0, sx * 0.42, 0.074 * b),
                (ny - 0.045, 0.0, 0.056 * hs, 0.054 * hs)]
    barefoot = d.get("barefoot", False)
    if "belly" in d:
        # A barrel of a body: the middle swells out and forward.
        kx, kz = d["belly"]
        for i, part in ((1, 0.35), (2, 0.7), (3, 1.0), (4, 0.75), (5, 0.4)):
            y, cz, rx, rz = prof[i]
            prof[i] = (y, cz + 0.02 * part * (kz - 1), rx * (1 + (kx - 1) * part), rz * (1 + (kz - 1) * part))
    neck = d.get("neck_r", 1.0)
    prof[-1] = (prof[-1][0], prof[-1][1], prof[-1][2] * neck, prof[-1][3] * neck)
    rig = Rigging(d, prof)
    body.weigh = rig.weigh
    assert th * (0.8 if straight else 1.0) < hx - 0.012, "the thighs would grow together"
    nr = (0.05 if human else 0.068) * neck * hs
    lumps = [loft([(top_hem - 0.012, 0, prof[0][1], prof[0][2] * 0.9, prof[0][3] * 0.9)]
                  + [(y, 0, cz, rx, rz) for y, cz, rx, rz in prof]),
             hull(((0, ny - 0.1, 0.0), nr), ((0, ny + 0.05, 0.01), nr * 0.9))]
    kz, hz = FORE * hip, -AFT * hip
    # The skirt of a tunic: it hangs clear of the thighs all round and is
    # cut away in an arch behind, where the tail comes out.
    vent = not human and tunic > 0.05
    skirt = []
    for i in range(7):
        v = i / 6
        y = top_hem - v * (top_hem - hem)
        if straight:
            front, rear = th * 1.05, -th * 1.08
        else:
            u = min(1.0, max(0.0, (hip - 0.03 - y) / (0.16 * hip - 0.03)))
            front = -0.024 + (0.3 * kz + 0.024) * u + th * 1.5
            rear = min(-0.024 + (0.3 * kz + 0.024) * u - th * 1.5, -0.155 * b)
        front, rear = front + 0.014 + 0.02 * e, rear - 0.012
        m = smoothstep(0.0, 0.6, v)
        skirt.append((y, prof[0][1] + ((front + rear) / 2 - prof[0][1]) * m,
                      prof[0][2] + (max(prof[0][2], hx + th + 0.024) * (1 + 0.05 * e * v) - prof[0][2]) * m,
                      prof[0][3] + (0.56 * (front - rear) - prof[0][3]) * m))

    def hem_y(p):
        """Where the tunic ends above `p`: higher in the arch over the tail."""
        if not vent:
            return hem
        _, cz, rx, rz = skirt[-1]
        nx, nz = p[0] / rx, (p[2] - cz) / rz
        return hem + (top_hem + 0.03 - hem) * smoothstep(0.84, 0.985, -nz / max(1e-6, math.hypot(nx, nz)))

    if tunic > 0.05:
        rig.skirt = lambda p: p[1] > hem_y(p) - 0.008
        bm, loops, around = bmesh.new(), [], 48
        for y, cz, rx, rz in skirt:
            loop = []
            for k in range(around):
                p = (rx * math.cos(math.tau * k / around), y, cz + rz * math.sin(math.tau * k / around))
                loop.append(bm.verts.new(to_b((p[0], y + (hem_y(p) - hem) * (top_hem + 0.03 - y) / (top_hem + 0.03 - hem), p[2]))))
            loops.append(loop)
        for la, lb in zip(loops, loops[1:]):
            for k in range(around):
                bm.faces.new((la[k], la[(k + 1) % around], lb[(k + 1) % around], lb[k]))
        for loop, y in ((loops[0], top_hem), (loops[-1], hem)):
            mid = bm.verts.new(to_b((0, y, skirt[-1][1])))
            for k in range(around):
                bm.faces.new((loop[k], loop[(k + 1) % around], mid))
        lumps.append(finish(bm))
    # A soft rolled collar standing round the neck.
    collar = d.get("collar", 0.25 if "scarf" in d else 0.3 if human else 0.8)
    ntop = ny - 0.03 + 0.04 * collar
    cr = nr + 0.012 + 0.036 * collar
    lumps.append(loft([(ny - 0.09, 0, 0.0, cr * 0.9, cr * 0.86), (ny - 0.05, 0, 0.004, cr * 1.08, cr * 1.02),
                       (ntop - 0.012, 0, 0.006, cr * 1.06, cr), (ntop + 0.004, 0, 0.006, cr * 0.9, cr * 0.86)]))
    if human:
        lumps += [hull(((0, hip + 0.0, -0.008), (hw * 0.86, 0.08, 0.122 * b))),
                  hull(((0, hip - 0.055, -0.014), (hw * 0.6, 0.07, 0.1 * b)))]
    else:
        # The pelvis: wide hips, deep behind for the tail's root.
        lumps += [hull(((0, hip + 0.0, -0.012), (hw * 0.9, 0.085, 0.138 * b))),
                  hull(((0, hip - 0.065, -0.06), (hw * 0.6, 0.07, 0.092 * b)))]
    cuff = d.get("sleeve", 0.83) * arm_len
    a = (0.054 if human else 0.064) * b
    # How far the sleeve widens to its cuff, and the size of the hand.
    bell = d.get("bell", 0.25 if human else 0.8)
    d["arm_r"] = 0.068 * a * (1.1 + 0.3 * bell) / 0.058
    rig.d = d
    # A short sleeve leaves a furred forearm, shorts a furred shin.
    bare, wrist = cuff < 0.7 * arm_len, arm_len - 0.1
    shorts = d.get("hem", 0.15) > 0.3 * hip
    # A beast's trousers stop above the hock and leave a furred shank.
    leg_hem = d["hem"] if shorts else 0.178 if straight else round(hip * 0.37, 3)
    # Where the paw, or the boot, begins.
    ankle = 0.2 if human else 0.178
    if straight and not human:
        ankle = 0.22 if shorts else 0.19
    if straight and not shorts:
        leg_hem = ankle = 0.15
    if barefoot:
        ankle = 0.1
    claws = []
    for s in (-1, 1):
        x = s * hx
        if straight:
            lumps += human_leg(d, s, shorts, leg_hem)
        # The leg of something that walks on its toes: a heavy haunch
        # carried forward to the knee, a shank that runs back to a hock
        # well off the ground, and a slim cannon down to the paw.
        hock_y = hip * (1 - HOCK)
        cannon = lambda y: hz * 0.86 * (y - PAD) / (hock_y - PAD)
        # The thigh keeps its weight all the way to the knee and stands
        # out at the hip; the shank and cannon are a limb, not a stick.
        leg = [((x + s * 0.012, hip - 0.03, -0.024), (th * 1.04, th * 0.9, th * 1.5)),
               ((x + s * 0.014, hip * 0.84, 0.3 * kz), (th * 1.06, th * 0.8, th * 1.46)),
               ((x + s * 0.008, hip * 0.72, 0.62 * kz), (th * 0.98, th * 0.72, th * 1.3)),
               ((x + s * 0.002, hip * 0.6, kz * 0.86), (th * 0.8, th * 0.62, th * 0.98)),
               ((x, hip * 0.47, 0.1 * kz), (th * 0.66, th * 0.6, th * 0.9)),
               ((x, hip * 0.38, hz * 0.5), (th * 0.56, th * 0.52, th * 0.72)),
               ((x, hock_y, hz * 0.86), th * 0.5),
               ((x, 0.2, cannon(0.2)), th * 0.44)]
        if straight:
            leg = []
        else:
            # The hem stands a little off the leg wherever the cloth ends.
            wide = lambda q: (q[0], q[2]) if isinstance(q, tuple) else (q, q)
            for (p0, r0), (p1, r1) in zip(leg, leg[1:]):
                if p1[1] <= leg_hem <= p0[1]:
                    u = (p0[1] - leg_hem) / (p0[1] - p1[1])
                    z = p0[2] + (p1[2] - p0[2]) * u
                    rx = wide(r0)[0] + (wide(r1)[0] - wide(r0)[0]) * u
                    rz = wide(r0)[1] + (wide(r1)[1] - wide(r0)[1]) * u
                    lumps.append(hull(((x, leg_hem + 0.03, z), (rx * 1.12, 0.03, rz * 1.12)),
                                      ((x, leg_hem + 0.008, z), (rx * 1.2, 0.012, rz * 1.2))))
        lumps += [hull(p, q) for p, q in zip(leg, leg[1:])]
        # A paw, not a foot: the cannon comes down onto a broad pad that
        # is all there is on the ground, and three round toes.
        f = d.get("foot", 1.0) * 1.2
        fx = x + s * 0.014
        if not straight:
            lumps += [hull(((x, 0.22, cannon(0.22)), th * 0.42), ((x, 0.1, -0.03), 0.054)),
                      hull(((x, 0.09, -0.024), 0.046), ((fx, 0.05 * f, 0.062 * f), (0.08 * f, 0.05 * f, 0.062 * f)))]
        for dx in () if straight else (-0.05, 0.0, 0.05):
            tz = (0.15 - abs(dx) * 0.4) * f
            lumps.append(hull(((fx + dx * f, 0.044 * f, 0.09 * f), 0.04 * f),
                              ((fx + dx * 1.16 * f, 0.036 * f, tz), 0.035 * f)))
            # A blunt claw at the end of each toe, pointing at the ground.
            claws.append(hull(((fx + dx * 1.16 * f, 0.034 * f, tz + 0.016 * f), 0.013 * f, 1),
                              ((fx + dx * 1.2 * f, 0.012 * f, tz + 0.05 * f), 0.004 * f, 1)))
        # The arm, held off the side for now.
        c, sn = math.cos(s * SPREAD), math.sin(s * SPREAD)

        def P(dx, down, dz):
            px, py = s * (0.01 + dx), -down
            return (s * sx + px * c - py * sn, sy + px * sn + py * c, dz)

        # A round shoulder, a lean elbow, a fuller forearm and a soft cuff.
        # The sleeve widens from the elbow and hangs a little behind the wrist.
        w = bell
        arm = [(P(-0.012, 0.012, 0), a * 1.14), (P(-0.002, 0.2 * arm_len, -0.004), a * (1.02 + 0.08 * w)),
               (P(0, 0.47 * arm_len, -0.006), a * (0.86 + 0.26 * w)), (P(0, 0.62 * arm_len, 0.0), a * (0.92 + 0.34 * w)),
               (P(0, cuff - 0.09, 0.004 - 0.012 * w), a * (0.94 + 0.44 * w)), (P(0, cuff - 0.03, 0.008 - 0.016 * w), a * (1.1 + 0.4 * w)),
               (P(0, cuff - 0.008, 0.008 - 0.016 * w), (a * (1.04 + 0.4 * w), 0.014, a * (1.04 + 0.4 * w)))]
        if bare:
            arm = [(P(-0.012, 0.012, 0), a * 1.14), (P(0, cuff - 0.07, 0), a * (1.1 + 0.16 * w)), (P(0, cuff - 0.025, 0.002), a * (1.18 + 0.2 * w)),
                   (P(0, cuff - 0.008, 0.002), (a * (1.16 + 0.2 * w), 0.014, a * (1.16 + 0.2 * w)))]
            fore = [(P(0, cuff - 0.04, 0), a * 0.94), (P(0, 0.47 * arm_len, -0.004), a * 0.82), (P(0, 0.62 * arm_len, 0.006), a * 0.94),
                    (P(0, arm_len - 0.12, 0.012), a * 0.72)]
            lumps += [hull(p, q) for p, q in zip(fore, fore[1:])]
        lumps += [hull(p, q) for p, q in zip(arm, arm[1:])]
        # A sloping shoulder from the collar out to the sleeve.
        lumps.append(hull(((s * 0.05, sy + 0.05, 0), 0.058 * b), (P(-0.014, 0.01, 0), a * 1.08)))
        # A paw of a hand: a broad palm, three fingers and a thumb.
        g = d.get("hand", 1.22)
        if human:
            # A hand: a flat palm, four fingers held together and a thumb.
            lumps += [hull((P(0, max(cuff - 0.03, arm_len - 0.13), 0.012), a * 0.62),
                           (P(0, arm_len - 0.012, 0.026), (a * 0.58, a * 0.9, a * 1.0)))]
            for i, dz in enumerate((-0.034, -0.011, 0.012, 0.035)):
                reach = (0.07, 0.085, 0.09, 0.08)[i]
                lumps.append(hull((P(0, arm_len + 0.02, 0.028 + dz * 0.9), a * 0.3),
                                  (P(-0.008, arm_len + reach, 0.034 + dz), a * 0.21)))
            lumps.append(hull((P(-0.02, arm_len - 0.03, 0.05), a * 0.36), (P(-0.04, arm_len + 0.03, 0.085), a * 0.23)))
            continue
        # A broad mitt of a palm; the middle finger is the longest and each
        # ends in a claw of its own length.
        lumps += [hull((P(0, max(cuff - 0.03, arm_len - 0.13), 0.012), a * 0.7),
                       (P(0, arm_len - 0.01, 0.03), (a * 0.7 * g, a * 0.95 * g, a * 1.1 * g)))]
        for dz, dx, reach in ((-0.036, 0.0, 0.092), (0.012, 0.012, 0.112), (0.06, 0.0, 0.1)):
            end = arm_len + reach * g
            lumps.append(hull((P(0, arm_len + 0.012, 0.03 + dz * 0.8 * g), a * 0.42 * g),
                              (P(-0.014 + dx, end, 0.036 + dz * g), a * 0.21 * g)))
            claws.append(hull((P(-0.014 + dx, end, 0.036 + dz * g), a * 0.16 * g, 1),
                              (P(-0.024 + dx, end + 0.034 * g, 0.04 + dz * 1.05 * g), 0.003, 1)))
        lumps.append(hull((P(-0.032, arm_len - 0.02, 0.055), a * 0.42 * g), (P(-0.058, arm_len + 0.045, 0.104), a * 0.26 * g)))
    skin = melt(lumps, 0.007, d.get("skin_tris", 7600), smoothing=5)
    # Clean seams where one garment ends: the jumper's hem, the collar, the
    # trouser hems and the cuffs.
    bm = bmesh.new()
    bm.from_mesh(skin)
    # The hem is cut flat: straighten the arch over the tail, cut, and put
    # it back.
    for v in bm.verts:
        v.co.z -= hem_y(to_fig(v.co)) - hem
    for y in (hem - 0.004, hem - 0.004 + BAND):
        bmesh.ops.bisect_plane(bm, geom=list(bm.verts) + list(bm.edges) + list(bm.faces),
                               plane_co=to_b((0, y, 0)), plane_no=to_b((0, 1, 0)), dist=0.0001)
    for v in bm.verts:
        v.co.z += hem_y(to_fig(v.co)) - hem
    cuts = [((0, ntop, 0), (0, 1, 0)), ((0, ankle, 0), (0, 1, 0)), ((0, ntop - BAND, 0), (0, 1, 0))]
    banded = leg_hem > ankle + 0.01
    if banded:
        cuts += [((0, leg_hem, 0), (0, 1, 0)), ((0, leg_hem + BAND, 0), (0, 1, 0))]
    # A human in shorts wears socks turned down over the boots.
    sock = ankle + 0.075 if human and shorts else ankle
    if sock > ankle:
        cuts.append(((0, sock, 0), (0, 1, 0)))
    for s in (-1, 1):
        c, sn = math.cos(s * SPREAD), math.sin(s * SPREAD)
        for down in (cuff, cuff - BAND, wrist) if bare else (cuff, cuff - BAND):
            cuts.append(((s * sx + down * sn, sy - down * c, 0), (sn, -c, 0)))
    # Mending: a knee patched with wool from an old jumper, an elbow with
    # trouser cloth. `patch` lists (where, side).
    knee_y = hip * (1 - (MID if straight else KNEE))
    knee = lambda p, s: (not shorts and abs(p[0] - s * hx) < 0.05 and knee_y - 0.055 < p[1] < knee_y + 0.06
                         and p[2] > (0.02 if straight else kz * 0.8))
    elbow = lambda p, down: not bare and 0.4 * arm_len < down < 0.6 * arm_len and p[2] < -0.012
    patches = [(where, s) for where, s in d.get("patch", ()) if not (where == "knee" and shorts)
               and not (where == "elbow" and bare)]
    for where, s in patches:
        if where == "knee":
            cuts += [((0, knee_y - 0.055, 0), (0, 1, 0)), ((0, knee_y + 0.06, 0), (0, 1, 0)),
                     ((s * hx - 0.05, 0, 0), (1, 0, 0)), ((s * hx + 0.05, 0, 0), (1, 0, 0))]
        else:
            c, sn = math.cos(s * SPREAD), math.sin(s * SPREAD)
            cuts += [((s * sx + down * sn, sy - down * c, 0), (sn, -c, 0)) for down in (0.4 * arm_len, 0.6 * arm_len)]
            cuts.append(((0, 0, -0.012), (0, 0, 1)))
    for co, no in cuts:
        bmesh.ops.bisect_plane(bm, geom=list(bm.verts) + list(bm.edges) + list(bm.faces),
                               plane_co=to_b(co), plane_no=to_b(no), dist=0.0001)
    paints = ["slot:coat", "slot:cloth", d.get("paw", "slot:pale"), fur,
              "hex:%06x" % d["shoe"] if straight and not barefoot else d.get("paw", "slot:pale"),
              "hex:%06x" % d.get("sock", 0xe4dccb), SEAM]
    for f in bm.faces:
        p = to_fig(f.calc_center_median())
        side = 1 if p[0] > 0 else -1
        share, down = rig.arm_share(p, side, SPREAD)
        if share > 0.5:
            f.material_index = 0 if down < cuff - BAND else 6 if down < cuff else 3 if bare and down < wrist else 2
        elif p[1] > ntop:
            f.material_index = 3
        elif p[1] > hem_y(p) - 0.004:
            f.material_index = 6 if p[1] > ntop - BAND or p[1] < hem_y(p) - 0.004 + BAND else 0
        elif banded and leg_hem < p[1] < leg_hem + BAND:
            f.material_index = 6
        else:
            f.material_index = 1 if p[1] > leg_hem else 3 if p[1] > sock else 5 if p[1] > ankle else 4
        if share > 0.5 and ("elbow", side) in patches and elbow(p, down):
            f.material_index = 1
        if share <= 0.5 and ("knee", side) in patches and knee(p, side):
            f.material_index = 0
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    skin = bpy.data.meshes.new("frag")
    bm.to_mesh(skin)
    bm.free()
    def hung(me):
        """Each point's joints; then the arms are let hang."""
        shares = []
        layer = me.attributes.get(SMOOTH)
        for v in me.vertices:
            p = to_fig(v.co)
            w = rig.weigh(p, SPREAD)
            shares.append(w)
            if layer:
                # The kept normal turns with the arm.
                for side, joints in ((-1, (11, 12)), (1, (13, 14))):
                    m = sum(share for j, share in w if j in joints)
                    n = to_fig(Vector(layer.data[v.index].vector))
                    if m > 0 and n.length > 0.5:
                        hang = SPREAD - math.radians(d.get("arm_out", 3.5 if human else 8.0))
                        c, sn = math.cos(side * hang), math.sin(side * hang)
                        q = Vector((n[0] * c + n[1] * sn, -n[0] * sn + n[1] * c, n[2]))
                        layer.data[v.index].vector = to_b(n.lerp(q, m).normalized())
            for side, joints in ((-1, (11, 12)), (1, (13, 14))):
                m = sum(share for j, share in w if j in joints)
                if m > 0:
                    x, y = p[0] - side * sx, p[1] - sy
                    # Not quite straight: the hands clear the haunches.
                    hang = SPREAD - math.radians(d.get("arm_out", 3.5 if human else 8.0))
                    c, sn = math.cos(side * hang), math.sin(side * hang)
                    q = (side * sx + x * c + y * sn, sy - x * sn + y * c, p[2])
                    v.co = to_b(tuple(u + (v_ - u) * m for u, v_ in zip(p, q)))
        return shares

    body.put(skin, paints, skin=hung(skin))
    # Horn that shows against the paw: pale on a dark one, dark on a pale.
    paw = d.get("paw", "slot:pale")
    tone = int(paw[4:], 16) if paw.startswith("hex:") else d["tints"][paw[5:]]
    dark = sum((tone >> k) & 255 for k in (16, 8, 0)) < 330
    for claw in claws:
        body.put(claw, "hex:d9cfbe" if dark else "hex:3b3533", skin=hung(claw))
    body.rig = rig
    return prof


def lock(points, width):
    """Flattened lock along a cubic. Carry the wide axis around the bend."""
    a, b, c, d = points
    bm = bmesh.new()
    across = Vector((1, 0, 0))
    rows = []
    for t, size in ((0, .52), (.16, .9), (.32, 1), (.48, .95), (.64, .8),
                    (.78, .56), (.9, .29), (1, .035)):
        u = 1-t
        p = a*u**3 + b*(3*t*u*u) + c*(3*t*t*u) + d*t**3
        tangent = ((b-a)*u*u + (c-b)*(2*t*u) + (d-c)*t*t).normalized()
        normal = tangent.cross(across).normalized()
        across = normal.cross(tangent)
        row = []
        for k in range(8):
            angle = math.tau*k/8
            offset = across*math.cos(angle) + normal*(.64*math.sin(angle))
            row.append(bm.verts.new(p + offset*(width*size)))
        if rows:
            prev = rows[-1]
            for k in range(8):
                bm.faces.new((prev[k-1], prev[k], row[k], row[k-1]))
        rows.append(row)
    bm.faces.new(rows[0])
    bm.faces.new(rows[-1])
    return finish(bm)


def shade(pieces, objects, d):
    """Paint the finished figure: every corner gets a tone that multiplies
    its flat colour in the game. Creases and overhangs are darkened by how
    much of the sky the rest of the figure hides from them (under the chin
    and the fringe, between the fingers, behind a hem), fur is darker along
    the back and the crown and mottled, cloth is faintly uneven, and
    whatever is near the ground carries the island's mud."""
    from mathutils import noise
    points, faces, spans = [], [], {}
    for name, ob in objects.items():
        me, plain, off = ob.data, pieces[name].plain, len(points)
        spans[name] = off
        points += [ob.matrix_world @ v.co for v in me.vertices]
        for p in me.polygons:
            if not all(plain[i] for i in p.vertices):
                faces.append([off + i for i in p.vertices])
    tree = BVHTree.FromPolygons(points, faces)
    # Rays over the hemisphere, more of them near its pole.
    count, reach = 28, 0.2
    rays = []
    for i in range(count):
        z = math.sqrt(1 - (i + 0.5) / count)
        a = i * 2.39996
        rr = math.sqrt(1 - z * z)
        rays.append((rr * math.cos(a), rr * math.sin(a), z))
    hip = d["hip"]
    fur = {"slot:body", "slot:pale", d.get("paw", "slot:pale"), d.get("tail_end", "slot:pale")}
    human = d.get("human", False)

    def tone(paint, p, n):
        """`p` and `n` in figure space."""
        t = 1.0
        q = Vector(p)
        if paint in fur and not human:
            # Darker where the weather falls, and never one flat colour.
            over = max(n[1], -n[2])
            t *= 1 - 0.13 * smoothstep(-0.1, 0.9, over)
            t *= 0.955 + 0.045 * noise.noise(q * 7.0) + 0.03 * noise.noise(Vector((q.x * 31, q.y * 5, q.z * 31)))
        elif paint in ("slot:coat", "slot:cloth") or (paint.startswith("hex:") and not human):
            t *= 0.97 + 0.03 * noise.noise(q * 11.0)
        if paint == "slot:cloth":
            # Trouser legs darken towards the hem.
            t *= 1 - 0.13 * (1 - smoothstep(0.34 * hip, 0.34 * hip + 0.2, p[1]))
        # Mud on whatever walks the island.
        t *= 1 - 0.16 * (1 - smoothstep(0.015, 0.13, p[1]))
        return t

    for name, ob in objects.items():
        me, plain, off = ob.data, pieces[name].plain, spans[name]
        paints = pieces[name].paints
        light = []
        for v in me.vertices:
            if plain[v.index]:
                light.append(1.0)
                continue
            n = v.normal
            side = n.orthogonal().normalized()
            up = n.cross(side)
            at = points[off + v.index] + n * 0.005
            hidden = 0.0
            for x, y, z in rays:
                hit = tree.ray_cast(at, side * x + up * y + n * z, reach)
                if hit[0] is not None:
                    hidden += 1 - hit[3] / reach
            light.append(1 - 0.72 * min(1.0, 1.9 * hidden / count))
        # Soften: one pass over the edges, so no single vertex is a spot.
        near = [[] for _ in me.vertices]
        for e in me.edges:
            a, b = e.vertices
            near[a].append(b)
            near[b].append(a)
        light = [0.5 * light[i] + 0.5 * sum(light[j] for j in near[i]) / len(near[i]) if near[i] and not plain[i] else light[i]
                 for i in range(len(light))]
        # Read everything before the layer exists: writing to it makes
        # Blender work the normals out again at every read.
        facing = [to_fig(v.normal) for v in me.vertices]
        tones = [1.0] * (4 * len(me.loops))
        for p in me.polygons:
            paint = paints[p.material_index]
            for li, vi in zip(p.loop_indices, p.vertices):
                if not plain[vi]:
                    c = light[vi] * tone(paint, to_fig(points[off + vi]), facing[vi])
                    tones[4 * li:4 * li + 3] = (c, c, c)
        layer = me.color_attributes.new("Col", "FLOAT_COLOR", "CORNER")
        layer.data.foreach_set("color", tones)
        me.color_attributes.active_color = layer
        me.color_attributes.render_color_index = me.color_attributes.find("Col")


def figure(key, d):
    if d.get("whole"):
        # Broad thighs need hips wide enough to keep them apart.
        straight = d.get("human") or d.get("straight")
        d = dict(d, hip_x=round(max(d["hip_x"], d["thigh"] * (0.8 if straight else 1.0) + 0.016), 3))
    hip, hx, sy, sx, ny, r = d["hip"], d["hip_x"], d["shoulder"], d["shoulder_x"], d["neck"], d["skull"]
    bulk, fur, hair = d.get("bulk", 1.0), "slot:body", "hex:%06x" % d["hair"]
    human = d.get("human", False)
    hs = d.get("head_scale", 1.0)
    c = (0.0, ny + (1.08 if human else 0.9) * r, 0.035)
    at = lambda x, y, z: (c[0] + x * r, c[1] + y * r, c[2] + z * r)
    pieces = {}

    # Head: skull, snout, cheek ruff and ears under one skin.
    head = pieces["head"] = Piece("head", (0.0, ny, 0.02))
    mz, mw = d["muzzle"], d.get("muzzle_w", 1.0)
    lumps = [
        hull((c, (r, 0.9 * r, 0.96 * r))),
        hull((at(0, -0.28, 0.62), (0.5 * r * mw, 0.4 * r, 0.42 * r)),
             (at(0, -0.36, 0.72 + mz), (0.2 * r * mw, 0.17 * r, 0.16 * r))),
        hull(((0, ny - 0.1, 0.0), 0.062 * hs), (at(0, -0.5, -0.1), 0.075 * hs)),
    ]
    if human:
        # A continuous profile from chin to temples. Shape the jaw below
        # the eyes independently of the forehead and cap.
        jaw = d.get("jaw", 1.0)
        profile = [
            (-0.99, 0.45, 0.10*jaw, 0.12), (-0.94, 0.39, 0.34*jaw, 0.34),
            (-0.81, 0.25, 0.57*jaw, 0.58), (-0.60, 0.10, 0.77*jaw, 0.79),
            (-0.37, 0.03, 0.91 + (jaw-1)*0.43, 0.91), (-0.12, 0, 0.978, 0.96),
            (0.12, -0.02, 1, 0.98), (0.40, -0.04, 0.94, 0.92),
            (0.66, -0.06, 0.75, 0.74), (0.84, -0.08, 0.46, 0.46),
            (0.92, -0.08, 0.12, 0.12),
        ]
        lumps = [
            loft([(c[1]+y*r, 0, c[2]+z*r, rx*r, rz*r) for y,z,rx,rz in profile]),
            hull((at(0, -0.14, 0.88), 0.095*r, 3),
                 (at(0, -0.38, 0.96), (0.112*r, 0.085*r, 0.105*r), 3)),
            hull(((0, ny - 0.1, 0.0), 0.05 * hs), (at(0, -0.5, -0.1), 0.058 * hs)),
        ]
        for s in (-1, 1):
            lumps.append(hull((at(s*0.965, -0.15, 0.02), (0.155*r, 0.235*r, 0.155*r), 3)))
    feline = key.startswith("lynx")
    fox = key.startswith("fox")
    canine = fox or key.startswith("wolf")
    if feline:
        # A pair of rounded whisker pads above a tucked chin. Keep a
        # continuous surface under both lobes of the animated smile.
        lumps[1] = hull((at(0, -0.42, 0.48), (0.57*r, 0.42*r, 0.42*r)),
                        (at(0, -0.58, 0.58 + mz), (0.32*r, 0.21*r, 0.21*r)))
        for side in (-1, 1):
            lumps.append(hull((at(side*0.28, -0.34, 0.64), (0.36*r, 0.29*r, 0.32*r)),
                              (at(side*0.15, -0.36, 0.69 + mz), (0.21*mw*r, 0.195*r, 0.21*r))))
    if canine:
        # One long wedge from the forehead to the nose: a shallow stop, a
        # broad base under the eyes, a ridge over each eye and a slim jaw.
        lumps[0] = hull((c, (0.98 * r, 0.88 * r, 0.95 * r)))
        lumps[1] = hull((at(0, -0.26, 0.50), (0.56 * r * mw, 0.40 * r, 0.42 * r)),
                        (at(0, -0.33, 0.62 + 0.5 * mz), (0.37 * r * mw, 0.27 * r, 0.26 * r)),
                        (at(0, -0.37, 0.66 + mz), (0.22 * r * mw, 0.17 * r, 0.15 * r)))
        lumps.append(hull((at(0, -0.53, 0.40), (0.47 * r * mw, 0.30 * r, 0.42 * r)),
                        (at(0, -0.56, 0.52 + 0.9 * mz), (0.17 * r * mw, 0.11 * r, 0.17 * r))))
        lumps.append(hull((at(0, 0.20, 0.76), 0.24 * r), (at(0, -0.24, 0.72 + mz), 0.13 * r)))
        for s in (-1, 1):
            lumps.append(hull((at(s * 0.20, 0.33, 0.80), 0.15 * r), (at(s * 0.74, 0.44, 0.44), 0.17 * r)))
            lumps.append(hull((at(s * 0.50, -0.30, 0.58), 0.27 * r)))
    # Otters and seals: a round, low skull, a short broad muzzle with two
    # big whisker pads and a thick neck. No ruff; the otter has small round
    # ears low on the sides of the head, the seal none at all.
    otter, seal = key.startswith("otter"), key.startswith("seal")
    coast = otter or seal
    neck_r = d.get("neck_r", 1.0)
    if coast:
        lumps[0] = hull((c, ((1.06 if otter else 1.0) * r, (0.86 if otter else 0.93) * r, 0.97 * r)))
        lumps[1] = hull((at(0, -0.40, 0.48), (0.6 * r * mw, 0.42 * r, 0.44 * r)),
                        (at(0, -0.56, 0.58 + mz), (0.34 * r * mw, 0.22 * r, 0.22 * r)))
        lumps[2] = hull(((0, ny - 0.1, 0.0), 0.062 * neck_r * hs), (at(0, -0.5, -0.1), 0.075 * neck_r * hs))
        for side in (-1, 1):
            lumps.append(hull((at(side * 0.27 * mw, -0.33, 0.64), (0.38 * r, 0.30 * r, 0.33 * r)),
                              (at(side * 0.17 * mw, -0.35, 0.69 + mz), (0.25 * mw * r, 0.21 * r, 0.22 * r))))
    # Cheek fur is a few swept points, not a collar as wide as the shoulders.
    ruff = d.get("ruff", 1.0) * 0.86
    flaps = []
    for s in () if human else (-1, 1):
        if coast:
            lumps.append(hull((at(s * 0.6, -0.3, 0.16), (0.42 * r, 0.44 * r, 0.5 * r))))
            if otter:
                lumps.append(hull((at(s * 0.93, 0.42, -0.05), (0.2 * r, 0.2 * r, 0.09 * r))))
                head.put(hull((at(s * 0.95, 0.43, 0.035), (0.115 * r, 0.115 * r, 0.04 * r))), "hex:%06x" % d["ear_in"])
            continue
        if feline:
            # A lynx's hanging sideburns, a shorthair's unbroken
            # cheek, or a fan of long fur swept back into the mane.
            tips = {
                "lynx": ((1.19, -0.28, -0.19), (1.14, -0.82, -0.12), (0.93, -1.03, 0.18)),
                "lynx-b": (),
                "lynx-c": ((1.32, -0.19, -0.16), (1.48, -0.54, -0.24),
                           (1.30, -0.88, -0.03), (1.02, -1.04, 0.21)),
            }[key]
            lumps.append(hull((at(s * 0.63, -0.27, 0.20), (0.39*r, 0.46*r, 0.51*r))))
        elif fox:
            # Sweep the cheek fur back from the jaw, leaving the muzzle narrow.
            lumps.append(hull((at(s * 0.69, -0.32, 0.14), (0.37 * r, 0.43 * r, 0.47 * r))))
            if key == "fox":
                tips = ((1.34, -0.09, -0.04), (1.26, -0.56, -0.12), (1.04, -0.89, 0.14))
            elif key == "fox-b":
                tips = ((1.20, -0.40, -0.22), (1.04, -0.99, -0.15))
            else:
                tips = ((1.25, -0.21, 0.03), (1.22, -0.73, 0.05), (0.95, -1.10, 0.22))
        else:
            lumps.append(hull((at(s * 0.62, -0.33, 0.12), (0.40 * r, 0.46 * r, 0.49 * r))))
            tips = ((1.29, -0.17, -0.18), (1.4, -0.54, -0.22), (1.17, -0.95, 0.06))
            if "ear_tip" in d:
                tips = ()
            elif key == "wolf-c":
                tips = ((1.18, -0.40, -0.26), (1.07, -1.11, -0.10), (0.86, -1.20, 0.31))
        for tx, ty, tz in tips:
            lumps.append(hull((at(s * 0.72, -0.38, 0.2), 0.3 * r),
                              (at(s * (0.72 + (tx - 0.72) * ruff), ty, tz), 0.02)))
        ear, ew, lean = d["ear"], d.get("ear_w", 1.0), d.get("ear_lean", 0.3)
        if "ear_tip" in d:
            # A lop ear: a flap from the crown down beside the cheek.
            tx, ty, tz = d["ear_tip"]
            rings = [(0.74, 0.55, 0, 0.14, 0.16), (0.78, 0.79, 0, 0.19, 0.25),
                     (0.60, 0.92, 0, 0.23, 0.32), (0.21, 1.03, 0.04, 0.18, 0.36),
                     (-0.26, 1.11, 0.10, 0.19, 0.43), (ty + 0.12, tx, tz, 0.16, 0.37),
                     (ty, tx, tz, 0.11, 0.25), (ty - 0.06, tx, tz, 0.04, 0.08)]
            flaps.append(loft([(c[1] + y * r, s * x * r, c[2] + z * r, w * r, depth * r)
                               for y, x, z, w, depth in rings]))
            continue
        cupped_ear(head, at, s, ear, ew, lean, d["ear_in"])
        # Start the ink brush inside the rounded apex.
        root = at(s * (0.54 + lean * 0.79), 0.56 + ear, -0.18)
        tip = at(s * (0.56 + lean * 0.88), 0.70 + ear, -0.16)
        if d.get("ear_tuft"):
            head.put(hull((root, 0.02), (add(tip, (s * 0.03, 0.11, -0.01)), 0.006)), "slot:ink")

    def cheek_line(x, z=1.0):
        # A shallow V under the eyes, climbing onto the cheek ruff.
        if coast:
            # The pale muzzle and throat: the edge falls away behind the cheek.
            u = min(abs(x), 1.0)
            return ((-0.2 + 0.2 * u * u) if otter else (-0.3 + 0.34 * u * u)) - 1.5 * max(0.0, 0.3 - z)
        if feline:
            # Pale bridge tapering down between the eyes.
            u = min(abs(x), 1.0)
            return -0.34 + 0.29*u*u + (0.48 if key == "lynx-b" else 0.13) * max(0, 1 - 3*u)**2
        if fox:
            return -0.24 + 0.31 * min(abs(x), 1.0) ** 3
        return -0.22 - 0.31 * abs(x) + 0.52 * min(x * x, 1.0)

    def face(p):
        if human:
            return None
        x, y, z = (p[0] - c[0]) / r, (p[1] - c[1]) / r, (p[2] - c[2]) / r
        if y < cheek_line(x, z) and z > -0.33:
            return "slot:pale"
        return None

    skin = melt(lumps, 0.006, 2800, smoothing=20) if human else melt(lumps, 0.009, 3600)
    if not human:
        # Cut a clean colour boundary through the decimated triangles.
        # Flatten the curved seam for the plane cut, then restore it.
        bm = bmesh.new()
        bm.from_mesh(skin)
        for v in bm.verts:
            v.co.z -= r * cheek_line(v.co.x / r, (-v.co.y - c[2]) / r)
        bmesh.ops.bisect_plane(bm, geom=list(bm.verts) + list(bm.edges) + list(bm.faces),
                               plane_co=(0, 0, c[1]), plane_no=(0, 0, 1), dist=0.0001)
        for v in bm.verts:
            v.co.z += r * cheek_line(v.co.x / r, (-v.co.y - c[2]) / r)
        if feline or fox:
            # Return the pale patch cleanly around the back of the jaw.
            bmesh.ops.bisect_plane(bm, geom=list(bm.verts) + list(bm.edges) + list(bm.faces),
                                   plane_co=(0, -c[2] + 0.33*r, 0), plane_no=(0, 1, 0), dist=0.0001)
        skin = finish(bm)
    head.put(skin, fur, face)
    tree = BVHTree.FromPolygons([v.co for v in skin.vertices], [tuple(q.vertices) for q in skin.polygons])

    def onface(x, y, out=0.0):
        # The point of the face in front of (x, y), in skull radii.
        hit = tree.ray_cast(to_b(at(x, y, 3.0)), Vector((0, 1, 0)))[0]
        return add(to_fig(hit), (0, 0, out)) if hit else at(x, y, 0.9)

    if flaps:
        head.put(melt(flaps, 0.011, 420), "hex:%06x" % d["ear_in"])
    if human:
        # The mouth: corners lifted by `smile`, `grin` wide (both in skull radii).
        smile, grin = d.get("smile", 0.07), d.get("grin", 0.2)
        line = [onface(grin * t, -0.645 + smile * t * t, 0.003) for t in (-1, -0.55, 0, 0.55, 1)]
        for (a, b), (ra, rb) in zip(zip(line, line[1:]), ((0.003, 0.0055), (0.0055, 0.0065), (0.0065, 0.0055), (0.0055, 0.003))):
            # Flat on the face: lips that stand out read as a beak from the side.
            head.put(hull((a, (ra, ra, 0.003), 1), (b, (rb, rb, 0.003), 1)), "hex:%06x" % d.get("lips", 0x7a3f3a))
    elif canine:
        # A broad wedge of a nose pad, wrapped over the tip of the snout.
        head.put(hull((at(0, -0.24, 0.72 + mz), (0.20 * r * mw, 0.105 * r, 0.11 * r)),
                      (at(0, -0.37, 0.77 + mz), (0.09 * r, 0.07 * r, 0.07 * r))), "slot:ink")
    else:
        nose = d.get("nose", 1.0)
        head.put(hull((at(0, -0.205, 0.86 + mz), (0.15*r*nose, 0.066*r*nose, 0.10*r)),
                      (at(0, -0.30, 0.90 + mz), (0.045*r, 0.044*r, 0.05*r))), "slot:ink")
    if coast:
        # Three long whiskers from each pad, swept out and back.
        for s in (-1, 1):
            for j in range(3):
                p = onface(s * (0.3 + 0.035 * j), -0.36 - 0.075 * j, 0.0)
                end = add(p, (s * r * (0.66 - 0.07 * j), r * (0.07 - 0.14 * j), -r * 0.16))
                head.put(hull((p, 0.0042, 1), (end, 0.0012, 1)), "hex:%06x" % d["whisker"])
    # Eyes: an almond opening drawn on the face.
    for s in (-1, 1):
        ex, ey = s * d.get("eye_x", 0.44) * r, d.get("eye_y", 0.02) * r
        e, n, w, h = almond_eye(head, tree, d, r, s, to_b(onface(ex / r, ey / r)), fur)
        turn = Vector((0, -1, 0)).rotation_difference(n)
        ux, uz = turn @ Vector((1, 0, 0)), turn @ Vector((0, 0, 1))
        if human or "brow" in d:
            # Keep brows in their own primitive, separate even from matching hair and ears.
            # A brow: (tilt, lift) in eye heights; a positive tilt lifts the inner end.
            tilt, lift = d.get("brow", (0.0, 0.0))
            up = 1.22 if human else 1.02
            # A human brow is a fine arch that thins to its outer end.
            path = ((-0.85, tilt - 0.03), (-0.3, 0.6 * tilt + 0.07), (0.35, 0.09), (1.02, -tilt - 0.12)) if human else \
                ((-0.8, tilt), (0.1, 0.07), (.46 if key == "wolf" else .58 if feline else .78, -tilt - .1))
            # Follow the temple under the fringe. A straight extension of
            # the eye plane pokes through the hair in three-quarter view.
            ends = [to_fig(e + ux * (s * w * x) + uz * h * (up + lift + y)) for x, y in path]
            ends = [onface(x/r, (y-c[1])/r, .002 if human else .01) for x, y, _ in ends]
            thick = [v * hs for v in ((0.0042, 0.0056, 0.005, 0.0022) if human else (0.011, 0.012, 0.007))]
            for i in range(len(ends) - 1):
                head.put(hull((ends[i], thick[i], 1), (ends[i + 1], thick[i + 1], 1)),
                         "hex:30241f" if human else d["brow_tint"])
        if "glasses" in d:
            # Round wire rims standing just off the lashes.
            g, rim = e + n * 0.017 + uz * (0.05 * w), w * 1.2
            ring = [to_fig(g + ux * (rim * math.cos(math.tau * i / 20)) + uz * (rim * 0.94 * math.sin(math.tau * i / 20)))
                    for i in range(20)]
            wire = "hex:%06x" % d["glasses"]
            for a, b in zip(ring, ring[1:] + ring[:1]):
                head.put(hull((a, 0.0026, 1), (b, 0.0026, 1)), wire)
            inner, outer = to_fig(g - ux * (s * rim)), to_fig(g + ux * (s * rim))
            head.put(hull((inner, 0.0026, 1), ((0, inner[1] + 0.006, inner[2] + 0.006), 0.0026, 1)), wire)
            head.put(hull((outer, 0.0026, 1), (at(s * 0.98, 0.02, 0.0), 0.0026, 1)), wire)
    # Only fuse the foundation. Keep the ridges and tapered ends of the locks.
    mop = d.get("mop", 1.0)
    locks = [hull((at(0, 0.62 - 0.2 * (1 - mop), -0.18), (0.78 * r, 0.42 * r * max(mop, 0.1), 0.8 * r)))]
    if key == "lynx-b":
        # A close crop following the back of the skull.
        locks = [hull((at(0, 0.51, -0.12), (0.74*r, 0.41*r, 0.71*r), 3))]
    if "mane" in d and not human:
        # Sweep a continuous fall of hair from the crown to the nape.
        locks.append(hull((at(0, 0.32, -0.56), (0.79*r, 0.62*r, 0.54*r)),
                          (at(0, max(-1.24, d["mane"][-1][1]+.53), -.83), (0.58*r, 0.42*r, 0.27*r))))
    if human:
        # Hair lies over the crown, the sides and the back of the skull.
        hair = "slot:pale"
        cy, ry = d.get("cap", (0.2, 0.9))
        locks.append(hull((at(0, cy, -0.22), (1.1*r, ry*r, 0.97*r), 3)))
        if "mane" in d:
            # A continuous curtain over the raised back of the scarf.
            locks.append(hull((at(0, 0, -0.78), (0.78*r, 0.6*r, 0.41*r)),
                              (at(0, -1.62, -1.06), (0.64*r, 0.36*r, 0.22*r))))
        if "bun" in d:
            bx, by, bz, br = d["bun"]
            locks.append(hull((at(bx, by, bz), br * r)))
        for px, py, pz, pr in d.get("puffs", ()):
            locks.append(hull((at(px, py, pz), pr * r)))
    if key == "otter":
        locks = [hull((at(0, .78, .18), (.48*r, .21*r, .47*r), 3))]
    if mop > 0:
        head.put(melt(locks, 0.007, 1350, smoothing=8) if human else melt(locks, 0.012, 650), hair)

        def sweep(width, *points):
            head.put(lock([to_b(at(*p)) for p in points], width*r), hair)

        # Rise from the part, round the forehead, then turn the tips
        # towards the face. Split the longer sweeps into unequal points.
        for x0, x1, y1, z1 in d["locks"]:
            side = 1 if x1 > x0 else -1
            rise = 1.28 if human else .94 + .35*mop
            if not human:
                z1 -= .06 + .44*max(0, y1-.22)
                rise -= .35*max(0, y1-.34)
            root = (x0*.72, .84 if human else .68, -.12)
            arch = (x0, rise, .42)
            bend = (x0*.34 + x1*.66, y1+.23, z1+(.29 if human else .17))
            sweep(.26 if human else .224, root, arch, bend, (x1, y1, z1))
            if y1 < .47:
                sweep(.105, root, (x0-side*.17, rise+.06, .45),
                      (bend[0]-side*.19, y1+.34, z1+(.32 if human else .21)),
                      (x1-side*.16, y1+.12, z1+.065))
        for side in (-1, 1):
            if human:
                sweep(.21, (side*.58, .81, .02), (side*1.04, .68, .44),
                      (side*.91, .08, .58), (side*.89, d["temple"], .42))
            for x, y, z in d.get("mane", ()):
                sweep(.34, (side*.38, .6, -.42), (side*.88, .27, -.94),
                      (side*(x+.17), y+.27, z-.32), (side*x, y, z))
            if "mane" in d:
                length = d["mane"][-1][1]
                sweep(.36, (side*.16, .84, -.23), (side*.26, .79, -1.26),
                      (side*.16, length*.68, -1.32), (side*.1, length + (.16 if side > 0 else .04), -.98))
            elif not human and key != "otter":
                sweep(.31, (side*.12, .73, .13), (side*.34, 1.15, -.47),
                      (side*.27, .54, -1.01), (side*.48, .21, -.79))
            elif human and "puffs" not in d:
                # Comb the back down behind the ears.
                for x in (.24, .69):
                    sweep(.32, (0, 1, -.14), (side*x, .94, -1.14),
                          (side*(x+.16), .02, -1.18+x*.46), (side*x, -.5+x*.17, -.86+x*.36))
        if "puffs" in d:
            for i, (x, y, z, radius) in enumerate(d["puffs"]):
                # Short hooks breaking up the outline of the curls.
                sign = -1 if i%2 else 1
                out = radius if z > 0 else -radius
                sweep(.18, (x, y+.1, z), (x-sign*.36, y+.2, z+out),
                      (x-sign*.21, y-.34, z+out*1.34), (x+sign*.14, y-.27, z+out*.92))
    if "knit" in d:
        # A knitted cap pulled down to the brows: a puffed crown in the
        # jumper's colour, a turned-up brim and a bobble.
        ring = lambda rows: loft([(c[1] + y * r, 0, c[2] - 0.02 * r, a * r, a * 0.98 * r) for y, a in rows])
        head.put(ring([(0.5, 0.94), (0.56, 1.0), (0.74, 0.9), (0.92, 0.7), (1.05, 0.44), (1.11, 0.16)]), "slot:coat")
        head.put(ring([(0.4, 0.93), (0.37, 1.03), (0.42, 1.07), (0.56, 1.06), (0.6, 1.01), (0.6, 0.93)]), "hex:%06x" % d["knit"])
        head.put(hull((at(0, 1.2, -0.02), 0.2 * r)), "hex:%06x" % d["knit"])

    # Body: hips in cloth, a loose jumper with a rolled collar, a chest ruff.
    body = pieces["body"] = Piece("body", (0.0, 0.0, 0.0))
    w = lambda v: v * bulk
    hw = hx + d["thigh"] * 0.85
    whole = d.get("whole") and "deck" not in d
    if not whole:
        body.put(loft([
            (hip - 0.13, 0, 0, 0.05, 0.05), (hip - 0.1, 0, 0, hw * 0.72, w(0.1)), (hip - 0.02, 0, -0.01, hw, w(0.125)),
            (hip + 0.07, 0, -0.005, hw * 0.96, w(0.12)), (hip + 0.11, 0, 0, hw * 0.8, w(0.1)),
        ]), "slot:cloth")
    t = sy - hip
    nk = 0.78 if human else 1.0
    # The jumper's outline by height, for whatever is worn over it.
    # A straight, deep barrel under the hound's stripes.
    waist = (0.185, 0.139) if key == "wolf-b" else (0.15, 0.112)
    if key in ("lynx-c", "fox-c"):
        waist = (0.184, 0.147)
    prof = [(hip + 0.035, 0.0, hw * 1.06, w(0.14)), (hip + 0.1, 0.0, hw * 1.03, w(0.137)), (hip + 0.42 * t, 0.0, w(waist[0]), w(waist[1])),
            (hip + 0.75 * t, 0.012, sx * 0.9, w(0.128)), (sy - 0.01, 0.005, sx * 0.97, w(0.118)), (sy + 0.05, 0.0, sx * 0.72, w(0.1)),
            (ny - 0.045, 0.0, 0.12 * nk, 0.105 * nk)]

    if whole:
        prof = seamless(key, d, body)
    elif "deck" in d:
        d["deck"](body, d)
    else:
        body.put(loft([
            (hip + 0.03, 0, 0, hw * 0.9, w(0.11)),
            *((y, 0, z, rx, rz) for y, z, rx, rz in prof),
            (ny - 0.005, 0, 0.005, 0.128 * nk, 0.118 * nk),
            (ny + 0.02, 0, 0.005, 0.11 * nk, 0.1 * nk), (ny + 0.02, 0, 0.005, 0.07 * nk, 0.066 * nk), (ny - 0.03, 0, 0, 0.06 * nk, 0.06 * nk),
        ]), "slot:coat")
    if not whole:
        body.put(hull(((0, ny - 0.07, 0), 0.066 * nk), ((0, ny + 0.05, 0.01), 0.066 * nk)), fur)

    def girth(y):
        for (y0, *a), (y1, *b) in zip(prof, prof[1:]):
            if y <= y1 or y1 == prof[-1][0]:
                u = min(1.0, max(0.0, (y - y0) / (y1 - y0)))
                return [p + (q - p) * u for p, q in zip(a, b)]

    def on(x, y, side=1, lift=1.03):
        cz, rx, rz = girth(y)
        return (x, y, cz + side * rz * lift * math.sqrt(max(0.04, 1 - (x / rx) ** 2)))

    def wrap(y0, y1, gx, gz, lip=0.012):
        ys = sorted({y0, y1} | {p[0] for p in prof if y0 < p[0] < y1})
        rings = [(y, 0, girth(y)[0], girth(y)[1] * gx, girth(y)[2] * gz) for y in ys]
        first, last = rings[0], rings[-1]
        return loft([(first[0] - lip, 0, first[2], first[3] / gx, first[4] / gz)] + rings
                    + [(last[0] + lip, 0, last[2], last[3] / gx, last[4] / gz)])

    if "bands" in d and "deck" not in d:
        # A striped jumper: (colour, count).
        tint, count = d["bands"]
        for i in range(count):
            y = hip + 0.13 + (sy - 0.07 - hip - 0.13) * i / max(1, count - 1)
            if whole:
                y = hip + 0.12 + (sy - 0.1 - hip - 0.12) * i / max(1, count - 1)
            body.put(wrap(y - 0.022, y + 0.022, 1.02, 1.025, 0.006), "hex:%06x" % tint)
    if whole and "deck" not in d:
        # Coloured yarn worked into the seams: a raglan line from the
        # collar to each armpit, front and back.
        for s in (-1, 1):
            for side in (1, -1):
                if side > 0 and ("vest" in d or d.get("bib")):
                    continue
                path = [on(s * (0.06 + (sx * 0.78 - 0.06) * u), ny - 0.065 - (ny - 0.065 - sy + 0.11) * u ** 1.25, side, 1.035)
                        for u in (0, 0.2, 0.4, 0.6, 0.8, 1)]
                for p0, p1 in zip(path, path[1:]):
                    body.put(hull((p0, 0.0075, 1), (p1, 0.0075, 1)), SEAM)
    if d.get("hood"):
        # A hood lying on the shoulders, its point hanging down the back.
        back = lambda x, y, out: add(on(x, y, -1, 1.0), (0, 0, -out))
        body.put(melt([hull(((0, ny - 0.03, -0.085 * bulk), (0.125, 0.05, 0.075)), (back(0, sy - 0.02, 0.05), (0.14, 0.06, 0.06)),
                            (back(0, sy - 0.15, 0.035), (0.085, 0.05, 0.04)), (back(0, sy - 0.25, 0.012), 0.022)),
                       *[hull(((s * 0.1, ny - 0.035, 0.0), (0.05, 0.036, 0.085)), ((s * 0.075, ny - 0.07, 0.1), (0.035, 0.03, 0.03)))
                         for s in (-1, 1)]], 0.008, 520), "slot:coat")
    if d.get("pocket"):
        # A pouch across the front of the tunic, its top edge sewn in yarn.
        y0, y1 = hip + 0.07, hip + 0.34 * t
        pw = 0.62 * girth(y0)[1]
        body.put(hull(*[(on(x * pw * (1 - 0.25 * v), y0 + (y1 - y0) * v, lift=1.04), (0.02, 0.02, 0.012), 1)
                        for x in (-1, -0.5, 0, 0.5, 1) for v in (0, 0.5, 1)]), "slot:coat")
        edge = [on(x * pw * 0.75, y1 + 0.004, lift=1.075) for x in (-1, -0.5, 0, 0.5, 1)]
        for p0, p1 in zip(edge, edge[1:]):
            body.put(hull((p0, 0.0075, 1), (p1, 0.0075, 1)), SEAM)
    if "vest" in d:
        # A padded body warmer, zipped down the front.
        body.put(wrap(hip + 0.3 * t, sy + 0.035, 1.035, 1.12), "hex:%06x" % d["vest"])
        zip_ = [on(0, hip + 0.3 * t + (sy + 0.02 - hip - 0.3 * t) * i / 5, lift=1.125) for i in range(6)]
        for a, b in zip(zip_, zip_[1:]):
            body.put(hull((a, (0.007, 0.007, 0.005), 1), (b, (0.007, 0.007, 0.005), 1)), "hex:d8d2c4")
    if d.get("bib"):
        # Dungarees: a high waist, a bib on the chest and straps to the collar.
        body.put(wrap(hip + 0.045, hip + 0.4 * t, 1.03, 1.04), "slot:cloth")
        y0, y1 = hip + 0.36 * t, hip + 0.8 * t
        bw = 0.5 * girth(y1)[1]
        body.put(hull(*[(on(x * bw, y, lift=1.05), (0.012, 0.012, 0.007), 1) for x in (-1, -0.5, 0, 0.5, 1) for y in (y0, (y0 + y1) / 2, y1)]),
                 "slot:cloth")
        body.put(hull((on(0, (y0 + y1) / 2 + 0.02, lift=1.09), (0.05, 0.035, 0.006), 1)), "slot:cloth")
        for s in (-1, 1):
            for side, low in ((1, y1 - 0.02), (-1, y0)):
                n = 6
                path = [on(s * (bw * 0.82 + (0.07 * nk - bw * 0.82) * i / n), low + (ny - 0.05 - low) * i / n, side, 1.06) for i in range(n + 1)]
                for a, b in zip(path, path[1:]):
                    body.put(hull((a, (0.02, 0.012, 0.008), 1), (b, (0.02, 0.012, 0.008), 1)), "slot:cloth")
            body.put(hull((on(s * bw * 0.82, y1 - 0.015, lift=1.11), 0.011, 1)), "hex:d9b24a")
    if "scarf" in d:
        # A scarf wound round the collar, one end hanging down the chest.
        k, tint = (0.86 if human else 1.0), "hex:%06x" % d["scarf"]
        top = ny + (0.018 if human else 0.04)
        body.put(loft([(ny - 0.075, 0, 0, 0.1 * k, 0.09 * k), (ny - 0.055, 0, 0.004, 0.15 * k, 0.138 * k),
                       (ny - 0.015, 0, 0.006, 0.162 * k, 0.15 * k), (top - 0.008, 0, 0.006, 0.15 * k, 0.14 * k),
                       (top, 0, 0.005, 0.125 * k, 0.115 * k), (top, 0, 0.005, 0.07 * k, 0.066 * k)]), tint)
        end = ny - d.get("scarf_end", 0.3)
        body.put(hull(((0.06, ny - 0.04, 0.13 * k), (0.045, 0.035, 0.03), 1), (on(0.075, (ny + end) / 2, lift=1.12), (0.042, 0.02, 0.014), 1),
                      (on(0.08, end, lift=1.1), (0.046, 0.016, 0.012), 1)), tint)
    if not human and not coast and key not in ("lynx-c", "fox-b") and "deck" not in d:
        # Carry the tufts over the curve of the sweater, even on the
        # barrel-chested hound. The centre lock hangs lowest.
        tufts = []
        for x in (-0.064, 0., 0.064):
            end = ny - (0.157 if x else 0.197)
            if key == "fox-c":
                # Flare the ruff to either side, clear of the first stripe.
                tufts.append(hull(((0, ny - 0.02, 0.116), (0.072, 0.048, 0.046)),
                                  (on(x * 0.9, ny - 0.092, lift=1.14), (0.041, 0.036, 0.032)),
                                  (on(x * 1.54, end + 0.015, lift=1.12), 0.009)))
                continue
            if key == "lynx":
                # Fan the bib over the padded collar and zipper.
                end -= 0.036
                tufts.append(hull(((0, ny - 0.016, 0.102), (0.065, 0.048, 0.039)),
                                  (on(x * 0.58, sy, lift=1.18), (0.055, 0.053, 0.032)),
                                  (on(x, end, lift=1.18), 0.008)))
                continue
            tufts.append(hull(((0, ny - 0.02, 0.102), (0.048, 0.049, 0.035)),
                              (on(x * 0.55, ny - 0.11), (0.038, 0.036, 0.022)),
                              (on(x, end), 0.009)))
        body.put(melt(tufts, 0.007, 340), "slot:pale")

    # Arms hang straight from the shoulder; the paw holds at `hand`.
    arm_len = d["arm"]
    for s, name in ((1, "arm_p"), (-1, "arm_n")):
        arm = pieces[name] = Piece(name, (s * sx, sy, 0.0))
        if whole:
            continue
        a = w(0.062)
        cuff = d.get("sleeve", 0.83) * arm_len
        k = cuff / 0.83
        # Slope the sleeve head into the shoulder seam, with the fullest
        # part of the deltoid just below the joint.
        shoulder = [
            (sy + 0.054, sx - 0.064, 0, 0.023, 0.034),
            (sy + 0.041, sx - 0.039, 0, a * 1.02, a * 0.94),
            (sy + 0.017, sx - 0.012, 0, a * 1.12, a * 1.13),
            (sy - 0.018, sx, 0, a * 1.15, a * 1.22),
        ]
        sleeve = loft(shoulder + [
            (sy - 0.06, sx + 0.008, 0, a * 1.1, a * 1.12),
            (sy - max(0.45 * k, 0.09), sx + 0.01, 0.0, a * 0.98, a), (sy - max(0.74 * k, 0.1), sx + 0.01, 0.01, a * 1.02, a * 1.04),
            (sy - 0.8 * k - 0.03 * (arm_len - k), sx + 0.01, 0.012, a * 1.14, a * 1.16), (sy - cuff, sx + 0.01, 0.012, a * 1.1, a * 1.1),
            (sy - cuff, sx + 0.01, 0.012, a * 0.6, a * 0.6),
        ])
        py = sy - arm_len
        px = sx + 0.01
        paw = [hull(((px, py + 0.1, 0.014), a * 0.72), ((px, py, 0.03), (a * 0.72, a * 0.95, a * 1.05)))]
        for dz, dx in ((-0.03, 0.0), (0.012, 0.012), (0.055, 0.0)):
            paw.append(hull(((px, py - 0.01, 0.03 + dz * 0.8), a * 0.42),
                            ((px - 0.012 + dx, py - 0.085, 0.035 + dz), a * 0.3)))
        paw.append(hull(((px - 0.03, py + 0.02, 0.05), a * 0.4), ((px - 0.05, py - 0.03, 0.085), a * 0.27)))
        bare = cuff < 0.7 * arm_len
        if bare:
            # A short sleeve leaves a furred forearm.
            paw.append(hull(((px, sy - cuff + 0.03, 0.006), a * 0.86), ((px, sy - 0.6 * arm_len, 0.01), a * 0.9),
                            ((px, py + 0.09, 0.014), a * 0.74)))
        paw = melt(paw, 0.008, 420 if bare else 320)
        rings = []
        if "bands" in d:
            yb = sy - 0.1
            while yb > sy - cuff + 0.05:
                rings.append(loft([(yb + 0.026, sx + 0.009, 0.003, a, a), (yb + 0.02, sx + 0.009, 0.003, a * 1.15, a * 1.17),
                                   (yb - 0.02, sx + 0.009, 0.004, a * 1.14, a * 1.16), (yb - 0.026, sx + 0.009, 0.004, a, a)]))
                yb -= 0.11
        if s < 0:
            sleeve, paw, rings = mirrored(sleeve), mirrored(paw), [mirrored(m) for m in rings]
        arm.put(sleeve, "slot:coat")
        for m in rings:
            arm.put(m, "hex:%06x" % d["bands"][0])
        wrist = py + 0.11
        arm.put(paw, d.get("paw", "slot:pale"), (lambda p: fur if p[1] > wrist else None) if bare else None)

    # Legs: a broad thigh under cloth, a furred ankle and a big paw.
    th = d["thigh"]
    for s, name in ((1, "leg_p"), (-1, "leg_n")):
        leg = pieces[name] = Piece(name, (s * hx, hip, 0.0))
        if whole:
            continue
        hem = d.get("hem", 0.15)
        shorts = hem > 0.3 * hip
        cloth = loft([
            (hip + 0.05, hx - 0.01, -0.005, th * 0.55, th * 0.6), (hip, hx, -0.01, th * 0.98, th * 1.08),
            (hip - 0.12, hx + 0.004, -0.008, th, th * 1.1), ((hip - 0.12 + hem) / 2, hx, -0.004, th * 0.95, th * 1.03),
            (hem + 0.012, hx, 0.0, th * 0.93, th), (hem, hx, 0.0, th * 0.88, th * 0.94), (hem, hx, 0, 0.03, 0.03),
        ]) if shorts else loft([
            (hip + 0.05, hx - 0.01, -0.005, th * 0.55, th * 0.6), (hip, hx, -0.01, th * 0.98, th * 1.08),
            (hip - 0.12, hx + 0.004, -0.008, th, th * 1.1), (hip * 0.68, hx, 0.0, th * 0.88, th * 0.95),
            (hip * 0.5, hx, 0.008, th * 0.7, th * 0.74), (hip * 0.3, hx, 0.0, th * 0.66, th * 0.7),
            (hem + 0.01, hx, 0.0, th * 0.8, th * 0.84), (hem, hx, 0.0, th * 0.74, th * 0.78), (hem, hx, 0, 0.03, 0.03),
        ])
        f = d.get("foot", 1.0)
        foot = [hull(((hx, hem + 0.03, 0.0), 0.052), ((hx, 0.06, -0.01), 0.056)),
                hull(((hx, 0.055, -0.025), 0.055), ((hx + 0.004, 0.047 * f, 0.1 * f), (0.078 * f, 0.047 * f, 0.075 * f)))]
        if human:
            # A boot instead of a paw.
            foot = [hull(((hx, hem + 0.03, 0.0), 0.05), ((hx, 0.065, -0.012), 0.055)),
                    hull(((hx, 0.05, -0.03), 0.05), ((hx + 0.003, 0.042, 0.1 * f), (0.056, 0.042, 0.07)))]
        for dx in () if human else (-0.048, 0.0, 0.048):
            foot.append(hull(((hx + dx, 0.04, 0.11 * f), 0.036), ((hx + dx * 1.15, 0.033, (0.185 - abs(dx) * 0.35) * f), 0.033)))
        if shorts:
            foot.append(hull(((hx, hem + 0.04, -0.002), th * 0.74), ((hx, hip * 0.3, -0.012), th * 0.62),
                             ((hx, 0.16, -0.005), 0.058)))
        foot = melt(foot, 0.009, 520 if shorts else 380)
        if s < 0:
            cloth, foot = mirrored(cloth), mirrored(foot)
        leg.put(cloth, "slot:cloth")
        leg.put(foot, "hex:%06x" % d["shoe"] if human else d.get("paw", "slot:pale"),
                (lambda p: fur if p[1] > 0.17 else None) if shorts else None)

    # The rigid tail: only seen where the preview has no flexible one.
    (a1, b1, c1), rad = d.get("tail", ([0.1, 0], [0.2, 0], [0.3, 0])), d.get("tail_r", (0.05, 0.05, 0.05))
    tp = (0.0, hip - 0.0, -0.11 * bulk)
    tail = pieces["tail"] = Piece("tail", tp)
    links, n = [], 9
    pt = lambda u: tuple(tp[i] + 3 * (1 - u) ** 2 * u * q0 + 3 * (1 - u) * u * u * q1 + u ** 3 * q2
                         for i, (q0, q1, q2) in enumerate(((0, 0, 0), (a1[1], b1[1], c1[1]), (-a1[0], -b1[0], -c1[0]))))
    rr = lambda u: (1 - u) ** 3 * rad[0] + 3 * (1 - u) ** 2 * u * rad[1] + 3 * (1 - u) * u * u * rad[2] + 0.02
    for i in range(n):
        u0, u1 = i / n, (i + 1) / n
        links.append(hull((pt(u0), rr(u0)), (pt(u1), rr(u1))))
    end = pt(1.0)
    reach = d.get("tail_tip", 0.3)
    tail.put(melt(links, 0.014, 420), fur,
             lambda p: d.get("tail_end", "slot:pale") if (Vector(p) - Vector(end)).length < reach else None)
    if human:
        del pieces["tail"]

    objects = {name: piece.build(key, d["tints"]) for name, piece in pieces.items() if piece.frags}
    bpy.context.view_layer.update()
    shade(pieces, objects, d)
    top = max((ob.matrix_world @ Vector(co)).z for ob in objects.values() for co in ob.bound_box)
    low = min((ob.matrix_world @ Vector(co)).z for ob in objects.values() for co in ob.bound_box)
    back = max((objects["body"].matrix_world @ v.co).y for v in objects["body"].data.vertices
               if max(sy - 0.35, d["hip"] + 0.12) < (objects["body"].matrix_world @ v.co).z < sy)
    return pieces, objects, {"top": round(top, 3), "low": round(low, 3), "hand": [0.0, -round(arm_len, 3), 0.03],
                             "back": round(-back, 3)}


TINTS = {"coat": 0x3f7f86, "cloth": 0x3a3d45, "body": 0x8d949b, "pale": 0xf2ece0, "ink": 0x22242a}

DESIGNS = {
    # A tall, lean canine: long snout, high ears, hair over one eye.
    "wolf": dict(
        patch=[("knee", -1)],
        tunic=0.95, loose=0.7, pocket=True,
        hip=0.95, hip_x=0.1, thigh=0.108,shoulder=1.44, shoulder_x=0.205, neck=1.57, skull=0.19, arm=0.6,
        muzzle=0.80, ear=1.18, ear_w=1.32, ear_lean=0.46, ear_in=0x2c3350, iris=0x4fa3c4, hair=0xc9d2d6, lid=0.3, eye=0.32,
        locks=[(-0.55, -1.02, -0.28, 0.67), (-0.12, -0.86, 0.15, 0.78), (0.29, -0.17, 0.26, 1.05), (0.55, 0.91, 0.18, 0.65)],
        mane=[(0.95, -0.9, -0.5), (0.6, -1.15, -0.75)],
        tail=([0.32, -0.05], [0.43, -0.86], [1.02, -0.68]), tail_r=(0.085, 0.19, 0.25),
        scarf=0xb0453a, scarf_end=0.36, brow=(0.1, 0.0), brow_tint="hex:8f989d",
        eye_x=0.47, eye_y=0.06,
        tints=TINTS,
    ),
    # A short fox with a wide face, enormous ears and a big ruff.
    "fox": dict(
        patch=[("elbow", 1)],
        hood=True, loose=0.7,
        hip=0.64, hip_x=0.105, thigh=0.112,shoulder=1.06, shoulder_x=0.19, neck=1.18, skull=0.2, arm=0.5,
        muzzle=0.62, muzzle_w=0.92, ear=1.56, ear_w=1.56, ear_lean=0.61, ruff=1.2, ear_in=0x3b2a26, iris=0xd9a23a,
        hair=0xb5522a, lid=0.57, eye=0.37, eye_y=0.09, eye_x=0.46, bulk=1.02, paw="slot:ink", foot=0.95,
        locks=[(-0.35, -0.76, 0.57, 0.83), (0.1, -0.12, 0.47, 0.98), (0.45, 0.70, 0.59, 0.83)],
        tail=([0.32, -0.36], [0.91, -0.36], [1.12, 0.21]), tail_r=(0.064, 0.17, 0.39), tail_tip=0.36,
        bib=True, brow=(0.14, 0.02), brow_tint="hex:8a3c1e",
        tints=dict(TINTS, body=0xd9763a, coat=0x6f8f5a),
    ),
    # A broad-cheeked cat: short blunt snout, tufted ears, bobbed tail.
    "lynx": dict(
        patch=[("knee", -1)],
        tunic=0.75, loose=0.6,
        hip=0.78, hip_x=0.115, thigh=0.12,shoulder=1.25, shoulder_x=0.23, neck=1.37, skull=0.2, arm=0.56,
        muzzle=0.22, muzzle_w=1.25, ear=1.01, ear_w=1.25, ear_lean=0.41, ear_tuft=True, ruff=1.15, ear_in=0xf2ece0,
        iris=0x8fb04a, hair=0x8a6a45, lid=0.46, eye=0.38, eye_x=0.47, eye_y=0.06, bulk=1.14, foot=1.12,
        locks=[(-0.42, -0.86, 0.36, 0.74), (0.20, -0.18, 0.36, 1.02), (0.48, 0.17, 0.61, 0.87)],
        tail=([0.11, 0.02], [0.30, -0.06], [0.32, -0.06]), tail_r=(0.062, 0.09, 0.15), tail_tip=0.14, tail_end="slot:ink",
        vest=0x4a4038, brow=(-0.06, 0.0), brow_tint="hex:6e5335", pupil=0.2, pupil_tall=2.3, eye_lower=0.42,
        tints=dict(TINTS, body=0xc7a26c, coat=0x8a5f93),
    ),
    # A stocky hound: lop ears, a broad blunt snout, heavy brow, short sleeves.
    "wolf-b": dict(
        tunic=0.3, loose=0.45, bell=0.5,
        hip=0.82, hip_x=0.12, thigh=0.125,shoulder=1.3, shoulder_x=0.245, neck=1.42, skull=0.2, arm=0.56,
        muzzle=0.48, muzzle_w=1.28, ear=0.0, ear_tip=(1.16, -1.06, 0.16), ear_in=0x5a3d2b,
        iris=0x8a5a26, hair=0x5a3d2b, lid=0.52, eye=0.33, bulk=1.2, foot=1.1, sleeve=0.3, mop=0.7,
        locks=[(-0.28, 0.09, 0.39, 0.97), (0.15, 0.58, 0.47, 0.85)],
        tail=([0.2, 0.05], [0.42, 0.22], [0.5, 0.56]), tail_r=(0.07, 0.075, 0.05), tail_tip=0.16,
        bands=(0xefe6d2, 4), brow=(0.2, 0.04), brow_tint="hex:5a3d2c",
        tints=dict(TINTS, body=0x9a6b42, pale=0xe8d5b0, coat=0xb0453a),
    ),
    # A shaggy dark dog: a thick mane, hair over both eyes, a curled plume, shorts.
    "wolf-c": dict(
        hood=True, loose=0.8,
        hip=0.88, hip_x=0.108, thigh=0.115,shoulder=1.36, shoulder_x=0.22, neck=1.49, skull=0.2, arm=0.58,
        muzzle=0.63, muzzle_w=1.05, ear=0.84, ear_w=1.45, ear_lean=0.73, ruff=1.15, ear_in=0x6b5560, iris=0xe0b040,
        hair=0x2b2e36, lid=0.42, eye=0.34, bulk=1.1, hem=0.47,
        locks=[(-0.55, -0.85, -0.1, 0.9), (-0.25, -0.62, 0.16, 1.02), (0.05, 0.0, 0.0, 1.06), (0.3, 0.55, 0.22, 1.02),
               (0.55, 0.85, -0.1, 0.9)],
        mane=[(1.1, -0.7, -0.4), (0.8, -1.2, -0.6), (0.4, -1.35, -0.9)],
        tail=([0.3, 0.1], [0.62, 0.62], [0.22, 0.8]), tail_r=(0.08, 0.17, 0.2), tail_tip=0.2,
        bib=True, brow=(0.06, 0.02), brow_tint="hex:22242a",
        tints=dict(TINTS, body=0x3a3c42, pale=0xb9bcc0, coat=0xd9a441),
    ),
    # A tall, slender dark fox: narrow snout, long hair down the back, a long brush.
    "fox-b": dict(
        patch=[("elbow", -1)],
        tunic=1.25, loose=0.4, bell=1.0,
        hip=0.86, hip_x=0.095, thigh=0.1,shoulder=1.3, shoulder_x=0.185, neck=1.42, skull=0.185, arm=0.56,
        muzzle=0.85, muzzle_w=0.8, ear=1.49, ear_w=1.26, ear_lean=0.39, ruff=0.95, ear_in=0x976969, iris=0x6fb7c9,
        hair=0x2a2628, lid=0.31, eye=0.34, eye_y=0.08, eye_x=0.45, bulk=0.95, paw="slot:ink", foot=0.95,
        locks=[(0.5, 0.2, 0.1, 1.04), (0.2, -0.12, 0.16, 1.05), (-0.3, -0.88, 0.12, 0.78)],
        mane=[(0.83, -1.29, -0.67), (0.46, -1.83, -1.12)],
        tail=([0.35, -0.2], [1.0, -0.5], [1.25, 0.0]), tail_r=(0.06, 0.16, 0.34), tail_tip=0.36,
        scarf=0xe6dcc6, scarf_end=0.42, brow=(-0.12, 0.0), brow_tint="hex:1d1a1d",
        tints=dict(TINTS, body=0x4a4648, pale=0xd8d4cc, coat=0x2f6f8f),
    ),
    # Winter fox: a stocky sailor with windblown silver hair and a high brush.
    "fox-c": dict(
        patch=[("knee", 1)],
        tunic=0.6, loose=0.7, hood=True,
        hip=0.72, hip_x=0.122, thigh=0.125,shoulder=1.17, shoulder_x=0.235, neck=1.305, skull=0.21, arm=0.555,
        muzzle=0.55, muzzle_w=1.09, ear=0.98, ear_w=1.47, ear_lean=0.85, ruff=1.08, ear_in=0x785356, iris=0x30877c,
        hair=0x727d91, lid=0.42, eye=0.355, bulk=1.18, foot=1.07, eye_y=0.07, eye_x=0.47,
        locks=[(-0.44, -0.80, 0.53, 0.76), (-0.32, 0.24, 0.28, 1.02), (0.02, 0.63, 0.58, 0.90),
               (0.38, 0.87, 0.58, 0.66)],
        mane=[(0.96, -0.63, -0.53), (0.62, -1.14, -0.76)],
        tail=([0.34, -0.14], [0.98, 0.08], [0.82, 0.72]), tail_r=(0.077, 0.19, 0.32), tail_tip=0.42,
        bands=(0xefe6d2, 2), brow=(0.03, 0.0), brow_tint="hex:394154",
        tints=dict(TINTS, body=0xb1bac7, pale=0xfff6e6, coat=0x285674),
    ),
    # A slim short-haired cat: big eyes, wide ears, a long thin tail, short sleeves.
    "lynx-b": dict(
        tunic=0.2, loose=0.3, bell=0.4,
        hip=0.74, hip_x=0.095, thigh=0.1,shoulder=1.14, shoulder_x=0.18, neck=1.25, skull=0.195, arm=0.52,
        muzzle=0.18, muzzle_w=1.0, ear=0.86, ear_w=1.39, ear_lean=0.79, ear_in=0xd9a0a0, iris=0xe6c23c,
        hair=0x26252b, lid=0.65, eye=0.38, eye_x=0.46, eye_y=0.055, bulk=0.95, foot=0.9, sleeve=0.3, mop=0.55,
        locks=[(-0.12, 0.43, 0.47, 0.93)],
        tail=([0.3, -0.1], [0.6, -0.7], [0.95, -0.2]), tail_r=(0.045, 0.05, 0.045), tail_tip=0.16,
        bands=(0x2b2e36, 3), brow=(0.16, 0.03), brow_tint="hex:55545c", pupil=0.2, pupil_tall=2.3, eye_lower=0.42,
        tints=dict(TINTS, body=0x2e2d33, pale=0xe9e4da, coat=0xc75b7a),
    ),
    # A big long-haired cat: a wide mane and ruff, sleepy eyes, a plume held high.
    "lynx-c": dict(
        patch=[("knee", 1), ("elbow", -1)],
        tunic=1.05, loose=0.9, pocket=True,
        hip=0.84, hip_x=0.118, thigh=0.122,shoulder=1.34, shoulder_x=0.24, neck=1.47, skull=0.21, arm=0.58,
        muzzle=0.25, muzzle_w=1.2, ear=0.86, ear_w=1.53, ear_lean=0.92, ruff=1.06, ear_in=0xe7b9a5,
        iris=0x4f9fd0, hair=0xe9dcc2, lid=0.32, eye=0.39, eye_x=0.46, eye_y=0.04, mop=1.24, bulk=1.2, foot=1.15,
        locks=[(-0.46, -0.99, -0.11, 0.67), (-0.3, -0.15, 0.39, 0.98), (-0.03, 0.83, 0.44, 0.76), (0.52, 0.98, 0.04, 0.7)],
        mane=[(1.12, -1.01, -0.36), (0.76, -1.34, -0.56), (0.40, -1.42, -0.84)],
        tail=([0.3, 0.1], [0.8, 0.3], [0.9, 0.9]), tail_r=(0.08, 0.2, 0.26), tail_tip=0.3,
        scarf=0x923f31, scarf_end=0.41, brow=(0.05, 0.0), brow_tint="hex:b9a48a", pupil=0.2, pupil_tall=2.3, eye_lower=0.42,
        tints=dict(TINTS, body=0xd8c7a8, pale=0xf5eee0, coat=0x4f7a5c),
    ),
    # Humans are the smallest islanders: no fur, snout or tail; hair is the
    # `pale` slot, so each family has its own hair colour, and hands are skin.
    # A neat short cut with a fringe swept to one side.
    "human": dict(
        patch=[("elbow", 1)],
        human=True, hip=0.84, hip_x=0.088, thigh=0.098, shoulder=1.27, shoulder_x=0.185, neck=1.385, skull=0.158,
        arm=0.54, muzzle=0, ear=0, iris=0x6b4a2e, hair=0, temple=-0.26, eye=0.29, eye_x=0.42, eye_y=-0.08, bulk=0.9,
        eye_upper=0.36, eye_lower=0.42, eye_slant=0.08, iris_r=0.68, pupil=0.44, pupil_tall=1.1, lash=0.05,
        paw="slot:body", shoe=0x4a3a30, cap=(0.3, 0.8), mop=0.9,
        locks=[(-0.38, -0.80, 0.15, 0.64), (0.09, -0.56, 0.19, 0.86), (0.38, -0.17, 0.30, 0.95), (0.48, 0.84, 0.16, 0.60)],
        glasses=0x2a2c33, vest=0x3a3d45, brow=(0.05, 0.0), smile=0.06,
        tints=dict(TINTS, body=0xae7351, pale=0x2a2226, coat=0x3f7f86),
    ),
    # Tall and slender, long hair down the back, parted in the middle.
    "human-b": dict(
        patch=[("knee", 1)],
        tunic=0.9, loose=0.45, bell=0.6,
        human=True, hip=0.9, hip_x=0.082,thigh=0.09, shoulder=1.33, shoulder_x=0.17, neck=1.445, skull=0.152,
        arm=0.56, muzzle=0, ear=0, iris=0x4f7f5a, hair=0, temple=-0.68, eye=0.30, eye_x=0.42, eye_y=-0.08, bulk=0.82,
        eye_upper=0.30, eye_lower=0.38, eye_slant=0.2, iris_r=0.64, pupil=0.42, pupil_tall=1.15,
        jaw=0.92, paw="slot:body", shoe=0x2f3138, cap=(0.1, 1.0), mop=0.85, lips=0x9a4a48,
        locks=[(-0.44, -0.83, -0.58, 0.49), (-0.19, 0.08, 0.05, 1.0), (0.05, 0.68, 0.14, 0.79), (0.42, 0.82, -0.72, 0.47)],
        mane=[(0.94, -1.52, -0.22), (0.64, -2.1, -0.7), (0.15, -2.45, -0.86)],
        scarf=0xe6dcc6, scarf_end=0.34, brow=(-0.08, 0.02), smile=0.04, grin=0.16,
        tints=dict(TINTS, body=0xe2b18b, pale=0x7a3b22, coat=0x8a5f93),
    ),
    # Short and sturdy: a round face, hair tied up in a knot, sleeves rolled.
    "human-c": dict(
        patch=[("knee", -1)],
        human=True, hip=0.76, hip_x=0.1, thigh=0.112, shoulder=1.17, shoulder_x=0.205, neck=1.285, skull=0.165,
        arm=0.5, muzzle=0, ear=0, iris=0x8a5a30, hair=0, temple=-0.16, eye=0.29, eye_x=0.43, eye_y=-0.06, bulk=1.12,
        eye_upper=0.46, eye_lower=0.46, eye_slant=0.04, iris_r=0.72, pupil=0.46, pupil_tall=1.0, lash=0.05,
        jaw=1.1, paw="slot:body", shoe=0x5a4630, cap=(0.25, 0.85), mop=0.8, sleeve=0.36, bun=(0, 1.0, -0.5, 0.42),
        locks=[(-0.37, -0.88, -0.12, 0.55), (0.0, -0.12, 0.48, 0.88), (0.4, 0.85, 0.05, 0.58)],
        bib=True, brow=(0.14, 0.04), smile=0.11, grin=0.25,
        tints=dict(TINTS, body=0x704538, pale=0x1d1a1c, coat=0xd9a441),
    ),
    # A big cloud of curls, shorts and boots.
    "human-d": dict(
        hood=True, loose=0.5,
        human=True, hip=0.86, hip_x=0.09,thigh=0.102, shoulder=1.29, shoulder_x=0.19, neck=1.405, skull=0.16,
        arm=0.55, muzzle=0, ear=0, iris=0x5a8fb0, hair=0, temple=-0.38, eye=0.31, eye_x=0.43, eye_y=-0.08, bulk=0.95,
        eye_upper=0.40, eye_lower=0.44, eye_slant=0.14, iris_r=0.70, pupil=0.42, pupil_tall=1.1, lash=0.055,
        paw="slot:body", shoe=0x6a3a2c, cap=(0.4, 0.95), mop=1.3, hem=0.44,
        puffs=[(-0.77, 0.48, 0.47, 0.36), (-0.44, 0.70, 0.71, 0.39), (0.04, 0.75, 0.73, 0.43),
               (0.51, 0.58, 0.68, 0.36), (0.84, 0.39, 0.43, 0.31), (-0.85, 0.55, -0.1, 0.52), (0.85, 0.55, -0.1, 0.52), (-0.5, 1.0, -0.1, 0.5), (0.5, 1.0, -0.1, 0.5),
               (0, 1.15, -0.3, 0.5), (-0.6, 0.5, -0.8, 0.55), (0.6, 0.5, -0.8, 0.55), (0, 0.9, -0.85, 0.55),
               (-0.95, 0.0, -0.4, 0.45), (0.95, 0.0, -0.4, 0.45), (0, 0.1, -1.0, 0.5)],
        locks=[(0, 0.14, 0.14, 1.02)],
        bands=(0xefe6d2, 4), brow=(0.2, 0.06), smile=0.09, grin=0.22,
        tints=dict(TINTS, body=0xae7351, pale=0x5a3a22, coat=0xb0453a),
    ),
    # A long-bodied otter: a broad whiskered face, small round ears, a body
    # warmer, shorts, bare webbed feet and a heavy rudder of a tail.
    "otter": dict(
        straight=True, barefoot=True, belly=(1.08, 1.12),
        tunic=0.5, loose=0.5, hand=1.0,
        hip=0.7, hip_x=0.1, thigh=0.108,shoulder=1.27, shoulder_x=0.2, neck=1.385, skull=0.205, arm=0.54,
        muzzle=0.3, muzzle_w=1.3, nose=1.45, ear=0, ear_in=0x4a3026, iris=0x7a4a22, hair=0x512f25,
        eye=0.28, eye_x=0.47, eye_y=0.1, eye_upper=0.46, eye_lower=0.42, eye_slant=0.06, iris_r=0.8, pupil=0.5, pupil_tall=1.0,
        bulk=1.05, foot=1.05, hem=0.4, paw="hex:4a3328", mop=0.4,
        locks=[(-0.12, -0.43, 0.55, 0.82), (0.13, -0.08, 0.46, 0.93), (0.31, 0.36, 0.63, 0.75)],
        tail=([0.21, -0.12], [0.43, -0.64], [0.99, -0.56]), tail_r=(0.1, 0.09, 0.04), tail_end="slot:body",
        vest=0x4a4038, brow=(0.0, 0.1), brow_tint="hex:6b4631", whisker=0xf4efe2,
        tints=dict(TINTS, body=0x896347, pale=0xd3b993, coat=0x3f7f86),
    ),
    # A big, round seal: no ears, large dark eyes, a barrel of a striped
    # jumper, sea boots and a knitted cap.
    "seal": dict(
        straight=True, belly=(1.22, 1.6), neck_r=1.4, mop=0, knit=0xf3ead8,
        tunic=0.45, loose=0.3,
        hip=0.68, hip_x=0.125, thigh=0.13,shoulder=1.3, shoulder_x=0.255, neck=1.44, skull=0.23, arm=0.56,
        muzzle=0.34, muzzle_w=1.3, nose=1.2, ear=0, ear_in=0, iris=0x2f5560, hair=0,
        eye=0.35, eye_x=0.47, eye_y=0.08, eye_upper=0.4, eye_lower=0.42, eye_slant=0.04, iris_r=0.84, pupil=0.5, pupil_tall=1.0,
        bulk=1.3, foot=1.12, shoe=0x3a3432, paw="hex:5d6668",
        locks=[], tail=([0.06, 0.0], [0.12, -0.03], [0.17, -0.07]), tail_r=(0.05, 0.04, 0.02), tail_end="slot:body",
        bands=(0xefe6d2, 3), brow=(0.18, 0.06), brow_tint="hex:e1e4da", whisker=0xfff6df,
        tints=dict(TINTS, body=0x80898a, pale=0xbbc1bd, coat=0xb54335),
    ),
}


def refit(d):
    """The designs above were drawn four to five and a half heads tall, which
    reads as a toy. Keep each one's character but give it a grown body: a
    little more height, most of it for the short ones, and a head sized so
    the figure stands about six to six and a half heads tall."""
    clamp = lambda v, a, b: max(a, min(b, v))
    s = 1.04 + 0.06 * clamp((1.45 - d["neck"]) / 0.3, 0.0, 1.0)
    out = dict(d)
    # Most of the new height goes into the legs.
    out["hip"] = round(d["hip"] * (s + 0.035), 3)
    out["shoulder"] = round(out["hip"] + (d["shoulder"] - d["hip"]) * (s - 0.035), 3)
    out["neck"] = round(out["shoulder"] + (d["neck"] - d["shoulder"]) * s, 3)
    out["arm"] = round(d["arm"] * s, 3)
    if not (d.get("human") or d.get("straight")):
        # Someone on their toes is long in the leg: the hips of a short
        # design come up toward five eighths of the way to the collar, and
        # most of that comes out of the trunk, not onto the height.
        lift = max(0.0, 0.63 * out["neck"] - out["hip"])
        out["hip"] = round(out["hip"] + 0.8 * lift, 3)
        out["shoulder"] = round(out["shoulder"] + 0.3 * lift, 3)
        # Haunches: the hips of the beasts are as broad as their shoulders.
        out["thigh"] = round(d["thigh"] * 1.12, 3)
    if "hem" in d:
        out["hem"] = round(d["hem"] * out["hip"] / d["hip"], 3)
    ny = out["neck"]
    if d.get("human"):
        heads = clamp(6.2 + 0.6 * (ny - 1.3) / 0.25, 6.2, 6.8)
        r = ny / (1.91 * heads - 2)
    else:
        heads = clamp(5.7 + 0.9 * (ny - 1.2) / 0.45, 5.7, 6.6)
        r = ny / ((heads - 1) * 1.8)
    out["skull"] = round(min(d["skull"], r), 4)
    out["head_scale"] = round(0.5 + 0.5 * out["skull"] / d["skull"], 3)
    if d["ear"] and "ear_tip" not in d:
        # Ears are half the silhouette of a head: tall, broad at the root.
        out["ear"] = round(d["ear"] * 1.2 + 0.1, 3)
        out["ear_w"] = round(d.get("ear_w", 1.0) * 1.1, 3)
    if d["muzzle"] > 0.45:
        # A long snout stays long on the smaller skull.
        out["muzzle"] = round(d["muzzle"] * 1.14, 3)
    return out


# Everyone wears one seamless skin.
for _key, _design in list(DESIGNS.items()):
    _design.setdefault("whole", True)
    DESIGNS[_key] = refit(_design)
    print(f"// skull {_key} {DESIGNS[_key]['skull']}")
ONLY = os.environ.get("CAST_ONLY")
if ONLY:
    DESIGNS = {k: v for k, v in DESIGNS.items() if k in ONLY.split(",")}

PAINT = {"body": "Body", "coat": "Coat", "cloth": "Cloth", "pale": "Pale", "ink": "Ink"}
ROLE = {"body": "Body", "head": "Head", "tail": "Tail", "leg_n": "Leg(-1.)", "leg_p": "Leg(1.)",
        "arm_n": "Arm(-1.)", "arm_p": "Arm(1.)"}


def written(path):
    """Mesh names and each primitive's material, as the file has them."""
    with open(path, "rb") as f:
        f.read(12)
        size, _ = struct.unpack("<II", f.read(8))
        doc = json.loads(f.read(size))
    mats = [m["name"] for m in doc["materials"]]
    return [(m["name"], [mats[p["material"]].split(".")[0] for p in m["primitives"]]) for m in doc["meshes"]]


def main(designs=DESIGNS, builder=figure):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    report, x = {}, 0.0
    for key, d in designs.items():
        pieces, objects, facts = builder(key, d)
        for ob in bpy.data.objects:
            ob.select_set(ob in objects.values())
        path = os.path.join(OUT, key + ".glb")
        bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_yup=True,
                                  export_texcoords=True, export_animations=False,
                                  export_vertex_color="ACTIVE", export_all_vertex_colors=False)
        meshes = written(path)
        print(f"    Design {{\n        key: \"{key}\",\n        triangles: {sum(p.triangles for p in pieces.values() if p.frags)},")
        print(f"        // back {facts['back']:.3f}")
        print(f"        top: {facts['top']:.3f},\n        hand: [{facts['hand'][0]:.3f}, {facts['hand'][1]:.3f}, {facts['hand'][2]:.3f}],\n        parts: &[")
        for part in ("body", "head", "tail", "leg_n", "leg_p", "arm_n", "arm_p"):
            if part not in pieces:
                continue
            px, py, pz = pieces[part].pivot
            if not pieces[part].frags:
                # Only a joint: the seamless body carries this limb.
                print(f"            Piece {{ role: {ROLE[part]}, mesh: 0, pivot: [{px:.3f}, {py:.3f}, {pz:.3f}], paint: &[] }},")
                continue
            index = [m[0] for m in meshes].index(f"{key}-{part}")
            paints = ", ".join(f"Slot(S::{PAINT[n[5:]]})" if n.startswith("slot:") else f"Hex(0x{n[4:]})"
                               for n in meshes[index][1])
            px, py, pz = pieces[part].pivot
            print(f"            Piece {{ role: {ROLE[part]}, mesh: {index}, pivot: [{px:.3f}, {py:.3f}, {pz:.3f}], paint: &[{paints}] }},")
        print("        ],\n    },")
        report[key] = dict(facts, meshes=meshes)
        # The sheet: front, three-quarter, side and back of each design.
        x0 = x
        # CAST_TURNS=0,0.7 keeps the sheet to the front and three-quarter views.
        for turn in [float(v) for v in os.environ.get("CAST_TURNS", "0,0.7,1.5708,3.1416").split(",")]:
            for ob in list(objects.values()):
                twin = ob.copy()
                bpy.context.scene.collection.objects.link(twin)
                twin.matrix_world = Matrix.Translation((x, 0, 0)) @ Matrix.Rotation(turn, 4, "Z") @ ob.matrix_world
            x += 1.25
        for ob in objects.values():
            ob.hide_render = True
        report[key]["frame"] = (x0, x, facts["top"])
    with open(os.path.join(OUT, "cast.json"), "w") as f:
        json.dump(report, f, indent=1)
    if os.environ.get("CAST_SHEET", "1") == "0":
        return
    sc = bpy.context.scene
    cam = bpy.data.cameras.new("c")
    co = bpy.data.objects.new("c", cam)
    sc.collection.objects.link(co)
    cam.type = "ORTHO"
    cam.ortho_scale = x + 0.3
    co.location = (x / 2 - 0.6, -12, 1.12)
    co.rotation_euler = (math.pi / 2, 0, 0)
    sc.camera = co
    for rot, energy in (((0.9, 0, 0.6), 3.0), ((1.2, 0, -1.2), 1.0)):
        sun = bpy.data.lights.new("s", "SUN")
        sun.energy = energy
        so = bpy.data.objects.new("s", sun)
        so.rotation_euler = rot
        sc.collection.objects.link(so)
    world = bpy.data.worlds.new("w")
    sc.world = world
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.55, 0.6, 0.66, 1)
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 24
    sc.render.resolution_x = 1900
    sc.render.resolution_y = int(1900 * 2.5 / (x + 0.3))
    sc.render.filepath = os.path.join(OUT, "cast-sheet.png")
    bpy.ops.render.render(write_still=True)
    # And each design's heads close up, where the faces are judged.
    for key, r in report.items() if os.environ.get("CAST_HEADS", "1") != "0" else ():
        x0, x1, top = r["frame"]
        cam.ortho_scale = 2.6
        co.location = (x0 + 0.62, -12, top - 0.42)
        sc.render.resolution_x, sc.render.resolution_y = 1300, 500
        sc.render.filepath = os.path.join(OUT, f"cast-{key}.png")
        bpy.ops.render.render(write_still=True)


def deck_coat(body, d):
    hip, sy, sx, ny = (d[k] for k in ("hip", "shoulder", "shoulder_x", "neck"))
    t = sy - hip
    b = d.get("bulk", 1)
    hw = d["hip_x"] + d["thigh"] * 0.85
    # Box pleat at the hem, straight sides and a folded rain cape across
    # the shoulders. Leave clearance behind the hips for the tail root.
    cloth, shell, tape, snap = "slot:cloth", "slot:coat", "hex:eee0bd", "hex:d99a41"
    profile = [
        (hip, 0, .012, hw * 1.04, .131*b),
        (hip+.015, 0, .012, hw * 1.12, .149*b),
        (hip+.044, 0, .012, hw * 1.12, .149*b),
        (hip+.38*t, 0, .011, hw * 1.01, .133*b),
        (hip+.69*t, 0, .012, sx*.96, .143*b),
        (hip+.72*t, 0, .012, sx*.99, .151*b),
        (hip+.755*t, 0, .012, sx*.99, .151*b),
        (sy-.01, 0, .005, sx*1.02, .132*b),
        (sy+.048, 0, 0, sx*.83, .114*b),
        (ny-.04, 0, 0, .106, .098),
    ]
    def panel(p):
        y = p[1]
        if y < hip+.044 or y > hip+.755*t:
            return cloth
        if y > hip+.72*t:
            return tape
    body.put(loft(profile), shell, panel)
    # Raised stand collar with a turned-in lining.
    k = .87 if d.get("human") else 1
    collar = loft([(ny+dy, 0, -.008, rx*k, rz*k) for dy, rx, rz in [
        (-.082,.115,.104), (-.057,.151,.136), (.009,.144,.132),
        (.019,.136,.126), (.019,.111,.104), (-.033,.06,.06)]])
    # Dip the front edge and flare the corners away from the chin.
    for v in collar.vertices:
        x, y, z = to_fig(v.co)
        if z > 0 and y > ny:
            dip = max(0, 1-abs(x)/(.10*k))
            v.co = to_b((x*1.09, y-.065*dip, z+.014))
    body.put(collar, shell, lambda p: tape if p[1] > ny+.008 else None)
    # Storm flap, with press studs on the curve of the chest.
    body.put(loft([(y,0,z+rz,.026,.009) for y,_,z,_,rz in profile[1:-1]]), cloth)
    for i in range(5):
        y = hip + .076 + i*(t-.09)/4
        for a, c in zip(profile, profile[1:]):
            if a[0] <= y < c[0]:
                u = (y-a[0])/(c[0]-a[0])
                z = (a[2]+a[4])*(1-u) + (c[2]+c[4])*u
                body.put(hull(((0,y,z+.009),(.012,.012,.006),1)), snap)
    for s in (-1,1):
        # Slanted pocket welts hugging the front quarter of the coat.
        points = []
        for f in (.28,.46,.64):
            y = hip + t*(.11+.48*f)
            u = (y-hip-.044)/(.38*t-.044)
            z = .012 + (.149-.016*u)*b*math.sqrt(1-f*f)
            points.append(((s*f*hw*(1.12-.11*u),y,z),(.016,.018,.009),1))
        body.put(hull(*points), cloth)


def export_coats(keys):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bodies = []
    for key in keys:
        d = {k:v for k,v in DESIGNS[key].items() if k not in ("bib","vest","scarf")}
        d["deck"] = deck_coat
        pieces, objects, _ = figure(key,d)
        bodies.append(objects["body"])
    for ob in bpy.data.objects:
        ob.select_set(ob in bodies)
    path = os.path.join(OUT,"deck-coats.glb")
    bpy.ops.export_scene.gltf(filepath=path,export_format="GLB",use_selection=True,export_yup=True,
                              export_texcoords=False,export_animations=False)
    expected = ["hex:d99a41", "hex:eee0bd", "slot:body", "slot:cloth", "slot:coat"]
    assert written(path) == [(key+"-body", expected) for key in sorted(keys, key=lambda k: k+"-body")]


def watch_cap():
    cap = Piece("cap", (0, 0, 0))
    yarn, cream = "slot:coat", "hex:fff0cf"
    # Folded cuff dipping over the nape, high enough to clear the glasses.
    cuff = loft([
        (.30, 0, -.07, 1.06, 1.09), (.31, 0, -.07, 1.17, 1.19),
        (.37, 0, -.07, 1.23, 1.24), (.55, 0, -.07, 1.22, 1.24),
        (.63, 0, -.07, 1.20, 1.22), (.70, 0, -.07, 1.19, 1.21),
        (.75, 0, -.07, 1.15, 1.17), (.76, 0, -.07, 1.05, 1.08),
    ])
    cap.put(cuff, yarn, lambda p: cream if .55 < p[1] - .09 * p[2] < .63 else yarn)
    for v in cuff.vertices:
        v.co.y = v.co.y * 1.035 - .055
        v.co.x *= 1.045
        v.co.z -= .09 * v.co.y
    # Soft crown gathers to one side behind the head.
    cap.put(loft([
        (.44, 0, -.08, 1.12, 1.15), (.84, 0, -.09, 1.10, 1.13),
        (1.10, .02, -.17, 1.02, 1.02), (1.35, .08, -.31, .83, .84),
        (1.51, .15, -.47, .56, .61), (1.58, .24, -.66, .30, .35),
        (1.57, .32, -.82, .14, .17),
    ]), yarn)
    cap.put(hull(((.38, 1.62, -.94), .32)), cream)
    return cap.build("watch", TINTS)


def export_cap():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    watch_cap()
    path = os.path.join(OUT, "watch-cap.glb")
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", export_yup=True,
                              export_texcoords=False, export_animations=False)
    assert written(path) == [("watch-cap", ["hex:fff0cf", "slot:coat"])]


if __name__ == "__main__":
    import sys
    if "--deck-coats" in sys.argv:
        export_coats([key for key in DESIGNS if key != "fox-c"])
    elif "--watch-cap" in sys.argv:
        export_cap()
    else:
        main()
