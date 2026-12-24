"""Build the Hot Springs soak clips: hot_springs/soak_clips.glb.

    blender -b --factory-startup --python scripts/blender-soak-clips.py -- \
        --glb crates/sim_preview/assets/models/tango/hot_springs/soak_clips.glb \
        [--renders DIR] [--blend FILE] [--only human,fox]
    blender -b --factory-startup --python scripts/blender-soak-clips.py -- \
        --check crates/sim_preview/assets/models/tango/hot_springs/soak_clips.glb

--check builds nothing: it imports the exported file, puts pools.glb under
it, plays every clip and prints how deep any vertex goes into the stonework,
where the soles are against each step and where the waterline falls on each
body while it soaks.

Run it only in a background Blender: like blender-skiff-crew.py it builds
into the file it runs in.

What it makes. The resident bodies the preview already draws (the shipped
`human()`, `wolf()`, `fox()`, `lynx()`, `bear()`, `otter()` and `seal()`
builders from scripts/blender-cast.py), each skinned on the bone contract of
scripts/blender-skiff-crew.py (cast bones plus `grip.L/R` sockets), and
three clips that every body plays:

- StepIn: from the last dry flagstone, up the three flagstone steps, onto
  the mossy threshold, a pause with a hand out over the water, down the
  three wet steps into the pool (short legs, hip under 0.75 m, sit on the
  lip instead and slide off onto the first wet step) and onto the
  submerged seat ledge, then down to sit back on the heels, facing the
  middle of the pool.
- Soak: a seamless loop sitting back on the heels on the ledge with the
  water at the collar: slow breathing, the head tipping back and rolling,
  shoulders dropping, a hand trailing through the water, a heavy tail
  floating up and drifting behind.
- StepOut: rise off the heels, turn on the ledge to face the steps, climb
  the wet steps (short legs put their hands on the lip and climb up onto
  it), cross the threshold and step down the flagstones to where
  StepIn began, facing away from the pool.

Space. The clips are authored in the pool's own frame, so the file drops in
with the same transform as hot_springs/pools.glb: metres, +Y up, origin the
ground under the thermal pool's centre, the entry on -X, water at y = 0.7,
seat ledge top at y = -0.2. Each armature node (`soak-<kind>`) sits at that
origin turned so the body's +Z (its front) points along pool +X; the walk is
root motion baked into the bones, along the pool's z = 0 entry lane. Each
armature's `pool_frame` extra records this, and `slot_shift` the frames over
which the preview may slide the body sideways to its seat on the ledge
(`hot_springs::pose()` spaces soakers 0.85 m apart in z).

The waterline: the ledge is 0.9 m under the surface, so a body sitting on it
would be under water to the eyes; the soakers kneel and sit back on their
heels instead (seiza), which brings the surface to the collar.

Nothing here is imported, generated, scanned or textured. The pool set is
loaded from models/tango/hot_springs/pools.glb only to fit the feet and for
the checks and renders; it is not exported, because the game draws it.
"""
import bpy, math, sys, json, os
from mathutils import Vector, Matrix, Quaternion
from mathutils.bvhtree import BVHTree

argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
def opt(name, default=None):
    return argv[argv.index(name) + 1] if name in argv else default
GLB, RENDERS, BLEND, CHECK = opt("--glb"), opt("--renders"), opt("--blend"), opt("--check")
DEBUG = opt("--debug")  # kind:Clip:frame[:view],... single frames to --renders

if not bpy.app.background:
    raise RuntimeError("run with blender -b --factory-startup: this script builds into the open file")

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
MODELS = os.path.join(ROOT, "crates/sim_preview/assets/models/tango")
src = open(os.path.join(HERE, "blender-cast.py")).read()
src = src[:src.rindex("\nmain()")]
saved_argv = sys.argv
sys.argv = [sys.argv[0]]
cast = {"__name__": "blender_cast"}
exec(compile(src, "blender-cast.py", "exec"), cast)
sys.argv = saved_argv
V = Vector
to_b = cast["to_blender"]
FPS = 30
KINDS = tuple(k for k in ("human", "wolf", "fox", "lynx", "bear", "otter", "seal")
              if not opt("--only") or k in opt("--only").split(","))
CLIP_NAMES = ("StepIn", "Soak", "StepOut")

# ---------------------------------------------------------------- the pool
# Measured from scripts/blender-hot-springs-pools.py (pool frame, game axes).
WATER = 0.7
LEDGE_TOP = -0.2
# Tread tops and edges are read from pools.glb itself (tread_y below).
START_X = -8.85    # where StepIn starts and StepOut ends: the last dry flagstone
SEAT_X = -3.45     # the heels on the ledge (the kneel faces +X)

for ob in list(bpy.data.objects):
    bpy.data.objects.remove(ob)
sc = bpy.context.scene
sc.render.fps = FPS

def load_pool():
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=os.path.join(MODELS, "hot_springs/pools.glb"))
    new = [o for o in bpy.data.objects if o not in before]
    for o in new:
        o.name = "fit-" + o.name
    return new

def pool_tree(objs):
    stone = next(o for o in objs if o.type == "MESH" and "stonework" in o.name)
    bpy.context.view_layer.update()
    return BVHTree.FromObject(stone, bpy.context.evaluated_depsgraph_get()), stone.matrix_world.copy()

def in_stone(tree, mw_inv, p, mw):
    """Depth of a world (Blender) point under the first stone surface met
    from straight above, or 0. Steps, ledge and floor are solid to the
    footings, so anything under a top inside their footprint is in rock.
    Nothing hangs over the entry lane (the rope rail runs 0.9 m to the
    side), so the first surface from above is the tread itself."""
    q = mw_inv @ p
    hit = tree.ray_cast(q + V((0, 0, 4.)), V((0, 0, -1)))
    loc = hit[0]
    if loc is None:
        return 0.
    top = (mw @ loc).z
    if top <= p.z:
        return 0.
    # Inside: how far to the nearest face (a toe against a riser is a few
    # centimetres in, however tall the riser).
    near = tree.find_nearest(q)[0]
    return min(top - p.z, (mw @ near - p).length)

# Armature space: the node sits at the pool origin turned +90 deg about
# Blender Z, so armature -Y (the body's front) is pool +X.
ARM_MW = Matrix.Rotation(math.radians(90), 4, "Z")
ARM_INV = ARM_MW.inverted()

def P(x, y, z=0.):
    """Pool game point -> armature-local Blender point."""
    return ARM_INV @ to_b((x, y, z))

# ------------------------------------------------------------------- checks
def check(path):
    bpy.ops.import_scene.gltf(filepath=path)
    rigs = [o for o in bpy.data.objects if o.type == "ARMATURE" and o.name.startswith("soak-")]
    pool = load_pool()
    tree, mw = pool_tree(pool)
    inv = mw.inverted()
    out = {}
    for rig in sorted(rigs, key=lambda o: o.name):
        body = next(o for o in bpy.data.objects if o.type == "MESH" and o.parent == rig)
        tracks = {}
        for act in bpy.data.actions:
            slots = [s for s in getattr(act, "slots", []) if s.identifier == "OB" + rig.name]
            if act.name in CLIP_NAMES and slots:
                tracks[act.name] = (act, slots[0])
            for clip in CLIP_NAMES:
                if act.name.startswith(clip + "_") and rig.name in act.name:
                    tracks[clip] = (act, None)
        for tr in rig.animation_data.nla_tracks:
            tr.mute = True
        res = {}
        for clip in CLIP_NAMES:
            act, slot = tracks.get(clip, (None, None))
            if act is None:
                res[clip] = "missing"
                continue
            rig.animation_data.action = act
            if slot is not None:
                rig.animation_data.action_slot = slot
            n = int(round(act.frame_range[1]))
            deepest, first, last = (0., 0), None, None
            for f in range(0, n + 1, 2):
                sc.frame_set(f)
                deps = bpy.context.evaluated_depsgraph_get()
                ev = body.evaluated_get(deps)
                pts = [ev.matrix_world @ v.co for v in ev.data.vertices]
                d = max(in_stone(tree, inv, p, mw) for p in pts[::3])
                if d > deepest[0]:
                    deepest = (d, f)
                c = sum(pts, V()) / len(pts)
                if first is None:
                    first = c
                last = c
            res[clip] = {"frames": n, "deepest_into_stone_m": round(deepest[0], 3),
                         "at_frame": deepest[1],
                         "centre_start_xyz": [round(first.x, 2), round(first.z, 2), round(-first.y, 2)],
                         "centre_end_xyz": [round(last.x, 2), round(last.z, 2), round(-last.y, 2)]}
        out[rig.name] = res
    print("FILECHECK", json.dumps(out))

if CHECK:
    check(CHECK)
    raise SystemExit(0)

POOL_OBJS = load_pool()
STONE_TREE, STONE_MW = pool_tree(POOL_OBJS)
STONE_INV = STONE_MW.inverted()

# ------------------------------------------------------------------- bodies
def build(kind):
    """The cast body as one skinned mesh on the crew rig's bone contract
    (as build() in scripts/blender-skiff-crew.py, without the props)."""
    fig = cast[kind]()
    coll, objs = cast["realise"](fig)
    rig_ob = cast["rig"](fig, objs)
    name = "soak-" + kind
    rig_ob.name = rig_ob.data.name = name
    shared = {}
    for ob in objs.values():
        for i, slot in enumerate(ob.material_slots):
            key = slot.material.name.split("/")[-1].split(".")[0]
            if key not in shared:
                if key.startswith("hex:"):
                    m = bpy.data.materials.get(key) or slot.material
                else:
                    m = slot.material.copy()
                    m.name = kind + "/" + key
                shared[key] = m
            ob.material_slots[i].material = shared[key]
    bpy.ops.object.select_all(action="DESELECT")
    for ob in objs.values():
        ob.modifiers.clear()
        ob.select_set(True)
    body = objs["body"]
    bpy.context.view_layer.objects.active = body
    bpy.ops.object.join()
    body.name = body.data.name = kind + "-soaker"
    for k in ("paint", "tool_grip"):
        if k in body:
            del body[k]
    mesh = body.data
    order = sorted(shared, key=lambda m: (m.startswith("hex:"), m))
    old = [m.name.split("/")[-1].split(".")[0] for m in mesh.materials]
    idx = [0] * len(mesh.polygons)
    mesh.polygons.foreach_get("material_index", idx)
    mesh.materials.clear()
    for key in order:
        m = shared[key]
        if not key.startswith("hex:"):
            target = kind + "/" + key
            holder = bpy.data.materials.get(target)
            if holder is not None and holder is not m:
                holder.name = target + "-part"
            m.name = target
        mesh.materials.append(m)
    mesh.polygons.foreach_set("material_index", [order.index(old[i]) for i in idx])
    # Soft joints, at most four weights per vertex.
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
            o = {g: 0.5 * x for g, x in w.items()}
            for j in near[i]:
                for g, x in weights[j].items():
                    o[g] = o.get(g, 0.) + 0.5 * x / len(near[i])
            nxt.append(o)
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
    for ob in list(coll.objects):
        if ob not in (rig_ob, body):
            coll.objects.unlink(ob)

    digi = "hock.R" in fig.bones
    bpy.context.view_layer.objects.active = rig_ob
    bpy.ops.object.mode_set(mode="EDIT")
    eb = rig_ob.data.edit_bones
    used = {g.name for g in body.vertex_groups}
    for b in eb:
        b.use_deform = b.name in used or b.name == "root"
    for s in "LR":
        hand = eb["hand." + s]
        g = eb.new("grip." + s)
        g.head = hand.head.lerp(hand.tail, 0.62)
        g.tail = g.head + (hand.tail - hand.head).normalized() * 0.06
        g.parent = hand
        g.use_deform = True  # no weights; deform only so the exporter keeps it
        foot, shin = eb["foot." + s], eb["shin." + s]
        ik = eb.new("ik_foot." + s)
        ik.head, ik.tail, ik.roll = foot.head, foot.tail, foot.roll
        ik.parent = eb["root"]
        t = eb.new("ik_ankle." + s)
        end = eb["hock." + s].head if digi else shin.tail
        t.head, t.tail = end, end + V((0, 0, 0.05))
        t.parent = ik
        pole = eb.new("pole." + s)
        pole.head = shin.head + V((0, -0.6, 0))
        pole.tail = pole.head + V((0, 0, 0.05))
        pole.parent = eb["pelvis"]
        for b in (ik, t, pole):
            b.use_deform = False
    rest_ball = {s: V(eb["foot." + s].head) for s in "LR"}
    pelvis_rest = V(eb["pelvis"].head)
    thigh = eb["thigh.R"].length
    shin_len = eb["shin.R"].length
    hock_len = eb["hock.R"].length if digi else 0.
    neck_z = eb["neck"].head.z
    head_z = eb["head"].head.z
    shoulder_z = eb["upper_arm.R"].head.z
    bpy.ops.object.mode_set(mode="OBJECT")

    pb = rig_ob.pose.bones
    for s in "LR":
        c = pb["shin." + s].constraints.new("IK")
        c.target, c.subtarget = rig_ob, "ik_ankle." + s
        c.pole_target, c.pole_subtarget = rig_ob, "pole." + s
        c.chain_count = 2
        if digi:
            c = pb["hock." + s].constraints.new("DAMPED_TRACK")
            c.target, c.subtarget = rig_ob, "ik_foot." + s
        c = pb["foot." + s].constraints.new("COPY_ROTATION")
        c.target, c.subtarget = rig_ob, "ik_foot." + s
        c = pb["foot." + s].constraints.new("COPY_LOCATION")
        c.target, c.subtarget = rig_ob, "ik_foot." + s

    def rest_error():
        bpy.context.view_layer.update()
        names = ("shin", "hock") if digi else ("shin", "thigh")
        return sum((pb[n + "." + s].matrix.translation - pb[n + "." + s].bone.matrix_local.translation).length
                   + (pb[n + "." + s].tail - pb[n + "." + s].bone.tail_local).length
                   for n in names for s in "LR")
    best = None
    for angle in [a / 2 for a in range(-360, 360)]:
        for s in "LR":
            pb["shin." + s].constraints["IK"].pole_angle = math.radians(angle)
        e = rest_error()
        if best is None or e < best[0]:
            best = (e, angle)
    for s in "LR":
        pb["shin." + s].constraints["IK"].pole_angle = math.radians(best[1])
    print(kind, "leg pole angle", best[1], "rest error", round(best[0], 4))
    rig_ob.matrix_world = ARM_MW
    # How far each sole reaches ahead of and behind the foot bone's head,
    # from the vertices that follow the foot: footfalls are placed so the
    # toes stop short of the next riser.
    names = {g.index: g.name for g in body.vertex_groups}
    fy = [v.co.y - rest_ball["R"].y for v in mesh.vertices
          if v.groups and names[max(v.groups, key=lambda e: e.weight).group] == "foot.R"]
    toe, heel = -min(fy), max(fy)
    if digi:
        # A digitigrade hock stands out behind the ball of the foot.
        hock_back = eb_hock_back = rig_ob.data.bones["hock.R"].head_local.y - rest_ball["R"].y
        heel = max(heel, hock_back + 0.05)
    # Tail thickness under each tail joint's end, from the vertices it moves.
    tail_r = []
    for n in ("tail.01", "tail.02", "tail.03", "tail.04", "tail.05", "tail.06"):
        if n not in fig.bones:
            break
        end = rig_ob.data.bones[n].tail_local
        zs = [v.co.z for v in mesh.vertices if v.groups and names[max(v.groups, key=lambda e: e.weight).group] == n]
        tail_r.append(max(0.03, min(0.25, end.z - min(zs))) if zs else 0.05)
    tail = [n for n in ("tail.01", "tail.02", "tail.03", "tail.04", "tail.05", "tail.06") if n in fig.bones]
    return {"kind": kind, "fig": fig, "rig": rig_ob, "body": body, "pb": pb, "digi": digi,
            "rest_ball": rest_ball, "pelvis": pelvis_rest, "order": order, "tail": tail,
            "thigh": thigh, "shin": shin_len, "hock": hock_len, "neck_z": neck_z, "head_z": head_z,
            "shoulder_z": shoulder_z, "hip": pelvis_rest.z, "toe": toe, "heel": heel, "tail_r": tail_r,
            "top": max(v.y for p in fig.parts.values() for v in p["v"])}

# -------------------------------------------------------------- posing tools
def smooth(u):
    u = min(max(u, 0.), 1.)
    return u * u * (3 - 2 * u)

def bend(pb, name, x=0., y=0., z=0.):
    """Rotate a bone by degrees about the armature's axes (X side, Y back,
    Z up), applied in its own rest frame."""
    b = pb[name]
    q = Quaternion((1, 0, 0, 0))
    for axis, deg in ((V((1, 0, 0)), x), (V((0, 1, 0)), y), (V((0, 0, 1)), z)):
        if deg:
            q = Quaternion(axis, math.radians(deg)) @ q
    rest = b.bone.matrix_local.to_quaternion()
    b.rotation_mode = "QUATERNION"
    b.rotation_quaternion = rest.inverted() @ q @ rest

def set_arm_space(pb, name, pos, quat=None):
    """Put a root-parented bone's head at armature-space `pos`."""
    b = pb[name]
    rest = b.bone.matrix_local
    b.location = rest.to_3x3().inverted() @ (V(pos) - rest.translation)
    if quat is not None:
        r = rest.to_quaternion()
        b.rotation_mode = "QUATERNION"
        b.rotation_quaternion = r.inverted() @ quat @ r

def clear(pb):
    for b in pb:
        b.location = (0, 0, 0)
        b.rotation_mode = "QUATERNION"
        b.rotation_quaternion = (1, 0, 0, 0)
        b.scale = (1, 1, 1)

def yawq(deg):
    return Quaternion(V((0, 0, 1)), math.radians(deg))

def foot_pos(c, s, x, y, z, yaw, pitch=0.):
    """Armature-space head of foot `s` standing on pool (x, y, z) with the
    body turned `yaw` (0 faces pool +X), tipped `pitch` about its side axis."""
    rb = c["rest_ball"][s]
    off = yawq(yaw) @ V((rb.x, rb.y, 0.))
    return P(x, y) + V((0, 0, rb.z)) + V((off.x, off.y, 0.)) + ARM_INV.to_3x3() @ to_b((0, 0, z))

def pose_frame(c, p):
    """One pose. p: heading, pelvis (pool x, y, z), feet {s: (x, y, yaw,
    pitch, lift_height)}, pitch (trunk lean, + forward), look, tilt, breath,
    arms {s: (swing, elbow, splay)}, tail (lift, sway)."""
    pb = c["pb"]
    clear(pb)
    h = p["heading"]
    for s in "LR":
        x, y, fyaw, fpitch = p["feet"][s]
        q = yawq(fyaw) @ Quaternion(V((1, 0, 0)), math.radians(fpitch))
        set_arm_space(pb, "ik_foot." + s, foot_pos(c, s, x, y, 0., fyaw), q)
    px, py, pz = p["pelvis"]
    set_arm_space(pb, "pelvis", P(px, py, pz))
    pitch = p["pitch"]
    bend(pb, "pelvis", x=0.5 * pitch, y=p["tilt"], z=h)
    bend(pb, "spine", x=0.3 * pitch + 0.8 * p["breath"], z=p.get("twist", 0.) * 0.5)
    bend(pb, "chest", x=0.2 * pitch - 0.8 * p["breath"], y=p.get("roll", 0.) * 0.4,
         z=p.get("twist", 0.) * 0.5)
    # `look` is + up: the head tips back (a + bend about the side axis
    # tips a bone forward).
    bend(pb, "neck", x=-0.35 * pitch - 0.45 * p["look"], y=p.get("roll", 0.) * 0.5)
    bend(pb, "head", x=-0.2 * pitch - 0.55 * p["look"], y=p.get("roll", 0.) * 0.5)
    for s, side in (("R", 1), ("L", -1)):
        swing, elbow, splay = p["arms"][s]
        bend(pb, "upper_arm." + s, x=swing, y=-side * splay)
        bend(pb, "forearm." + s, x=elbow)
    lift, sway = p["tail"]
    for k, n in enumerate(c["tail"]):
        # +X about the side axis lifts a tail that trails behind.
        bend(pb, n, x=lift * (0.55 if k == 0 else 0.25),
             z=sway * (0.5 + 0.35 * k))

def lerp(a, b, u):
    return a + (b - a) * u

def mix(a, b, u):
    """Blend two pose dicts field by field."""
    if isinstance(a, dict):
        return {k: mix(a[k], b[k], u) for k in a}
    if isinstance(a, (tuple, list)):
        return tuple(mix(x, y, u) for x, y in zip(a, b))
    return lerp(a, b, u)

def track(keys, f):
    """Smoothstep between (frame, pose) keys."""
    if f <= keys[0][0]:
        return keys[0][1]
    if f >= keys[-1][0]:
        return keys[-1][1]
    i = max(j for j in range(len(keys)) if keys[j][0] <= f)
    u = smooth((f - keys[i][0]) / (keys[i + 1][0] - keys[i][0]))
    return mix(keys[i][1], keys[i + 1][1], u)

# ------------------------------------------------------------- the stairs
TREAD_CACHE = {}

def tread_y(x, z=0.):
    """Top of the stone under pool (x, z), read from pools.glb itself (0
    off the stonework). The pool's inner lining runs across the entry, so
    the back of the -5.5 tread is under the lining's slope: a table of
    tread tops would put toes into it."""
    key = (round(x, 3), round(z, 3))
    if key not in TREAD_CACHE:
        hit = STONE_TREE.ray_cast(STONE_INV @ to_b((x, 4., z)), V((0, 0, -1)))
        TREAD_CACHE[key] = 0. if hit[0] is None else (STONE_MW @ hit[0]).z
    return TREAD_CACHE[key]

BASE = {"pitch": 0., "look": 0., "tilt": 0., "breath": 0., "twist": 0., "roll": 0.,
        "arms": {s: (0., -10., 4.) for s in "LR"}, "tail": (8., 0.)}

def stand(c, x, heading, y=None, **kw):
    y = tread_y(x) if y is None else y
    p = dict(BASE, heading=heading, pelvis=(x, y + c["hip"] - 0.03, 0.),
             feet={s: (x, y, heading, 0.) for s in "LR"})
    p.update(kw)
    return p

def kneel(c, **kw):
    """Sitting back on the heels on the ledge, facing +X (seiza). Plantigrade
    feet lie tops-down under the seat; digitigrade ones lie along the hock
    with the toes curled up behind."""
    y = LEDGE_TOP
    if c["digi"]:
        feet = {s: (SEAT_X - 0.12, y - 0.01, 0., 135.) for s in "LR"}
        seat = y + c["hock"] * 0.35 + 0.16
    else:
        feet = {s: (SEAT_X, y - 0.005, 0., 168.) for s in "LR"}
        seat = y + 0.19
    lift = c.get("kneel_lift", 0.)
    feet = {s: (x, y + lift, yaw, pitch) for s, (x, y, yaw, pitch) in feet.items()}
    p = dict(BASE, heading=0., pelvis=(SEAT_X + 0.03, seat + lift + c.get("seat_extra", 0.), 0.), feet=feet,
             pitch=-3., look=4., arms={s: (-26., -26., 12.) for s in "LR"}, tail=(30., 0.))
    p.update(kw)
    return p

def gait(c, start, plants, stride=16, settle=3, lean=5.):
    """A stepped walk from pose `start`. plants: [(foot, x, yaw)], feet
    alternating; each swing takes `stride` frames, then `settle` frames
    with both feet down. Returns (frames, f -> pose)."""
    feet0 = {s: start["feet"][s] for s in "LR"}
    events, feet, t = [], dict(feet0), 0
    for s, x, yaw in plants:
        a = feet[s]
        b = (x, tread_y(x), yaw, 0.)
        events.append((s, t, t + stride, a, b))
        feet[s] = b
        t += stride + settle
    n = t
    H = c["hip"]
    leg = c["thigh"] + c["shin"] + c["hock"]
    ankle = c["rest_ball"]["R"].z

    def foot_at(s, f):
        cur = feet0[s]
        for es, t0, t1, a, b in events:
            if es != s:
                continue
            if f >= t1:
                cur = b
                continue
            if f > t0:
                u = (f - t0) / (t1 - t0)
                hu = smooth((u - 0.12) / 0.78)
                rise = b[1] - a[1]
                # Lift first and reach the new height early going up (the
                # toes clear the riser); going down, reach forward first.
                yu = smooth(u * (1.7 + 1.5 * min(rise, 0.5))) if rise > 0 else smooth((u - 0.5) / 0.5)
                y = a[1] + rise * yu + (0.06 + 0.25 * max(rise, 0.)) * math.sin(math.pi * u)
                yaw = a[2] + (b[2] - a[2]) * smooth(u)
                # Clear any tread the foot passes over (step-over-step
                # climbing skips one), toes and heel included.
                x = a[0] + (b[0] - a[0]) * hu
                if 0.03 < u < 0.97:
                    # Toes ahead, heel (and a digitigrade hock) behind.
                    dirn = 1. if math.cos(math.radians(yaw)) > 0 else -1.
                    back = c["heel"] + 0.6 * c["hock"]
                    span = c["toe"] + back + 0.08
                    over = max(tread_y(x + dirn * (-back - 0.04 + span * k / 10)) for k in range(11))
                    y = max(y, over + 0.04 * math.sin(math.pi * u) + 0.03)
                return (x, y, yaw, 0.), u
            break
        return cur, None

    def events_span(s, f):
        for es, t0, t1, a, b in events:
            if es == s and t0 < f < t1:
                return a, b
        return feet0[s], feet0[s]

    def sample(f):
        fs = {s: foot_at(s, f) for s in "LR"}
        pos = {s: fs[s][0] for s in "LR"}
        heading = (pos["L"][2] + pos["R"][2]) / 2
        fwd = math.cos(math.radians(heading))
        mx = (pos["L"][0] + pos["R"][0]) / 2
        # On a big step (up or down) the body leans over the leading foot.
        dy = pos["L"][1] - pos["R"][1]
        lead = pos["L"] if (pos["L"][0] - pos["R"][0]) * fwd > 0 else pos["R"]
        mx += (lead[0] - mx) * (0.6 if H > 0.75 else 0.95) * min(1., abs(dy) / 0.3)
        px = mx + fwd * 0.03
        swinging = [s for s in "LR" if fs[s][1] is not None]
        if swinging:
            sw = swinging[0]
            st = "L" if sw == "R" else "R"
            u = fs[sw][1]
            a, b = events_span(sw, f)
            # The body rides over the support foot and settles between
            # the feet as the swinging one lands (continuous with the
            # double-support frames either side).
            base = lerp((pos[st][1] + a[1]) / 2, (pos[st][1] + b[1]) / 2, smooth((u - 0.2) / 0.8))
            px = mx + fwd * 0.03 + 0.15 * (b[0] - a[0]) * math.sin(math.pi * u)
            bob = 0.012 * math.sin(math.pi * u)
        else:
            base = (pos["L"][1] + pos["R"][1]) / 2
            bob = 0.
        py = base + H - 0.04 + bob
        # A planted foot the hip has moved well past (stepping down, or
        # pushing off up a riser) comes up onto its toes, so the heel and
        # ankle don't fold under the sole; on a digitigrade foot this raises
        # the hock, which lengthens a short leg's reach.
        if True:
            out = {}
            for s in "LR":
                x, y, yw, _ = pos[s]
                d = math.cos(math.radians(yw))
                ahead = (px - x) * d
                low = max(0., y - min(pos["L"][1], pos["R"][1]))
                pitch = 38. * smooth((ahead + 1.2 * low - 0.12) / 0.3)
                if fs[s][1] is not None:
                    # A foot that leaves the tread on its toes flattens
                    # out early in the swing.
                    pitch *= 1 - smooth(fs[s][1] / 0.4)
                # Pivot on the toe tip (the foot is one rigid piece).
                rise = c["toe"] * math.sin(math.radians(pitch))
                back = c["toe"] * (1 - math.cos(math.radians(pitch)))
                out[s] = (x - d * back, y + rise, yw, pitch)
            pos = out
        # Keep the hip within reach of every planted foot, and of a landing
        # one as it comes down: project onto each reach circle in turn
        # (in the walking plane), which finds a point in their overlap.
        reach = 0.96 * (H - ankle)
        q = V((px, py))
        for _ in range(12):
            for s in "LR":
                u = fs[s][1]
                if u is not None and u < 0.7:
                    continue
                r = reach + (0. if u is None else (1 - smooth((u - 0.7) / 0.3)) * 0.4)
                ctr = V((pos[s][0], pos[s][1] + ankle))
                d = q - ctr
                if d.length > r:
                    q = ctr + d.normalized() * r
        px, py = q.x, q.y

        # Arms swing against the legs.
        d = (pos["R"][0] - pos["L"][0]) * fwd
        arms = {"R": (-28. * d, -12. - 6. * abs(d), 4.), "L": (28. * d, -12. - 6. * abs(d), 4.)}
        p = dict(start)
        p.update(heading=heading, pelvis=(px, py, 0.), feet=pos, arms=arms,
                 pitch=lean + 4. * max(0., pos["L"][1] - pos["R"][1]) * 0,
                 look=start["look"], tail=(10., 6. * d * 3))
        return p
    return n, sample

def seq(*parts):
    """Join (frames, f -> pose) parts end to end."""
    total = sum(n for n, _ in parts)
    def at(f):
        for n, fn in parts:
            if f <= n:
                return fn(f)
            f -= n
        return parts[-1][1](parts[-1][0])
    return total, at

def keys(*ks):
    """(frame, pose) keys as a part, frames relative to its start."""
    return ks[-1][0], lambda f: track(list(ks), f)

# ------------------------------------------------------------------- clips
def tread_span(x):
    """Back and front x of the flat tread under pool x."""
    top = tread_y(x)
    lo = hi = x
    while abs(tread_y(lo - 0.01) - top) < 0.03 and lo > x - 1.2:
        lo -= 0.01
    while abs(tread_y(hi + 0.01) - top) < 0.03 and hi < x + 1.2:
        hi += 0.01
    return lo, hi

def plant_x(c, x, heading, near=None):
    """Where the foot bone's head goes on the tread at x: toes 4 cm short
    of the riser ahead and the heel on the tread. `near` True puts the heel
    3 cm from the edge the walker comes from, False the toes 4 cm from the
    edge ahead (short legs use both, see stairs())."""
    lo, hi = tread_span(x)
    toe, heel = c["toe"], c["heel"]
    if heading == 0:
        if near is True:
            x = lo + 0.05 + heel
        elif near is False:
            x = hi - 0.04 - toe
        return max(min(x, hi - 0.04 - toe), lo + 0.02 + heel)
    if near is True:
        x = hi - 0.05 - heel
    elif near is False:
        x = lo + 0.04 + toe
    return min(max(x, lo + 0.04 + toe), hi - 0.02 - heel)

def stairs(c, xs, heading, first="R"):
    """Footfalls up or down a flight: long legs go step-over-step, one tread
    per footfall, then close up on the last; short legs (a 0.5 m fox hip
    against 0.44 m risers) step-to, both feet on every tread."""
    other = {"L": "R", "R": "L"}
    out, s = [], first
    step_to = c["hip"] < 0.75
    for i, x in enumerate(xs):
        if step_to:
            # The leading foot lands near the edge it comes over, the other
            # passes it to the far side and leads the next tread.
            out.append((s, plant_x(c, x, heading, near=True), heading))
            out.append((other[s], plant_x(c, x, heading, near=False if i < len(xs) - 1 else True), heading))
            s = other[s]
        elif i == len(xs) - 1:
            out.append((s, plant_x(c, x, heading), heading))
            out.append((other[s], plant_x(c, x, heading), heading))
        else:
            out.append((s, plant_x(c, x, heading), heading))
            s = other[s]
    return out

def short_legs(c):
    return c["hip"] < 0.75

def own_groups(c):
    """The bone that moves each body vertex most."""
    if "own" not in c:
        names = {g.index: g.name for g in c["body"].vertex_groups}
        c["own"] = [names[max(v.groups, key=lambda e: e.weight).group] if len(v.groups) else ""
                    for v in c["body"].data.vertices]
    return c["own"]

def lift_clear(c, p, groups=("pelvis", "spine", "thigh")):
    """Raise pose p's pelvis until no vertex the `groups` bones carry is in
    the stone: a seat rests on the slab instead of sinking into it or
    hovering over it (start the guess low). The feet are IK targets, so they
    stay where they are."""
    rig = c["rig"]
    if rig.animation_data:
        rig.animation_data.action = None
        for tr in rig.animation_data.nla_tracks:
            tr.mute = True
    own = own_groups(c)
    for _ in range(5):
        pose_frame(c, p)
        bpy.context.view_layer.update()
        ev = c["body"].evaluated_get(bpy.context.evaluated_depsgraph_get())
        worst = max((in_stone(STONE_TREE, STONE_INV, ev.matrix_world @ v.co, STONE_MW)
                     for v, g in zip(ev.data.vertices, own) if g.startswith(groups)), default=0.)
        if worst <= 0.004:
            break
        x, y, z = p["pelvis"]
        p = dict(p, pelvis=(x, y + worst + 0.008, z))
    return p

def aim_arms(c, p, target, pitches=(0.,)):
    """Swing and bend both arms (and, if given, try more trunk pitches) so
    the grip sockets come down nearest pool point `target` (x, y): a hand
    flat on the lip. The rig has no arm IK, so this searches the pose's own
    arm angles; the result is a plain pose like any other key."""
    rig = c["rig"]
    if rig.animation_data:
        rig.animation_data.action = None
        for tr in rig.animation_data.nla_tracks:
            tr.mute = True
    tx, ty = target
    best = None
    for pitch in pitches:
        for swing in range(-110, 61, 5):
            for elbow in (-50., -35., -20., -8., 0.):
                q = dict(p, pitch=pitch, arms={s: (float(swing), elbow, p["arms"][s][2]) for s in "LR"})
                pose_frame(c, q)
                bpy.context.view_layer.update()
                g = rig.matrix_world @ c["pb"]["grip.R"].head
                # Hands rest on the stone: penalise one pushed into it more
                # than one held a little above.
                dy = g.z - ty
                err = math.hypot(g.x - tx, dy if dy > 0 else 2.5 * dy)
                if best is None or err < best[0]:
                    best = (err, q)
    return best[1]

def on_toes(c, foot, pitch):
    """A planted foot (x, y, yaw, 0) raised `pitch` degrees onto its toe
    tip, which stays where it was (as the gait's push-off does)."""
    x, y, yaw, _ = foot
    d = math.cos(math.radians(yaw))
    a = math.radians(pitch)
    return (x - d * c["toe"] * (1 - math.cos(a)), y + c["toe"] * math.sin(a), yaw, pitch)

def lip(c):
    """The 0.44 m drop from the mossy threshold to the first wet tread, read
    from pools.glb: the slab's front edge and top, the tread's top, and a
    foot spot in the middle of that tread clear of the lining wedge (which
    rises to 0.75 m just in front of the riser)."""
    _, edge = tread_span(-6.3)
    lo, hi = tread_span(-5.4)
    land = ((lo + 0.02 + c["heel"]) + (hi - 0.04 - c["toe"])) / 2
    return edge, tread_y(-6.3), tread_y(-5.4), land

def lip_slide(c, top, walk_on):
    """Short legs (hip under 0.75 m) don't step down the 0.44 m riser: from
    standing on the threshold the body crouches, sits on the lip with its
    feet hanging over the wet tread, feels the water with one hand, then
    puts both hands on the lip behind the hips, scoots forward and slides
    off onto the tread. 84 frames, as long as the long legs' pause plus
    their first step down, so the clip keeps its length. `walk_on(stand)`
    is the gait on down from the landing; its first frame ends the slide."""
    edge, high, low, land = lip(c)
    H = c["hip"]
    feet = top["feet"]
    tx = (feet["L"][0] + feet["R"][0]) / 2
    sit_x = edge - 0.14
    hang = {s: (land + 0.02, low + 0.13, 0., 28.) for s in "LR"}
    # Sitting down, the legs slide out straight along the slab and over
    # the edge, then drop to hang: the feet stay well forward of the lining
    # wedge and the knees never fold back under the seat.
    out_x = min(sit_x + 0.8 * (c["thigh"] + c["shin"] + c["hock"]), land + 0.06)
    tuck = {s: (out_x, high + 0.05, 0., -6.) for s in "LR"}
    on_lip = {s: (20., -8., 24.) for s in "LR"}
    crouch = dict(top, pelvis=(tx + 0.06, high + 0.62 * H, 0.), pitch=30., look=-14.,
                  arms={s: (-38., -22., 10.) for s in "LR"})
    seated = lift_clear(c, dict(top, pelvis=(sit_x, high - 0.04, 0.), feet=hang, pitch=2., look=-16.,
                                arms=on_lip, tail=(14., 0.)))
    sy = seated["pelvis"][1]
    seated = aim_arms(c, seated, (sit_x + 0.02, high + 0.04), (2., 8.))
    on_lip = seated["arms"]
    perch = lift_clear(c, dict(seated, pelvis=(sit_x, sy, 0.), feet=tuck, pitch=12., look=-10.))
    feel = dict(seated, look=-26., pitch=seated["pitch"], arms={"R": (-58., -26., 8.), "L": on_lip["L"]})
    push = lift_clear(c, dict(seated, pelvis=(edge + 0.05, sy, 0.), pitch=16., look=-12.,
                              feet={s: (land, low + 0.06, 0., 18.) for s in "LR"}))
    push = aim_arms(c, push, (edge - 0.06, high + 0.04), (12., 18., 24.))
    stood = stand(c, land, 0.)
    walk = walk_on(stood)
    first = walk[1](0)
    landed = dict(first, pelvis=(land + 0.03, low + 0.8 * H, 0.), pitch=18., look=-8.,
                  arms={s: (-18., -20., 10.) for s in "LR"})
    return keys((0, top), (10, crouch), (22, perch), (32, seated), (42, feel), (56, feel),
                (64, push), (76, landed), (84, first)), walk

def lip_climb(c, low_pose, walk_on):
    """Short legs climbing out: standing on the wet tread facing the 0.44 m
    riser, the body leans in and puts both hands on the lip, lifts the
    leading foot straight up clear of the lining wedge and onto the slab,
    pushes on the hands and the leading leg to bring the hips over the
    edge, lifts the trailing foot up beside it and stands. 68 frames; the
    flights either side walk a frame faster per step than the long legs'
    so the clip keeps its length."""
    edge, high, low, _ = lip(c)
    H = c["hip"]
    f0 = low_pose["feet"]
    ax = (f0["L"][0] + f0["R"][0]) / 2
    top_x = edge - 0.14 - c["heel"]
    lead, trail = "R", "L"
    grip = (edge - 0.1, high + 0.04)
    reach = aim_arms(c, dict(low_pose, pelvis=(ax + 0.02, low + H - 0.1, 0.), look=-6.), grip,
                     (30., 38., 46., 54.))
    def feet(l, t):
        return {lead: l, trail: t}
    up_l = (f0[lead][0] - 0.05, high + 0.08, 180., -12.)
    on_l = (top_x, high, 180., 0.)
    lift = aim_arms(c, dict(reach, feet=feet(up_l, f0[trail]), pelvis=(ax - 0.04, low + H - 0.04, 0.)),
                    grip, (30., 38., 46., 54.))
    # The hips come up as the foot lands so the knee is over the slab and
    # the shin doesn't cut the corner of the riser.
    step = aim_arms(c, dict(reach, feet=feet(on_l, f0[trail]), pelvis=(ax - 0.12, low + H + 0.12, 0.)),
                    grip, (30., 38., 46., 54.))
    toes = on_toes(c, f0[trail], 34.)
    push = lift_clear(c, dict(step, feet=feet(on_l, toes), pelvis=(edge - 0.08, high + 0.7 * H, 0.),
                              pitch=30., look=-2.))
    push = aim_arms(c, push, (edge - 0.16, high + 0.04), (24., 32., 40.))
    # The trailing foot comes up under the body, high enough to clear the
    # lining wedge before it moves in over the riser.
    up_t = (f0[trail][0] - 0.08, high + 0.04, 180., -14.)
    over_t = (top_x + 0.06, high + 0.08, 180., 0.)
    raise_t = dict(push, feet=feet(on_l, up_t))
    swing = dict(push, feet=feet(on_l, over_t), pelvis=(top_x + 0.02, high + 0.78 * H, 0.), pitch=22.,
                 arms={s: (-24., -14., 10.) for s in "LR"})
    stood = stand(c, top_x, 180.)
    walk = walk_on(stood)
    first = walk[1](0)
    return keys((0, low_pose), (12, reach), (20, lift), (28, step), (40, push), (48, raise_t),
                (58, swing), (68, first)), walk

def clip_step_in(c):
    s0 = stand(c, START_X, 0., look=-6.)
    walk_up = gait(c, s0, stairs(c, [-8.05, -7.45, -6.9, -6.3], 0.), stride=17, settle=3, lean=8.)
    top = walk_up[1](walk_up[0])
    if short_legs(c):
        slide, walk_down = lip_slide(c, top, lambda st: gait(
            c, st, stairs(c, [-4.95, -4.38, -3.62], 0.), stride=18, settle=4, lean=10.))
        return seq(walk_up, slide, walk_down, settle_in(c, walk_down))
    # On the threshold: look down at the water, reach a hand out over it to
    # feel the heat, then go on down.
    feel = dict(top, look=-22., pitch=14., arms={"R": (-52., -30., 6.), "L": (-6., -12., 6.)})
    pause = keys((0, top), (14, feel), (30, feel), (40, dict(top, look=-10., pitch=6.)))
    down0 = pause[1](pause[0])
    last = walk_up_feet = down0["feet"]
    lead = "L" if walk_up_feet["L"][0] <= walk_up_feet["R"][0] else "R"
    walk_down = gait(c, down0, stairs(c, [-5.55, -4.95, -4.38, -3.62], 0., first=lead),
                     stride=18, settle=4, lean=10.)
    return seq(walk_up, pause, walk_down, settle_in(c, walk_down))

def settle_in(c, walk_down):
    at_ledge = walk_down[1](walk_down[0])
    k = kneel(c)
    # Crouch, put the knees down on the ledge, sit back on the heels.
    crouch = dict(at_ledge, pelvis=(at_ledge["pelvis"][0] + 0.05, at_ledge["pelvis"][1] - 0.22 * c["hip"], 0.),
                  pitch=24., look=-6., arms={s: (-30., -30., 10.) for s in "LR"})
    kd = k["feet"]["L"]
    knees = dict(k, pelvis=(SEAT_X + 0.18, k["pelvis"][1] + 0.18, 0.), pitch=18., look=-4.,
                 feet={s: (SEAT_X - 0.02, LEDGE_TOP + 0.04 + c["toe"] * 0.9 + kd[1] - LEDGE_TOP, 0., (kd[3] * 0.6)) for s in "LR"},
                 arms={s: (-34., -40., 10.) for s in "LR"})
    return keys((0, at_ledge), (14, crouch), (30, knees), (48, dict(k, pitch=4.)), (64, k))

def soak_pose(c, f, n):
    """The looping soak: every motion is a whole number of cycles in n."""
    w = 2 * math.pi * f / n
    k = kneel(c)
    breath = 0.5 + 0.5 * math.sin(w * 3)
    look = 10. + 14. * smooth(0.5 + 0.5 * math.sin(w - 1.2))   # head tips back, eyes up
    roll = 7. * math.sin(w)                                     # and rolls side to side
    trail = math.sin(w * 2)                                     # right hand trails in the water
    # Left hand rests on the thigh; the right drifts out through the water.
    arms = {"R": (-30. + 8. * trail, -22. + 10. * trail, 26. + 8. * trail),
            "L": (-26., -26. + 3. * math.sin(w), 12.)}
    k.update(breath=breath * 1.5, look=look, roll=roll, twist=4. * math.sin(w),
             pitch=-6. - 2. * math.sin(w), arms=arms,
             tail=(46. + 6. * math.sin(w * 2), 14. * math.sin(w)))
    px, py, pz = k["pelvis"]
    k["pelvis"] = (px, py - 0.012 * breath, pz)
    return k

def clip_soak(c):
    n = 240
    return n, lambda f: soak_pose(c, f, n)

def clip_step_out(c):
    k = soak_pose(c, 0, 240)
    up = stand(c, -3.5, 0., pitch=10.)
    up["feet"] = {s: (-3.5, LEDGE_TOP, 0., 0.) for s in "LR"}
    kd = kneel(c)["feet"]["L"]
    knees = dict(kneel(c), pelvis=(SEAT_X + 0.18, kneel(c)["pelvis"][1] + 0.18, 0.), pitch=22., look=-2.,
                 feet={s: (SEAT_X - 0.02, LEDGE_TOP + 0.04 + c["toe"] * 0.9 + kd[1] - LEDGE_TOP, 0., kd[3] * 0.6) for s in "LR"},
                 arms={s: (-30., -40., 10.) for s in "LR"})
    crouch = dict(up, pelvis=(-3.45, up["pelvis"][1] - 0.22 * c["hip"], 0.), pitch=26.,
                  arms={s: (-30., -30., 10.) for s in "LR"})
    rise = keys((0, k), (16, dict(kneel(c), pitch=10.)), (34, knees), (50, crouch), (66, up))
    # Turn round on the ledge in three short steps, then climb out.
    turn = gait(c, up, [("R", -3.55, 90.), ("L", -3.6, 180.), ("R", -3.62, 180.)],
                stride=14, settle=2, lean=4.)
    t_end = turn[1](turn[0])
    if short_legs(c):
        below = gait(c, t_end, stairs(c, [-4.3, -4.9, -5.4], 180., first="L"), stride=15, settle=3, lean=9.)
        up_lip, above = lip_climb(c, below[1](below[0]), lambda st: gait(
            c, st, stairs(c, [-6.88, -7.45, -8.05, -8.85], 180.), stride=15, settle=3, lean=9.))
        end = above[1](above[0])
        rest_ = keys((0, end), (14, dict(end, pitch=0., look=2.)))
        return seq(rise, turn, below, up_lip, above, rest_)
    climb = gait(c, t_end, stairs(c, [-4.3, -4.9, -5.4, -6.2, -6.88, -7.45, -8.05, -8.85], 180., first="L"),
                 stride=17, settle=3, lean=9.)
    end = climb[1](climb[0])
    rest_ = keys((0, end), (14, dict(end, pitch=0., look=2.)))
    return seq(rise, turn, climb, rest_)

CLIPS = (("StepIn", clip_step_in), ("Soak", clip_soak), ("StepOut", clip_step_out))

# -------------------------------------------------------------- tail clear
def pool_point(c, v):
    """Armature-space Blender point -> world Blender point."""
    return c["rig"].matrix_world @ v

def keep_tail_clear(c):
    """A tail must not sink into the treads or the ledge: lift its root
    until every tail joint is above the stone under it."""
    if not c["tail"]:
        return
    pb = c["pb"]
    for _ in range(30):
        bpy.context.view_layer.update()
        worst = 0.
        for k, n in enumerate(c["tail"]):
            # The brush is thick: keep its underside and flanks, not just
            # its bones, clear (it is thicker away from the root).
            r = c["tail_r"][k]
            for v in (pb[n].tail, (pb[n].head + pb[n].tail) / 2):
                w = pool_point(c, v)
                for off in (V((0, 0, -r)), V((r, 0, -0.5 * r)), V((-r, 0, -0.5 * r)),
                            V((0, r, -0.5 * r)), V((0, -r, -0.5 * r))):
                    worst = max(worst, in_stone(STONE_TREE, STONE_INV, w + off, STONE_MW))
        if worst <= 0. and short_legs(c):
            # The joint probes miss a brush draped over the threshold's
            # front edge (the joints hang out over the riser while the fur
            # lies on the corner): check the tail's own vertices too.
            ev = c["body"].evaluated_get(bpy.context.evaluated_depsgraph_get())
            own = own_groups(c)
            worst = max((in_stone(STONE_TREE, STONE_INV, ev.matrix_world @ v.co, STONE_MW)
                         for v, g in zip(ev.data.vertices, own) if g.startswith("tail")), default=0.)
            worst = worst if worst > 0.01 else 0.
        if worst <= 0.:
            return
        b = pb[c["tail"][0]]
        b.rotation_quaternion = Quaternion(b.bone.matrix_local.to_quaternion().inverted() @ V((1, 0, 0)),
                                           math.radians(4)) @ b.rotation_quaternion

def keep_hips_clear(c, poses, name, groups=("pelvis", "spine", "thigh")):
    """Short legs fold hard on 0.24 to 0.44 m risers, so a thigh or seat
    can dip into a tread edge between keys. Measure every frame, raise the
    pelvis by what went in (the IK feet stay put, so the legs straighten
    and the knee draws back from the riser), spread each lift over the
    frames around it so nothing pops, and measure again."""
    own = own_groups(c)
    n = len(poses)
    lift = [0.] * n
    for _ in range(3):
        need = [0.] * n
        for f in range(n):
            x, y, z = poses[f]["pelvis"]
            pose_frame(c, dict(poses[f], pelvis=(x, y + lift[f], z)))
            bpy.context.view_layer.update()
            ev = c["body"].evaluated_get(bpy.context.evaluated_depsgraph_get())
            need[f] = max((in_stone(STONE_TREE, STONE_INV, ev.matrix_world @ v.co, STONE_MW)
                           for v, g in zip(ev.data.vertices, own) if g.startswith(groups)), default=0.)
        if max(need) <= 0.008:
            break
        add = [d + 0.01 if d > 0.008 else 0. for d in need]
        # Hold each lift over the 5 frames either side, then ease it in and out.
        held = [max(add[max(0, f - 5):f + 6]) for f in range(n)]
        eased = [sum(held[max(0, f - 5):f + 6]) / len(held[max(0, f - 5):f + 6]) for f in range(n)]
        lift = [l + max(a, e) if a else l + e for l, a, e in zip(lift, add, eased)]
    print(c["kind"], name, "hip lift max %.3f at frame %d" % (max(lift), lift.index(max(lift))))
    out = []
    for p, l in zip(poses, lift):
        x, y, z = p["pelvis"]
        out.append(dict(p, pelvis=(x, y + l, z)))
    return out

# ---------------------------------------------------------------------- bake
def bake(c, name, fn):
    """Pose every frame with no animation live on the rig (so nothing the
    depsgraph evaluates can overwrite the pose being measured), then write
    the keys straight into the clip's F-curves."""
    n, at = fn(c)
    rig_ob, pb = c["rig"], c["pb"]
    rig_ob.animation_data_create()
    rig_ob.animation_data.action = None
    for tr in rig_ob.animation_data.nla_tracks:
        tr.mute = True
    poses = [at(f) for f in range(n + 1)]
    if short_legs(c) and name != "Soak":
        poses = keep_hips_clear(c, poses, name)
    frames = []
    for f in range(n + 1):
        pose_frame(c, poses[f])
        keep_tail_clear(c)
        frames.append({b.name: (tuple(b.location), tuple(b.rotation_quaternion)) for b in pb})
    act = bpy.data.actions.new(c["kind"] + "-" + name)
    act.use_fake_user = True
    rig_ob.animation_data.action = act
    for b in pb:
        for path, k, size in (("location", 0, 3), ("rotation_quaternion", 1, 4)):
            dp = 'pose.bones["%s"].%s' % (b.name, path)
            for i in range(size):
                fc = act.fcurve_ensure_for_datablock(rig_ob, dp, index=i, group_name=b.name)
                fc.keyframe_points.add(n + 1)
                co = []
                for f in range(n + 1):
                    co += [f, frames[f][b.name][k][i]]
                fc.keyframe_points.foreach_set("co", co)
                for kp in fc.keyframe_points:
                    kp.interpolation = "LINEAR"
                fc.update()
    act.frame_range = (0, n)
    rig_ob.animation_data.action = None
    tr = rig_ob.animation_data.nla_tracks.new()
    tr.name = name
    strip = tr.strips.new(name, 0, act)
    strip.name = name
    return act, n

def calibrate_kneel(c):
    """Raise the kneel until no foot or shin vertex is in the ledge (a
    digitigrade kneel rests on curled toes, so it sits higher)."""
    pose_frame(c, kneel(c))
    bpy.context.view_layer.update()
    deps = bpy.context.evaluated_depsgraph_get()
    ev = c["body"].evaluated_get(deps)
    names = {g.index: g.name for g in c["body"].vertex_groups}
    worst = 0.
    for v, src in zip(ev.data.vertices, c["body"].data.vertices):
        if not src.groups:
            continue
        g = names[max(src.groups, key=lambda e: e.weight).group]
        if g.startswith(("foot", "shin", "hock", "thigh")):
            p = ev.matrix_world @ v.co
            worst = max(worst, in_stone(STONE_TREE, STONE_INV, p, STONE_MW))
    c["kneel_lift"] = worst + 0.005 if worst > 0.005 else 0.

crew = {}
for kind in KINDS:
    crew[kind] = build(kind)
    calibrate_kneel(crew[kind])
for kind, c in crew.items():
    c["actions"] = []
    for name, fn in CLIPS:
        act, n = bake(c, name, fn)
        c["actions"].append((name, act, n))
        print(kind, name, n, "frames")

# ------------------------------------------------------------------- report
def sample(c, act, frame):
    for tr in c["rig"].animation_data.nla_tracks:
        tr.mute = True
    c["rig"].animation_data.action = act
    if getattr(act, "slots", None):
        c["rig"].animation_data.action_slot = act.slots[0]
    # Step off and back so the same frame number in another clip re-evaluates.
    sc.frame_set(frame + 1)
    sc.frame_set(frame)
    bpy.context.view_layer.update()

def mesh_points(ob):
    deps = bpy.context.evaluated_depsgraph_get()
    ev = ob.evaluated_get(deps)
    return [ev.matrix_world @ v.co for v in ev.data.vertices]

report = {}
for kind, c in crew.items():
    pb = c["pb"]
    r = report[kind] = {}
    for name, act, n in c["actions"]:
        deepest, foot_gap = (0., 0, "", None), 0.
        names = {g.index: g.name for g in c["body"].vertex_groups}
        own = [names[max(v.groups, key=lambda e: e.weight).group] if len(v.groups) else "?"
               for v in c["body"].data.vertices]
        neck, eyes = [], []
        for f in range(0, n + 1, 2):
            sample(c, act, f)
            pts = mesh_points(c["body"])
            for i, p in enumerate(pts[::2]):
                d = in_stone(STONE_TREE, STONE_INV, p, STONE_MW)
                if d > deepest[0]:
                    deepest = (d, f, own[i * 2], [round(p.x, 2), round(p.z, 2), round(-p.y, 2)])
            for s in "LR":
                foot_gap = max(foot_gap, (pb["foot." + s].head - pb["ik_foot." + s].head).length)
            if name == "Soak":
                mw = c["rig"].matrix_world
                neck.append((mw @ pb["neck"].head).z)
                eyes.append((mw @ pb["head"].tail).z)
        r[name] = {"frames": n, "deepest_into_stone_m": [round(deepest[0], 3), *deepest[1:]],
                   "foot_gap_m": round(foot_gap, 3)}
        if neck:
            r[name]["neck_base_y"] = [round(min(neck), 3), round(max(neck), 3)]
            r[name]["head_tip_y"] = [round(min(eyes), 3), round(max(eyes), 3)]
    r["standing_height_m"] = round(c["top"], 3)
print("CHECKS", json.dumps(report))

# --------------------------------------------------------------- provenance
for kind, c in crew.items():
    ob = c["rig"]
    ob["provenance"] = ("Original Isle of Tango geometry: the %s() body from scripts/blender-cast.py, "
                        "skinned on the scripts/blender-skiff-crew.py bone contract, fitted to "
                        "models/tango/hot_springs/pools.glb and animated by scripts/blender-soak-clips.py. "
                        "No imported third-party, generated, scanned or textured parts." % kind)
    ob["pool_frame"] = json.dumps({
        "note": "Put this node where hot_springs/pools.glb goes (pool() minus 0.7 m, unrotated). "
                "Metres, +Y up; the node turns the body's +Z front to pool +X; the walk is root motion "
                "along the entry lane z = 0. Water y = 0.7, seat ledge top y = -0.2.",
        "start": [START_X, round(tread_y(START_X), 3), 0.0], "seat_heels": [SEAT_X, LEDGE_TOP, 0.0],
        "end": [START_X, round(tread_y(START_X), 3), 0.0]})
    n_in = next(n for nm, _, n in c["actions"] if nm == "StepIn")
    n_out = next(n for nm, _, n in c["actions"] if nm == "StepOut")
    ob["slot_shift"] = json.dumps({
        "note": "Frames where the body is in the water past the last step: the preview may add the "
                "seat slot's z offset (0.85 m apart) smoothly over this window, and remove it over "
                "StepOut's window.",
        "StepIn": [n_in - 100, n_in - 20], "StepOut": [10, 66]})
    ob["scale"] = "1 unit = 1 m at the preview's base cast scale; standing height %.2f m" % c["top"]
    ob["clips"] = json.dumps({name: {"frames": n, "fps": FPS, "loop": name == "Soak"}
                              for name, _, n in c["actions"]})
    c["body"]["paint"] = json.dumps(c["order"])

# ------------------------------------------------------------------ export
for c in crew.values():
    c["rig"].animation_data.action = None
    for tr in c["rig"].animation_data.nla_tracks:
        tr.mute = False
if GLB:
    bpy.ops.object.select_all(action="DESELECT")
    for c in crew.values():
        c["rig"].select_set(True)
        c["body"].select_set(True)
    bpy.ops.export_scene.gltf(
        filepath=GLB, export_format="GLB", use_selection=True, use_active_scene=True,
        export_yup=True, export_apply=False, export_skins=True, export_def_bones=True,
        export_animations=True, export_animation_mode="NLA_TRACKS", export_force_sampling=True,
        export_frame_range=False, export_extras=True,
        export_cameras=False, export_lights=False, export_texcoords=False,
        export_vertex_color="NONE", export_morph=False)
    print("WROTE", GLB)

# ----------------------------------------------------------------- renders
if RENDERS:
    os.makedirs(RENDERS, exist_ok=True)
    def solo(kind):
        for k, c in crew.items():
            c["body"].hide_render = k != kind
            c["rig"].hide_render = k != kind
    def still(kind, name, f):
        c = crew[kind]
        act = next(a for nm, a, _ in c["actions"] if nm == name)
        sample(c, act, f)
    def shot(path, d, centre, scale, size=(560, 560), cut=None):
        cam = cast["camera"]("cam", d, centre, scale)
        if cut is not None:
            # A cutaway: drop everything nearer the camera than `cut` metres
            # in front of the body, so the rim stones don't hide it.
            cam.data.clip_start = 30 - cut
        cast["shot"](path, cam, False, size)
        bpy.data.objects.remove(cam)
    # Game-axis camera directions, as blender-cast.py's camera() takes them.
    SIDE = (0.05, 0.25, 1.0)      # from +Z, looking across the entry lane
    QUART = (0.75, 0.55, 0.85)
    water = next(o for o in POOL_OBJS if "water" in o.name)
    water.hide_render = not opt("--water")
    if DEBUG:
        for item in DEBUG.split(","):
            kind, name, f, *v = item.split(":")
            solo(kind)
            still(kind, name, int(f))
            c = crew[kind]
            hip = c["rig"].matrix_world @ c["pb"]["pelvis"].head
            centre = (hip.x, hip.z, -hip.y)
            d = {"side": SIDE, "flat": (0, 0, 1), "q": QUART, "front": (1, 0.2, 0.05), "back": (-1, 0.3, 0.1)}[v[0] if v else "side"]
            shot(f"{RENDERS}/dbg-{kind}-{name}-{f}-{v[0] if v else 'side'}.png", d, centre, 2.6, (480, 480),
                 cut=float(v[1]) if len(v) > 1 else 0.9)
    else:
        # A see-through surface so the kneeling bodies and the waterline read.
        wm = water.data.materials[0]
        bsdf = next(nd for nd in wm.node_tree.nodes if nd.type == "BSDF_PRINCIPLED")
        bsdf.inputs["Alpha"].default_value = 0.45
        water.hide_render = False
        rows = []
        for kind in crew:
            solo(kind)
            row = []
            c = crew[kind]
            n_in = next(n for nm, _, n in c["actions"] if nm == "StepIn")
            n_out = next(n for nm, _, n in c["actions"] if nm == "StepOut")
            for name, f in (("StepIn", int(n_in * 0.25)), ("StepIn", int(n_in * 0.42)),
                            ("StepIn", int(n_in * 0.75)), ("StepIn", n_in - 30), ("Soak", 60),
                            ("Soak", 180), ("StepOut", int(n_out * 0.3)), ("StepOut", int(n_out * 0.55))):
                still(kind, name, f)
                hip = c["rig"].matrix_world @ c["pb"]["pelvis"].head
                path = f"{RENDERS}/{kind}-{name}-{f:03d}.png"
                shot(path, SIDE, (hip.x, max(hip.z, 0.3), -hip.y), 3.2, cut=0.9)
                row.append(path)
            rows.append(row)
        cast["sheet"](f"{RENDERS}/sheet.png", rows)
        # Hero: an afternoon at the pool. Each body plays its own clip
        # frame (its NLA strip slid so scene frame F lands there) and the
        # soakers sit at the preview's four seat slots on the ledge.
        F = 1000
        cast_plan = [("human", "StepIn", 0.42, 0.0), ("otter", "StepIn", 0.85, 0.0),
                     ("wolf", "Soak", 30, -1.275), ("fox", "Soak", 100, -0.425),
                     ("lynx", "Soak", 170, 0.425), ("bear", "Soak", 220, 1.275),
                     ("seal", "StepOut", 0.86, 0.0)]
        for kind, c in crew.items():
            c["rig"].hide_render = c["body"].hide_render = True
        for kind, name, at, z in cast_plan:
            if kind not in crew:
                continue
            c = crew[kind]
            n = next(n for nm, _, n in c["actions"] if nm == name)
            f = int(n * at) if isinstance(at, float) else at
            c["rig"].animation_data.action = None
            for tr in c["rig"].animation_data.nla_tracks:
                tr.mute = tr.name != name
                if tr.name == name:
                    st = tr.strips[0]
                    st.frame_start_ui = F - f
            c["rig"].matrix_world = Matrix.Translation(to_b((0, 0, z))) @ ARM_MW
            c["rig"].hide_render = c["body"].hide_render = False
        sc.frame_set(F)
        cam = cast["camera"]("cam", (0.55, 0.62, 0.95), (-5.0, 0.55, 0.0), 7.5)
        cast["shot"](f"{RENDERS}/hero.png", cam, False, (1400, 900))
        bpy.data.objects.remove(cam)
        cam = cast["camera"]("cam", (0.95, 0.35, 0.25), (-3.6, 0.45, 0.0), 4.2)
        cast["shot"](f"{RENDERS}/soakers.png", cam, False, (1200, 800))
        bpy.data.objects.remove(cam)
        for kind, c in crew.items():
            c["rig"].matrix_world = ARM_MW
            for tr in c["rig"].animation_data.nla_tracks:
                tr.mute = False
                tr.strips[0].frame_start_ui = 0
if BLEND:
    bpy.ops.wm.save_as_mainfile(filepath=BLEND)
