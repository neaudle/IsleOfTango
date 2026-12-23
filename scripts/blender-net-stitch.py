"""Build the Needle Cove net-mending rig: needle_cove_net_stitch.glb.

    blender -b --factory-startup --python scripts/blender-net-stitch.py -- \
        --glb crates/sim_preview/assets/models/tango/cast/needle_cove_net_stitch.glb \
        [--renders DIR]
    blender -b --factory-startup --python scripts/blender-net-stitch.py -- \
        --check crates/sim_preview/assets/models/tango/cast/needle_cove_net_stitch.glb

What it shows. A mender stands at the Needle Cove net frame
(workshop/needle_cove_net_frame.glb), where a torn net is half mended in
black tarred twine, and plays NetStitch, one stitch per loop:

- The .L hand holds the fresh mesh just beside the last knot, keeping it
  taut, and gives it a small tug as each stitch closes.
- The .R hand pushes the wooden netting needle in under the mesh bar,
  lifts it up behind the bar and draws it back out above it.
- Then it pulls the needle out and down to the .R side. The twine is drawn
  out of the knot, held taut for a moment, then the hand swings back up
  for the next pass.

The twine runs from the knot to the needle's heel the whole time, so it
stretches as the needle draws away and goes slack as the hand comes back.

Nothing is remodelled. This script runs the Kittiwake crew builder
(scripts/blender-skiff-crew.py) for the body, skinning, IK and posing tools.
The body is the shipped human() cast builder, the same figure as
cast/human.glb, on the shared cast bone names. The only new geometry is the
netting needle (64 triangles) and one strand of twine (8 triangles), both
built here. The needle matches the one hanging on the frame's right post.

For the rigid-part Preview residents (cast.rs: Body, Head, Arm, Leg parts on
joint pivots, which is how cast/human.glb is drawn), the armature carries a
`retarget` extra: the clip sampled every two frames as stance turn, hip
drop, trunk pitch, an `activity::Arm` angle for each arm and the needle and
knot positions. Any design can play the gesture from it without a skeleton.

Space. Metres, +Y up, the armature faces +Z with feet on y = 0, which is the
shed floor. The origin is the mending spot in front of the tear: see the
`station_at_net_frame` extra for where it sits in the frame's own space.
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
CLIP = "NetStitch"
FRAMES = 72  # 2.4 s at 30 fps; frame 72 is frame 0 again

# ------------------------------------------------- the net frame's own figures
# From scripts/blender-net-frame.py (its Blender space: x across, -y toward
# the mender, z up). The net bellies toward the mender; the last knot of the
# repair sits just right of the tear's centre, where the working end hangs.
NET_Y, HEAD_Z, LEAD_Z, NET_HALF = -0.11, 2.36, 0.5, 1.42
TEAR = (0.45, 1.36, 0.46, 0.34)

def net_y(x, z):
    t = (z - LEAD_Z) / (HEAD_Z - LEAD_Z)
    across = 1 - (x / NET_HALF) ** 2
    return NET_Y - 0.07 * math.sin(math.pi * t) * (0.4 + 0.6 * across) - 0.015 * math.sin(7 * x)

def net_front(fx, h):
    """Frame-local game z of the net's mender-side face at frame x, height h."""
    return -net_y(fx, h)

# The knot in frame-local game coordinates (x across, y up, z toward the mender).
KNOT_F = V((TEAR[0] + 0.05, TEAR[1] - 0.03, net_front(TEAR[0], TEAR[1]) + 0.006))
# The mending spot in frame-local game coordinates. The mender faces -Z
# (the frame), so the rig is yawed 180 degrees. workbenches.rs stands its
# worker 1.3 m out from the frame's centre line, too far to reach the net;
# this spot is 0.62 m out, in front of the tear.
STATION = V((0.48, 0.0, 0.62))

def frame_to_crew(p):
    """Frame-local game point to rig-local game point (yawed 180 degrees)."""
    return V((-(p[0] - STATION.x), p[1], -(p[2] - STATION.z)))

def crew_to_frame(p):
    return V((STATION.x - p[0], p[1], STATION.z - p[2]))

def net_front_crew(x, h):
    """Rig-local game z of the net's face at rig x and height h."""
    f = crew_to_frame((x, h, 0.))
    return frame_to_crew((f.x, h, net_front(f.x, h))).z

KNOT = frame_to_crew(KNOT_F)

# Needle: grip point at the origin, tip along +axis.
NEEDLE_HEEL, NEEDLE_TIP = -0.07, 0.15


def check(path):
    """Re-import the export and measure the fit from the file alone: the
    .R grip against the needle, the .L grip against the net's face, the
    twine's ends, the floor and the loop seam."""
    for ob in list(bpy.data.objects):
        bpy.data.objects.remove(ob)
    sc = bpy.context.scene
    sc.render.fps = 30
    bpy.ops.import_scene.gltf(filepath=path)
    rig = next(o for o in bpy.data.objects if o.type == "ARMATURE")
    station = json.loads(rig["station_at_net_frame"])
    body = next(o for o in bpy.data.objects if o.type == "MESH" and o.parent == rig and o.name.endswith("-body"))
    needle = next(o for o in bpy.data.objects if o.type == "MESH" and o.parent == rig
                  and o.parent_bone == "prop.needle")
    twine = next(o for o in bpy.data.objects if o.type == "MESH" and o.name.endswith("-twine"))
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
    needle_gap, net_gap, low, knot_drift, seam = 0., 0., 9., 0., 0.
    tip_behind, stretch = -9., [9., 0.]
    knot = V(station["knot_in_rig"])
    knot_b = V((knot.x, -knot.z, knot.y))
    first = None
    for f in range(0, n + 1):
        sc.frame_set(f)
        deps = bpy.context.evaluated_depsgraph_get()
        ev = body.evaluated_get(deps)
        low = min(low, min((ev.matrix_world @ v.co).z for v in ev.data.vertices))
        ne = needle.evaluated_get(deps)
        tree = BVHTree.FromObject(ne, deps)
        g = rig.matrix_world @ rig.pose.bones["grip.R"].head
        loc = tree.find_nearest(ne.matrix_world.inverted() @ g)[0]
        needle_gap = max(needle_gap, (ne.matrix_world @ loc - g).length)
        tip = max((ne.matrix_world @ v.co for v in ne.data.vertices), key=lambda p: -p.y)
        net_z = net_front_crew(tip.x, tip.z)
        tip_behind = max(tip_behind, -tip.y - net_z)
        gl = rig.matrix_world @ rig.pose.bones["grip.L"].head
        net_gap = max(net_gap, abs(-gl.y - net_front_crew(gl.x, gl.z)))
        tw = twine.evaluated_get(deps)
        pts = [tw.matrix_world @ v.co for v in tw.data.vertices]
        near = min((p - knot_b).length for p in pts)
        knot_drift = max(knot_drift, near)
        span = max((p - knot_b).length for p in pts)
        stretch = [min(stretch[0], span), max(stretch[1], span)]
        mats = [b.matrix.copy() for b in rig.pose.bones]
        if f == 0:
            first = mats
        elif f == n:
            seam = max(max(abs(x - y) for ra, rb in zip(a, b) for x, y in zip(ra, rb))
                       for a, b in zip(first, mats))
    print("FILECHECK", json.dumps({
        "frames": n, "grip_R_to_needle_surface_max_m": round(needle_gap, 3),
        "grip_L_to_net_face_max_m": round(net_gap, 3),
        "needle_tip_behind_net_max_m": round(tip_behind, 3),
        "twine_knot_end_drift_max_m": round(knot_drift, 3),
        "twine_span_m": [round(s, 3) for s in stretch],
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
# Elbows hang down and a little out while the hands work at chest height,
# not flared wide as round a basket.
K["ELBOW_OUT"] = 0.18


def material(name, rgb, rough=0.8):
    m = bpy.data.materials.get(name) or bpy.data.materials.new(name)
    m.use_nodes = True
    c = [((rgb >> s) & 255) / 255 for s in (16, 8, 0)]
    lin = [x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c]
    bsdf = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Base Color"].default_value = (*lin, 1)
    bsdf.inputs["Roughness"].default_value = rough
    bsdf.inputs["Metallic"].default_value = 0.
    return m

# The frame's needle is pale worn wood with tarred twine wound on it; the
# repair twine is the frame's "Fresh tarred twine".
WOOD = material("hex:b89b6c", 0xb89b6c)
TAR = material("hex:1f1913", 0x1f1913, 0.7)


def needle_mesh():
    """A flat wooden netting needle along +Y, grip point at the origin:
    notched heel, straight body, pointed tip, a band of twine wound on it."""
    me = bpy.data.meshes.new("netting-needle")
    w, t = 0.016, 0.004
    outline = [(0., NEEDLE_HEEL + 0.014), (w, NEEDLE_HEEL), (w, 0.10), (0., NEEDLE_TIP),
               (-w, 0.10), (-w, NEEDLE_HEEL)]
    vs, fs, mats = [], [], []
    n = len(outline)
    for z in (t, -t):
        vs += [(x, y, z) for x, y in outline]
    fs.append(list(range(n)))
    fs.append(list(range(2 * n - 1, n - 1, -1)))
    mats += [0, 0]
    for i in range(n):
        j = (i + 1) % n
        fs.append([i, n + i, n + j, j])
        mats.append(0)
    # Twine wound round the middle: a box a little proud of the wood.
    base = len(vs)
    lo, hi, ww, tt = -0.045, 0.055, w + 0.0025, t + 0.0025
    vs += [(x, y, z) for x in (-ww, ww) for y in (lo, hi) for z in (-tt, tt)]
    for q in ((0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)):
        fs.append([base + k for k in q])
        mats.append(1)
    me.from_pydata(vs, [], fs)
    me.materials.append(WOOD)
    me.materials.append(TAR)
    me.polygons.foreach_set("material_index", mats)
    me.update()
    return me

TWINE_REST = 0.20
TWINE_R = 0.007  # 14 mm across: as wide as the frame's own twine ribbons

def twine_mesh():
    """One square strand along +Y from 0 to TWINE_REST, open at both ends."""
    me = bpy.data.meshes.new("repair-twine")
    r = TWINE_R
    ring = [(-r, -r), (r, -r), (r, r), (-r, r)]
    vs = [(x, y, z) for y in (0., TWINE_REST) for x, z in ring]
    fs = [[i, (i + 1) % 4, 4 + (i + 1) % 4, 4 + i] for i in range(4)]
    me.from_pydata(vs, [], fs)
    me.materials.append(TAR)
    me.update()
    return me


# ---------------------------------------------------------------- build the body
c = K["build"]("human")
rig = c["rig"]
rig.name = rig.data.name = "netstitch-human"
for key in ("net", "basket"):
    bpy.data.objects.remove(c["props"].pop(key))
bpy.context.view_layer.objects.active = rig
bpy.ops.object.mode_set(mode="EDIT")
eb = rig.data.edit_bones
for key in ("net", "basket"):
    eb.remove(eb["prop." + key])
for name, head in (("prop.needle", to_b((0.2, 1.2, 0.2))), ("prop.knot", to_b(KNOT)),
                   ("prop.twine", to_b(KNOT) + V((0, TWINE_REST, 0)))):
    b = eb.new(name)
    b.head = head
    b.tail = head + V((0, 0.05, 0))
    b.roll = 0
    b.parent = eb["root"]
    b.use_deform = True
bpy.ops.object.mode_set(mode="OBJECT")
pb = c["pb"] = rig.pose.bones
K["clear"](pb)
bpy.context.view_layer.update()
coll = rig.users_collection[0]
needle = bpy.data.objects.new("human-needle", needle_mesh())
coll.objects.link(needle)
needle.parent, needle.parent_type, needle.parent_bone = rig, "BONE", "prop.needle"
bpy.context.view_layer.update()
needle.matrix_world = Matrix.Translation(pb["prop.needle"].bone.head_local)
twine = bpy.data.objects.new("human-twine", twine_mesh())
coll.objects.link(twine)
twine.parent = rig
twine.matrix_world = Matrix.Translation(pb["prop.knot"].bone.head_local)
gk, gt = twine.vertex_groups.new(name="prop.knot"), twine.vertex_groups.new(name="prop.twine")
gk.add([0, 1, 2, 3], 1., "REPLACE")
gt.add([4, 5, 6, 7], 1., "REPLACE")
twine.modifiers.new("rig", "ARMATURE").object = rig
c["props"] = {"needle": needle, "twine": twine}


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

# Body: stand square to the net, lean in a little and look at the hands.
# The shoulders open to the .R side as the needle draws out.
BODY_KEYS = [
    (0, rest(pitch=6., look=16., py=-0.02)),
    (22, rest(pitch=9., look=18., py=-0.03, yaw=-3.)),
    (42, rest(pitch=4., look=12., py=-0.02, yaw=7., tilt=1.5, breath=0.4)),
    (52, rest(pitch=3., look=11., py=-0.02, yaw=8., tilt=2., breath=0.7)),
    (62, rest(pitch=5., look=14., py=-0.02, yaw=3., breath=0.3)),
]
# .R grip (rig-local game coordinates) and the needle's pointing direction.
K_ = KNOT
R_KEYS = [
    (0, (K_ + V((0.12, -0.11, -0.17)))),   # ready, below and in front of the bar
    (12, (K_ + V((0.05, -0.08, -0.10)))),  # in under the bar: the tip goes behind
    (22, (K_ + V((0.03, -0.01, -0.09)))),  # lifted up behind the bar
    (30, (K_ + V((0.05, 0.08, -0.16)))),   # drawn back out above it
    (42, (K_ + V((0.32, -0.14, -0.15)))),  # pulled out and down: the twine runs taut
    (52, (K_ + V((0.38, -0.19, -0.17)))),  # a last tug to set the knot
    (62, (K_ + V((0.24, -0.13, -0.17)))),  # swing back up
]
AIM_KEYS = [
    (0, V((-0.25, 0.30, 1.0))),
    (12, V((-0.15, 0.35, 1.0))),
    (22, V((-0.05, 0.75, 1.0))),
    (30, V((-0.10, 0.30, 1.0))),
    (42, V((0.82, -0.38, -0.42))),
    (52, V((0.82, -0.42, -0.38))),
    (62, V((0.45, -0.05, 0.25))),
]
# .L grip: pinching the fresh mesh just left of the knot (the mender's
# left, the frame's +x), palm on the net's face. It tugs the mesh 1 cm
# toward the body as the knot sets.
L_AT = V((-0.11, KNOT.y - 0.06, 0.))
L_KEYS = [(0, 0.), (30, 0.), (44, 0.6), (52, 1.), (62, 0.2)]


def r_grip(f):
    return vec_keys(R_KEYS, f)

def needle_axis(f):
    return vec_keys(AIM_KEYS, f).normalized()

def l_grip(f):
    p = V(L_AT)
    p.z = net_front_crew(p.x, p.y) - 0.012 - 0.010 * cyclic(L_KEYS, f)
    return p

def aim(d_game):
    """Armature-space rotation taking +Y (the bones' rest axis) onto game
    direction d, the needle's flat face toward the sky."""
    return to_b(d_game).normalized().to_track_quat("Y", "Z")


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


def pose(f):
    p = {k: cyclic([(t, b[k]) for t, b in BODY_KEYS], f) for k in K["BODY"]}
    p["grip"] = 1.
    K["pose_body"](c, p)
    bpy.context.view_layer.update()
    gaps = (place_grip("R", to_b(r_grip(f))), place_grip("L", to_b(l_grip(f))))
    # The needle sits in the .R grip, pointing where the clip aims it.
    a = needle_axis(f)
    q = aim(a)
    g = pb["grip.R"].head.copy()
    set_arm_space(pb, "prop.needle", g, q)
    # The twine runs from the knot to the needle's heel; both its bones
    # point along it, so the strand's square section stays square.
    heel = g + to_b(a) * NEEDLE_HEEL
    run = heel - to_b(KNOT)
    qt = run.normalized().to_track_quat("Y", "Z")
    set_arm_space(pb, "prop.knot", to_b(KNOT), qt)
    set_arm_space(pb, "prop.twine", heel, qt)
    bpy.context.view_layer.update()
    return gaps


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
    blender-crosswind-handoff.py does: stance turn, hip drop over hip
    height, trunk pitch, an `activity::Arm` angle per arm (radians about the
    shoulder's side axis; negative raises the arm forward) and reach over
    the straight arm, plus the needle's grip point and tip direction."""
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
        g, a = r_grip(f), needle_axis(f)
        rows.append({"f": f, "turn": round(turn, 1),
                     "hip_drop": round((pel0.z - pb["pelvis"].head.z) / hip, 3),
                     "trunk_pitch": round(pitch, 1), "arm_r": arms["R"], "arm_l": arms["L"],
                     "needle": [round(g.x, 3), round(g.y, 3), round(g.z, 3)],
                     "needle_dir": [round(a.x, 3), round(a.y, 3), round(a.z, 3)]})
    rig.animation_data.action = None
    for t in rig.animation_data.nla_tracks:
        t.mute = False
    return rows

RETARGET = retarget()


# ---------------------------------------------------------------- the frame (fit and renders only)
before = set(bpy.data.objects)
bpy.ops.import_scene.gltf(filepath=os.path.join(MODELS, "workshop/needle_cove_net_frame.glb"))
frame_objs = [o for o in bpy.data.objects if o not in before]
place = Matrix.Translation(to_b(frame_to_crew((0., 0., 0.)))) @ Matrix.Rotation(math.pi, 4, "Z")
for o in [o for o in frame_objs if o.parent is None]:
    o.matrix_world = place @ o.matrix_world
bpy.context.view_layer.update()
frame_trees = {}
for o in frame_objs:
    if o.type == "MESH":
        me = o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
        frame_trees[o.name] = BVHTree.FromPolygons([o.matrix_world @ v.co for v in me.vertices],
                                                    [list(p.vertices) for p in me.polygons])

# ---------------------------------------------------------------- checks
rig.animation_data.action = act
for t in rig.animation_data.nla_tracks:
    t.mute = True
names = {g.index: g.name for g in c["body"].vertex_groups}
owner = [names[max(v.groups, key=lambda e: e.weight).group] if len(v.groups) else "?"
         for v in c["body"].data.vertices]
low, through, frame_hit, tip_behind = 9., 0., (9., None, None, None), -9.
for f in range(FRAMES + 1):
    sc.frame_set(f)
    bpy.context.view_layer.update()
    deps = bpy.context.evaluated_depsgraph_get()
    ev = c["body"].evaluated_get(deps)
    for i, v in enumerate(ev.data.vertices):
        p = ev.matrix_world @ v.co
        low = min(low, p.z)
        if not owner[i].startswith("hand"):
            # Anything but the hands must stay on the mender's side of the net.
            through = max(through, -p.y - net_front_crew(p.x, p.z))
        if f % 6 == 0:
            for name, tree in frame_trees.items():
                hit = tree.find_nearest(p, 0.3)
                if hit[0] is not None and hit[3] < frame_hit[0] and "net" not in name.split("_")[-1]:
                    frame_hit = (hit[3], name, owner[i], f)
    ne = c["props"]["needle"].evaluated_get(deps)
    tip = ne.matrix_world @ V((0, NEEDLE_TIP, 0))
    tip_behind = max(tip_behind, -tip.y - net_front_crew(tip.x, tip.z))
rig.animation_data.action = None
for t in rig.animation_data.nla_tracks:
    t.mute = False
report = {"grip_gap_R_L_m": [round(g, 4) for g in gap_max], "lowest_vertex_m": round(low, 3),
          "body_past_net_face_m": round(through, 3),
          "body_to_frame_timber_min": [round(frame_hit[0], 3), *frame_hit[1:]],
          "needle_tip_behind_net_m": round(tip_behind, 3),
          "standing_height_m": round(c["top"], 3), "reach_m": round(c["reach"], 3),
          "knot_in_rig": [round(x, 3) for x in KNOT]}
print("CHECKS", json.dumps(report))

# ---------------------------------------------------------------- provenance
rig["provenance"] = ("Original Isle of Tango geometry: the human() body from scripts/blender-cast.py "
                     "(the figure in cast/human.glb), skinned and animated with the "
                     "scripts/blender-skiff-crew.py tools, and a netting needle and twine strand built "
                     "by scripts/blender-net-stitch.py, fitted to workshop/needle_cove_net_frame.glb. "
                     "No imported third-party, generated, scanned or textured parts.")
rig["space"] = ("metres; +Y up; faces +Z (toward the net); feet on y=0 = the shed floor; origin is the "
                "mending spot in front of the tear; .R / grip.R is +X")
rig["scale"] = ("1 unit = 1 m at the preview's base cast scale; standing height %.2f m; the needle is "
                "0.22 x 0.032 m" % c["top"])
rig["station_at_net_frame"] = json.dumps({
    "translation": [round(STATION.x, 3), 0.0, round(STATION.z, 3)], "yaw_deg": 180.0,
    "knot_in_rig": [round(x, 3) for x in KNOT],
    "frame": "needle_cove_net_frame.glb's own space (origin on the floor under the middle of the frame, "
             "net on its +Z face): put this node at the translation, turned 180 degrees about Y so it "
             "faces the net. That is 0.62 m out from the frame, in front of the tear and its last knot; "
             "workbenches.rs STAND_Z (1.3 m) is out of arm's reach of the net."})
rig["clips"] = json.dumps({CLIP: {"frames": FRAMES, "fps": K["FPS"], "loop": True,
                                  "needle_in": [12, 22], "needle_out": 30, "twine_taut": [42, 52]}})
rig["props"] = json.dumps({"prop.needle": "netting needle, wood with tarred twine wound on it; grip at "
                                          "its origin, tip along the bone's +Y",
                           "prop.knot": "twine strand's fixed end, at the net's last knot",
                           "prop.twine": "twine strand's moving end, at the needle's heel"})
rig["retarget"] = json.dumps({
    "about": "NetStitch sampled every 2 frames for rigid-part Preview residents. turn: stance yaw in "
             "degrees (+ toward .R). hip_drop: pelvis drop over standing hip height. trunk_pitch: forward "
             "lean in degrees. arm_r/arm_l: [activity::Arm angle in radians (negative raises the arm "
             "forward), shoulder-to-hand over arm length]. needle: rig-frame x, y, z of the .R grip; "
             "needle_dir: where its tip points. Both hands hold throughout. The needle and knot belong "
             "to the net, so keep their positions unscaled.",
    "hip_m": round(c["pelvis"].z, 3), "shoulder_m": round(c["shoulder"]["R"].z, 3),
    "knot": [round(x, 3) for x in KNOT], "rows": RETARGET})
c["body"]["paint"] = json.dumps(c["order"])

# ---------------------------------------------------------------- export
if GLB:
    for s in [s for s in bpy.data.scenes if s != sc]:
        bpy.data.scenes.remove(s)
    bpy.ops.object.select_all(action="DESELECT")
    for ob in (rig, c["body"], needle, twine):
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
    centre = (0.0, 1.15, 0.25)
    beats = (0, 12, 22, 30, 42, 52, 62)
    row1, row2 = [], []
    for f in beats:
        still(f)
        cam = cast["camera"]("cam", (-1.0, 0.35, -0.55), centre, 2.2)
        path = f"{RENDERS}/side-{f:03d}.png"
        cast["shot"](path, cam, False, (480, 480))
        bpy.data.objects.remove(cam)
        row1.append(path)
        cam = cast["camera"]("cam", (0.15, 0.25, -1.0), (0.0, 1.3, 0.3), 1.2)
        path = f"{RENDERS}/hands-{f:03d}.png"
        cast["shot"](path, cam, False, (480, 480))
        bpy.data.objects.remove(cam)
        row2.append(path)
    cast["sheet"](f"{RENDERS}/sheet.png", [row1, row2])
    still(42)
    cam = cast["camera"]("cam", (-0.9, 0.30, -0.75), (0.2, 1.2, 0.1), 3.4)
    cast["shot"](f"{RENDERS}/hero.png", cam, False, (1200, 1000))
    bpy.data.objects.remove(cam)
    still(42)
    cam = cast["camera"]("cam", (0.75, 0.35, -0.65), (0.0, 1.25, 0.3), 1.3)
    cast["shot"](f"{RENDERS}/close.png", cam, False, (1000, 1000))
    bpy.data.objects.remove(cam)
