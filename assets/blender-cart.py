import bpy, math, os, random
from mathutils import Matrix, Vector, Euler
OUT = os.environ["BLENDER_MCP_OUTPUT"]
bpy.ops.wm.read_factory_settings(use_empty=True)
_m = {}
def srgb(c):
    c/=255.0
    return c/12.92 if c<=0.04045 else ((c+0.055)/1.055)**2.4
def mat(h, rough=0.85, metal=0.0):
    k=(h,rough,metal)
    if k in _m: return _m[k]
    m=bpy.data.materials.new("rw_%06x"%h); m.use_nodes=True
    b=m.node_tree.nodes["Principled BSDF"]
    col=(srgb(h>>16&255),srgb(h>>8&255),srgb(h&255),1)
    b.inputs["Base Color"].default_value=col; b.inputs["Roughness"].default_value=rough; b.inputs["Metallic"].default_value=metal
    m.diffuse_color=col; _m[k]=m; return m
parts=[]
# game frame helper: g(x,y,z) game (x right, y up, z forward) -> blender (x, -z, y)
def G(x,y,z): return Vector((x,-z,y))
def box(c, s, h, rot=(0,0,0), bevel=0.012):
    bpy.ops.mesh.primitive_cube_add(size=1, location=G(*c))
    o=bpy.context.object; o.scale=(s[0], s[2], s[1]); o.rotation_euler=Euler((rot[0], -rot[2], rot[1]))  # rot about game x, y(up), z
    o.data.materials.append(mat(h) if isinstance(h,int) else h)
    if bevel:
        md=o.modifiers.new("b","BEVEL"); md.width=bevel; md.segments=1
    parts.append(o); return o
def cyl(c, r, length, h, axis='x', verts=20, bevel=0.0):
    bpy.ops.mesh.primitive_cylinder_add(vertices=verts, radius=r, depth=length, location=G(*c))
    o=bpy.context.object
    if axis=='x': o.rotation_euler=Euler((0, math.pi/2, 0))
    elif axis=='z': o.rotation_euler=Euler((math.pi/2,0,0))
    o.data.materials.append(mat(h) if isinstance(h,int) else h)
    if bevel:
        md=o.modifiers.new("b","BEVEL"); md.width=bevel; md.segments=1
    parts.append(o); return o
def torus(c, R, r, h, axis='x'):
    bpy.ops.mesh.primitive_torus_add(major_radius=R, minor_radius=r, major_segments=24, minor_segments=8, location=G(*c))
    o=bpy.context.object
    if axis=='x': o.rotation_euler=Euler((0, math.pi/2, 0))
    o.data.materials.append(mat(h)); parts.append(o); return o
def finish(name):
    global parts
    bpy.ops.object.select_all(action='DESELECT')
    for o in parts:
        o.select_set(True)
    bpy.context.view_layer.objects.active=parts[0]
    for o in parts:
        bpy.context.view_layer.objects.active=o
        for md in list(o.modifiers):
            bpy.ops.object.modifier_apply(modifier=md.name)
    bpy.context.view_layer.objects.active=parts[0]
    bpy.ops.object.join()
    o=bpy.context.object; o.name=name
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    bpy.ops.object.shade_flat()
    bpy.ops.export_scene.gltf(filepath=os.path.join(OUT,name+".glb"), export_format="GLB", use_selection=True, export_yup=True, export_apply=True)
    parts=[]
    return o

WOOD=0x7a5a40; WOOD2=0x8c6b4c; DARK=0x4a3a2c; IRON=0x2d3134; TEAL=0x4f7672; OX=0x9a4a35; STONE=0x4b4f55; STONE2=0x5d6168; STONE3=0x3c4046; TARP=0x6c7a4a; ROPE=0xc9b78a; CABLE=0x23262a; COPPER=0x9a5a36
AX=0.40   # axle height = wheel radius
# ---- hand cart body: origin on ground under axle, +Z forward (away from hauler)
bed_y=AX+0.10
# bed planks
for i,x in enumerate([-0.30,-0.10,0.10,0.30]):
    box((x,bed_y,0.12),(0.195,0.04,1.30), WOOD if i%2 else WOOD2)
# side rails (low, slatted, splayed) painted teal, worn
for s in (-1,1):
    box((s*0.42,bed_y+0.17,0.12),(0.035,0.30,1.30), TEAL, rot=(0,0,-s*0.10))
    box((s*0.435,bed_y+0.33,0.12),(0.06,0.04,1.36), DARK, rot=(0,0,-s*0.10))
# head board (front) taller, tail board lower
box((0,bed_y+0.20,0.77),(0.86,0.38,0.035), TEAL)
box((0,bed_y+0.40,0.77),(0.92,0.045,0.06), DARK)
box((0,bed_y+0.10,-0.53),(0.82,0.18,0.035), OX)
# under frame + axle blocks
for s in (-1,1):
    box((s*0.30,bed_y-0.06,0.12),(0.07,0.08,1.36), DARK)
    box((s*0.30,AX+0.01,0.0),(0.09,0.10,0.16), IRON)
cyl((0,AX,0),0.028,1.16,IRON,'x',12)
# shafts: from frame back and up to the hands, with a cross bar
for s in (-1,1):
    box((s*0.36,bed_y+0.115,-1.05),(0.055,0.055,1.12), WOOD2, rot=(-0.19,0,0))
cyl((0,bed_y+0.225,-1.60),0.03,0.86,DARK,'x',10)
for s in (-1,1):
    cyl((s*0.40,bed_y+0.225,-1.60),0.04,0.10,OX,'x',10)
# prop leg under the tail so it stands level when set down
for s in (-1,1):
    box((s*0.30,0.23,-0.44),(0.05,0.46,0.05), DARK, rot=(0.12,0,0))
box((0,0.03,-0.47),(0.66,0.05,0.07), DARK)
# iron corner straps + a tin plate
for s in (-1,1):
    box((s*0.42,bed_y+0.2,0.775),(0.05,0.36,0.045), IRON, bevel=0)
box((0,bed_y+0.22,0.792),(0.22,0.12,0.008), 0xd9cfb5, bevel=0)
finish("hand_cart")

# ---- wheel: origin at centre, axis X
torus((0,0,0),0.37,0.032,IRON)
torus((0,0,0),0.335,0.03,WOOD2)
cyl((0,0,0),0.075,0.14,DARK,'x',12)
cyl((0,0,0),0.03,0.17,IRON,'x',8)
for k in range(8):
    a=k*math.pi/4
    o=box((0,math.sin(a)*0.19,math.cos(a)*0.19),(0.035,0.035,0.30), WOOD if k%2 else WOOD2, rot=(-a,0,0), bevel=0)
# one spoke painted so the turn reads
box((0,0.19,0),(0.04,0.30,0.04), OX, rot=(0,0,0), bevel=0)
finish("cart_wheel")

# ---- stone load: sits on bed; origin at bed surface centre (game y=0 is bed top)
random.seed(4)
spots=[(-0.22,0.09,0.50),(0.20,0.10,0.45),(0.0,0.08,0.10),(-0.24,0.10,-0.22),(0.22,0.09,-0.18),(-0.05,0.27,0.36),(0.12,0.26,-0.05),(-0.14,0.25,-0.02),(0.02,0.42,0.16)]
for i,(x,y,z) in enumerate(spots):
    s=(random.uniform(0.26,0.40),random.uniform(0.16,0.22),random.uniform(0.26,0.38))
    box((x,y,z+0.12),s,[STONE,STONE2,STONE3][i%3],rot=(random.uniform(-0.2,0.2),random.uniform(0,3),random.uniform(-0.2,0.2)),bevel=0.03)
finish("cart_load_stone")

# ---- bundle load: sacks under a lashed tarp
box((0,0.17,0.12),(0.70,0.34,1.10),TARP,bevel=0.09)
box((0,0.40,0.02),(0.52,0.2,0.70),TARP,rot=(0.05,0.1,0),bevel=0.08)
for z in (-0.25,0.12,0.5):
    box((0,0.18,z),(0.74,0.37,0.03),ROPE,bevel=0)
box((0.2,0.54,0.3),(0.3,0.12,0.42),0xcdbf9a,rot=(0,0.5,0.1),bevel=0.05)
finish("cart_load_bundle")

# ---- cable drum: axis X, origin at centre
for s in (-1,1):
    cyl((s*0.17,0,0),0.30,0.035,WOOD2,'x',20)
    cyl((s*0.195,0,0),0.07,0.02,IRON,'x',10)
    box((s*0.192,0.15,0),(0.012,0.22,0.06),DARK,bevel=0)
    box((s*0.192,-0.1,0.12),(0.012,0.06,0.2),OX,bevel=0)
cyl((0,0,0),0.21,0.30,CABLE,'x',20)
for x in (-0.1,-0.03,0.04,0.11):
    torus((x,0,0),0.212,0.022,CABLE)
torus((0.075,0,0),0.214,0.02,COPPER)
finish("cable_drum")

# preview render
import glob
bpy.ops.wm.read_factory_settings(use_empty=True)
def imp(name, loc, rot=(0,0,0)):
    bpy.ops.import_scene.gltf(filepath=os.path.join(OUT,name+".glb"))
    o=bpy.context.selected_objects[0]; o.location=loc; o.rotation_euler=rot; return o
imp("hand_cart",(0,0,0)); imp("cart_wheel",(-0.58,0,0.40)); imp("cart_wheel",(0.58,0,0.40),(0.6,0,0)); imp("cart_load_stone",(0,0,0.52))
imp("hand_cart",(2.3,0,0)); imp("cart_wheel",(2.3-0.58,0,0.40)); imp("cart_wheel",(2.3+0.58,0,0.40)); imp("cart_load_bundle",(2.3,0,0.52))
imp("cable_drum",(-1.7,0,0.30))
bpy.ops.mesh.primitive_plane_add(size=30); bpy.context.object.data.materials.append(mat(0x8a8a6a))
bpy.ops.object.light_add(type='SUN', location=(3,-3,6)); bpy.context.object.data.energy=3.5; bpy.context.object.rotation_euler=(0.7,0.2,0.5)
bpy.ops.object.camera_add(location=(4.6,3.8,2.6)); cam=bpy.context.object
d=Vector((0.4,0,0.5))-cam.location; cam.rotation_euler=d.to_track_quat('-Z','Y').to_euler(); bpy.context.scene.camera=cam; cam.data.lens=38
sc=bpy.context.scene; sc.render.engine='CYCLES'; sc.cycles.samples=24; sc.render.resolution_x=1100; sc.render.resolution_y=620
sc.world=bpy.data.worlds.new("w"); sc.world.use_nodes=True; sc.world.node_tree.nodes["Background"].inputs[0].default_value=(0.6,0.7,0.8,1); sc.world.node_tree.nodes["Background"].inputs[1].default_value=0.8
sc.render.filepath=os.path.join(OUT,"cart.png"); bpy.ops.render.render(write_still=True)
print(os.listdir(OUT))
