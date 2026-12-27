# The stand's road pickup (sim_preview/src/lifts.rs): a two-tone crew cab
# with the back seats out, a stake-sided bed, a roof rack and a spare.
# Nose along Blender -Y (glTF +Z); origin on the ground under the back of
# the cab, so the bed runs from y=0 to y=2.45 and sim_core::lifts::seat_offset
# places sit inside it. Writes road_pickup.glb to BLENDER_MCP_OUTPUT.
import bpy, os, math
OUT = os.environ["BLENDER_MCP_OUTPUT"]
bpy.ops.wm.read_factory_settings(use_empty=True)

def srgb(h):
    c = [((h >> s) & 255) / 255 for s in (16, 8, 0)]
    return tuple(((x + 0.055) / 1.055) ** 2.4 if x > 0.04045 else x / 12.92 for x in c)

def mat(name, h, rough=0.8, metal=0.0):
    m = bpy.data.materials.new(name); m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*srgb(h), 1)
    b.inputs["Roughness"].default_value = rough; b.inputs["Metallic"].default_value = metal
    return m

TEAL = mat("body_teal", 0x2f7f78, 0.6); CREAM = mat("body_cream", 0xe6d3a8, 0.65)
RUST = mat("rust", 0x8a4a2a, 0.95); PRIMER = mat("primer_door", 0xa8473a, 0.85)
DARK = mat("dark", 0x1f2224, 0.9); TYRE = mat("tyre", 0x17181a, 0.95)
HUB = mat("hub", 0xd9c79a, 0.6); GLASS = mat("glass", 0x4a6670, 0.25)
WOOD = mat("wood", 0x9a7446, 0.9); WOOD2 = mat("wood_dark", 0x775632, 0.9)
STEEL = mat("steel", 0x70777a, 0.5, 0.6); LAMP = mat("lamp", 0xf4e7b0, 0.3); RED = mat("tail", 0xb7362c, 0.4)
parts = []

def box(name, size, loc, m, bevel=0.03, rot=(0, 0, 0), taper=None):
    bpy.ops.mesh.primitive_cube_add(size=1, location=loc, rotation=rot)
    o = bpy.context.object; o.name = name; o.scale = size
    bpy.ops.object.transform_apply(scale=True)
    if taper:  # (top scale x, top scale y, top shift y)
        for v in o.data.vertices:
            if v.co.z > 0:
                v.co.x *= taper[0]; v.co.y = v.co.y * taper[1] + taper[2]
    if bevel:
        b = o.modifiers.new("b", "BEVEL"); b.width = bevel; b.segments = 2
        bpy.ops.object.modifier_apply(modifier="b")
    o.data.materials.append(m); parts.append(o); return o

def cyl(name, r, d, loc, m, axis='X', verts=20, bevel=0.0):
    rot = (0, math.pi / 2, 0) if axis == 'X' else ((math.pi / 2, 0, 0) if axis == 'Y' else (0, 0, 0))
    bpy.ops.mesh.primitive_cylinder_add(radius=r, depth=d, vertices=verts, location=loc, rotation=rot)
    o = bpy.context.object; o.name = name
    if bevel:
        b = o.modifiers.new("b", "BEVEL"); b.width = bevel; b.segments = 2; b.angle_limit = math.radians(40)
        bpy.ops.object.modifier_apply(modifier="b")
    o.data.materials.append(m); parts.append(o); return o

W = 1.86
box("chassis", (1.1, 4.7, 0.16), (0, 0.1, 0.52), DARK, 0.02)
# The bed: boards at 0.72, low steel sides, stake rails above them.
box("bed_floor", (W, 2.5, 0.08), (0, 1.2, 0.68), WOOD2, 0.015)
for i in range(6):
    box(f"plank{i}", (0.27, 2.46, 0.02), (-0.72 + i * 0.288, 1.2, 0.725), WOOD if i % 2 else WOOD2, 0.006)
for s in (-1, 1):
    box(f"side{s}", (0.06, 2.5, 0.34), (s * (W / 2 - 0.03), 1.2, 0.89), TEAL, 0.015)
    box(f"side_rust{s}", (0.065, 0.7, 0.1), (s * (W / 2 - 0.03), 1.9 if s > 0 else 0.6, 0.78), RUST, 0.01)
    for k, y in enumerate((0.12, 0.9, 1.68, 2.38)):
        box(f"stake{s}{k}", (0.07, 0.07, 0.62), (s * (W / 2 - 0.03), y, 1.3), WOOD2, 0.01)
    box(f"rail_a{s}", (0.04, 2.4, 0.11), (s * (W / 2 - 0.03), 1.25, 1.24), WOOD, 0.01)
    box(f"rail_b{s}", (0.04, 2.4, 0.11), (s * (W / 2 - 0.03), 1.25, 1.50), WOOD if s > 0 else WOOD2, 0.01)
    box(f"flare{s}", (0.12, 1.0, 0.1), (s * (W / 2 + 0.02), 1.55, 0.98), TEAL, 0.03)
box("headboard", (W, 0.06, 0.5), (0, 0.0, 0.97), TEAL, 0.015)
box("tailgate", (W - 0.1, 0.05, 0.32), (0, 2.46, 0.88), CREAM, 0.015)
box("tail_rust", (0.6, 0.055, 0.1), (0.3, 2.462, 0.78), RUST, 0.01)
box("bumper_r", (W, 0.1, 0.12), (0, 2.52, 0.55), STEEL, 0.02)
for s in (-1, 1):
    box(f"taillamp{s}", (0.1, 0.04, 0.16), (s * 0.84, 2.49, 0.9), RED, 0.01)
    box(f"mudflap{s}", (0.36, 0.02, 0.3), (s * 0.74, 2.12, 0.42), DARK, 0.005)
# The cab: teal below, cream above, one door from another truck.
box("cab_lower", (W, 1.8, 0.62), (0, -0.9, 0.93), TEAL, 0.06)
box("cab_upper", (W - 0.08, 1.62, 0.66), (0, -0.86, 1.55), CREAM, 0.07, taper=(0.9, 0.86, 0.04))
box("roof", (W - 0.2, 1.5, 0.06), (0, -0.83, 1.9), CREAM, 0.025)
box("door_l", (0.03, 0.86, 0.56), (-(W / 2 + 0.005), -1.15, 0.94), PRIMER, 0.012)
box("door_r", (0.03, 0.86, 0.56), ((W / 2 + 0.005), -1.15, 0.94), TEAL, 0.012)
for s in (-1, 1):
    box(f"handle{s}", (0.03, 0.12, 0.03), (s * (W / 2 + 0.025), -0.85, 1.1), STEEL, 0.006)
    box(f"win_f{s}", (0.03, 0.62, 0.4), (s * (W / 2 - 0.075), -1.15, 1.56), GLASS, 0.01)
    box(f"win_r{s}", (0.03, 0.5, 0.4), (s * (W / 2 - 0.075), -0.42, 1.56), GLASS, 0.01)
    box(f"mirror_arm{s}", (0.22, 0.03, 0.03), (s * (W / 2 + 0.1), -1.62, 1.36), DARK, 0.005)
    box(f"mirror{s}", (0.03, 0.1, 0.2), (s * (W / 2 + 0.2), -1.62, 1.42), DARK, 0.008)
    box(f"sill{s}", (0.1, 1.5, 0.06), (s * (W / 2 + 0.03), -0.85, 0.56), STEEL, 0.015)
box("windscreen", (W - 0.34, 0.03, 0.46), (0, -1.60, 1.56), GLASS, 0.01, rot=(math.radians(-12), 0, 0))
box("rear_window", (W - 0.5, 0.03, 0.36), (0, -0.11, 1.58), GLASS, 0.01)
box("nose", (W - 0.06, 1.0, 0.5), (0, -2.25, 0.9), TEAL, 0.07, taper=(0.94, 0.92, 0.0))
box("bonnet_patch", (0.7, 0.5, 0.02), (0.3, -2.3, 1.155), RUST, 0.008)
box("grille", (1.1, 0.05, 0.3), (0, -2.76, 0.92), CREAM, 0.015)
for i in range(5):
    box(f"slat{i}", (1.0, 0.06, 0.025), (0, -2.765, 0.81 + i * 0.055), DARK, 0.004)
for s in (-1, 1):
    cyl(f"headlamp{s}", 0.12, 0.08, (s * 0.72, -2.76, 0.95), LAMP, 'Y', 16, 0.01)
    cyl(f"lamp_ring{s}", 0.145, 0.05, (s * 0.72, -2.745, 0.95), STEEL, 'Y', 16, 0.008)
    box(f"fender{s}", (0.14, 1.0, 0.12), (s * (W / 2 + 0.02), -2.1, 0.98), TEAL, 0.035)
box("bumper_f", (W + 0.04, 0.12, 0.16), (0, -2.84, 0.56), STEEL, 0.025)
box("winch", (0.4, 0.16, 0.14), (0, -2.9, 0.6), DARK, 0.02)
# Roof rack, the spare and a crate nobody has claimed.
for s in (-1, 1):
    box(f"rack_rail{s}", (0.035, 1.4, 0.035), (s * 0.72, -0.83, 2.06), STEEL, 0.008)
    for k, y in enumerate((-1.45, -0.83, -0.2)):
        box(f"rack_leg{s}{k}", (0.03, 0.03, 0.14), (s * 0.72, y, 1.99), STEEL, 0.005)
for k, y in enumerate((-1.45, -1.03, -0.6, -0.2)):
    box(f"rack_bar{k}", (1.47, 0.03, 0.03), (0, y, 2.05), STEEL, 0.006)
cyl("spare", 0.4, 0.24, (-0.2, -0.95, 2.2), TYRE, 'Z', 20, 0.05)
cyl("spare_hub", 0.2, 0.25, (-0.2, -0.95, 2.2), HUB, 'Z', 12, 0.02)
box("rack_crate", (0.5, 0.4, 0.26), (0.42, -0.42, 2.2), WOOD, 0.015)
for s in (-1, 1):
    for k, y in enumerate((-2.05, 1.55)):
        cyl(f"tyre{s}{k}", 0.46, 0.3, (s * 0.8, y, 0.46), TYRE, 'X', 22, 0.06)
        cyl(f"hub{s}{k}", 0.22, 0.32, (s * 0.8, y, 0.46), HUB if not (s > 0 and k == 1) else RUST, 'X', 12, 0.02)
cyl("exhaust", 0.035, 0.9, (-0.86, -0.06, 1.55), DARK, 'Z', 10)
box("jerry", (0.34, 0.14, 0.44), (0.55, 0.11, 0.98), PRIMER, 0.03)

bpy.ops.object.select_all(action='DESELECT')
for o in parts:
    o.select_set(True)
bpy.context.view_layer.objects.active = parts[0]
bpy.ops.object.join()
truck = bpy.context.object; truck.name = "road_pickup"
bpy.ops.object.shade_flat()
bpy.ops.export_scene.gltf(filepath=os.path.join(OUT, "road_pickup.glb"), export_format='GLB', use_selection=True, export_apply=True)
