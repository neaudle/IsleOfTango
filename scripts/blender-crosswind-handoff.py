"""Build the Crosswind catch handoff rig: crosswind-catch-handoff.glb.

    blender -b --factory-startup --python scripts/blender-crosswind-handoff.py -- \
        --glb crates/sim_preview/assets/models/tango/cast/crosswind-catch-handoff.glb \
        [--renders DIR]
    blender -b --factory-startup --python scripts/blender-crosswind-handoff.py -- \
        --check crates/sim_preview/assets/models/tango/cast/crosswind-catch-handoff.glb

What it shows. A work skiff lies moored broadside along the Crosswind
Harbor pier. Its catch comes up the pier face on the landing's lift. One
resident stands at the deck edge between two mooring posts and plays
CatchHandoff:

- Look down at the boat while the basket rises up the pier face.
- Squat at the edge, take both rope handles and lift the basket up and in
  over the edge (two-handed, legs driving).
- Step back from the edge with it at the belly, turn to the .R side and set
  it down on the deck.
- Straighten, then look back at the boat.

The deck stands about 3.3 m above the water (`scene::deck_top()` 0.14 m;
sea level -3.2 m; skiff floor 0.28 m under the surface), so a person in the
skiff cannot hand a basket up by arm alone. The clip therefore takes the
basket from the top of the existing lift in boat.rs, which already raises
it out of the skiff and onto the deck edge.

Nothing is remodelled. This script runs the Kittiwake crew builder
(scripts/blender-skiff-crew.py) for its bodies, skinning, IK and posing
tools, then fits them to the Crosswind deck edge instead of the Kittiwake
transom. The bodies are the shipped human(), lynx() and fox() cast builders
on the shared cast bone names, so each is a rig reference for the same
clip. The basket is the mesh of models/tango/tools/fish_basket.glb at its
own size (0.60 x 0.45 x 0.40 m).

For the rigid-part Preview residents (cast.rs: Body, Head, Arm, Leg and
Tail parts on joint pivots), the human armature carries a `retarget` extra.
It is the clip sampled every two frames as stance turn, hip drop, trunk
pitch, an `activity::Arm` angle for each arm and the basket pose. Any design
can play the gesture from it without a skeleton.

Space. Metres, +Y up, each armature faces +Z with feet on y = 0, which is
the deck's walking surface. The deck edge is at z = EDGE. The origin is the
handoff station: in the world it sits on the pier's berth-side edge at the
moored skiff's midships, facing the skiff (see the `station_at_crosswind`
extra).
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
CLIP = "CatchHandoff"
# Frames during which both hands hold the basket.
HOLD = (26, 94)
# The deck's berth-side edge, ahead of the station (crew-local z). The toes
# of a squatting human stop about 0.12 m short of it.
EDGE = 0.40
# Pier and berth figures from the game (scene.rs, ports.rs, boat.rs, water.rs).
DECK_TOP = 0.14            # scene::deck_top()
SEA = -3.2                 # water::LEVEL
SKIFF_DRAFT = 0.28         # boat.rs DRAFT: skiff origin under the surface
BERTH_X = -5.0             # CROSSWIND_BERTH_X: hull centre from the pier axis
DECK_HALF = 2.9            # the deck slab is 5.8 m wide about the pier axis
SLAB = 0.44                # deck slab thickness
POST_X, POST_Z = -2.85, 1.85  # mooring posts: pier axis offset, +/- along the berth
# Where the station stands along the berth, from the slot (toward the bow,
# +Z). The berth fittings (harbor/crosswind-berth-fittings.glb) put a
# boarding ladder with grab rails at slot z +/- 0.24 and the north fender's
# lanyard at z 1.05. Here the .L forearm clears the rail as it reaches
# for the handles, and the basket's 0.6 m span stays short of the lanyard.
ALONG = 0.72
# The fittings' face gear stands proud of the pier face: the top waler by
# 0.10 m (0.08 to 0.36 m under the deck) and the tally board by 0.135 m.
# The basket comes up 4 cm outside them.
FACE_GEAR = 0.135


def check(path):
    """Re-import the export and measure the fit from the file alone: grip
    sockets against the basket, the basket against the deck slab, the body
    against the deck and the feet against the edge."""
    for ob in list(bpy.data.objects):
        bpy.data.objects.remove(ob)
    sc = bpy.context.scene
    # The importer maps glTF seconds onto the scene rate: match the clip's.
    sc.render.fps = 30
    bpy.ops.import_scene.gltf(filepath=path)
    out = {}
    for rig in sorted((o for o in bpy.data.objects if o.type == "ARMATURE"), key=lambda o: o.name):
        edge = json.loads(rig["deck"])["edge_z"]
        body = next(o for o in bpy.data.objects if o.type == "MESH" and o.parent == rig
                    and any(m.type == "ARMATURE" for m in o.modifiers))
        basket = next(o for o in bpy.data.objects if o.type == "MESH" and o.parent == rig
                      and o.parent_bone == "prop.basket")
        groups = {g.index: g.name for g in body.vertex_groups}
        foot = [bool(v.groups) and groups[max(v.groups, key=lambda e: e.weight).group].startswith("foot")
                for v in body.data.vertices]
        act, slot = None, None
        for a in bpy.data.actions:
            slots = [s for s in getattr(a, "slots", []) if s.identifier == "OB" + rig.name]
            if a.name == CLIP and slots:
                act, slot = a, slots[0]
            elif a.name.startswith(CLIP + "_") and rig.name in a.name:
                act = a
        if act is None:
            out[rig.name] = "missing"
            continue
        for tr in rig.animation_data.nla_tracks:
            tr.mute = True
        rig.animation_data.action = act
        if slot is not None:
            rig.animation_data.action_slot = slot
        n = int(round(act.frame_range[1]))
        grip_gap, low_body, slab_hits, toe, travel = 0., 9., 0, -9., 0.
        start = None
        for f in range(0, n + 1):
            sc.frame_set(f)
            deps = bpy.context.evaluated_depsgraph_get()
            ev = body.evaluated_get(deps)
            for v in ev.data.vertices:
                p = ev.matrix_world @ v.co
                if -p.y < edge:          # over the deck, not out past its edge
                    low_body = min(low_body, p.z)
                if foot[v.index]:        # soles and toes: how near the edge they come
                    toe = max(toe, -p.y)
            pe = basket.evaluated_get(deps)
            for v in pe.data.vertices:
                p = pe.matrix_world @ v.co
                if -p.y < edge - 0.005 and p.z < -0.005:
                    slab_hits += 1
            here = pe.matrix_world.translation.copy()
            start = start or here
            travel = max(travel, (here - start).length)
            if HOLD[0] + 2 <= f <= HOLD[1] - 2:
                tree = BVHTree.FromObject(pe, deps)
                inv = pe.matrix_world.inverted()
                for s in "LR":
                    g = rig.matrix_world @ rig.pose.bones["grip." + s].head
                    loc = tree.find_nearest(inv @ g)[0]
                    grip_gap = max(grip_gap, (pe.matrix_world @ loc - g).length)
        out[rig.name] = {"frames": n, "grip_to_basket_surface_max_m": round(grip_gap, 3),
                         "lowest_body_vertex_over_deck_m": round(low_body, 3),
                         "basket_vertex_frames_in_slab": slab_hits,
                         "foot_ahead_max_m": round(toe, 3), "edge_z": edge,
                         "basket_travel_m": round(travel, 2),
                         "has_retarget": "retarget" in rig.keys()}
    print("FILECHECK", json.dumps(out))

if CHECK:
    check(CHECK)
    raise SystemExit(0)

# ------------------------------------------------- borrow the Kittiwake crew tools
# Everything above its build section: the cast bodies, skinning, IK helper
# bones, pose and bake helpers. It reads no arguments of ours.
crew_src = open(os.path.join(HERE, "blender-skiff-crew.py")).read()
MARK = "\n# ------------------------------------------------------------------ build"
assert MARK in crew_src, "blender-skiff-crew.py lost its build marker"
saved_argv = sys.argv
sys.argv = [sys.argv[0]]
K = {"__name__": "skiff_crew", "__file__": os.path.join(HERE, "blender-skiff-crew.py")}
exec(compile(crew_src[:crew_src.index(MARK)], "blender-skiff-crew.py", "exec"), K)
sys.argv = saved_argv
to_b, rest, prop_track, cast = K["to_b"], K["rest"], K["prop_track"], K["cast"]
sc = bpy.context.scene
bpy.data.objects.remove(bpy.data.objects["fit-skiff"])
# The reach solver keeps arms that pass out over an obstacle at least
# 0.10 m above its top: here the obstacle is the deck edge itself.
K["RAIL_IN"] = K["RAIL_OUT"] = EDGE
K["RAIL_TOP"] = 0.0
# Point the elbows straight back instead of out to the side as at the
# Kittiwake transom. The ladder's grab rail stands 0.48 m to the .L side of
# the station, and while the grip blends in (frames 24 to 30) the arms
# swing toward their IK pole: a side pole sweeps the .L forearm into the
# rail; a back pole keeps the sweep in the arm's own plane.
K["ELBOW_OUT"] = 0.0

# Free arms. The crew poser swings a free upper arm by +0.75 x the trunk
# lean, which with the trunk's own lean points the arm back along the
# spine; at the Kittiwake transom the lean stays small, but at this deck
# edge the hands come free at up to 70 degrees and would fling up behind
# the back. Here they hang toward the deck instead. Once the grip is on, IK
# replaces this.
_pose_body = K["pose_body"]
def pose_body(c, p):
    _pose_body(c, p)
    for s, side in (("R", 1), ("L", -1)):
        K["bend"](c["pb"], "upper_arm." + s, x=-0.9 * p["pitch"] + p["arm"], y=-side * 4)
K["pose_body"] = pose_body

BASKET_H = K["BASKET_H"]
LAND = K["BASKET_LAND"]          # set-down spot by the .R hip, handles across
LANDING = K["BASKET_LANDING"]
# The basket comes up just outside the face's top waler, handles across
# the crew's front so one hand takes each.
OFF = EDGE + FACE_GEAR + K["PROP_HALF"]["basket"].y + 0.04


def clip_handoff(c):
    H = c["hip"]
    belly = c["shoulder"]["R"].z - 0.50
    below = (V((0, -0.62, OFF)), 0., 0., 0.)             # still on the lift, under the deck
    arrive = (V((0, BASKET_H - 0.10, OFF)), 0., 0., 0.)  # handles at the deck edge
    clear = (V((0, BASKET_H + 0.16, OFF - 0.02)), 0., -3., 0.)
    held = (V((0, belly, 0.36)), 0., 0., 0.)
    turning = (V((0.30, belly - 0.04, -0.02)), 50., 0., 0.)
    over = (LANDING + V((-0.04, 0.20, 0.0)), 88., 0., 0.)
    basket = [(0, below), (24, arrive), (30, arrive), (44, clear), (58, held),
              (74, turning), (86, over), (HOLD[1], LAND)]
    G = ("basket", "basket")
    T = 70.
    body = [
        (0, rest(look=26.), None),
        (12, rest(look=30., py=-0.03 * H), None),
        # Squat and lean with free hands, then take the handles in a few
        # frames: a long partial IK blend swings the arms out like wings.
        (20, rest(py=-0.34 * H, pz=-0.07, look=24., arm=-22., elbow=-20., grip=0.), G),
        (26, rest(py=-0.42 * H, pz=-0.09, look=20., grip=1.), G),
        (30, rest(py=-0.48 * H, pz=-0.12, look=16., grip=1.), G),
        (44, rest(py=-0.32 * H, pz=-0.12, look=10., grip=1.), G),
        (58, rest(py=-0.03 * H, pz=-0.14, rz=-0.18, lz=-0.14, look=2., grip=1.), G),
        (74, rest(turn=T * 0.5, pz=-0.08, py=-0.06 * H, rz=-0.12, lz=-0.08, grip=1.), G),
        (86, rest(turn=T, py=-0.22 * H, pz=-0.04, rz=-0.04, lz=-0.04, look=6., grip=1.), G),
        (HOLD[1], rest(turn=T, py=-0.34 * H, pz=-0.06, look=10., grip=1.), G),
        (98, rest(turn=T, py=-0.31 * H, pz=-0.05, look=10., grip=0., arm=-8.), None),
        (110, rest(turn=T * 0.35, py=-0.02, breath=1., look=4.), None),
        (124, rest(look=18., yaw=-12.), None),
    ]
    return 124, body, {"basket": prop_track(basket)}


# ---------------------------------------------------------------- build
crew = {}
report = {}
# Every resident body the preview draws from the cast (as the Hot Springs
# soak clips), so any of them can be the one on the deck.
KINDS = ("human", "wolf", "fox", "lynx", "bear", "otter", "seal")
for kind in KINDS:
    c = K["build"](kind)
    name = "handoff-" + kind
    c["rig"].name = c["rig"].data.name = name
    # Only the basket travels with this clip: drop the net and its bone.
    net = c["props"].pop("net")
    bpy.data.objects.remove(net)
    bpy.context.view_layer.objects.active = c["rig"]
    bpy.ops.object.mode_set(mode="EDIT")
    c["rig"].data.edit_bones.remove(c["rig"].data.edit_bones["prop.net"])
    bpy.ops.object.mode_set(mode="OBJECT")
    c["pb"] = c["rig"].pose.bones
    act, n, solved = K["bake"](c, CLIP, clip_handoff)
    c["action"], c["frames"] = act, n
    crew[kind] = c
    report[kind] = {"solve": solved, "standing_height_m": round(c["top"], 3), "reach_m": round(c["reach"], 3)}

# ---------------------------------------------------------------- retarget table
def retarget(c):
    """Sample the baked clip into angles a rigid-part Preview resident can
    play: the stance turn, how far the hips drop (as a share of hip height),
    the trunk's forward lean and an `activity::Arm` angle per arm (radians
    about the shoulder's side axis; negative raises the arm forward, the
    Preview's own sign). `reach` is shoulder-to-hand distance over the
    straight arm length, so a design with stiff arms can tell when to tip
    the trunk further instead."""
    rig, pb = c["rig"], c["pb"]
    rig.animation_data.action = c["action"]
    for tr in rig.animation_data.nla_tracks:
        tr.mute = True
    sc.frame_set(0)
    pel0 = pb["pelvis"].bone.head_local.copy()
    hip = c["pelvis"].z
    rows = []
    for f in range(0, c["frames"] + 1, 2):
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
        bk = pb["prop.basket"].matrix
        bpos = bk.translation
        bside = bk.to_3x3() @ K["PROP_REST_Q"]["basket"].to_matrix() @ V((1, 0, 0))
        rows.append({"f": f, "turn": round(turn, 1),
                     "hip_drop": round((pel0.z - pb["pelvis"].head.z) / hip, 3),
                     "trunk_pitch": round(pitch, 1),
                     "arm_r": arms["R"], "arm_l": arms["L"],
                     "grip": round(pb["hand.R"].constraints["reach"].influence, 2),
                     "basket": [round(bpos.x, 3), round(bpos.z, 3), round(-bpos.y, 3),
                                round(math.degrees(math.atan2(-bside.y, bside.x)), 1)]})
    rig.animation_data.action = None
    for tr in rig.animation_data.nla_tracks:
        tr.mute = False
    return rows

for c in crew.values():
    c["retarget"] = retarget(c)

# ---------------------------------------------------------------- deck (fit and renders only)
def box(name, lo, hi, rgb):
    """Axis-aligned box from game-space corners."""
    me = bpy.data.meshes.new(name)
    xs, ys, zs = (lo[0], hi[0]), (lo[1], hi[1]), (lo[2], hi[2])
    vs = [to_b((x, y, z)) for x in xs for y in ys for z in zs]
    fs = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    me.from_pydata(vs, [], fs)
    ob = bpy.data.objects.new(name, me)
    sc.collection.objects.link(ob)
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    c_ = [((rgb >> s) & 255) / 255 for s in (16, 8, 0)]
    lin = [x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c_]
    next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED").inputs["Base Color"].default_value = (*lin, 1)
    me.materials.append(m)
    return ob

# Station in the pier's frame: the edge is EDGE ahead, so the station is
# DECK_HALF - EDGE in from the berth-side face.
water = SEA - DECK_TOP          # crew-local water level
skiff_z = EDGE + (-(BERTH_X) - DECK_HALF)   # hull centre ahead of the station
scenery = [
    box("deck", (-4.0, -SLAB, EDGE - 2 * DECK_HALF), (4.0, 0.0, EDGE), 0x7b6a58),
    box("water", (-9., water - 0.01, -6.), (9., water, 12.), 0x4f6f74),
]
SKIFF_ME = K["SKIFF_ME"]
skiff = bpy.data.objects.new("berth-skiff", SKIFF_ME)
sc.collection.objects.link(skiff)
# The hull lies along the pier (crew-local X), bow toward the .R side,
# midships at the slot, ALONG behind the station's .L side.
skiff.matrix_world = (Matrix.Translation(to_b((-ALONG, water - SKIFF_DRAFT, skiff_z)))
                      @ Matrix.Rotation(math.radians(90), 4, "Z"))
scenery.append(skiff)
# The berth fittings, placed as their own doc says: origin on the deck top
# at the face, level with the slot; their +X (inboard) is crew -Z, their
# +Z (toward the bow) is crew +X.
before = set(bpy.data.objects)
bpy.ops.import_scene.gltf(filepath=os.path.join(MODELS, "harbor/crosswind-berth-fittings.glb"))
fittings = [o for o in bpy.data.objects if o not in before and o.type == "MESH"]
place = Matrix.Translation(to_b((-ALONG, 0., EDGE))) @ Matrix.Rotation(math.radians(90), 4, "Z")
for o in [o for o in bpy.data.objects if o not in before and o.parent is None]:
    o.matrix_world = place @ o.matrix_world
bpy.context.view_layer.update()
FIT_TREES, FIT_NAMES = [], []
for o in fittings:
    FIT_NAMES.append(o.name)
    me = o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    FIT_TREES.append(BVHTree.FromPolygons([o.matrix_world @ v.co for v in me.vertices],
                                          [list(p.vertices) for p in me.polygons]))
def clearance(points):
    """Nearest approach of `points` to the berth fittings: (metres, part,
    point index)."""
    best = (9., None, None)
    for t, name in zip(FIT_TREES, FIT_NAMES):
        for i, p in enumerate(points):
            hit = t.find_nearest(p, 0.5)
            if hit[0] is not None and hit[3] < best[0]:
                best = (hit[3], name, i)
    return best

# ---------------------------------------------------------------- checks
for kind, c in crew.items():
    rig, pb = c["rig"], c["pb"]
    rig.animation_data.action = c["action"]
    for tr in rig.animation_data.nla_tracks:
        tr.mute = True
    hand, foot, low, toe = 0., 0., 9., -9.
    body_gap, basket_gap = (9., None, None, None), (9., None, None, None)
    names = {g.index: g.name for g in c["body"].vertex_groups}
    owner = [names[max(v.groups, key=lambda e: e.weight).group] if len(v.groups) else "?"
             for v in c["body"].data.vertices]
    for f in range(c["frames"] + 1):
        sc.frame_set(f)
        bpy.context.view_layer.update()
        for s in "LR":
            if pb["hand." + s].constraints["reach"].influence > 0.99:
                hand = max(hand, (pb["hand." + s].tail - pb["ik_hand." + s].head).length)
            foot = max(foot, (pb["foot." + s].head - pb["ik_foot." + s].head).length)
            toe = max(toe, -pb["foot." + s].tail.y)
        deps = bpy.context.evaluated_depsgraph_get()
        ev = c["body"].evaluated_get(deps)
        pts = [ev.matrix_world @ v.co for v in ev.data.vertices]
        low = min(low, min(p.z for p in pts if -p.y < EDGE))
        bk = c["props"]["basket"].evaluated_get(deps)
        d, part, i = clearance(pts)
        if d < body_gap[0]:
            body_gap = (d, part, owner[i], f)
        d, part, i = clearance([bk.matrix_world @ v.co for v in bk.data.vertices])
        if d < basket_gap[0]:
            basket_gap = (d, part, "basket", f)
    report[kind].update(hand_ik_gap_m=round(hand, 3), foot_ik_gap_m=round(foot, 3),
                        lowest_vertex_over_deck_m=round(low, 3), toe_ahead_max_m=round(toe, 3),
                        body_to_berth_fittings_min=[round(body_gap[0], 3), *body_gap[1:]],
                        basket_to_berth_fittings_min=[round(basket_gap[0], 3), *basket_gap[1:]])
    rig.animation_data.action = None
    for tr in rig.animation_data.nla_tracks:
        tr.mute = False
print("CHECKS", json.dumps(report))

# ---------------------------------------------------------------- provenance
for kind, c in crew.items():
    ob = c["rig"]
    ob["provenance"] = ("Original Isle of Tango geometry: the %s() body from scripts/blender-cast.py and "
                        "the fish_basket mesh from models/tango/tools; skinned, fitted to the Crosswind "
                        "Harbor pier edge and animated by scripts/blender-crosswind-handoff.py (on the "
                        "scripts/blender-skiff-crew.py tools). No imported third-party, generated, "
                        "scanned or textured parts." % kind)
    ob["space"] = ("metres; +Y up; faces +Z; feet on y=0 = the deck's walking surface; origin is the "
                   "handoff station %.2f m back from the berth-side deck edge, facing the moored skiff; "
                   ".R / grip.R is +X" % EDGE)
    ob["scale"] = ("1 unit = 1 m at the preview's base cast scale; standing height %.2f m; the basket "
                   "is fish_basket.glb at scale 1 (0.60 x 0.45 x 0.40 m)" % c["top"])
    ob["deck"] = json.dumps({"edge_z": EDGE, "slab_m": SLAB, "slot_x": -ALONG, "face_gear_m": FACE_GEAR,
                             "piles_x": [round(-ALONG - POST_Z, 2), round(-ALONG + POST_Z, 2)], "skiff_centre_z": round(skiff_z, 2)})
    ob["station_at_crosswind"] = json.dumps({
        "translation": [round(-BERTH_X - DECK_HALF + EDGE, 3), "deck_top()", ALONG], "yaw_deg": -90.0,
        "frame": "the berth slot from Piers::crosswind_slots (pier axis x - 5, berth z): put this node "
                 "at slot + translation (x, z), on the deck top, turned so +Z faces -X (the skiff); "
                 "the node then stands between the slot's two mooring posts (slot z +/- 1.85), on the bow "
                 "side of the berth fittings' boarding ladder (slot z +/- 0.24)"})
    ob["clips"] = json.dumps({CLIP: {"frames": c["frames"], "fps": K["FPS"], "loop": False,
                                     "hold": list(HOLD), "basket_arrives": 24, "basket_set_down": HOLD[1]}})
    ob["props"] = json.dumps({"prop.basket": "models/tango/tools/fish_basket.glb (centred, scale 1)"})
    if kind == "human":
        ob["retarget"] = json.dumps({
            "about": "CatchHandoff sampled every 2 frames for rigid-part Preview residents. turn: "
                     "stance yaw in degrees (+ toward .R). hip_drop: pelvis drop over standing hip "
                     "height. trunk_pitch: forward lean in degrees. arm_r/arm_l: [activity::Arm angle "
                     "in radians (negative raises the arm forward), shoulder-to-hand over arm length]. "
                     "grip: 0 free, 1 holding. basket: station-frame x, y, z of its centre and yaw in "
                     "degrees; positions belong to the deck, so keep them unscaled.",
            "hip_m": round(c["pelvis"].z, 3), "shoulder_m": round(c["shoulder"]["R"].z, 3),
            "rows": c["retarget"]})
    c["body"]["paint"] = json.dumps(c["order"])

# ---------------------------------------------------------------- export
if GLB:
    # The fittings and tool imports bring their own (empty) scenes. Drop
    # them so the rig is scene 0, which is where Preview's
    # GltfAssetLabel::Scene(0) looks.
    for s in [s for s in bpy.data.scenes if s != sc]:
        bpy.data.scenes.remove(s)
    bpy.ops.object.select_all(action="DESELECT")
    for c in crew.values():
        for ob in (c["rig"], c["body"], *c["props"].values()):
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
    def solo(kind):
        for k, c in crew.items():
            for ob in (c["rig"], c["body"], *c["props"].values()):
                ob.hide_render = k != kind
    def still(c, f):
        for tr in c["rig"].animation_data.nla_tracks:
            tr.mute = True
        c["rig"].animation_data.action = c["action"]
        sc.frame_set(f)
        bpy.context.view_layer.update()
    DEBUG = opt("--debug")  # kind:frame,... front views only, for fitting work
    if DEBUG:
        for item in DEBUG.split(","):
            kind, f = item.split(":")
            solo(kind)
            still(crew[kind], int(f))
            cam = cast["camera"]("cam", (-0.15, 0.35, 1.0), (-0.2, 0.5, 0.4), 2.4)
            cast["shot"](f"{RENDERS}/dbg-{kind}-{f}.png", cam, False, (600, 600))
            bpy.data.objects.remove(cam)
        raise SystemExit(0)
    beats = (6, 24, 32, 46, 60, 80, 94, 124)
    rows = []
    for kind, c in crew.items():
        solo(kind)
        row = []
        for f in beats:
            still(c, f)
            cam = cast["camera"]("cam", (-0.95, 0.42, 0.55), (0.1, 0.55, 0.2), 3.0)
            path = f"{RENDERS}/{kind}-{f:03d}.png"
            cast["shot"](path, cam, False, (480, 480))
            bpy.data.objects.remove(cam)
            row.append(path)
        rows.append(row)
    cast["sheet"](f"{RENDERS}/sheet.png", rows)
    # Hero: the human lifting the basket in over the edge, the skiff below.
    solo("human")
    still(crew["human"], 46)
    cam = cast["camera"]("cam", (-0.85, 0.34, 0.75), (0.3, -1.5, 1.5), 7.6)
    cast["shot"](f"{RENDERS}/hero.png", cam, False, (1200, 900))
    bpy.data.objects.remove(cam)
    still(crew["human"], 32)
    cam = cast["camera"]("cam", (-1.0, 0.25, 0.0), (0.0, 0.5, 0.4), 2.8)
    cast["shot"](f"{RENDERS}/side-take.png", cam, False, (800, 800))
    bpy.data.objects.remove(cam)
