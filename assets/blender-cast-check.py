# Renders a seamless design of blender-cast.py standing, striding, seated and
# reaching, so its skin can be judged bent before it goes into the game.
#
#   CAST_ONLY=wolf blender --background --python assets/blender-cast-check.py
#
# The bends are worked out here exactly as the game does them: each vertex
# follows up to four joints by the shares stored in its two UV layers.
# Writes cast-check.png to $BLENDER_MCP_OUTPUT (or the working directory).
import bpy, math, os
from mathutils import Matrix, Vector

HERE = os.environ.get("BLENDER_MCP_ASSETS") or os.path.dirname(os.path.abspath(__file__))
cast = {"__name__": "cast"}
exec(compile(open(os.path.join(HERE, "blender-cast.py")).read(), "blender-cast.py", "exec"), cast)
to_b, to_fig = cast["to_b"], cast["to_fig"]


def about(pivot, angle, axis="X"):
    """A turn about a joint, in figure space (x left, y up, z forward)."""
    t = Matrix.Translation(Vector(pivot))
    return t @ Matrix.Rotation(angle, 4, axis) @ t.inverted()


def joints(rest, pose):
    """World matrices of the fifteen joints for `pose`, a dict of angles."""
    m = [Matrix.Identity(4) for _ in rest]
    m[1] = about((0, rest[3][1] + 0.14, 0), pose.get("chest", 0.0))
    m[2] = m[1] @ about(rest[2], pose.get("head", 0.0))
    for i, side in ((3, "l"), (7, "r")):
        chain = Matrix.Identity(4)
        for k, name in enumerate(("hip", "knee", "hock", "pad")):
            chain = chain @ about(rest[i + k], pose.get(name + "_" + side, 0.0))
            m[i + k] = chain
    for i, side in ((11, "l"), (13, "r")):
        m[i] = m[1] @ about(rest[i], pose.get("arm_" + side, 0.0)) @ about(rest[i], pose.get("out_" + side, 0.0), "Z")
        m[i + 1] = m[i] @ about(rest[i + 1], pose.get("elbow_" + side, 0.0))
    return m


POSES = [
    ("standing", {}),
    ("stride", dict(hip_l=-0.52, knee_l=0.5, hock_l=-0.25, hip_r=0.42, knee_r=0.25, hock_r=-0.3, pad_r=0.5,
                    arm_l=0.45, elbow_l=-0.35, arm_r=-0.5, elbow_r=-0.5, chest=0.04)),
    ("seated", dict(hip_l=-1.32, knee_l=1.32, hip_r=-1.32, knee_r=1.32, arm_l=-0.35, elbow_l=-0.6,
                    arm_r=-0.35, elbow_r=-0.6)),
    ("reach", dict(arm_r=-1.9, elbow_r=-0.2, arm_l=-0.9, elbow_l=-1.1, out_l=0.25, head=-0.2, hip_l=0.1, hip_r=-0.1)),
]


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    key = (os.environ.get("CAST_ONLY") or "wolf").split(",")[0]
    d = cast["DESIGNS"][key]
    pieces, objects, facts = cast["figure"](key, d)
    d = pieces["body"].rig.d
    rest = pieces["body"].rig.rest()
    body = objects["body"]
    layers = [body.data.uv_layers["skin0"], body.data.uv_layers["skin1"]]
    shares = {}
    for loop in body.data.loops:
        (a, b), (c, e) = layers[0].data[loop.index].uv, layers[1].data[loop.index].uv
        shares[loop.vertex_index] = [(int(v), min(1.0, max(0.0, (v - int(v) - 0.25) * 2))) for v in (a, 1 - b, c, 1 - e)]
    turns = (0.0, 0.75, 1.5708, 3.1416)
    x = 0.0
    for row, (name, pose) in enumerate(POSES):
        m = joints(rest, pose)
        bent = body.data.copy()
        for v in bent.vertices:
            p = Vector(to_fig(v.co))
            q = Vector()
            for j, share in shares[v.index]:
                q += (m[j] @ p) * share
            v.co = to_b(q)
        for col, turn in enumerate(turns):
            place = Matrix.Translation((col * 1.3, 0, -row * 2.4)) @ Matrix.Rotation(turn, 4, "Z")
            ob = bpy.data.objects.new(name, bent)
            bpy.context.scene.collection.objects.link(ob)
            ob.matrix_world = place
            for part, joint in (("head", 2), ("tail", 0)):
                if part not in objects:
                    continue
                twin = objects[part].copy()
                bpy.context.scene.collection.objects.link(twin)
                # Blender's axes: figure (x, y, z) is (x, -z, y) there.
                fig = Matrix(((1, 0, 0, 0), (0, 0, -1, 0), (0, 1, 0, 0), (0, 0, 0, 1)))
                twin.matrix_world = place @ fig @ m[joint] @ fig.inverted() @ objects[part].matrix_world
    for ob in objects.values():
        ob.hide_render = True
    sc = bpy.context.scene
    cam = bpy.data.cameras.new("c")
    co = bpy.data.objects.new("c", cam)
    sc.collection.objects.link(co)
    cam.type = "ORTHO"
    rows = int(os.environ.get("CAST_ROWS", len(POSES)))
    first = int(os.environ.get("CAST_ROW", 0))
    cam.ortho_scale = 5.4
    co.location = (1.95, -12, 1.05 - 2.4 * (first + (rows - 1) / 2))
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
    sc.render.resolution_x = 1800
    sc.render.resolution_y = int(1800 * 2.4 * rows / 5.4)
    sc.render.filepath = os.path.join(os.environ.get("BLENDER_MCP_OUTPUT", "."), "cast-check.png")
    bpy.ops.render.render(write_still=True)


main()
