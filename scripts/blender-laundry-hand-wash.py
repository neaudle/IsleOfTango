"""Build the wash-house hand-wash rig: wash_house/laundry_hand_wash.glb.

    blender -b --factory-startup --python scripts/blender-laundry-hand-wash.py -- \
        --glb crates/sim_preview/assets/models/tango/wash_house/laundry_hand_wash.glb \
        [--renders DIR]
    blender -b --factory-startup --python scripts/blender-laundry-hand-wash.py -- \
        --check crates/sim_preview/assets/models/tango/wash_house/laundry_hand_wash.glb

What it shows. A resident stands at the wash house's laundry basin
(wash_house/laundry_basin.glb), leaning over its rolled front rim, and plays
HandWash, one wash per loop:

- Rub: both hands hold a wet shirt in the front of the basin at the water
  line and rub it against itself, knuckles to knuckles, three strokes.
- Plunge: the hands push the bunched cloth down under the soapy water and
  swish it out toward the washboard and back.
- Lift: they draw it up clear of the rim and open it between both hands so
  it hangs and drains over the basin, give it a small shake, then lower it
  back to the water for the next rub.

Nothing is remodelled. This script runs the Kittiwake crew builder
(scripts/blender-skiff-crew.py) for the body, skinning, IK and posing tools,
as scripts/blender-net-stitch.py does. The body is the shipped human() cast
builder, the same figure as cast/human.glb, on the shared cast bone names
plus grip.L/R. The only new geometry is the shirt being washed (48
triangles), a sheet skinned to six cloth bones (three along the held edge,
three along the hem), so the clip moves body and cloth together.

For the rigid-part Preview residents (cast.rs: Body, Head, Arm, Leg parts on
joint pivots, which is how cast/human.glb is drawn), the armature carries a
`retarget` extra: the clip sampled every two frames as stance turn, hip
drop, trunk pitch, an `activity::Arm` angle for each arm and the cloth's
held centre. Any design can play the gesture from it without a skeleton.

Space. Metres, +Y up, the armature faces +Z with feet on y = 0, which is the
wash-house floor. The origin is the washing spot in front of the basin: see
the `station_at_laundry_basin` extra for where it sits in the basin's own
space.
"""
import bpy, math, sys, json, os
from mathutils import Vector as V, Matrix, Quaternion
from mathutils.bvhtree import BVHTree

argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
def opt(name, default=None):
    return argv[argv.index(name) + 1] if name in argv else default
GLB, RENDERS, CHECK = opt("--glb"), opt("--renders"), opt("--check")

if not bpy.app.background:
    raise RuntimeError("run with blender -b --factory-startup: this script builds into the open file")

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
MODELS = os.path.join(ROOT, "crates/sim_preview/assets/models/tango")
BASIN_GLB = os.path.join(MODELS, "wash_house/laundry_basin.glb")
CLIP = "HandWash"
FRAMES = 96  # 3.2 s at 30 fps; frame 96 is frame 0 again

# ------------------------------------------------- the basin's own figures
# From scripts/blender-laundry-basin.py, in the basin's glTF space (x along
# the basin, y up, +z toward the washer). Water at 0.80, basin floor at
# 0.62, rolled rim at 0.95; the front rim's outer edge is at z = +0.455.
# The washboard leans on the back rim, its foot 0.26 m behind the centre;
# the front of the water, to about 0.2 m behind the centre, is clear.
WATER, FLOOR, RIM, FRONT_RIM = 0.80, 0.62, 0.95, 0.455
# The washing spot in basin-local game coordinates. The washer faces -Z
# (the basin), so the rig is yawed 180 degrees about Y.
STATION = V((0.0, 0.0, 0.70))

def basin_to_rig(p):
    return V((-p[0], p[1], STATION.z - p[2]))

def rig_to_basin(p):
    return V((-p[0], p[1], STATION.z - p[2]))

# Where the cloth is rubbed, in rig-local game coordinates: just in front
# of the basin's centre, at the water line.
RUB = basin_to_rig((0.0, WATER + 0.04, 0.10))


def check(path):
    """Re-import the export and measure from the file alone: both grips
    against the cloth's held edge, the cloth against the basin floor, the
    floor under the feet and the loop seam."""
    for ob in list(bpy.data.objects):
        bpy.data.objects.remove(ob)
    sc = bpy.context.scene
    sc.render.fps = 30
    bpy.ops.import_scene.gltf(filepath=path)
    rig = next(o for o in bpy.data.objects if o.type == "ARMATURE")
    station = json.loads(rig["station_at_laundry_basin"])
    body = next(o for o in bpy.data.objects if o.type == "MESH" and o.name.endswith("-body"))
    cloth = next(o for o in bpy.data.objects if o.type == "MESH" and o.name.endswith("-cloth"))
    act = next((a for a in bpy.data.actions if a.name.startswith(CLIP)), None)
    if act is None:
        print("FILECHECK", json.dumps({"missing": CLIP}))
        return
    for tr in rig.animation_data.nla_tracks:
        tr.mute = True
    rig.animation_data.action = act
    slots = [s for s in getattr(act, "slots", [])]
    if slots:
        rig.animation_data.action_slot = slots[0]
    n = int(round(act.frame_range[1]))
    sz = station["translation"][2]
    # Basin floor in Blender space (rig at the origin): game y = z here.
    grip_gap, low, cloth_low, seam, first = 0., 9., 9., 0., None
    heights = []
    for f in range(0, n + 1):
        sc.frame_set(f)
        deps = bpy.context.evaluated_depsgraph_get()
        ev = body.evaluated_get(deps)
        low = min(low, min((ev.matrix_world @ v.co).z for v in ev.data.vertices))
        cl = cloth.evaluated_get(deps)
        pts = [cl.matrix_world @ v.co for v in cl.data.vertices]
        cloth_low = min(cloth_low, min(p.z for p in pts))
        tree = BVHTree.FromObject(cl, deps)
        for s in "LR":
            g = rig.matrix_world @ rig.pose.bones["grip." + s].head
            loc = tree.find_nearest(cl.matrix_world.inverted() @ g)[0]
            grip_gap = max(grip_gap, (cl.matrix_world @ loc - g).length)
            heights.append(g.z)
        mats = [b.matrix.copy() for b in rig.pose.bones]
        if f == 0:
            first = mats
        elif f == n:
            seam = max(max(abs(x - y) for ra, rb in zip(a, b) for x, y in zip(ra, rb))
                       for a, b in zip(first, mats))
    print("FILECHECK", json.dumps({
        "frames": n, "station_z_in_basin": sz,
        "grip_to_cloth_max_m": round(grip_gap, 3),
        "grip_height_m": [round(min(heights), 3), round(max(heights), 3)],
        "cloth_lowest_m": round(cloth_low, 3), "basin_floor_m": FLOOR,
        "lowest_body_vertex_m": round(low, 3), "loop_seam_max": round(seam, 5),
        "has_retarget": "retarget" in rig.keys()}))

if CHECK:
    check(CHECK)
    raise SystemExit(0)

# ------------------------------------------------- borrow the Kittiwake crew tools
crew_src = open(os.path.join(HERE, "blender-skiff-crew.py")).read()
MARK = "\n# ------------------------------------------------------------------ build"
assert MARK in crew_src, "blender-skiff-crew.py lost its build marker"
saved_argv = sys.argv
sys.argv = [sys.argv[0]]
K = {"__name__": "skiff_crew", "__file__": os.path.join(HERE, "blender-skiff-crew.py")}
exec(compile(crew_src[:crew_src.index(MARK)], "blender-skiff-crew.py", "exec"), K)
sys.argv = saved_argv
to_b, rest, cast, set_arm_space = K["to_b"], K["rest"], K["cast"], K["set_arm_space"]
sc = bpy.context.scene
bpy.data.objects.remove(bpy.data.objects["fit-skiff"])
# Elbows hang down and a little out while the hands work low and in front.
K["ELBOW_OUT"] = 0.22


def material(name, rgb, rough=0.8):
    m = bpy.data.materials.get(name) or bpy.data.materials.new(name)
    m.use_nodes = True
    c = [((rgb >> s) & 255) / 255 for s in (16, 8, 0)]
    lin = [x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c]
    bsdf = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Base Color"].default_value = (*lin, 1)
    bsdf.inputs["Roughness"].default_value = rough
    bsdf.inputs["Metallic"].default_value = 0.
    m.use_backface_culling = False
    return m

# A faded indigo work shirt, darker where it is wet through.
SHIRT = material("hex:3e5470", 0x3e5470, 0.6)
SHIRT_DRY = material("hex:5d7391", 0x5d7391, 0.9)

# The shirt: a sheet 0.50 m across and 0.36 m deep, held along its top edge.
CW, CH, NX, NY = 0.50, 0.36, 6, 4
CLOTH_REST = V((0.0, 0.40, 1.10))  # rest centre of the held edge (rig game coords)
TOP = ("cloth.L", "cloth.M", "cloth.R")
HEM = ("hem.L", "hem.M", "hem.R")
XS = (-CW / 2, 0.0, CW / 2)  # bone columns across the sheet (.R is +X)


def cloth_mesh():
    """A grid in rig-local Blender space, rows hanging down from the held
    edge. Returns the mesh and, per vertex, its four bone weights."""
    me = bpy.data.meshes.new("wash-shirt")
    vs, ws = [], []
    for j in range(NY + 1):
        v = j / NY
        for i in range(NX + 1):
            u = i / NX
            x = -CW / 2 + CW * u
            p = CLOTH_REST + V((x, -CH * v, 0.))
            vs.append(to_b(p))
            # Hat functions across (L, M, R), linear down (top, hem).
            col = u * 2
            k = min(int(col), 1)
            t = col - k
            w = {}
            for names, rw in ((TOP, 1 - v), (HEM, v)):
                for name, cw in ((names[k], 1 - t), (names[k + 1], t)):
                    if rw * cw > 1e-4:
                        w[name] = w.get(name, 0.) + rw * cw
            ws.append(w)
    fs, mats = [], []
    for j in range(NY):
        for i in range(NX):
            a = j * (NX + 1) + i
            fs.append([a, a + NX + 1, a + NX + 2, a + 1])
            # The top band, where the hands hold, wrings out a shade paler.
            mats.append(1 if j == 0 and i in (0, NX - 1) else 0)
    me.from_pydata(vs, [], fs)
    me.materials.append(SHIRT)
    me.materials.append(SHIRT_DRY)
    me.polygons.foreach_set("material_index", mats)
    me.update()
    return me, ws


# ---------------------------------------------------------------- build the body
c = K["build"]("human")
rig = c["rig"]
rig.name = rig.data.name = "handwash-human"
for key in ("net", "basket"):
    bpy.data.objects.remove(c["props"].pop(key))
bpy.context.view_layer.objects.active = rig
bpy.ops.object.mode_set(mode="EDIT")
eb = rig.data.edit_bones
for key in ("net", "basket"):
    eb.remove(eb["prop." + key])
REST_HEAD = {}
for names, dy in ((TOP, 0.), (HEM, -CH)):
    for name, x in zip(names, XS):
        p = CLOTH_REST + V((x, dy, 0.))
        REST_HEAD[name] = p
        b = eb.new("prop." + name)
        b.head = to_b(p)
        b.tail = b.head + V((0, 0, 0.05))
        b.roll = 0
        b.parent = eb["root"]
        b.use_deform = True
bpy.ops.object.mode_set(mode="OBJECT")
pb = c["pb"] = rig.pose.bones
K["clear"](pb)
bpy.context.view_layer.update()
coll = rig.users_collection[0]
me, weights = cloth_mesh()
cloth = bpy.data.objects.new("human-cloth", me)
coll.objects.link(cloth)
cloth.parent = rig
groups = {n: cloth.vertex_groups.new(name="prop." + n) for n in TOP + HEM}
for i, w in enumerate(weights):
    for n, x in w.items():
        groups[n].add([i], x, "REPLACE")
cloth.modifiers.new("rig", "ARMATURE").object = rig
c["props"] = {"cloth": cloth}


# ---------------------------------------------------------------- the clip
def cyclic(keys, f, n=FRAMES):
    """Catmull-Rom through periodic (frame, value) keys; the last key is
    the first again at frame n, so the loop has no seam in value or slope."""
    ts = [k for k, _ in keys]
    vs = [v for _, v in keys]
    m = len(keys)
    f = f % n
    i = max(j for j in range(m) if ts[j] <= f)
    t0 = ts[i]
    t1 = ts[i + 1] if i + 1 < m else n
    v0, v1 = vs[i], vs[(i + 1) % m]
    vm, tm_ = vs[(i - 1) % m], ts[i - 1] - (n if i == 0 else 0)
    vp, tp_ = vs[(i + 2) % m], (ts[(i + 2) % m] + (n if i + 2 >= m else 0))
    span = t1 - t0
    u = (f - t0) / span
    dm = (v1 - vm) / (t1 - tm_) * span
    dp = (vp - v0) / (tp_ - t0) * span
    h00, h10 = 2 * u ** 3 - 3 * u ** 2 + 1, u ** 3 - 2 * u ** 2 + u
    h01, h11 = -2 * u ** 3 + 3 * u ** 2, u ** 3 - u ** 2
    return h00 * v0 + h10 * dm + h01 * v1 + h11 * dp

def vec_keys(keys, f):
    return V([cyclic([(t, v[k]) for t, v in keys], f) for k in range(3)])

# Body: hips against the front of the stand, a lean over the rim to put the
# hands in the water, deeper for the plunge, more upright for the lift.
BODY_KEYS = [
    (0, rest(pitch=30., look=24., py=-0.03, pz=-0.02)),
    (16, rest(pitch=31., look=24., py=-0.035, pz=-0.02, yaw=2., breath=0.3)),
    (32, rest(pitch=30., look=24., py=-0.03, pz=-0.02, yaw=-2.)),
    (46, rest(pitch=31., look=22., py=-0.035, pz=-0.02, breath=0.2)),
    (56, rest(pitch=38., look=20., py=-0.05, pz=-0.03)),
    (64, rest(pitch=36., look=20., py=-0.05, pz=-0.03, yaw=-2.)),
    (74, rest(pitch=16., look=14., py=-0.02, pz=-0.01, breath=0.6)),
    (82, rest(pitch=15., look=15., py=-0.02, pz=-0.01, breath=0.8, tilt=1.)),
    (90, rest(pitch=24., look=20., py=-0.025, pz=-0.02, breath=0.3)),
]
R0 = RUB
D = V((0.0, 0.0, 1.0))  # rig +Z: away from the washer, toward the washboard
# .R and .L grips (rig-local game coordinates). During the rub the hands
# work against each other, one pushing out as the other draws back.
def rub(s, dz, dy=0.):
    return R0 + V((s * 0.075, dy, dz))

R_KEYS = [
    (0, rub(1, 0.06)), (8, rub(1, -0.05, 0.01)), (16, rub(1, 0.06)), (24, rub(1, -0.05, 0.01)),
    (32, rub(1, 0.06)), (40, rub(1, -0.04, 0.01)),
    (48, R0 + V((0.12, -0.04, 0.02))),     # opening out to take the cloth down
    (56, R0 + V((0.13, -0.11, 0.10))),     # plunged, pushing out toward the board
    (64, R0 + V((0.12, -0.10, -0.04))),    # and drawn back under the water
    (74, R0 + V((0.20, 0.29, -0.06))),     # lifted clear of the rim, opened
    (78, R0 + V((0.21, 0.31, -0.05))),     # a shake
    (82, R0 + V((0.20, 0.28, -0.06))),
    (90, R0 + V((0.10, 0.06, 0.03))),      # lowered to the water again
]
L_KEYS = [
    (0, rub(-1, -0.05, 0.01)), (8, rub(-1, 0.06)), (16, rub(-1, -0.05, 0.01)), (24, rub(-1, 0.06)),
    (32, rub(-1, -0.05, 0.01)), (40, rub(-1, 0.05)),
    (48, R0 + V((-0.12, -0.04, 0.03))),
    (56, R0 + V((-0.13, -0.11, 0.08))),
    (64, R0 + V((-0.12, -0.10, -0.05))),
    (74, R0 + V((-0.20, 0.29, -0.06))),
    (78, R0 + V((-0.21, 0.27, -0.05))),
    (82, R0 + V((-0.20, 0.28, -0.06))),
    (90, R0 + V((-0.10, 0.05, 0.01))),
]
# How the hem hangs below the held edge: 0 bunched in the water under the
# hands, 1 hanging free to drain.
HANG_KEYS = [(0, 0.), (40, 0.), (48, 0.1), (56, 0.05), (64, 0.15), (72, 0.9), (82, 1.), (90, 0.3)]


def grip(side, f):
    return vec_keys(R_KEYS if side == "R" else L_KEYS, f)

def hang(f):
    return min(max(cyclic(HANG_KEYS, f), 0.), 1.)


def cloth_points(f):
    """Rig-local game positions for the six cloth bones."""
    r, l = grip("R", f), grip("L", f)
    mid = (r + l) / 2 + V((0, -0.025, 0.015))
    h = hang(f)
    sway = 0.02 * math.sin(2 * math.pi * f / FRAMES * 3)
    # Bunched: the hem is folded under the hands, just below the water,
    # and pushed a little away from the washer. Hanging: straight down,
    # the middle a little lower.
    out = {"cloth.L": l, "cloth.M": mid, "cloth.R": r}
    for name, top, spread in (("hem.L", l, -0.05), ("hem.M", mid, 0.), ("hem.R", r, 0.05)):
        bunched = V((top.x + spread * 1.6, min(top.y - 0.04, WATER + 0.01), top.z + 0.13))
        hung = top + V((spread * 0.4, -CH + (0.03 if name != "hem.M" else -0.0), 0.02 + sway))
        p = bunched.lerp(hung, h)
        p.y = max(p.y, FLOOR + 0.03)
        out[name] = p
    return out


def place_grip(side, want_b):
    """Move the hand's IK target until the grip socket sits at `want_b`
    (armature space). The target is the fingertip, the grip is the palm."""
    t = V(want_b)
    for _ in range(6):
        set_arm_space(pb, "ik_hand." + side, t)
        bpy.context.view_layer.update()
        err = want_b - pb["grip." + side].head
        if err.length < 1e-4:
            break
        t += err
    return (want_b - pb["grip." + side].head).length


LEAN = [0.] * (FRAMES + 1)  # extra trunk pitch per frame, solved below


def pose(f, extra=None):
    p = {k: cyclic([(t, b[k]) for t, b in BODY_KEYS], f) for k in K["BODY"]}
    p["grip"] = 1.
    p["pitch"] += LEAN[f % FRAMES] if extra is None else extra
    K["pose_body"](c, p)
    bpy.context.view_layer.update()
    gaps = (place_grip("R", to_b(grip("R", f))), place_grip("L", to_b(grip("L", f))))
    # The held edge follows the palms as they actually ended up.
    want = {name: to_b(p_) for name, p_ in cloth_points(f).items()}
    want["cloth.R"] = pb["grip.R"].head.copy()
    want["cloth.L"] = pb["grip.L"].head.copy()
    for name, p_ in want.items():
        set_arm_space(pb, "prop." + name, p_)
    bpy.context.view_layer.update()
    return gaps


# The keyed lean is the posture; where a hand would fall short of the
# cloth, lean a little further. Solve the smallest extra pitch per frame,
# hold it across the stroke (a +-6 frame max) and ease it (a +-5 frame
# mean, wrapping round the loop) so the trunk rocks with the strokes
# instead of twitching.
need = []
for f in range(FRAMES):
    e = 0.
    while e < 30. and max(pose(f, e)) > 0.002:
        e += 1.
    need.append(e)
held = [max(need[(f + k) % FRAMES] for k in range(-6, 7)) for f in range(FRAMES)]
eased = [sum(held[(f + k) % FRAMES] for k in range(-5, 6)) / 11 for f in range(FRAMES)]
LEAN[:] = eased + [eased[0]]


act = bpy.data.actions.new("human-" + CLIP)
act.use_fake_user = True
rig.animation_data_create()
rig.animation_data.action = act
gap_max = [0., 0.]
for f in range(FRAMES + 1):
    gaps = pose(f)
    gap_max = [max(a, b) for a, b in zip(gap_max, gaps)]
    for b in pb:
        b.keyframe_insert("location", frame=f)
        b.keyframe_insert("rotation_quaternion", frame=f)
    for s in "LR":
        pb["hand." + s].constraints["reach"].keyframe_insert("influence", frame=f)
act.frame_range = (0, FRAMES)
tr = rig.animation_data.nla_tracks.new()
tr.name = CLIP
strip = tr.strips.new(CLIP, 0, act)
strip.name = CLIP
rig.animation_data.action = None


# ---------------------------------------------------------------- retarget table
def retarget():
    """Sample the baked clip for rigid-part Preview residents, as
    blender-net-stitch.py does: stance turn, hip drop over hip height, trunk
    pitch, an `activity::Arm` angle per arm (radians about the shoulder's
    side axis; negative raises the arm forward) and reach over the straight
    arm, plus the cloth's held centre and how far its hem hangs."""
    rig.animation_data.action = act
    for t in rig.animation_data.nla_tracks:
        t.mute = True
    sc.frame_set(0)
    pel0 = pb["pelvis"].bone.head_local.copy()
    hip = c["pelvis"].z
    rows = []
    for f in range(0, FRAMES + 1, 2):
        sc.frame_set(f)
        bpy.context.view_layer.update()
        side = pb["pelvis"].matrix.to_3x3() @ V((1, 0, 0))
        turn = math.degrees(math.atan2(side.y, side.x))
        q = Quaternion(V((0, 0, 1)), math.radians(-turn))
        trunk = q @ (pb["neck"].head - pb["pelvis"].head)
        pitch = math.degrees(math.atan2(-trunk.y, trunk.z))
        arms = {}
        for s in "LR":
            sh = pb["upper_arm." + s].head
            d = q @ (pb["hand." + s].tail - sh)
            arms[s] = [round(-math.atan2(-d.y, -d.z), 3), round(d.length / c["reach"], 2)]
        m = (grip("R", f) + grip("L", f)) / 2
        rows.append({"f": f, "turn": round(turn, 1),
                     "hip_drop": round((pel0.z - pb["pelvis"].head.z) / hip, 3),
                     "trunk_pitch": round(pitch, 1), "arm_r": arms["R"], "arm_l": arms["L"],
                     "cloth": [round(m.x, 3), round(m.y, 3), round(m.z, 3)],
                     "hang": round(hang(f), 2)})
    rig.animation_data.action = None
    for t in rig.animation_data.nla_tracks:
        t.mute = False
    return rows

RETARGET = retarget()


# ---------------------------------------------------------------- the basin (fit and renders only)
before = set(bpy.data.objects)
bpy.ops.import_scene.gltf(filepath=BASIN_GLB)
basin_objs = [o for o in bpy.data.objects if o not in before]
place = Matrix.Translation(to_b(basin_to_rig((0., 0., 0.)))) @ Matrix.Rotation(math.pi, 4, "Z")
for o in [o for o in basin_objs if o.parent is None]:
    o.matrix_world = place @ o.matrix_world
bpy.context.view_layer.update()
# The solid parts only: the water, suds and scum are surfaces the hands
# and cloth pass through.
SOFT = ("soapy_water", "suds", "soap_scum")
solid_v, solid_f = [], []
for o in basin_objs:
    if o.type != "MESH":
        continue
    me_ = o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    base = len(solid_v)
    solid_v += [o.matrix_world @ v.co for v in me_.vertices]
    for p in me_.polygons:
        mat = o.material_slots[p.material_index].material if o.material_slots else None
        if mat is not None and any(mat.name.startswith(s) for s in SOFT):
            continue
        solid_f.append([base + i for i in p.vertices])
BASIN = BVHTree.FromPolygons(solid_v, solid_f)

A0, B0, A1, B1, WALL, THICK = 0.50, 0.34, 0.60, 0.43, 0.92, 0.015  # blender-laundry-basin.py

def in_cavity(p):
    """Is Blender-space point `p` inside the basin's open bowl (above its
    floor, inside its inner wall, below the rim)? The basin model builds no
    inner wall below the water, so the face test cannot be used there."""
    q = rig_to_basin(V((p.x, p.z, -p.y)))
    if not FLOOR <= q.y <= RIM:
        return False
    t = min((q.y - FLOOR) / (WALL - FLOOR), 1.)
    a, b = A0 + (A1 - A0) * t - THICK, B0 + (B1 - B0) * t - THICK
    return (q.x / a) ** 2 + (q.z / b) ** 2 < 1.

def inside(p, reach=0.12):
    """How far `p` is behind the nearest solid face of the basin (0 if in front)."""
    q = rig_to_basin(V((p.x, p.z, -p.y)))
    if in_cavity(p):
        return 0.
    t = min(max((q.y - FLOOR) / (WALL - FLOOR), 0.), 1.)
    a, b = A0 + (A1 - A0) * t - THICK, B0 + (B1 - B0) * t - THICK
    if q.y < FLOOR and (q.x / a) ** 2 + (q.z / b) ** 2 < 1.:
        return FLOOR - q.y  # through the basin's floor
    hit = BASIN.find_nearest(p, reach)
    if hit[0] is None:
        return 0.
    d = (p - hit[0]).dot(hit[1])
    # Behind the face only if the nearest point is straight in front of it
    # (inside the face, not past its edge: then the point is round the
    # corner, outside the solid).
    return -d if -d > 0.95 * hit[3] else 0.


# ---------------------------------------------------------------- checks
rig.animation_data.action = act
for t in rig.animation_data.nla_tracks:
    t.mute = True
names = {g.index: g.name for g in c["body"].vertex_groups}
owner = [names[max(v.groups, key=lambda e: e.weight).group] if len(v.groups) else "?"
         for v in c["body"].data.vertices]
low, worst, worst_hand, nearest = 9., (0., None, None, None), (0., None, None), 9.
cloth_low, cloth_in = 9., 0.
for f in range(FRAMES + 1):
    sc.frame_set(f)
    bpy.context.view_layer.update()
    deps = bpy.context.evaluated_depsgraph_get()
    ev = c["body"].evaluated_get(deps)
    for i, v in enumerate(ev.data.vertices):
        p = ev.matrix_world @ v.co
        low = min(low, p.z)
        d = inside(p)
        hand = owner[i].startswith(("hand", "forearm"))
        if hand and d > worst_hand[0]:
            worst_hand = (d, owner[i], f)
        if not hand and d > worst[0]:
            worst = (d, owner[i], f, [round(x, 3) for x in rig_to_basin(V((p.x, p.z, -p.y)))])
        if not hand and f % 8 == 0:
            hit = BASIN.find_nearest(p, 0.3)
            if hit[0] is not None:
                nearest = min(nearest, hit[3])
    cl = cloth.evaluated_get(deps)
    for v in cl.data.vertices:
        p = cl.matrix_world @ v.co
        cloth_low = min(cloth_low, p.z)
        cloth_in = max(cloth_in, inside(p, 0.05))
rig.animation_data.action = None
for t in rig.animation_data.nla_tracks:
    t.mute = False
report = {"grip_gap_R_L_m": [round(g, 4) for g in gap_max], "lowest_vertex_m": round(low, 3),
          "body_into_basin_max": [round(worst[0], 3), worst[1], worst[2], worst[3]],
          "hands_into_basin_max": [round(worst_hand[0], 3), worst_hand[1], worst_hand[2]],
          "body_to_basin_min_m": round(nearest, 3),
          "cloth_lowest_m": round(cloth_low, 3), "cloth_into_basin_m": round(cloth_in, 3),
          "standing_height_m": round(c["top"], 3), "reach_m": round(c["reach"], 3),
          "rub_in_basin": [round(x, 3) for x in rig_to_basin(RUB)]}
print("CHECKS", json.dumps(report))

# ---------------------------------------------------------------- provenance
rig["provenance"] = ("Original Isle of Tango geometry: the human() body from scripts/blender-cast.py "
                     "(the figure in cast/human.glb), skinned and animated with the "
                     "scripts/blender-skiff-crew.py tools, and a wet shirt sheet built by "
                     "scripts/blender-laundry-hand-wash.py, fitted to wash_house/laundry_basin.glb. "
                     "No imported third-party, generated, scanned or textured parts.")
rig["space"] = ("metres; +Y up; faces +Z (toward the basin); feet on y=0 = the wash-house floor; "
                "origin is the washing spot in front of the basin; .R / grip.R is +X")
rig["scale"] = ("1 unit = 1 m at the preview's base cast scale; standing height %.2f m; the shirt is "
                "%.2f x %.2f m" % (c["top"], CW, CH))
rig["station_at_laundry_basin"] = json.dumps({
    "translation": [round(STATION.x, 3), 0.0, round(STATION.z, 3)], "yaw_deg": 180.0,
    "rub_in_basin": [round(x, 3) for x in rig_to_basin(RUB)],
    "frame": "laundry_basin.glb's own space (origin on the floor under the middle of the basin, the "
             "washer's side on +Z): put this node at the translation, turned 180 degrees about Y so it "
             "faces the basin. The hips then rest against the front of the stand and the hands reach "
             "the water in the clear front of the basin."})
rig["clips"] = json.dumps({CLIP: {"frames": FRAMES, "fps": K["FPS"], "loop": True,
                                  "rub": [0, 46], "plunge": [48, 66], "lift": [70, 86],
                                  "lower": [86, 96]}})
rig["props"] = json.dumps({"prop.cloth.L/M/R": "the shirt's held edge: .L and .R at the palms, .M "
                                               "between them",
                           "prop.hem.L/M/R": "the shirt's hem: bunched under the water while it is "
                                             "rubbed, hanging free while it drains"})
rig["retarget"] = json.dumps({
    "about": "HandWash sampled every 2 frames for rigid-part Preview residents. turn: stance yaw in "
             "degrees (+ toward .R). hip_drop: pelvis drop over standing hip height. trunk_pitch: "
             "forward lean in degrees. arm_r/arm_l: [activity::Arm angle in radians (negative raises "
             "the arm forward), shoulder-to-hand over arm length]. cloth: rig-frame x, y, z of the "
             "middle of the held edge; hang: 0 bunched in the water, 1 hanging free. Both hands hold "
             "throughout. The cloth belongs to the basin, so keep its positions unscaled.",
    "hip_m": round(c["pelvis"].z, 3), "shoulder_m": round(c["shoulder"]["R"].z, 3),
    "water_y": WATER, "rows": RETARGET})
c["body"]["paint"] = json.dumps(c["order"])

# ---------------------------------------------------------------- export
if GLB:
    for s in [s for s in bpy.data.scenes if s != sc]:
        bpy.data.scenes.remove(s)
    bpy.ops.object.select_all(action="DESELECT")
    for ob in (rig, c["body"], cloth):
        ob.select_set(True)
    bpy.ops.export_scene.gltf(
        filepath=GLB, export_format="GLB", use_selection=True, export_yup=True,
        export_apply=False, export_skins=True, export_def_bones=True,
        export_animations=True, export_animation_mode="NLA_TRACKS", export_force_sampling=True,
        export_frame_range=False, export_extras=True,
        export_cameras=False, export_lights=False, export_texcoords=False,
        export_vertex_color="NONE", export_morph=False)
    print("WROTE", GLB)

# ---------------------------------------------------------------- renders
if RENDERS:
    os.makedirs(RENDERS, exist_ok=True)
    for t in rig.animation_data.nla_tracks:
        t.mute = True
    rig.animation_data.action = act
    def still(f):
        sc.frame_set(f)
        bpy.context.view_layer.update()
    centre = (0.0, 0.95, 0.45)
    beats = (0, 8, 40, 56, 64, 78, 90)
    row1, row2 = [], []
    for f in beats:
        still(f)
        cam = cast["camera"]("cam", (-1.0, 0.25, 0.25), centre, 2.3)
        path = f"{RENDERS}/side-{f:03d}.png"
        cast["shot"](path, cam, False, (480, 480))
        bpy.data.objects.remove(cam)
        row1.append(path)
        cam = cast["camera"]("cam", (0.35, 0.75, 1.0), (0.0, 0.95, 0.65), 1.5)
        path = f"{RENDERS}/basin-{f:03d}.png"
        cast["shot"](path, cam, False, (480, 480))
        bpy.data.objects.remove(cam)
        row2.append(path)
    cast["sheet"](f"{RENDERS}/sheet.png", [row1, row2])
    for f, name in ((8, "hero-rub"), (78, "hero-lift")):
        still(f)
        cam = cast["camera"]("cam", (-0.8, 0.35, 0.9), (0.0, 0.95, 0.45), 2.6)
        cast["shot"](f"{RENDERS}/{name}.png", cam, False, (1000, 1000))
        bpy.data.objects.remove(cam)
