"""Build small, original, story-bearing Tango household objects.

Run with:
  blender -b --factory-startup -P scripts/blender-fungus-objects.py -- OUTPUT_DIR

Each GLB is a complete, independent scene in metres, with its resting contact
plane at Z=0. The forms are intentionally low-poly but materially legible at
small Preview scale. No external images, fonts, or assets are used.
"""
from __future__ import annotations

import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector


def reset():
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete(use_global=False)
    for data in (bpy.data.meshes, bpy.data.curves, bpy.data.materials):
        for item in list(data):
            if item.users == 0:
                data.remove(item)


def mat(name, color, rough=0.8, metallic=0.0):
    m = bpy.data.materials.new(name)
    m.diffuse_color = (*color, 1)
    m.use_nodes = True
    bsdf = m.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = (*color, 1)
    bsdf.inputs["Roughness"].default_value = rough
    bsdf.inputs["Metallic"].default_value = metallic
    return m


def mesh(name, verts, faces, materials, face_mats=None):
    data = bpy.data.meshes.new(name)
    data.from_pydata(verts, [], faces)
    data.materials.clear()
    for material in materials:
        data.materials.append(material)
    data.update()
    obj = bpy.data.objects.new(name, data)
    bpy.context.collection.objects.link(obj)
    if face_mats:
        for poly, idx in zip(data.polygons, face_mats):
            poly.material_index = idx
    return obj


def ellipsoid(name, loc, scale, material, seg=10, rings=6):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=seg, ring_count=rings, radius=1, location=loc)
    obj = bpy.context.object
    obj.name = name
    obj.scale = scale
    obj.data.materials.append(material)
    return obj


def tube(name, points, radius, material, sides=6):
    """Small faceted tube along polyline, suitable for spectacle rims/arms."""
    pts = [Vector(p) for p in points]
    verts, faces = [], []
    for i, p in enumerate(pts):
        tangent = (pts[min(i + 1, len(pts)-1)] - pts[max(0, i-1)]).normalized()
        ref = Vector((0, 0, 1))
        if abs(tangent.dot(ref)) > 0.9:
            ref = Vector((0, 1, 0))
        u = tangent.cross(ref).normalized()
        v = tangent.cross(u).normalized()
        for j in range(sides):
            a = math.tau * j / sides
            q = p + radius * (math.cos(a) * u + math.sin(a) * v)
            verts.append(tuple(q))
    for i in range(len(pts)-1):
        for j in range(sides):
            a = i*sides+j
            b = i*sides+(j+1)%sides
            faces.append((a,b,b+sides,a+sides))
    faces.extend([tuple(reversed(range(sides))), tuple((len(pts)-1)*sides+j for j in range(sides))])
    return mesh(name, verts, faces, [material])


def woodpiece(name, x0, x1, y, z, radius_y, radius_z, material, facets=9, knot=None):
    # Irregular hand-cut billet with slightly lopsided rings and a few facets.
    rings = [(x0, .78), (x0+.012, .96), (x0+.035, 1.0), (x1-.028, .95), (x1-.008, .8), (x1, .76)]
    verts, faces, mids = [], [], []
    for ri, (x, factor) in enumerate(rings):
        for j in range(facets):
            a = math.tau * j / facets
            irregular = 1 + .06*math.sin(j*5+ri*.8) + .025*math.cos(j*3)
            verts.append((x, y + math.cos(a)*radius_y*factor*irregular,
                          z + math.sin(a)*radius_z*factor*irregular))
    for r in range(len(rings)-1):
        for j in range(facets):
            faces.append((r*facets+j, r*facets+(j+1)%facets,
                          (r+1)*facets+(j+1)%facets, (r+1)*facets+j))
            mids.append(1 if j in (2,3) and r in (1,2,3) else 0)
    faces += [tuple(reversed(range(facets))), tuple((len(rings)-1)*facets+j for j in range(facets))]
    mids += [0, 1]
    obj = mesh(name, verts, faces, [material, mat("fresh hand-cut wood", (.56,.32,.16), .92)], mids)
    if knot:
        ellipsoid(name+" — stubborn knot", (knot, y, z+.003), (.015, radius_y*.42, radius_z*.48),
                  mat("dark resin knot", (.20,.105,.055), .93), 8, 5)
    return obj


def plaque(name, center, length, width, thickness, material):
    # Rounded, low-relief plaque, cut as an eight-sided slab.
    x,y,z = center
    outline=[(-.42,-.5),(.42,-.5),(.5,-.30),(.5,.3),(.42,.5),(-.42,.5),(-.5,.30),(-.5,-.30)]
    verts=[]
    for h in (0, thickness):
        for a,b in outline:
            verts.append((x+a*length,y+b*width,z+h))
    faces=[tuple(reversed(range(8))),tuple(range(8,16))]
    faces += [(i,(i+1)%8,(i+1)%8+8,i+8) for i in range(8)]
    return mesh(name,verts,faces,[material])


# Existing Preview cells are 0.61 m apart; match their current marker footprint.
# If the game-table/cell layout is rescaled, change these two values together.
GAME_X_FOOTPRINT = 0.19
GAME_O_OUTER_DIAMETER = 0.19


def export(name, out):
    bpy.ops.object.select_all(action="SELECT")
    bpy.context.view_layer.objects.active = bpy.context.selected_objects[0]
    bpy.ops.export_scene.gltf(filepath=str(out/(name+".glb")), export_format="GLB",
        export_yup=True, use_selection=True, use_active_scene=True,
        export_cameras=False, export_lights=False, export_apply=True)


def carving(stage, out):
    reset()
    drift=mat("sun-warmed driftwood",(.27,.135,.058),.93)
    edge=mat("fresh pale cut",(.57,.36,.19),.94)
    dark=mat("deep cut shadow",(.055,.026,.012),.98)
    ink=mat("storm-blue inlay",(.035,.16,.20),.78)
    cinnabar=mat("small vermilion maker mark",(.64,.12,.055),.77)
    if stage == "carving-blank":
        # A genuine knot interrupts the intended long curve; faint guide lines.
        woodpiece("knotted driftwood blank",-.082,.082,0,.022,.024,.022,edge,knot=-.018)
        ellipsoid("dark resin knot",(-.018,0,.043),(.025,.016,.006),dark,8,5)
        tube("faint curved guide",[(-.055,-.019,.045),(-.025,-.022,.046),(.008,-.019,.047),(.040,-.014,.044)],.0014,ink,5)
        ellipsoid("pencil start dot",(.049,-.014,.044),(.003,.003,.0015),cinnabar,6,4)
    elif stage == "carving-split":
        # Two halves remain together on the table: the dark jagged seam reads at a glance.
        woodpiece("split prototype — near half",-.082,.082,-.020,.022,.012,.018,edge,knot=-.018)
        woodpiece("split prototype — far half",-.082,.082,.020,.022,.012,.018,edge,knot=-.018)
        # Show the interrupted cut from above as a thin, winding dark cleft.
        tube("open split, dark end grain",[(-.080,0,.033),(-.060,-.001,.037),(-.038,.001,.034),(-.012,-.001,.036),(.016,.001,.034),(.042,-.001,.037),(.080,0,.033)],.0028,dark,5)
        ellipsoid("fresh torn splinter",(.043,-.025,.039),(.020,.005,.003),edge,7,4)
    else:
        # A spare, pale offcut carries a deliberately shallow, readable long-tail motif.
        plaque("shallow relief offcut",(0,0,.006),.15,.060,.014,edge)
        # Dragon-fish: low raised, continuous tapered body and an expressive curled tail.
        tube("incised long-tail sea creature",[(-.060,.002,.024),(-.043,.006,.026),(-.026,.006,.028),(-.008,.003,.029),(.012,-.002,.027),(.032,-.007,.024),(.049,-.006,.022),(.062,.001,.021)],.0040,drift,7)
        ellipsoid("little carved head",(-.060,.002,.025),(.011,.010,.004),drift,8,5)
        ellipsoid("single dark eye",(-.064,-.004,.029),(.0021,.0014,.0013),ink,6,4)
        # Tail is broad and forked, with the small ventral crook retained in silhouette.
        mesh("carved forked tail",[(.055,.000,.022),(.078,.010,.022),(.071,.001,.022),(.080,-.009,.022),(.052,-.005,.022),
             (.055,.000,.024),(.078,.010,.024),(.071,.001,.024),(.080,-.009,.024),(.052,-.005,.024)],
             [(0,1,2,3,4),(5,6,7,8,9)], [drift])
        tube("single swept fin",[(-.023,.005,.029),(-.010,.016,.029),(.003,.004,.029)],.0013,ink,5)
        # Tool marks are short, directional facets rather than decorative noise.
        for i,x in enumerate((-.035,-.018,.000,.018,.035)):
            tube(f"knife facet {i+1}",[(x,-.017,.021),(x+.006,-.017,.022)],.0008,drift,4)
        ellipsoid("maker's vermilion dot",(.062,.021,.021),(.0025,.0025,.001),cinnabar,6,4)
    export(stage,out)


def table_game_token(name, out):
    reset()
    grain=mat("light cedar inlay",(.68,.43,.20),.82)
    teal=mat("sea-glass blue enamel",(.045,.25,.26),.48)
    cinnabar=mat("vermilion lacquer",(.58,.11,.055),.55)
    if name=="table-game-x":
        # Exactly one tactile X token, two low, rounded cedar bars joined at centre.
        def diagonal(angle):
            half=GAME_X_FOOTPRINT/math.sqrt(2)*.98; width=GAME_X_FOOTPRINT*.095; thick=.010
            u=Vector((math.cos(angle),math.sin(angle),0)); v=Vector((-u.y,u.x,0))
            verts=[]
            for z in (.001,.001+thick):
                for a,b in ((-half,-width/2),(half,-width/2),(half,width/2),(-half,width/2)):
                    p=u*a+v*b; verts.append((p.x,p.y,z))
            faces=[(0,3,2,1),(4,5,6,7),(0,1,5,4),(1,2,6,5),(2,3,7,6),(3,0,4,7)]
            mesh("carved cedar X stroke",verts,faces,[cinnabar])
        diagonal(math.pi/4); diagonal(-math.pi/4)
        ellipsoid("tiny sea-glass centre stud",(0,0,.012),(.008,.008,.003),teal,8,5)
    else:
        # One O marker: continuous faceted ring, painted warm cedar and inset teal ticks.
        outer=GAME_O_OUTER_DIAMETER; minor=outer*.064; major=outer/2-minor; base=minor+.001; rings=16; sides=7; verts=[]; faces=[]
        for i in range(rings):
            a=math.tau*i/rings
            for j in range(sides):
                b=math.tau*j/sides
                r=major+minor*math.cos(b)
                verts.append((r*math.cos(a),r*math.sin(a),base+minor*math.sin(b)))
        for i in range(rings):
            for j in range(sides):
                faces.append((i*sides+j,((i+1)%rings)*sides+j,((i+1)%rings)*sides+(j+1)%sides,i*sides+(j+1)%sides))
        mesh("single cedar O ring",verts,faces,[teal])
        # Three tiny warm inlay tabs make the ring legible as a deliberately made piece.
        for i in range(3):
            a=math.tau*i/3
            ellipsoid("cedar rim inlay",(major*math.cos(a),major*math.sin(a),base+minor+.001),(.009,.003,.001),grain,7,4)
    export(name,out)


def crate_box(name, center, size, material):
    x,y,z=center; sx,sy,sz=(v/2 for v in size)
    verts=[(x+dx*sx,y+dy*sy,z+dz*sz) for dx,dy,dz in
          [(-1,-1,-1),(1,-1,-1),(1,1,-1),(-1,1,-1),
           (-1,-1,1),(1,-1,1),(1,1,1),(-1,1,1)]]
    faces=[(0,3,2,1),(4,5,6,7),(0,1,5,4),(1,2,6,5),(2,3,7,6),(3,0,4,7)]
    return mesh(name,verts,faces,[material])


def crate_frame(rope, floats, out):
    variant = "rope" if rope else "floats" if floats else "fittings"
    name={"rope":"bay-rope-crate","floats":"bay-floats-crate","fittings":"bay-fittings-crate"}[variant]
    reset()
    cedar=mat("tar-darkened quay cedar",(.24,.115,.047),.94)
    fresh=mat("worn pale slat edges",(.48,.30,.15),.94)
    inside=mat("sunlit crate floor",(.37,.21,.10),.96)
    teal=mat("sea-glass enamel",(.045,.26,.25),.52)
    orange=mat("buoy orange paint",(.78,.29,.075),.72)
    rope_mat=mat("tarred hemp rope",(.30,.18,.085),.98)
    cord=mat("blue splice twine",(.06,.20,.24),.94)
    steel=mat("salt-dulled galvanized steel",(.31,.37,.36),.42,.60)
    iron=mat("blackened iron fitting",(.075,.085,.078),.5,.68)
    gold=mat("small brass pin",(.66,.43,.15),.36,.58)
    # Match the actual generic dock-cargo body (0.96 x 0.64 x 0.76 m).
    # Open top makes the actual cargo legible from above.
    crate_box("broad crate floor",(0,0,.035),(1.32,.70,.07),inside)
    for x in (-.70,.70):
        for y in (-.35,.35):
            crate_box("square corner post",(x,y,.34),(.10,.10,.68),cedar)
    # Three unevenly gapped courses on all four sides, with a hand-used look.
    for row,z in enumerate((.145,.325,.505)):
        h=.105 if row!=1 else .115
        for y in (-.35,.35):
            crate_box("long side slat",(0,y,z),(1.30,.075,h),cedar if row!=1 else fresh)
        for x in (-.685,.685):
            crate_box("end slat",(x,0,z),(.085,.64,h),cedar if row!=1 else fresh)
    # Leave the top open; nothing should obscure the cargo from the camera.
    # Brass nails are restrained accents, repeated only at the slat corners.
    for z in (.145,.325,.505):
        for x in (-.56,.56):
            for y in (-.392,.392):
                ellipsoid("slat nail",(x,y,z),(.010,.003,.010),gold,7,4)
    if rope:
        # Three substantial horizontal coils of tarred line sit in the crate;
        # the loose end and blue splice identify rope at an ordinary overhead view.
        for layer in range(3):
            r=.19-layer*.018
            pts=[]
            for i in range(33):
                a=math.tau*i/32
                rr=r+.008*math.sin(3*a+layer)
                pts.append((rr*math.cos(a)-.04,rr*math.sin(a),.56+layer*.027))
            tube("neatly laid rope coil",pts,.014,rope_mat,7)
        tube("short rope end",[(.14,.04,.62),(.25,.02,.65),(.33,.08,.62),(.39,.13,.62)],.014,rope_mat,7)
        tube("blue splice whipping",[(.382,.12,.62),(.40,.14,.62),(.415,.155,.62)],.0025,cord,5)
    elif floats:
        # The floats are large enough to distinguish from loose stones and small
        # enough to fit under the crate rim: lacquered orange and blue glass.
        for i,(x,y,m) in enumerate(((-.38,-.15,orange),(-.15,-.14,teal),(.09,-.15,orange),(.34,-.14,teal),(-.27,.13,teal),(.12,.12,orange))):
            ellipsoid("handblown net float",(x,y,.56),(.075,.075,.075),m,10,6)
            ellipsoid("float neck and net eye",(x,y,.635),(.017,.017,.012),steel,8,4)
        # A single length of net line lies over the rounded float cluster.
        tube("net lash left",[(-.46,-.22,.65),(-.30,-.02,.68),(-.10,.20,.65),(.12,.0,.68),(.36,-.20,.65)],.004,rope_mat,5)
        tube("net lash right",[(-.42,.20,.65),(-.22,.02,.68),(0,-.19,.65),(.18,.01,.68),(.38,.19,.65)],.004,cord,5)
    else:
        # Mooring kit: forged rings, turnbuckle-sized couplers, and shaped cleats.
        for i,(x,y,m) in enumerate(((-.34,-.14,steel),(-.10,-.14,iron),(.17,-.14,steel),(.39,-.14,iron))):
            # Ring sits flat with a rounded square-ish silhouette.
            pts=[]
            for j in range(13):
                a=math.tau*j/12
                pts.append((x+.065*math.cos(a),y+.065*math.sin(a),.59))
            tube("forged mooring ring",pts,.011,m,7)
            crate_box("short coupler body",(x,y+.14,.56),(.10,.035,.045),steel)
            ellipsoid("pin head",(x-.047,y+.14,.59),(.009,.009,.009),gold,7,4)
        # Two small wedges are visibly wood, set beside the metal rather than
        # looking like a pile of anonymous grey cubes.
        for x in (-.28,.29):
            mesh("timber chock",[(x-.07,.25,.53),(x+.07,.25,.53),(x+.07,.25,.60),
                  (x-.07,.25,.53),(x+.07,.25,.60),(x-.07,.25,.56)],
                  [(0,1,2),(3,4,5)],[fresh])
    # The source geometry is laid out generously for readable hand-authored
    # contents; scale all positions and shapes together to the current crate
    # body, keeping its bottom on z=0. The cargo remains visibly legible.
    for obj in bpy.context.scene.objects:
        obj.location.x *= 0.64
        obj.location.y *= 0.95
        obj.location.z *= 0.94
        obj.scale.x *= 0.64
        obj.scale.y *= 0.95
        obj.scale.z *= 0.94
    export(name,out)
    # A wet cargo variant preserves the simulation's existing state without
    # recoloring the rope, buoy glass or metal contents along with the wood.
    wet_wood=mat("brine-darkened cedar",(.12,.205,.22),.97)
    wet_edge=mat("wet pale slat edges",(.29,.41,.39),.96)
    wet_inside=mat("wet crate floor",(.20,.31,.30),.97)
    wet_map={"tar-darkened quay cedar":wet_wood,
             "worn pale slat edges":wet_edge,
             "sunlit crate floor":wet_inside}
    for obj in bpy.context.scene.objects:
        if obj.type!="MESH":
            continue
        for i,material in enumerate(obj.data.materials):
            if material and material.name in wet_map:
                obj.data.materials[i]=wet_map[material.name]
    export(name+"-wet",out)


def spectacles(out):
    reset()
    shell=mat("smoke-brown acetate",(.19,.105,.055),.37)
    glass=mat("warm clear lens",(.52,.69,.66),.28)
    brass=mat("tiny brass hinge",(.62,.39,.14),.32,.55)
    # Folded compact readers at true adult scale, resting flat. Lens pair spans 14 cm.
    for cx in (-.034,.034):
        # Ring in XY plane, with subtle polygonal handmade profile.
        pts=[]
        for i in range(13):
            a=math.tau*i/12
            pts.append((cx+.029*math.cos(a),.0+.020*math.sin(a),.004))
        tube("rounded-square acetate lens rim",pts,.0021,shell,6)
        ellipsoid("slightly warm lens",(cx,0,.002),(.026,.017,.0008),glass,12,5)
        ellipsoid("brass hinge",(cx*1.76,0,.004),(.003,.003,.002),brass,8,4)
    tube("bridge with low keyhole curve",[(-.009,0,.004),(-.005,-.002,.005),(0,-.003,.006),(.005,-.002,.005),(.009,0,.004)],.0016,shell,6)
    # Temples folded toward the wearer, short clean paired lines.
    for sign in (-1,1):
        x=sign*.062
        tube("folded temple",[(x,0,.004),(x-sign*.004,-.016,.004),(x-sign*.016,-.026,.003),(x-sign*.020,-.025,.003)],.0015,shell,5)
    export("reading-spectacles",out)


def umbrella(out):
    reset()
    cloth=mat("deep tide-green woven canopy",(.105,.26,.23),.92)
    seam=mat("ochre seam tape",(.77,.47,.20),.88)
    wrap=mat("brick-red keeper strap",(.50,.14,.10),.84)
    wood=mat("turned handle, old ash",(.34,.17,.075),.68)
    metal=mat("worn steel ferrule",(.33,.39,.38),.32,.62)
    # Compact umbrella, 25 cm folded. Tapered cloth packet has visible stitched gores.
    n=8; rings=[(-.119,.009),(-.101,.012),(.073,.010),(.101,.007)]
    verts=[]; faces=[]; mids=[]
    for k,(x,r) in enumerate(rings):
        for j in range(n):
            a=math.tau*j/n + .15
            rr=r*(1+.07*math.cos(j*3))
            verts.append((x,rr*math.cos(a),.014+rr*math.sin(a)))
    for k in range(len(rings)-1):
        for j in range(n):
            faces.append((k*n+j,k*n+(j+1)%n,(k+1)*n+(j+1)%n,(k+1)*n+j))
            mids.append(1 if j in (0,4) else 0)
    mesh("folded stitched canopy",verts,faces,[cloth,seam],mids)
    # Slim shaft, strap, ferrule and distinctive J crook are actually visible.
    tube("folded umbrella shaft",[(-.145,0,.014),(-.119,0,.014),(.100,0,.014),(.122,0,.014)],.0024,metal,6)
    tube("keeper strap across canopy",[(.031,-.011,.014),(.031,.011,.014)],.0023,wrap,6)
    ellipsoid("strap buckle",(.031,-.012,.014),(.004,.002,.0015),metal,7,4)
    ellipsoid("rounded canopy tip",(.105,0,.014),(.006,.006,.006),metal,8,5)
    # A small J handle tucks alongside the ferrule rather than floating free.
    tube("hook handle",[(.122,0,.014),(.134,0,.014),(.140,-.001,.009),(.139,-.004,.005),(.134,-.006,.004),(.131,-.005,.007)],.003,wood,7)
    export("folding-umbrella",out)


def main():
    args=sys.argv[sys.argv.index("--")+1:] if "--" in sys.argv else []
    if len(args)!=1:
        raise SystemExit("expected one output directory after --")
    out=Path(args[0]); out.mkdir(parents=True,exist_ok=True)
    for stage in ("carving-blank","carving-split","carving-shallow"):
        carving(stage,out)
    spectacles(out)
    umbrella(out)
    for model in ("table-game-x","table-game-o"):
        table_game_token(model,out)
    crate_frame(True,False,out)
    crate_frame(False,True,out)
    crate_frame(False,False,out)
    print(f"Wrote thirteen original Tango object GLBs to {out}")


if __name__=="__main__":
    main()
