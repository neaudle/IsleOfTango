"""Build the skinned, animated organic dragons.

    blender -b --factory-startup --python scripts/blender-dragon-rigged.py -- \
        --glb crates/sim_preview/assets/models/tango/cast/dragon-rigged.glb \
        [--variant swept] [--renders DIR] [--blend FILE]

The default builds Gus Roy's long-tailed `dragon` (dragon-rigged.glb).
`--variant swept` builds Kai Oka's `dragon-swept` body
(dragon-swept-rigged.glb) on the same skeleton: its tail is shorter and
already curls out to the .R side, so its clips swing that tail less, let
it answer the hips sooner and, when seated, uncurl it a little so it lies
beside the chair instead of under the hips. Everything else (legs, arms,
spine, foot IK, ground speed, seat height) is shared.

Run it only in a background Blender: like blender-cast.py it builds into
the file it runs in.

The mesh is not remodelled. The script loads the `dragon()` builder from
scripts/blender-cast.py, so the geometry, the broad-bellied tail section
with its two shallow keels, the wardrobe paint slots and the right-hand
tool grip are the same ones dragon.glb ships. The parts are joined into
one mesh and skinned to the bones that builder already names. Then three
clips are baked:

- Walk: one in-place gait cycle (32 frames at 30 fps). Phase 0 is the game's
  gait phase 0: the .R foot touches down in front. Each foot stays on the
  ground for half the cycle and slides back 0.538 m relative to the body,
  which equals the game's ground advance for this hip height
  (gait.rs: 4 x 0.32 x hip 0.84 = 1.075 m per cycle). Driving the clip by
  gait phase keeps the toes planted.
- Turn: one in-place loop of pivot steps for a turn toward the .L side at
  90 degrees per loop. The game supplies the yaw; the stance foot turns
  against it in the body's frame, so it stays planted.
- Sit: a one-shot from standing to seated (frames 0 to 24), then a held,
  breathing seat (frames 24 to 36). The root stays on the floor. The hip
  joint drops from 0.84 m to 0.70 m, which rests the trousers on the
  preview's 0.575 m chair cushion. The tail sweeps out to the .R side.

Foot IK runs on helper bones while the clips are sampled. Only deform bones
(and the `grip.R` tool socket) are exported, so the GLB contains plain baked
transforms.
"""
import bpy, math, sys, json, os
from mathutils import Vector, Matrix, Quaternion

argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
def opt(name, default=None):
    return argv[argv.index(name) + 1] if name in argv else default
GLB, RENDERS, BLEND = opt("--glb"), opt("--renders"), opt("--blend")
VARIANT = opt("--variant", "long")
if VARIANT not in ("long", "swept"):
    raise SystemExit("--variant must be long or swept")
SWEPT = VARIANT == "swept"
NAME = "dragon-swept-rigged" if SWEPT else "dragon-rigged"

if not bpy.app.background:
    raise RuntimeError("run with blender -b --factory-startup: this script builds into the open file")

# Load the shared builders without running blender-cast.py's own main().
HERE = os.path.dirname(os.path.abspath(__file__))
src = open(os.path.join(HERE, "blender-cast.py")).read()
src = src[:src.rindex("\nmain()")]
saved_argv = sys.argv
sys.argv = [sys.argv[0]]
cast = {"__name__": "blender_cast"}
exec(compile(src, "blender-cast.py", "exec"), cast)
sys.argv = saved_argv
V = Vector
FPS = 30
WALK_N, TURN_N, SIT_N, SIT_DOWN = 32, 32, 36, 24
HIP = 0.84
CYCLE = 4 * 0.32 * HIP          # ground covered by one Walk loop (gait.rs)
HALF_STRIDE = CYCLE / 4          # stance slide either side of neutral
GRIP_GAME = None                 # filled from the builder's tool_grip

for ob in list(bpy.data.objects):
    bpy.data.objects.remove(ob)
sc = bpy.context.scene
sc.render.fps = FPS

fig = cast["dragon"](swept=SWEPT)
coll, objs = cast["realise"](fig)
rig_ob = cast["rig"](fig, objs)
rig_ob.name = rig_ob.data.name = NAME
pivot = fig.parts["arm_p"]["pivot"]
GRIP_GAME = pivot + V(fig.parts["arm_p"]["tool_grip"])

# ---------------------------------------------------------------- one mesh
# Shared materials, one per paint entry, named exactly as the preview's
# paint table expects ("slot:body", "hex:c8643c", ...).
shared = {}
for ob in objs.values():
    for i, slot in enumerate(ob.material_slots):
        key = slot.material.name.split("/")[-1].split(".")[0]
        if key not in shared and slot.material.name == key:
            shared[key] = slot.material  # a shared hex colour: use as is
        elif key not in shared:
            clash = bpy.data.materials.get(key)
            if clash and clash is not slot.material:
                # blender-cast.py's base material holds the bare name.
                clash.name = key + "-base"
            m = slot.material.copy()
            m.name = key
            shared[key] = m
        ob.material_slots[i].material = shared[key]
bpy.ops.object.select_all(action="DESELECT")
for ob in objs.values():
    ob.modifiers.clear()
    ob.select_set(True)
body = objs["body"]
bpy.context.view_layer.objects.active = body
bpy.ops.object.join()
body.name = body.data.name = NAME + "-mesh"
for k in ("paint", "tool_grip"):
    if k in body:
        del body[k]
mesh = body.data
order = sorted({m.name for m in mesh.materials}, key=lambda m: (m.startswith("hex:"), m))
old = [m.name for m in mesh.materials]
idx = [0] * len(mesh.polygons)
mesh.polygons.foreach_get("material_index", idx)
mesh.materials.clear()
for name in order:
    mesh.materials.append(shared[name])
mesh.polygons.foreach_set("material_index", [order.index(old[i]) for i in idx])

# Joints get soft weights: rigid part groups blend over the loft rings on
# either side of each joint, then every vertex keeps at most four bones.
groups = {g.index: g.name for g in body.vertex_groups}
weights = [{groups[e.group]: e.weight for e in v.groups} for v in mesh.vertices]
near = [[] for _ in mesh.vertices]
for e in mesh.edges:
    a, b = e.vertices
    near[a].append(b)
    near[b].append(a)
for _ in range(2):
    nxt = []
    for i, w in enumerate(weights):
        if not near[i]:
            nxt.append(dict(w))
            continue
        out = {g: 0.5 * x for g, x in w.items()}
        for j in near[i]:
            for g, x in weights[j].items():
                out[g] = out.get(g, 0.) + 0.5 * x / len(near[i])
        nxt.append(out)
    weights = nxt
for g in list(body.vertex_groups):
    body.vertex_groups.remove(g)
vg = {}
for i, w in enumerate(weights):
    top = sorted(w.items(), key=lambda kv: -kv[1])[:4]
    total = sum(x for _, x in top) or 1.
    for g, x in top:
        if x / total > 1e-3:
            if g not in vg:
                vg[g] = body.vertex_groups.new(name=g)
            vg[g].add([i], x / total, "REPLACE")
body.modifiers.new("rig", "ARMATURE").object = rig_ob

# ------------------------------------------------------------- the skeleton
to_b = cast["to_blender"]
bpy.context.view_layer.objects.active = rig_ob
bpy.ops.object.mode_set(mode="EDIT")
eb = rig_ob.data.edit_bones
used = {g.name for g in body.vertex_groups}
for b in eb:
    b.use_deform = b.name in used or b.name == "root"
grip = eb.new("grip.R")
grip.head = to_b(GRIP_GAME)
grip.tail = grip.head + V((0, -0.08, 0))
grip.parent = eb["hand.R"]
grip.use_deform = True  # no weights; deform only so the exporter keeps it
for s in ("L", "R"):
    foot, hock, shin = eb["foot." + s], eb["hock." + s], eb["shin." + s]
    ik = eb.new("ik_foot." + s)
    ik.head, ik.tail, ik.roll = foot.head, foot.tail, foot.roll
    ik.parent = eb["root"]
    t = eb.new("ik_hock." + s)
    t.head, t.tail = hock.head, hock.head + V((0, 0, 0.05))
    t.parent = ik
    pole = eb.new("pole." + s)
    pole.head = shin.head + V((0, -0.6, 0))
    pole.tail = pole.head + V((0, 0, 0.05))
    pole.parent = eb["root"]
    for b in (ik, t, pole):
        b.use_deform = False
rest_ball = {s: V(eb["foot." + s].head) for s in "LR"}
bpy.ops.object.mode_set(mode="OBJECT")

pb = rig_ob.pose.bones
for s in "LR":
    c = pb["shin." + s].constraints.new("IK")
    c.target, c.subtarget = rig_ob, "ik_hock." + s
    c.pole_target, c.pole_subtarget = rig_ob, "pole." + s
    c.chain_count = 2
    c = pb["hock." + s].constraints.new("DAMPED_TRACK")
    c.target, c.subtarget = rig_ob, "ik_foot." + s
    c = pb["foot." + s].constraints.new("COPY_ROTATION")
    c.target, c.subtarget = rig_ob, "ik_foot." + s
    # The toes sit exactly on the IK target, so stance feet cannot creep.
    c = pb["foot." + s].constraints.new("COPY_LOCATION")
    c.target, c.subtarget = rig_ob, "ik_foot." + s

def rest_error():
    bpy.context.view_layer.update()
    return sum((pb[n + "." + s].matrix.translation - pb[n + "." + s].bone.matrix_local.translation).length
               + (pb[n + "." + s].tail - pb[n + "." + s].bone.tail_local).length
               for n in ("shin", "hock") for s in "LR")
best = None
for angle in [a / 2 for a in range(-360, 360)]:
    for s in "LR":
        pb["shin." + s].constraints["IK"].pole_angle = math.radians(angle)
    e = rest_error()
    if best is None or e < best[0]:
        best = (e, angle)
for s in "LR":
    pb["shin." + s].constraints["IK"].pole_angle = math.radians(best[1])
print("pole angle", best[1], "rest error", round(best[0], 4))

# ------------------------------------------------------------- posing tools
def smooth(u):
    u = min(max(u, 0.), 1.)
    return u * u * (3 - 2 * u)

def bend(name, x=0., y=0., z=0.):
    """Rotate a bone by degrees about the armature's rest axes (X side,
    Y back, Z up), applied in its own rest frame."""
    b = pb[name]
    q = Quaternion((1, 0, 0, 0))
    for axis, deg in ((V((1, 0, 0)), x), (V((0, 1, 0)), y), (V((0, 0, 1)), z)):
        if deg:
            q = Quaternion(axis, math.radians(deg)) @ q
    rest = b.bone.matrix_local.to_quaternion()
    b.rotation_mode = "QUATERNION"
    b.rotation_quaternion = rest.inverted() @ q @ rest

def shift(name, d):
    """Move a bone by an armature-space offset."""
    b = pb[name]
    b.location = b.bone.matrix_local.to_3x3().inverted() @ V(d)

def place_foot(s, offset, lift=0., yaw=0., heel=0.):
    """Put the ball of foot `s` at its rest spot moved by `offset`
    (armature space), lifted, yawed about the root, and with the hock
    raised by `heel` (push-off) while the toes stay flat."""
    q = Quaternion(V((0, 0, 1)), math.radians(yaw))
    ball = q @ (rest_ball[s] + V(offset)) + V((0, 0, lift))
    b = pb["ik_foot." + s]
    b.rotation_mode = "QUATERNION"
    rest = b.bone.matrix_local.to_quaternion()
    b.rotation_quaternion = rest.inverted() @ q @ rest
    b.location = b.bone.matrix_local.to_3x3().inverted() @ (ball - rest_ball[s])
    h = pb["ik_hock." + s]
    h.location = h.bone.matrix_local.to_3x3().inverted() @ V((0, heel * 0.4, heel))

def clear():
    for b in pb:
        b.location = (0, 0, 0)
        b.rotation_mode = "QUATERNION"
        b.rotation_quaternion = (1, 0, 0, 0)
        b.scale = (1, 1, 1)

def key_all(frame):
    for b in pb:
        b.keyframe_insert("location", frame=frame)
        b.keyframe_insert("rotation_quaternion", frame=frame)

def gait_foot(p):
    """The game's gait.rs foot cycle for a walk: offset +1 front, -1 back."""
    if p < 0.5:
        return 1 - 4 * p, 0.
    u = (p - 0.5) / 0.5
    return 2 * u * u * (3 - 2 * u) - 1, math.sin(math.pi * u)

# ------------------------------------------------------------------- clips
TAILS = ("tail.01", "tail.02", "tail.03", "tail.04")
# Tail motion per variant. The long tail is heavy and far-reaching: it
# lags the hips and its tip travels furthest. The swept tail is about two
# thirds as long and its outer half already points sideways (.R), so a
# bend about the vertical there moves the tip fore and aft rather than out:
# it gets smaller, quicker swings and less sideways bias.
if SWEPT:
    T_WALK_SWING, T_WALK_GROW, T_WALK_LAG = 3.0, 0.8, 0.4
    T_WALK_LIFT = (2.5, 1.5, 0.5, 0.)
    T_TURN_BIAS, T_TURN_GROW, T_TURN_WAVE = 3.0, 1.0, (2.5, 0.6)
    # name, lift, sweep (degrees). The root lifts and swings .R so the
    # tail leaves the seat at its side; the curl opens slightly to rest
    # the tip along the floor beside the chair.
    T_SIT = (("tail.01", 17, -16), ("tail.02", 6, -4), ("tail.03", -6, 8), ("tail.04", -8, 10))
else:
    T_WALK_SWING, T_WALK_GROW, T_WALK_LAG = 4.0, 1.6, 0.55
    T_WALK_LIFT = (0., 2.0, 0., 0.)
    T_TURN_BIAS, T_TURN_GROW, T_TURN_WAVE = 5.0, 3.0, (3.0, 1.0)
    T_SIT = (("tail.01", 15, -14), ("tail.02", 7, -12), ("tail.03", -2, -16), ("tail.04", -4, -18))

def walk(f):
    ph = f / WALK_N
    w = math.tau * ph
    for s, side in (("R", 1), ("L", -1)):
        p = (ph + (0.5 if side < 0 else 0.)) % 1.
        off, sw = gait_foot(p)
        push = smooth((p - 0.3) / 0.2) * (1 - smooth((p - 0.55) / 0.1))
        place_foot(s, (0, -off * HALF_STRIDE, 0), lift=0.11 * sw, heel=0.045 * push + 0.03 * sw)
    shift("pelvis", (0.028 * math.sin(w), 0, -0.022 * math.cos(2 * w) - 0.012))
    bend("pelvis", x=1.5, y=2.5 * math.sin(w), z=-5 * math.cos(w))
    bend("spine", x=1.5, z=4 * math.cos(w))
    bend("chest", x=1., y=-1.5 * math.sin(w), z=4 * math.cos(w))
    bend("neck", x=-2.5 + 1.2 * math.cos(2 * w), z=-2 * math.cos(w))
    bend("head", x=-1 + 1.5 * math.cos(2 * w - 0.5))
    for s, side in (("R", 1), ("L", -1)):
        a = 17 * side * math.cos(w)
        bend("upper_arm." + s, x=a, y=-side * 3)
        bend("forearm." + s, x=-12 - 6 * max(0., -side * math.cos(w - 0.4)))
        bend("wing." + s, x=1.5 * math.sin(2 * w - 1.0), y=side * 1.5)
    # The heavy tail answers the hips late and travels further at the tip.
    for k, name in enumerate(TAILS):
        bend(name, x=T_WALK_LIFT[k] + 1.2 * math.cos(2 * w - 1.0 - 0.6 * k),
             z=(T_WALK_SWING + T_WALK_GROW * k) * math.sin(w - 0.9 - T_WALK_LAG * k))

def turn(f):
    ph = f / TURN_N
    w = math.tau * ph
    for s, side in (("R", 1), ("L", -1)):
        p = (ph + (0.5 if side < 0 else 0.)) % 1.
        if p < 0.5:
            yaw, lift = -22.5 + 45 * (p / 0.5), 0.
        else:
            u = (p - 0.5) / 0.5
            yaw, lift = 22.5 - 45 * smooth(u), math.sin(math.pi * u)
        place_foot(s, (0, 0, 0), lift=0.085 * lift, yaw=yaw, heel=0.03 * lift)
    shift("pelvis", (0.03 * math.sin(w), 0, -0.018 * math.cos(2 * w) - 0.02))
    bend("pelvis", x=2, y=2 * math.sin(w), z=-6 + 3 * math.cos(w))
    bend("spine", z=-3)
    bend("chest", z=-4 + 2 * math.cos(w))
    bend("neck", x=-2, z=-6)
    bend("head", z=-6, y=2)
    for s, side in (("R", 1), ("L", -1)):
        bend("upper_arm." + s, x=6 * side * math.cos(w) - 4, y=-side * 6)
        bend("forearm." + s, x=-18)
    # Turning toward .L flings the tail toward .R; it lags and settles.
    for k, name in enumerate(TAILS):
        bend(name, x=(2.5 if k == 1 else 0.),
             z=(T_TURN_BIAS + T_TURN_GROW * k)
             + (T_TURN_WAVE[0] + T_TURN_WAVE[1] * k) * math.sin(w - 1.1 - 0.6 * k))

def sit(f):
    s_ = smooth(f / SIT_DOWN)
    # The tail leads out sideways before the hips arrive, so it never
    # sits under them.
    t_ = smooth(f / (SIT_DOWN * 0.7))
    breath = 0. if f < SIT_DOWN else math.sin(math.tau * (f - SIT_DOWN) / (SIT_N - SIT_DOWN))
    # Each foot shuffles a little forward on the way down: .R first.
    for s, d0 in (("R", 0.), ("L", 0.25)):
        u = smooth((f / SIT_DOWN - d0) / 0.45)
        lift = math.sin(math.pi * min(max((f / SIT_DOWN - d0) / 0.45, 0.), 1.))
        place_foot(s, (0, -0.06 * u, 0), lift=0.05 * lift, heel=-0.06 * s_)
    shift("pelvis", (0, 0.13 * s_, -0.14 * s_))
    bend("pelvis", x=-9 * s_)
    bend("spine", x=2 * s_ + 0.6 * breath)
    bend("chest", x=3 * s_ - 0.8 * breath)
    bend("neck", x=-4 * s_)
    bend("head", x=3 * s_ + 0.5 * breath)
    for s, side in (("R", 1), ("L", -1)):
        bend("upper_arm." + s, x=-24 * s_, y=-side * 6 * s_)
        bend("forearm." + s, x=-48 * s_)
        bend("hand." + s, x=10 * s_)
        bend("wing." + s, x=-4 * s_)
    for name, lift, sweep in T_SIT:
        bend(name, x=lift * t_, z=sweep * t_)

actions = []
rig_ob.animation_data_create()
for name, n, fn in (("Walk", WALK_N, walk), ("Turn", TURN_N, turn), ("Sit", SIT_N, sit)):
    act = bpy.data.actions.new(name)
    act.use_fake_user = True
    rig_ob.animation_data.action = act
    for f in range(n + 1):
        clear()
        fn(f)
        key_all(f)
    act.frame_range = (0, n)
    actions.append(act)
    # Push each clip to its own NLA track; the exporter writes one glTF
    # animation per track, named after it.
    tr = rig_ob.animation_data.nla_tracks.new()
    tr.name = name
    strip = tr.strips.new(name, 0, act)
    strip.name = name
    tr.mute = False
rig_ob.animation_data.action = None
clear()

# ------------------------------------------------------------- checks
def sample(act, frame):
    rig_ob.animation_data.action = act
    sc.frame_set(frame)
    bpy.context.view_layer.update()

owner = [max(v.groups, key=lambda e: e.weight).group if len(v.groups) else -1 for v in mesh.vertices]
gname = {g.index: g.name for g in body.vertex_groups}

def world_mesh_min():
    deps = bpy.context.evaluated_depsgraph_get()
    ev = body.evaluated_get(deps)
    z, i = min(((ev.matrix_world @ v.co).z, v.index) for v in ev.data.vertices)
    return z, gname.get(owner[i], "?")

for tr in rig_ob.animation_data.nla_tracks:
    tr.mute = True
report = {}
for act, n in zip(actions, (WALK_N, TURN_N, SIT_N)):
    worst_ik, low = 0., (9., "")
    for f in range(n + 1):
        sample(act, f)
        for s in "LR":
            worst_ik = max(worst_ik, (pb["shin." + s].tail - pb["ik_hock." + s].head).length)
        low = min(low, world_mesh_min())
    report[act.name] = {"ik_gap_m": round(worst_ik, 4), "lowest_vertex_m": round(low[0], 4), "lowest_on": low[1]}
# Planted check: during Walk stance the ball of the foot must move back by
# exactly the body's ground advance per frame.
slip = 0.
for f in range(0, WALK_N // 2):
    sample(actions[0], f)
    a = pb["foot.R"].head.copy()
    sample(actions[0], f + 1)
    b = pb["foot.R"].head.copy()
    slip = max(slip, abs((b - a).y - CYCLE / WALK_N), abs((b - a).z))
report["Walk"]["stance_slip_m_per_frame"] = round(slip, 5)
sample(actions[2], SIT_N)
report["Sit"]["seat_of_trousers_m"] = round((rig_ob.matrix_world @ pb["pelvis"].head).z, 3)
rig_ob.animation_data.action = None
clear()
bpy.context.view_layer.update()
report["rest_lowest_vertex_m"] = [round(x, 4) if isinstance(x, float) else x for x in world_mesh_min()]
rig_ob.animation_data.action = None
for tr in rig_ob.animation_data.nla_tracks:
    tr.mute = False
print("CHECKS", json.dumps(report))

# --------------------------------------------------------------- provenance
rig_ob["provenance"] = ("Original Isle of Tango geometry from scripts/blender-cast.py "
                        + ("dragon(swept=True)" if SWEPT else "dragon()") + "; "
                        "skinned and animated by scripts/blender-dragon-rigged.py. No imported, "
                        "generated, scanned or textured parts.")
rig_ob["space"] = "metres; +Y up; faces +Z; feet on y=0; .R / grip.R is the preview's right (arm_p, +X)"
rig_ob["scale"] = "1 unit = 1 m at preview base scale 1; standing height %.2f m; hip %.2f m" % (
    max(v.y for p in fig.parts.values() for v in p["v"]), HIP)
rig_ob["clips"] = json.dumps({
    "Walk": {"frames": WALK_N, "fps": FPS, "loop": True, "metres_per_loop": round(CYCLE, 4),
             "phase0": "foot.R touches down in front (gait.rs phase 0)"},
    "Turn": {"frames": TURN_N, "fps": FPS, "loop": True, "degrees_per_loop": 90, "toward": ".L"},
    "Sit": {"frames": SIT_N, "fps": FPS, "loop": False, "settled_from": SIT_DOWN,
            "seat_of_trousers_m": report["Sit"]["seat_of_trousers_m"], "cushion_m": 0.575},
})
rig_ob["tool_grip_bone"] = "grip.R"
rig_ob["tool_grip"] = [round(v, 3) for v in fig.parts["arm_p"]["tool_grip"]]
body["paint"] = json.dumps(order)

# ------------------------------------------------------------------ export
if GLB:
    bpy.ops.object.select_all(action="DESELECT")
    rig_ob.select_set(True)
    body.select_set(True)
    bpy.ops.export_scene.gltf(
        filepath=GLB, export_format="GLB", use_selection=True, export_yup=True,
        export_apply=False, export_skins=True, export_def_bones=True,
        export_animations=True, export_animation_mode="NLA_TRACKS", export_force_sampling=True,
        export_frame_range=False, export_anim_single_armature=True, export_extras=True,
        export_cameras=False, export_lights=False, export_texcoords=False,
        export_vertex_color="NONE", export_morph=False)
    print("WROTE", GLB)

# ----------------------------------------------------------------- renders
PREVIEW = {"slot:body": 0x4f857c, "slot:coat": 0xb0503c, "slot:cloth": 0x3b4552,
           "slot:pale": 0xd9d2b8, "slot:ink": 0x191619}

def colour(m, rgb):
    c = [((rgb >> s) & 255) / 255 for s in (16, 8, 0)]
    lin = [x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c]
    bsdf = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Base Color"].default_value = (*lin, 1)

if RENDERS:
    os.makedirs(RENDERS, exist_ok=True)
    for k, rgb in PREVIEW.items():
        if k in shared:
            colour(shared[k], rgb)
    ground = bpy.data.objects.new("ground", bpy.data.meshes.new("ground"))
    ground.data.from_pydata([(-4, -4, 0), (4, -4, 0), (4, 4, 0), (-4, 4, 0)], [], [(0, 1, 2, 3)])
    gm = bpy.data.materials.new("ground")
    gm.use_nodes = True
    colour(gm, 0x8a8f86)
    ground.data.materials.append(gm)
    sc.collection.objects.link(ground)
    for tr in rig_ob.animation_data.nla_tracks:
        tr.mute = True
    shots = [("rest", None, 0, (-0.7, 0.25, 0.7)),
             ("walk-contact", 0, 0, (-1, 0.1, 0.05)), ("walk-passing", 0, 8, (-1, 0.1, 0.05)),
             ("walk-quarter", 0, 4, (-0.7, 0.35, 0.7)),
             ("turn", 1, 12, (-0.5, 0.9, 0.6)), ("sit-side", 2, SIT_N, (-1, 0.15, 0.1)),
             ("sit-quarter", 2, SIT_N, (-0.6, 0.35, 0.75)),
             # From above and behind, where the tail's sideways curl reads.
             ("rest-top", None, 0, (0.08, 1, -0.3)), ("walk-rear", 0, 8, (0.55, 0.45, -0.75)),
             ("sit-top", 2, SIT_N, (0.08, 1, -0.3))]
    for name, a, frame, d in shots:
        if a is None:
            rig_ob.animation_data.action = None
            clear()
        else:
            sample(actions[a], frame)
        # Render-only stand-in for the preview's chair: a cushion top at
        # 0.575 m under the seated hips. It is not exported.
        cushion = bpy.data.objects.get("cushion")
        if a == 2 and not cushion:
            seat = rig_ob.matrix_world @ pb["pelvis"].head
            cushion = bpy.data.objects.new("cushion", bpy.data.meshes.new("cushion"))
            x0, x1, y0, y1 = -0.27, 0.27, seat.y - 0.2, seat.y + 0.25
            cushion.data.from_pydata([(x, y, z) for z in (0.0, 0.575) for y in (y0, y1) for x in (x0, x1)], [],
                                     [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)])
            cm = bpy.data.materials.new("cushion")
            colour(cm, 0x7a5a3c)
            cushion.data.materials.append(cm)
            sc.collection.objects.link(cushion)
        if cushion:
            cushion.hide_render = a != 2
        cam = cast["camera"]("cam-" + name, d, (0, 1.05, -0.45), 3.4)
        cast["shot"](f"{RENDERS}/{name}.png", bpy.data.objects["cam-" + name], False, (640, 640))
    cast["sheet"](f"{RENDERS}/sheet.png", [[f"{RENDERS}/{n}.png" for n, *_ in shots[:5]],
                                           [f"{RENDERS}/{n}.png" for n, *_ in shots[5:]]])
    rig_ob.animation_data.action = None
    for tr in rig_ob.animation_data.nla_tracks:
        tr.mute = False
if BLEND:
    bpy.ops.wm.save_as_mainfile(filepath=BLEND)
