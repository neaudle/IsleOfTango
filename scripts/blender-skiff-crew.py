"""Build the Kittiwake boat-shed crew action rig: kittiwake-skiff-work.glb.

    blender -b --factory-startup --python scripts/blender-skiff-crew.py -- \
        --glb crates/sim_preview/assets/models/tango/cast/kittiwake-skiff-work.glb \
        [--renders DIR] [--blend FILE]
    blender -b --factory-startup --python scripts/blender-skiff-crew.py -- \
        --check crates/sim_preview/assets/models/tango/cast/kittiwake-skiff-work.glb

--check builds nothing: it imports the exported file into an empty scene,
puts skiff.glb under each crew as its `station_in_skiff` extra says, plays
every clip and prints how far each grip socket is from the prop it holds,
how deep any vertex goes into the hull and how low any vertex goes.

Run it only in a background Blender: like blender-cast.py it builds into the
file it runs in.

What it makes. Three skinned crew figures on one shared bone contract, each
with its own copy of the shed's groundfish net and catch basket, and three
clips that every figure plays:

- NetLoad: lift the net off the landing, carry it, swing it over the
  gunwale and let it drop onto the bottom boards between the thwarts.
- NetHaul: lean over the gunwale, take the net by its near edge, drag it up
  the inside of the hull in two pulls, heave it over the rail and set it
  down on the landing.
- CatchBasketLift: lean in, take both rope handles of the catch basket,
  lift it clear of the rail, step back with it at the belly and set it down
  on the landing.

Nothing is remodelled. The bodies are the shipped `human()`, `lynx()` and
`fox()` builders from scripts/blender-cast.py (the human, engineered-lynx
and engineered-fox residents: Dag Fell, Pell Fell and Hollis Bree work the
Kittiwake boat shed). The net and basket are the meshes of
models/tango/tools/groundfish_net.glb and fish_basket.glb, and the hull the
crew is fitted against is models/tango/skiff.glb, read from the files the
game loads. The skiff is used only for fitting, checks and renders; it is
not exported, because the game already draws it.

Space. Each crew armature (`crew-human`, `crew-lynx`, `crew-fox`) is a
top-level node at the glTF origin: metres, +Y up, facing +Z, feet on y = 0.
The origin is the crew's work station on the landing astern of the
skiff, facing the bow over the transom: skiff-local (0, 0, STATIONS[kind])
with no turn (crew +Z is the skiff's bow, +Z). The stern sheets are the
only stretch of bottom boards the shipped thwarts and oars leave clear, so
the net and basket lie there. Each armature's `station_in_skiff` extra
records its exact offset (the fox stands 0.12 m further aft for its lean).
The transom and board heights below are measured from the skiff mesh.

Props are bones (`prop.net`, `prop.basket`) with their meshes as children,
so one clip moves body and props together and each figure's props are its
own. IK (feet planted, hands on the net or the basket handles) runs on
helper bones while the clips are sampled; only deform bones, the grip
sockets and the prop bones are exported.
"""
import bpy, math, sys, json, os
from mathutils import Vector, Matrix, Quaternion, Euler
from mathutils.bvhtree import BVHTree

argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
def opt(name, default=None):
    return argv[argv.index(name) + 1] if name in argv else default
GLB, RENDERS, BLEND = opt("--glb"), opt("--renders"), opt("--blend")
DEBUG = opt("--debug")  # kind:Clip:frame[:view],... renders single frames to --renders

if not bpy.app.background:
    raise RuntimeError("run with blender -b --factory-startup: this script builds into the open file")

CHECK = opt("--check")
HOLDS = {"NetLoad": ("net", 32, 84), "NetHaul": ("net", 18, 108), "CatchBasketLift": ("basket", 20, 94)}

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
KINDS = ("human", "lynx", "fox")
# The crew's station in skiff-local game coordinates (x, z) and its facing.
# The station is astern, facing the bow over the transom: the stern sheets
# aft of the oars' ends (gz -2.42 to -1.6) are the only part of the bottom
# boards that the shipped oars and thwarts leave clear and within reach.
STATION_X, STATION_Z, STATION_YAW = 0.0, -2.80, 0.0
# The transom cap seen from the station: outer face, inner edge and top
# (crew-local z, y). Measured from skiff.glb below.
RAIL_OUT = RAIL_IN = RAIL_TOP = None

for ob in list(bpy.data.objects):
    bpy.data.objects.remove(ob)
sc = bpy.context.scene
sc.render.fps = FPS


def check(path):
    """Re-import the exported GLB and measure the fit from the file alone."""
    bpy.ops.import_scene.gltf(filepath=path)
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=os.path.join(MODELS, "skiff.glb"))
    skiff_src = next(o for o in bpy.data.objects if o not in before and o.type == "MESH")
    deps = bpy.context.evaluated_depsgraph_get()
    hull = BVHTree.FromObject(skiff_src, deps)
    out = {}
    rigs = [o for o in bpy.data.objects if o.type == "ARMATURE" and o.name.startswith("crew-")]
    for rig in sorted(rigs, key=lambda o: o.name):
        st = json.loads(rig["station_in_skiff"])
        tx, _, tz = st["translation"]
        a = math.radians(st["yaw_deg"])
        # The skiff's frame seen from the crew (as skiff_to_crew below).
        dx, dz = -tx, -tz
        origin = V((dx * math.cos(a) - dz * math.sin(a), -(dx * math.sin(a) + dz * math.cos(a)), 0))
        to_skiff = (Matrix.Translation(origin) @ Matrix.Rotation(-a, 4, "Z")).inverted()
        body = next(o for o in bpy.data.objects if o.type == "MESH" and o.parent == rig
                    and any(m.type == "ARMATURE" for m in o.modifiers))
        props = {k: next(o for o in bpy.data.objects if o.type == "MESH" and o.parent == rig
                         and o.parent_bone == "prop." + k) for k in ("net", "basket")}
        # Blender 5 imports one action per glTF animation with a slot per
        # animated node; older importers made one action per node instead.
        tracks = {}
        for act in bpy.data.actions:
            for clip in HOLDS:
                slots = [s for s in getattr(act, "slots", []) if s.identifier == "OB" + rig.name]
                if act.name == clip and slots:
                    tracks[clip] = (act, slots[0])
                elif act.name.startswith(clip + "_") and rig.name in act.name:
                    tracks[clip] = (act, None)
        for tr in rig.animation_data.nla_tracks:
            tr.mute = True
        res = {}
        for clip, (key, f0, f1) in HOLDS.items():
            act, slot = tracks.get(clip, (None, None))
            if act is None:
                res[clip] = "missing"
                continue
            rig.animation_data.action = act
            if slot is not None:
                rig.animation_data.action_slot = slot
            n = int(round(act.frame_range[1]))
            grip_gap, deepest, low, moved = 0., 0., 9., 0.
            start = None
            for f in range(0, n + 1, 2):
                sc.frame_set(f)
                deps = bpy.context.evaluated_depsgraph_get()
                ev = body.evaluated_get(deps)
                pts = [ev.matrix_world @ v.co for v in ev.data.vertices]
                low = min(low, min(p.z for p in pts))
                for p in pts:
                    q = to_skiff @ p
                    n_hits, o = 0, q.copy()
                    for _ in range(12):
                        loc = hull.ray_cast(o, V((0, 0, 1)))[0]
                        if loc is None:
                            break
                        n_hits += 1
                        o = loc + V((0, 0, 1e-4))
                    if n_hits % 2:
                        loc = hull.find_nearest(q)[0]
                        deepest = max(deepest, (loc - q).length)
                pe = props[key].evaluated_get(deps)
                if start is None:
                    start = pe.matrix_world.translation.copy()
                moved = max(moved, (pe.matrix_world.translation - start).length)
                if f0 + 2 <= f <= f1 - 2:
                    tree = BVHTree.FromObject(pe, deps)
                    inv = pe.matrix_world.inverted()
                    for s_ in "LR":
                        g = rig.matrix_world @ rig.pose.bones["grip." + s_].head
                        loc = tree.find_nearest(inv @ g)[0]
                        grip_gap = max(grip_gap, (pe.matrix_world @ loc - g).length)
            res[clip] = {"frames": n, "holds": key, "grip_to_prop_surface_max_m": round(grip_gap, 3),
                         "deepest_into_hull_m": round(deepest, 3), "lowest_vertex_m": round(low, 3),
                         "prop_travel_m": round(moved, 2)}
        out[rig.name] = res
    print("FILECHECK", json.dumps(out))

if CHECK:
    check(CHECK)
    raise SystemExit(0)


def skiff_to_crew(x, y, z):
    """Skiff-local game point to crew-local game point."""
    a = math.radians(STATION_YAW)
    dx, dz = x - STATION_X, z - STATION_Z
    # Crew +Z is skiff (sin a, cos a); crew +X is skiff (cos a, -sin a).
    return V((dx * math.cos(a) - dz * math.sin(a), y, dx * math.sin(a) + dz * math.cos(a)))

# ---------------------------------------------------------------- props
def load(path):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=os.path.join(MODELS, path))
    new = [o for o in bpy.data.objects if o not in before]
    meshes = [o for o in new if o.type == "MESH"]
    me = meshes[0].data
    for o in new:
        bpy.data.objects.remove(o)
    return me

NET_ME = load("tools/groundfish_net.glb")
BASKET_ME = load("tools/fish_basket.glb")
SKIFF_ME = load("skiff.glb")
# Both tool files carry their own copies of the shared tango_* paints (same
# colours); point the props at one material per name so the export keeps
# the original names.
for me in (NET_ME, BASKET_ME):
    for i, m in enumerate(me.materials):
        base = bpy.data.materials.get(m.name.split(".")[0])
        if base is not None and base is not m:
            me.materials[i] = base
# Centre each prop mesh on its bounding box so prop bones turn about the
# middle of the bundle, not the floor under it.
PROP_HALF = {}
for key, me in (("net", NET_ME), ("basket", BASKET_ME)):
    lo = V([min(v.co[k] for v in me.vertices) for k in range(3)])
    hi = V([max(v.co[k] for v in me.vertices) for k in range(3)])
    c = (lo + hi) / 2
    me.transform(Matrix.Translation(-c))
    PROP_HALF[key] = (hi - lo) / 2
NET_H, BASKET_H = PROP_HALF["net"].z, PROP_HALF["basket"].z
# Grab points in prop-local Blender coordinates (about the centre).
GRAB = {
    # The two ends of the folded bundle, for lifting it off the landing.
    "net_ends": (V((-0.40, 0.0, 0.02)), V((0.40, 0.0, 0.02))),
    # The near edge (+Y faces the crew once the net lies in the hull).
    "net_edge": (V((-0.30, 0.31, 0.06)), V((0.30, 0.31, 0.06))),
    # The two rope handles at the basket's short ends.
    "basket": (V((-0.30, 0.0, 0.13)), V((0.30, 0.0, 0.13))),
}
# The net is a rounded heap whose edge falls away under the nominal grab
# points (9-12 cm of air there), so snap every grab point onto the prop's
# own surface: the hands then close on mesh, not beside it.
for _key, _me, _names in (("net", NET_ME, ("net_ends", "net_edge")), ("basket", BASKET_ME, ("basket",))):
    _tree = BVHTree.FromPolygons([v.co.copy() for v in _me.vertices], [list(p.vertices) for p in _me.polygons])
    for _n in _names:
        GRAB[_n] = tuple(_tree.find_nearest(g)[0] for g in GRAB[_n])

# On the landing the net lies behind the crew's .L hip and the basket
# behind the .R hip, clear of the hull's flare, so neither is in the way of
# the next lift.
NET_LANDING = V((-0.74, NET_H, -0.10))
BASKET_LANDING = V((0.74, BASKET_H, -0.10))
# Prop poses (centre, yaw, pitch, roll in degrees). On the landing the net's
# float edge faces the crew; in the hull it lies fore-and-aft with that edge
# toward the gunwale. The basket's rope handles run fore-and-aft in the
# hull and across the crew's side on the landing.
NET_LAND = (NET_LANDING, -98., 0., 0.)
BASKET_LAND = (BASKET_LANDING, 90., 0., 0.)

# --------------------------------------------------------------- skiff (fit only)
skiff = bpy.data.objects.new("fit-skiff", SKIFF_ME)
sc.collection.objects.link(skiff)
# Place the skiff in crew space (game yaw a is a Blender turn of -a about Z).
skiff.matrix_world = Matrix.Translation(to_b(skiff_to_crew(0, 0, 0))) @ Matrix.Rotation(math.radians(-STATION_YAW), 4, "Z")
bpy.context.view_layer.update()
# The tree is in the skiff's own (Blender) frame: query it in skiff space.
SKIFF_BVH = BVHTree.FromObject(skiff, bpy.context.evaluated_depsgraph_get())

def skiff_top(x, z):
    """Height of the first surface met from above at skiff-local game (x, z)."""
    loc = SKIFF_BVH.ray_cast(V((x, -z, 3.)), V((0, 0, -1)))[0]
    return loc.z if loc else 0.

def transom():
    """Outer face, inner edge and top of the transom cap behind the station."""
    out = SKIFF_BVH.ray_cast(V((0., 4., 0.62)), V((0, -1, 0)))[0]
    z_out = -out.y
    top = skiff_top(0., z_out + 0.01)
    z_in = z_out
    while skiff_top(0., z_in + 0.01) > top - 0.05:
        z_in += 0.01
    return z_out, z_in, top

def rest_on_boards(key, x, z):
    """Lay a prop (long axis across the boat) on the bottom boards centred
    at skiff (x, z): sit it on the highest board under its corners and tip
    it to the boards' fore-and-aft slope."""
    hx, hz = PROP_HALF[key].x, PROP_HALF[key].y
    aft = max(skiff_top(x + sx * hx, z - hz) for sx in (-1, 1))
    fore = max(skiff_top(x + sx * hx, z + hz) for sx in (-1, 1))
    pitch = math.degrees(math.atan2(aft - fore, 2 * hz))
    lift = abs(math.sin(math.radians(pitch))) * hz
    y = max(aft, fore) - lift + PROP_HALF[key].z + 0.006
    return skiff_to_crew(x, y, z), pitch

# How far behind the transom each body stands. The fox leans its trunk
# forward against its brush, so it stands further back to keep its chest
# clear of the transom cap.
STATIONS = {"human": -2.80, "lynx": -2.82, "fox": -2.92}
# How far out to the side of the elbow its IK pole sits: larger flares the
# elbows wider round a load. scripts/blender-crosswind-handoff.py narrows it
# to clear a ladder rail beside its station.
ELBOW_OUT = 0.35

def set_station(kind):
    """Point the station-dependent globals (skiff placement, transom and
    the props' spots in the stern sheets) at one crew's station."""
    global STATION_Z, SKIFF_INV, RAIL_OUT, RAIL_IN, RAIL_TOP
    global NET_HULL, NET_PITCH, BASKET_HULL, BASKET_PITCH, NET_IN_HULL, BASKET_IN_HULL
    STATION_Z = STATIONS[kind]
    skiff.matrix_world = (Matrix.Translation(to_b(skiff_to_crew(0, 0, 0)))
                          @ Matrix.Rotation(math.radians(-STATION_YAW), 4, "Z"))
    bpy.context.view_layer.update()
    SKIFF_INV = skiff.matrix_world.inverted()
    z_out, z_in, RAIL_TOP = transom()
    RAIL_OUT = skiff_to_crew(0, 0, z_out).z
    RAIL_IN = skiff_to_crew(0, 0, z_in).z
    # The net and basket lie in the stern sheets, across the boat, near
    # edge and rope handles within reach over the transom.
    NET_HULL, NET_PITCH = rest_on_boards("net", 0.0, -2.02)
    BASKET_HULL, BASKET_PITCH = rest_on_boards("basket", 0.0, -2.05)
    NET_IN_HULL = (NET_HULL, 0., NET_PITCH, 0.)
    BASKET_IN_HULL = (BASKET_HULL, 0., BASKET_PITCH, 0.)

def penetration(p):
    """How far a point inside the hull is from the nearest hull surface."""
    loc = SKIFF_BVH.find_nearest(SKIFF_INV @ V(p))[0]
    return (loc - SKIFF_INV @ V(p)).length if loc else 0.

def inside_hull(p):
    """Is a crew-space (Blender) point inside the hull's planking, gunwale,
    thwarts or oars? Count crossings on a ray straight up in skiff space:
    each part is closed, so an odd count is inside. The open interior, the
    air under the thwarts and oars and the air under the flared sides all
    come out even."""
    q = SKIFF_INV @ V(p)
    if not (-2.62 < q.y < 2.62 and q.z < 0.96 and abs(q.x) < 1.36):
        return False
    n, o = 0, q
    for _ in range(12):
        loc = SKIFF_BVH.ray_cast(o, V((0, 0, 1)))[0]
        if loc is None:
            break
        n += 1
        o = loc + V((0, 0, 1e-4))
    return n % 2 == 1

# ---------------------------------------------------------------- crew
def build(kind):
    fig = cast[kind]()
    coll, objs = cast["realise"](fig)
    rig_ob = cast["rig"](fig, objs)
    name = "crew-" + kind
    rig_ob.name = rig_ob.data.name = name
    # One mesh, materials named "<kind>/slot:body" (the cast convention;
    # the preview strips the prefix) or the shared "hex:" colours.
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
    body.name = body.data.name = kind + "-body"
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
            # Take the exact "<kind>/slot:x" name; the per-part copies
            # realise() made hold it or its numbered variants.
            target = kind + "/" + key
            holder = bpy.data.materials.get(target)
            if holder is not None and holder is not m:
                holder.name = target + "-part"
            m.name = target
        mesh.materials.append(m)
    mesh.polygons.foreach_set("material_index", [order.index(old[i]) for i in idx])
    body["paint"] = json.dumps(order)
    # Soft joints, at most four weights per vertex (as blender-dragon-rigged.py).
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
    for ob in list(coll.objects):
        if ob not in (rig_ob, body):
            coll.objects.unlink(ob)

    # ------------------------------------------------ helper bones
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
        pole.parent = eb["root"]
        h = eb.new("ik_hand." + s)
        h.head, h.tail = hand.tail, hand.tail + V((0, 0, 0.05))
        h.parent = eb["root"]
        side = 1 if s == "R" else -1
        ep = eb.new("pole_arm." + s)
        elbow = eb["forearm." + s].head
        ep.head = elbow + V((side * ELBOW_OUT, 0.45, 0.0))
        ep.tail = ep.head + V((0, 0, 0.05))
        ep.parent = eb["chest"]
        for b in (ik, t, pole, h, ep):
            b.use_deform = False
    for key, rest in (("net", NET_LANDING), ("basket", BASKET_LANDING)):
        b = eb.new("prop." + key)
        b.head = to_b(rest)
        b.tail = b.head + V((0, 0.1, 0))
        b.roll = 0
        b.parent = eb["root"]
        b.use_deform = True
    rest_ball = {s: V(eb["foot." + s].head) for s in "LR"}
    shoulder_rest = {s: V(eb["upper_arm." + s].head) for s in "LR"}
    reach = sum(eb[n + ".R"].length for n in ("upper_arm", "forearm", "hand"))
    pelvis_rest = V(eb["pelvis"].head)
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
        c = pb["hand." + s].constraints.new("IK")
        c.name = "reach"
        c.target, c.subtarget = rig_ob, "ik_hand." + s
        c.pole_target, c.pole_subtarget = rig_ob, "pole_arm." + s
        c.chain_count = 3
        c.influence = 0.

    def rest_error(names, bones):
        bpy.context.view_layer.update()
        return sum((pb[n + "." + s].matrix.translation - pb[n + "." + s].bone.matrix_local.translation).length
                   + (pb[n + "." + s].tail - pb[n + "." + s].bone.tail_local).length
                   for n in names for s in "LR")
    for chain, names, cname in (("shin", ("shin", "hock") if digi else ("shin", "thigh"), "IK"),
                                ("hand", ("upper_arm", "forearm"), "reach")):
        if cname == "reach":
            for s in "LR":
                pb["hand." + s].constraints["reach"].influence = 1.
        best = None
        for angle in [a / 2 for a in range(-360, 360)]:
            for s in "LR":
                pb[chain + "." + s].constraints[cname].pole_angle = math.radians(angle)
            e = rest_error(names, None)
            if best is None or e < best[0]:
                best = (e, angle)
        for s in "LR":
            pb[chain + "." + s].constraints[cname].pole_angle = math.radians(best[1])
            if cname == "reach":
                pb["hand." + s].constraints["reach"].influence = 0.
        print(kind, chain, "pole angle", best[1], "rest error", round(best[0], 4))

    # Prop meshes hang on their bones.
    props = {}
    for key, me in (("net", NET_ME), ("basket", BASKET_ME)):
        ob = bpy.data.objects.new(kind + "-" + key, me)
        coll.objects.link(ob)
        ob.parent = rig_ob
        ob.parent_type = "BONE"
        ob.parent_bone = "prop." + key
        bpy.context.view_layer.update()
        ob.matrix_world = Matrix.Translation(pb["prop." + key].bone.head_local) @ PROP_REST_Q[key].to_matrix().to_4x4()
        props[key] = ob
    hip = pelvis_rest.z
    return {"kind": kind, "fig": fig, "rig": rig_ob, "body": body, "pb": pb, "digi": digi,
            "rest_ball": rest_ball, "shoulder": shoulder_rest, "reach": reach,
            "pelvis": pelvis_rest, "order": order, "props": props,
            "hip": max(v.y for v in fig.parts["leg_p"]["v"]) - 0.03,
            "top": max(v.y for p in fig.parts.values() for v in p["v"]),
            "tail": [n for n in ("tail.01", "tail.02", "tail.03", "tail.04") if n in fig.bones]}

# ------------------------------------------------------------- posing tools
def smooth(u):
    u = min(max(u, 0.), 1.)
    return u * u * (3 - 2 * u)

def bend(pb, name, x=0., y=0., z=0.):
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

def set_arm_space(pb, name, pos, quat=None):
    """Put a root-parented bone's head at armature-space `pos`."""
    b = pb[name]
    rest = b.bone.matrix_local
    b.location = rest.to_3x3().inverted() @ (V(pos) - rest.translation)
    if quat is not None:
        r = rest.to_quaternion()
        b.rotation_mode = "QUATERNION"
        b.rotation_quaternion = r.inverted() @ quat @ r

def prop_quat(yaw, pitch, roll):
    """Prop turn in game terms: yaw about up, then pitch about the crew's
    side axis (positive tips the far edge down), then roll."""
    return (Quaternion(V((0, 0, 1)), math.radians(yaw))
            @ Quaternion(V((1, 0, 0)), math.radians(pitch))
            @ Quaternion(V((0, 1, 0)), math.radians(roll)))

PROP_REST_Q = {}

def clear(pb):
    for b in pb:
        b.location = (0, 0, 0)
        b.rotation_mode = "QUATERNION"
        b.rotation_quaternion = (1, 0, 0, 0)
        b.scale = (1, 1, 1)

# Body parameters interpolated between keys.
BODY = ("px", "py", "pz", "pitch", "yaw", "tilt", "grip", "look", "turn", "lturn", "rturn",
        "lx", "lz", "llift", "lyaw", "rx", "rz", "rlift", "ryaw", "arm", "elbow", "breath")

def pose_body(c, p):
    """Apply one body pose `p` (dict of BODY values) to crew `c`."""
    pb = c["pb"]
    clear(pb)
    # `turn` swings the whole stance about the root (each foot by its own
    # lturn / rturn, which lead and lag it so the feet step round in turn).
    for s, pre in (("L", "l"), ("R", "r")):
        t = p[pre + "turn"]
        q = Quaternion(V((0, 0, 1)), math.radians(t + p[pre + "yaw"]))
        turn = Quaternion(V((0, 0, 1)), math.radians(t))
        ball = turn @ (c["rest_ball"][s] + to_b((p[pre + "x"], 0, p[pre + "z"])))
        ball = ball + V((0, 0, p[pre + "lift"]))
        set_arm_space(pb, "ik_foot." + s, ball, q)
    turn = Quaternion(V((0, 0, 1)), math.radians(p["turn"]))
    set_arm_space(pb, "pelvis", c["pelvis"] + turn @ to_b((p["px"], p["py"], p["pz"])))
    pitch, yaw = p["pitch"], p["yaw"]
    bend(pb, "pelvis", x=0.52 * pitch, y=p["tilt"], z=p["turn"] + yaw * 0.7)
    bend(pb, "spine", x=0.27 * pitch + 0.6 * p["breath"], z=yaw * 0.15)
    bend(pb, "chest", x=0.21 * pitch - 0.6 * p["breath"], z=yaw * 0.15)
    bend(pb, "neck", x=-0.30 * pitch + 0.4 * p["look"])
    bend(pb, "head", x=-0.18 * pitch + 0.6 * p["look"])
    for s, side in (("R", 1), ("L", -1)):
        # Free arms hang toward the ground, not along the leaning trunk.
        bend(pb, "upper_arm." + s, x=0.75 * pitch + p["arm"], y=-side * 4)
        bend(pb, "forearm." + s, x=p["elbow"])
        pb["hand." + s].constraints["reach"].influence = min(max(p["grip"], 0.), 1.)
    for k, n in enumerate(c["tail"]):
        # A heavy tail answers the hip hinge: it lifts less than the
        # pelvis tips it, so the brush stays a counterweight near the floor.
        bend(pb, n, x=(-0.45 if k == 0 else -0.08) * 0.52 * pitch
             + 2.0 * math.sin(p["breath"] * 0.5 + k), z=-0.25 * yaw * (0.4 + 0.3 * k))

def place_props(c, props):
    """props: {"net": (pos game, yaw, pitch, roll), ...}"""
    for key, (pos, yaw, pitch, roll) in props.items():
        set_arm_space(c["pb"], "prop." + key, to_b(pos), prop_quat(yaw, pitch, roll) @ PROP_REST_Q[key].inverted())

def grab_targets(c, props, grab):
    key, which = grab
    pos, yaw, pitch, roll = props[key]
    m = Matrix.Translation(to_b(pos)) @ prop_quat(yaw, pitch, roll).to_matrix().to_4x4()
    a, b = (m @ g for g in GRAB[which])
    # Give each hand the point on its own side of the crew as it faces the
    # prop (.R is the crew's right, +X when facing +Z).
    mid = (a + b) / 2
    facing = math.atan2(mid.x, -mid.y) if mid.xy.length > 0.25 else 0.
    right = V((math.cos(facing), math.sin(facing), 0))
    return (a, b) if (a - b).dot(right) > 0 else (b, a)

def set_hands(c, targets):
    if targets is None:
        return
    r, l = targets
    set_arm_space(c["pb"], "ik_hand.R", r)
    set_arm_space(c["pb"], "ik_hand.L", l)

def solve_reach(c, p, targets):
    """Choose the smallest trunk pitch (and the yaw toward the hands'
    targets) that brings both shoulders within reach, with the arms passing
    over the gunwale instead of through it."""
    r, l = targets
    mid = (r + l) / 2
    turn = Quaternion(V((0, 0, 1)), math.radians(p["turn"]))
    pel = c["pelvis"] + turn @ to_b((p["px"], p["py"], p["pz"]))
    d = mid - pel
    # Game x is Blender x; game z is Blender -y. Yaw is on top of the stance turn.
    yaw = math.degrees(math.atan2(d.x, -d.y)) - p["turn"] if d.xy.length > 0.15 else 0.
    yaw = max(-70., min(70., (yaw + 180.) % 360. - 180.))
    pb = c["pb"]
    best = None
    for pitch in range(-10, 121, 2):
        q = dict(p, pitch=float(pitch), yaw=yaw, grip=0., lturn=p["turn"], rturn=p["turn"])
        pose_body(c, q)
        bpy.context.view_layer.update()
        worst = 0.
        for s, t in (("R", r), ("L", l)):
            sh = pb["upper_arm." + s].head
            excess = (t - sh).length - 0.93 * c["reach"]
            # Gunwale clearance on the straight line shoulder -> hand.
            sz, tz = -sh.y, -t.y
            if tz > RAIL_IN and sz < RAIL_IN:
                k = (RAIL_IN - sz) / (tz - sz) if abs(tz - sz) > 1e-4 else 0.
                k = min(max(k, 0.), 1.)
                y = sh.z + (t.z - sh.z) * k
                excess = max(excess, (RAIL_TOP + 0.10) - y)
            worst = max(worst, excess)
        if best is None or worst < best[0] - 1e-4:
            best = (worst, pitch)
        if worst <= 0.:
            best = (worst, pitch)
            break
    return float(best[1]), yaw, best[0]

def catmull(keys, t, field):
    """Catmull-Rom through (frame, value) keys, flat at the ends."""
    ts = [k[0] for k in keys]
    if t <= ts[0]:
        return keys[0][1][field]
    if t >= ts[-1]:
        return keys[-1][1][field]
    i = max(j for j in range(len(ts)) if ts[j] <= t)
    t0, t1 = ts[i], ts[i + 1]
    u = (t - t0) / (t1 - t0)
    v0, v1 = keys[i][1][field], keys[i + 1][1][field]
    vm = keys[i - 1][1][field] if i > 0 else v0
    vp = keys[i + 2][1][field] if i + 2 < len(keys) else v1
    # Tangents from the neighbouring keys (per-frame units), Hermite basis.
    span = t1 - t0
    tm = (v1 - vm) / (t1 - keys[i - 1][0]) * span if i > 0 else 0.
    tp = (vp - v0) / (keys[i + 2][0] - t0) * span if i + 2 < len(keys) else 0.
    h00, h10 = 2 * u ** 3 - 3 * u ** 2 + 1, u ** 3 - 2 * u ** 2 + u
    h01, h11 = -2 * u ** 3 + 3 * u ** 2, u ** 3 - u ** 2
    return h00 * v0 + h10 * tm + h01 * v1 + h11 * tp

def lerp_keys(keys, t):
    """Smoothstep between keys (no overshoot): used for the grip weight and props."""
    ts = [k[0] for k in keys]
    if t <= ts[0]:
        return keys[0][1]
    if t >= ts[-1]:
        return keys[-1][1]
    i = max(j for j in range(len(ts)) if ts[j] <= t)
    u = smooth((t - ts[i]) / (ts[i + 1] - ts[i]))
    a, b = keys[i][1], keys[i + 1][1]
    return tuple(x + (y - x) * u for x, y in zip(a, b))

# ------------------------------------------------------------------- clips
def rest(**kw):
    p = {k: 0. for k in BODY}
    p.update(kw)
    return p

def fall(start, end, f0, frames, spin=(0., 0., 0.)):
    """Prop keys for a short drop from `start` to `end` (pos, yaw, pitch, roll)."""
    out = []
    for i in range(frames + 1):
        u = i / frames
        g = u * u
        pos = V(start[0]).lerp(V(end[0]), u)
        pos.y = start[0].y + (end[0].y - start[0].y) * g
        ang = [a + (b - a) * u for a, b in zip(start[1:], end[1:])]
        out.append((f0 + i, (pos, *ang)))
    # A small settle as the bundle slumps onto the boards.
    out.append((f0 + frames + 3, (V(end[0]) + V((0, 0.012, 0)), end[1], end[2] + spin[1], end[3] + spin[2])))
    out.append((f0 + frames + 7, end))
    return out

PROP_VERTS = {}

def clear_of_hull(key, pose):
    """Lift a prop pose until none of its vertices is inside the hull (the
    net rides up the transom instead of through it)."""
    pos, yaw, pitch, roll = pose
    if key not in PROP_VERTS:
        me = NET_ME if key == "net" else BASKET_ME
        PROP_VERTS[key] = [v.co.copy() for v in me.vertices]
    m = prop_quat(yaw, pitch, roll).to_matrix()
    pos = V(pos)
    for _ in range(60):
        base = to_b(pos)
        if not any(inside_hull(base + m @ v) for v in PROP_VERTS[key]):
            break
        pos.y += 0.01
    return (pos, yaw, pitch, roll)

def prop_track(keys, key=None):
    """keys: [(frame, (pos, yaw, pitch, roll))]. Returns f -> pose. With a
    prop `key`, every key pose is first lifted clear of the hull."""
    if key:
        keys = [(f, clear_of_hull(key, pose)) for f, pose in keys]
    flat = [(f, (p.x, p.y, p.z, a, b, c)) for f, (p, a, b, c) in keys]
    def at(f):
        x, y, z, a, b, c = lerp_keys(flat, f)
        return (V((x, y, z)), a, b, c)
    return at

def clip_netload(c):
    """Turn to the net lying at the .L side, squat and take it by its float
    edge, stand and turn back with it, swing it over the transom and let it
    drop onto the stern sheets."""
    H = c["hip"]
    carry = max(0.86, c["shoulder"]["R"].z - 0.30)
    over = V((0.0, max(carry, RAIL_TOP + NET_H + 0.10), RAIL_IN + 0.24))
    land, hull = NET_LAND, NET_IN_HULL
    rel = 84
    net = [(0, land), (32, land),
           (44, (NET_LANDING + V((0.12, 0.34, 0.0)), NET_LAND[1] + 8., -12., 0.)),
           (58, (V((-0.40, carry - 0.04, 0.02)), -60., -10., 0.)),
           (70, (V((-0.04, max(carry, RAIL_TOP + NET_H + 0.06), RAIL_OUT + 0.10)), -8., -6., 0.)),
           (rel, (over, 0., -4., 0.))]
    net += fall((over, 0., -4., 0.), hull, rel, 9, spin=(0., 4., -3.))
    basket = [(0, BASKET_LAND)]
    G = ("net", "net_edge")
    T = -70.
    body = [
        (0, rest(), None),
        (8, rest(look=16., yaw=-30.), None),
        (22, rest(turn=T, py=-0.04 * H, look=14.), None),
        (32, rest(turn=T, py=-0.36 * H, pz=-0.06, look=10., grip=1.), G),
        (44, rest(turn=T, py=-0.20 * H, pz=-0.03, look=6., grip=1.), G),
        (58, rest(turn=T * 0.45, py=-0.04 * H, grip=1., tilt=-3.), G),
        (70, rest(py=-0.02 * H, grip=1.), G),
        (rel, rest(py=-0.02 * H, grip=1., look=8.), G),
        (rel + 4, rest(py=-0.02 * H, grip=0., look=16., arm=-10., elbow=-30., pitch=26.), None),
        (rel + 16, rest(look=14., pitch=16., arm=-4., elbow=-14.), None),
        (112, rest(breath=1., look=6.), None),
        (122, rest(), None),
    ]
    return 122, body, {"net": prop_track(net, "net"), "basket": prop_track(basket)}

def clip_nethaul(c):
    """Lean in over the transom, take the net by its float edge, draw it
    aft up the stern sheets in two pulls, heave it over the cap, turn and
    set it down at the .L side."""
    H = c["hip"]
    carry = max(0.86, c["shoulder"]["R"].z - 0.30)
    hull, land = NET_IN_HULL, NET_LAND
    top = RAIL_TOP + NET_H
    p1 = (NET_HULL + V((0, 0.04, -0.06)), 0., -14., 0.)
    p2 = (NET_HULL + V((0, 0.14, -0.08)), 0., -34., 0.)
    p3 = (V((0, top + 0.12, RAIL_IN + 0.12)), 0., -30., 0.)
    p4 = (V((0, max(carry, top + 0.08), RAIL_OUT - 0.02)), -6., -12., 0.)
    p5 = (V((-0.38, carry - 0.06, 0.0)), -55., -8., 0.)
    p6 = (NET_LANDING + V((0.12, 0.30, 0.0)), NET_LAND[1] + 8., -10., 0.)
    net = [(0, hull), (18, hull), (32, p1), (40, p1), (52, p2), (64, p3), (74, p4), (88, p5),
           (100, p6), (108, land)]
    basket = [(0, BASKET_LAND)]
    G = ("net", "net_edge")
    T = -70.
    body = [
        (0, rest(), None),
        (8, rest(look=12.), None),
        (18, rest(py=-0.02, look=10., grip=1.), G),
        (32, rest(pz=-0.06, py=-0.05, rz=-0.14, look=8., grip=1., tilt=2.), G),
        (40, rest(pz=-0.02, py=-0.03, rz=-0.14, look=10., grip=1.), G),
        (52, rest(pz=-0.08, py=-0.06, rz=-0.20, lz=-0.06, look=6., grip=1., tilt=-2.), G),
        (64, rest(pz=-0.08, py=-0.05, rz=-0.20, lz=-0.06, look=4., grip=1.), G),
        (74, rest(pz=-0.06, py=-0.04, rz=-0.18, lz=-0.06, grip=1.), G),
        (88, rest(turn=T * 0.5, py=-0.06 * H, grip=1.), G),
        (100, rest(turn=T, py=-0.24 * H, pz=-0.03, look=10., grip=1.), G),
        (108, rest(turn=T, py=-0.36 * H, pz=-0.06, look=10., grip=1.), G),
        (112, rest(turn=T, py=-0.33 * H, pz=-0.05, look=10., grip=0., arm=-10.), None),
        (124, rest(turn=T * 0.3, py=-0.02, breath=1., look=4.), None),
        (136, rest(), None),
    ]
    return 136, body, {"net": prop_track(net, "net"), "basket": prop_track(basket)}

def clip_basket(c):
    """Lean in over the transom, take both rope handles, lift the catch
    basket clear of the cap, step back with it at the belly, turn and set it
    down at the .R side."""
    H = c["hip"]
    belly = max(RAIL_TOP + BASKET_H + 0.06, c["shoulder"]["R"].z - 0.34)
    hull, land = BASKET_IN_HULL, BASKET_LAND
    b1 = (BASKET_HULL + V((0, 0.22, -0.02)), 0., 0., 0.)
    b2 = (V((0, belly + 0.04, RAIL_IN + 0.12)), 0., -2., 0.)
    b3 = (V((0, belly, RAIL_OUT - 0.10)), 0., 0., 0.)
    b4 = (V((0.30, belly - 0.04, -0.06)), 50., 0., 0.)
    b5 = (BASKET_LANDING + V((-0.04, 0.22, 0.0)), 88., 0., 0.)
    basket = [(0, hull), (20, hull), (36, b1), (50, b2), (60, b3), (74, b4), (86, b5), (94, land)]
    net = [(0, NET_LAND)]
    G = ("basket", "basket")
    T = 70.
    body = [
        (0, rest(), None),
        (8, rest(look=12.), None),
        (20, rest(py=-0.02, look=10., grip=1.), G),
        (36, rest(py=-0.06 * H, look=8., grip=1.), G),
        (50, rest(pz=-0.06, py=-0.04 * H, look=4., grip=1.), G),
        (60, rest(pz=-0.16, py=-0.04 * H, rz=-0.20, lz=-0.14, grip=1.), G),
        (74, rest(turn=T * 0.5, pz=-0.06, py=-0.06 * H, rz=-0.08, lz=-0.06, grip=1.), G),
        (86, rest(turn=T, py=-0.22 * H, pz=-0.03, look=6., grip=1.), G),
        (94, rest(turn=T, py=-0.34 * H, pz=-0.06, look=10., grip=1.), G),
        (98, rest(turn=T, py=-0.31 * H, pz=-0.05, look=10., grip=0., arm=-8.), None),
        (110, rest(turn=T * 0.3, py=-0.02, breath=1., look=4.), None),
        (122, rest(), None),
    ]
    return 122, body, {"net": prop_track(net), "basket": prop_track(basket, "basket")}

PROP_REST_Q.update(net=prop_quat(*NET_LAND[1:]), basket=prop_quat(*BASKET_LAND[1:]))

def keep_tail_up(c):
    """A tail that rests on the ground must not sink into it when the hips
    drop or tip: lift the root of the tail until no tail joint is lower
    than it is standing."""
    if not c["tail"]:
        return
    pb = c["pb"]
    rest_z = c.setdefault("tail_rest", {n: pb[n].bone.tail_local.z for n in c["tail"]})
    for _ in range(16):
        bpy.context.view_layer.update()
        low = min(pb[n].tail.z - rest_z[n] for n in c["tail"])
        if low > -0.01:
            return
        b = pb[c["tail"][0]]
        b.rotation_quaternion = Quaternion(b.bone.matrix_local.to_quaternion().inverted() @ V((1, 0, 0)), math.radians(4)) @ b.rotation_quaternion

CLIPS = (("NetLoad", clip_netload), ("NetHaul", clip_nethaul), ("CatchBasketLift", clip_basket))

STEP_LAG = 4

def foot_point(keys, f, pre):
    t = math.radians(catmull(keys, f, "turn"))
    x, z = catmull(keys, f, pre + "x"), catmull(keys, f, pre + "z")
    side = -1 if pre == "l" else 1
    # Rough foot position in game x/z, enough to tell when it moves.
    fx, fz = side * 0.12 + x, z
    return V((fx * math.cos(t) + fz * math.sin(t), -fx * math.sin(t) + fz * math.cos(t)))

def bake(c, name, fn):
    n, body, props = fn(c)
    # Step feet: fill a lift arc wherever a foot offset changes between keys.
    keys = []
    solved = []
    for f, p, grab in body:
        p = dict(p)
        if grab is not None:
            state = {k: props[k](f) for k in props}
            t = grab_targets(c, state, grab)
            pitch, yaw, gap = solve_reach(c, p, t)
            p["pitch"] = pitch + p["pitch"]
            p["yaw"] = yaw + p["yaw"]
            solved.append((f, round(pitch, 1), round(yaw, 1), round(gap, 3)))
        keys.append((f, p, grab))
    bodykeys = [(f, p) for f, p, _ in keys]
    gripkeys = [(f, (p["grip"],)) for f, p, _ in keys]
    act = bpy.data.actions.new(c["kind"] + "-" + name)
    act.use_fake_user = True
    rig_ob, pb = c["rig"], c["pb"]
    rig_ob.animation_data_create()
    rig_ob.animation_data.action = act
    for f in range(n + 1):
        p = {k: catmull(bodykeys, f, k) for k in BODY}
        p["grip"] = lerp_keys(gripkeys, f)[0]
        # Stepping: the .L foot leads a turn to the .L side and the .R foot
        # leads one to the .R side; a foot lifts while it travels.
        for pre, lead in (("l", -1.), ("r", 1.)):
            d = STEP_LAG if lead * (catmull(bodykeys, f + 1, "turn") - catmull(bodykeys, f - 1, "turn")) > 0 else -STEP_LAG
            p[pre + "turn"] = catmull(bodykeys, f + d, "turn")
            prev = foot_point(bodykeys, f + d - 1, pre)
            nxt = foot_point(bodykeys, f + d + 1, pre)
            speed = (nxt - prev).length / 2
            p[pre + "lift"] += min(0.08, 1.6 * speed)
            for k in ("x", "z"):
                p[pre + k] = catmull(bodykeys, f + d, pre + k)
        pose_body(c, p)
        state = {k: props[k](f) for k in props}
        place_props(c, state)
        keep_tail_up(c)
        # Each clip handles one prop; the hands' targets ride on it (the
        # reach weight decides when they actually hold it).
        g = next((g for _, _, g in keys if g is not None), None)
        if g is not None:
            set_hands(c, grab_targets(c, state, g))
        for b in pb:
            b.keyframe_insert("location", frame=f)
            b.keyframe_insert("rotation_quaternion", frame=f)
        for s in "LR":
            pb["hand." + s].constraints["reach"].keyframe_insert("influence", frame=f)
    act.frame_range = (0, n)
    tr = rig_ob.animation_data.nla_tracks.new()
    tr.name = name
    strip = tr.strips.new(name, 0, act)
    strip.name = name
    rig_ob.animation_data.action = None
    return act, n, solved

# ------------------------------------------------------------------ build
crew = {}
for kind in KINDS:
    crew[kind] = build(kind)

report = {}
clip_len = {}
for kind, c in crew.items():
    set_station(kind)
    report[kind] = {"solve": {}, "station_z": STATION_Z,
                    "transom_crew_z_y": [round(RAIL_OUT, 3), round(RAIL_IN, 3), round(RAIL_TOP, 3)]}
    c["actions"] = []
    for name, fn in CLIPS:
        act, n, solved = bake(c, name, fn)
        c["actions"].append((name, act, n))
        clip_len[name] = n
        report[kind]["solve"][name] = solved

# ------------------------------------------------------------- checks
def sample(c, act, frame):
    c["rig"].animation_data.action = act
    sc.frame_set(frame)
    bpy.context.view_layer.update()

def mesh_points(ob):
    deps = bpy.context.evaluated_depsgraph_get()
    ev = ob.evaluated_get(deps)
    return [ev.matrix_world @ v.co for v in ev.data.vertices]

owner = {}
for kind, c in crew.items():
    me = c["body"].data
    names = {g.index: g.name for g in c["body"].vertex_groups}
    owner[kind] = [names[max(v.groups, key=lambda e: e.weight).group] if len(v.groups) else "?" for v in me.vertices]
for kind, c in crew.items():
    set_station(kind)
    rig_ob, pb = c["rig"], c["pb"]
    for tr in rig_ob.animation_data.nla_tracks:
        tr.mute = True
    for name, act, n in c["actions"]:
        worst_hand, worst_foot, low, hull_hits, prop_hits = 0., 0., 9., 0, 0
        hit_frames, prop_frames, hit_bones = [], [], {}
        deepest, prop_deepest = (0., None, None), (0., None, None)
        for f in range(n + 1):
            sample(c, act, f)
            for s in "LR":
                inf = pb["hand." + s].constraints["reach"].influence
                if inf > 0.99:
                    worst_hand = max(worst_hand, (pb["hand." + s].tail - pb["ik_hand." + s].head).length)
                worst_foot = max(worst_foot, (pb["foot." + s].head - pb["ik_foot." + s].head).length)
            pts = mesh_points(c["body"])
            low = min(low, min(p.z for p in pts))
            hit = [i for i, p in enumerate(pts) if inside_hull(p)]
            for i in hit:
                g = owner[kind][i]
                hit_bones[g] = hit_bones.get(g, 0) + 1
                depth = penetration(pts[i])
                if depth > deepest[0]:
                    deepest = (depth, f, g)
            if hit:
                hit_frames.append((f, len(hit)))
            hull_hits = max(hull_hits, len(hit))
            for key in ("net", "basket"):
                inside = [p for p in mesh_points(c["props"][key]) if inside_hull(p)]
                ph = len(inside)
                for q in inside:
                    d = penetration(q)
                    if d > prop_deepest[0]:
                        prop_deepest = (d, f, key)
                if ph:
                    prop_frames.append((f, key, ph))
                prop_hits = max(prop_hits, ph)
        r = report[kind].setdefault(name, {})
        r.update({"frames": n, "hand_gap_m": round(worst_hand, 3), "foot_gap_m": round(worst_foot, 3),
                  "lowest_vertex_m": round(low, 3), "body_verts_in_hull_max": hull_hits,
                  "prop_verts_in_hull_max": prop_hits, "hit_frames": hit_frames,
                  "hit_bones": hit_bones, "prop_frames": prop_frames,
                  "deepest_body_m": [round(deepest[0], 3), deepest[1], deepest[2]],
                  "deepest_prop_m": [round(prop_deepest[0], 3), prop_deepest[1], prop_deepest[2]]})
    rig_ob.animation_data.action = None
    clear(pb)
    bpy.context.view_layer.update()
    report[kind]["rest_lowest_vertex_m"] = round(min(p.z for p in mesh_points(c["body"])), 4)
    report[kind]["standing_height_m"] = round(c["top"], 3)
    report[kind]["reach_m"] = round(c["reach"], 3)
    for tr in rig_ob.animation_data.nla_tracks:
        tr.mute = False
print("CHECKS", json.dumps(report))

# --------------------------------------------------------------- provenance
for kind, c in crew.items():
    set_station(kind)
    ob = c["rig"]
    ob["provenance"] = ("Original Isle of Tango geometry: the %s() body from scripts/blender-cast.py, "
                        "the groundfish_net and fish_basket meshes from models/tango/tools; skinned, "
                        "fitted to models/tango/skiff.glb and animated by scripts/blender-skiff-crew.py. "
                        "No imported third-party, generated, scanned or textured parts." % kind)
    ob["space"] = ("metres; +Y up; faces +Z; feet on y=0; origin is this crew's work station on "
                   "the landing astern of the skiff, facing the bow over the transom; .R / grip.R is +X")
    ob["station_in_skiff"] = json.dumps({"translation": [STATION_X, 0.0, STATION_Z], "yaw_deg": STATION_YAW,
                                         "note": "skiff.glb frame (origin at the hull bottom centre, bow +Z, "
                                                 "Y up): put this node there, with the skiff's floor level "
                                                 "as the crew's floor"})
    ob["scale"] = "1 unit = 1 m at the preview's base cast scale; standing height %.2f m" % c["top"]
    ob["clips"] = json.dumps({name: {"frames": n, "fps": FPS, "loop": False} for name, _, n in c["actions"]})
    ob["props"] = json.dumps({"prop.net": "models/tango/tools/groundfish_net.glb (centred)",
                              "prop.basket": "models/tango/tools/fish_basket.glb (centred)"})
    c["body"]["paint"] = json.dumps(c["order"])

# ------------------------------------------------------------------ export
if GLB:
    bpy.ops.object.select_all(action="DESELECT")
    for c in crew.values():
        c["rig"].select_set(True)
        c["body"].select_set(True)
        for ob in c["props"].values():
            ob.select_set(True)
    bpy.ops.export_scene.gltf(
        filepath=GLB, export_format="GLB", use_selection=True, export_yup=True,
        export_apply=False, export_skins=True, export_def_bones=True,
        export_animations=True, export_animation_mode="NLA_TRACKS", export_force_sampling=True,
        export_frame_range=False, export_extras=True,
        export_cameras=False, export_lights=False, export_texcoords=False,
        export_vertex_color="NONE", export_morph=False)
    print("WROTE", GLB)

# ----------------------------------------------------------------- renders
def colour(m, rgb):
    c_ = [((rgb >> s) & 255) / 255 for s in (16, 8, 0)]
    lin = [x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c_]
    bsdf = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Base Color"].default_value = (*lin, 1)

if RENDERS:
    os.makedirs(RENDERS, exist_ok=True)
    ground = bpy.data.objects.new("ground", bpy.data.meshes.new("ground"))
    ground.data.from_pydata([(-6, -6, 0), (6, -6, 0), (6, 6, 0), (-6, 6, 0)], [], [(0, 1, 2, 3)])
    gm = bpy.data.materials.new("ground")
    gm.use_nodes = True
    colour(gm, 0x7d776b)
    ground.data.materials.append(gm)
    sc.collection.objects.link(ground)
    def solo(kind):
        for k, c in crew.items():
            hide = k != kind
            for ob in [c["rig"], c["body"], *c["props"].values()]:
                ob.hide_render = hide
    def still(c, name, f):
        for tr in c["rig"].animation_data.nla_tracks:
            tr.mute = True
        act = next(a for nm, a, _ in c["actions"] if nm == name)
        sample(c, act, f)

    if DEBUG:
        for item in DEBUG.split(","):
            kind, name, f, *v = item.split(":")
            c = crew[kind]
            set_station(kind)
            solo(kind)
            still(c, name, int(f))
            d = {"x": (1, 0.25, 0.1), "-x": (-1, 0.25, 0.1), "q": (-0.75, 0.55, -0.55),
                 "top": (0.05, 1, -0.1), "back": (-0.55, 0.62, -0.75)}[v[0] if v else "back"]
            cam = cast["camera"]("cam", d, (0, 0.7, 0.35), 2.6)
            cast["shot"](f"{RENDERS}/dbg-{kind}-{name}-{f}-{v[0] if v else 'back'}.png", cam, False, (480, 480))
            bpy.data.objects.remove(cam)
    else:
        # One row per body, three beats per clip, from behind the .L
        # shoulder where the transom, the stern sheets and both landing
        # spots are all in view.
        beats = [("NetLoad", 32), ("NetLoad", 76), ("NetLoad", 100),
                 ("NetHaul", 40), ("NetHaul", 68), ("NetHaul", 106),
                 ("CatchBasketLift", 22), ("CatchBasketLift", 58), ("CatchBasketLift", 94)]
        rows = []
        for kind, c in crew.items():
            set_station(kind)
            solo(kind)
            row = []
            for name, f in beats:
                still(c, name, f)
                cam = cast["camera"]("cam", (-0.62, 0.62, -0.72), (0.05, 0.62, 0.42), 2.7)
                path = f"{RENDERS}/{kind}-{name}-{f:03d}.png"
                cast["shot"](path, cam, False, (560, 560))
                bpy.data.objects.remove(cam)
                row.append(path)
            rows.append(row)
        cast["sheet"](f"{RENDERS}/sheet.png", rows)
        # Hero still: Dag (human) lifting the catch basket clear of the cap.
        set_station("human")
        solo("human")
        still(crew["human"], "CatchBasketLift", 56)
        cam = cast["camera"]("cam", (-0.78, 0.5, -0.62), (0.0, 0.72, 0.75), 3.3)
        cast["shot"](f"{RENDERS}/hero.png", cam, False, (1200, 900))
        bpy.data.objects.remove(cam)
    for c in crew.values():
        c["rig"].animation_data.action = None
        for tr in c["rig"].animation_data.nla_tracks:
            tr.mute = False
if BLEND:
    bpy.ops.wm.save_as_mainfile(filepath=BLEND)
