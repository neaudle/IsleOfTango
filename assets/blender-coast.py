"""Build otter and seal with Blender --background --python assets/blender-coast.py.

Uses the cast exporter, axes and paint slots. Both use the preview's limb
skins. The otter's rudder follows the curve in cast/tail.rs.
"""
import math
import bpy
import os
import runpy
from mathutils import Vector

root = os.environ.get("BLENDER_MCP_ASSETS") or os.path.dirname(__file__)
cast = runpy.run_path(os.path.join(root, "blender-cast.py"))
Piece, loft, hull, melt, to_b, mirrored = (
    cast[k] for k in ("Piece", "loft", "hull", "melt", "to_b", "mirrored")
)
FUR, CREAM, INK = "slot:body", "slot:pale", "slot:ink"
COAT, BIB, BRASS = "slot:coat", "slot:cloth", "hex:efb854"
WHITE = "hex:fff6df"
designs = {
    "otter": dict(hip=.8, stance=.102, shoulder=1.34, span=.203, neck=1.46, arm=.556,
                  tints=dict(cast["TINTS"], body=0x896347, pale=0xd3b993)),
    "seal": dict(hip=.72, stance=.127, shoulder=1.27, span=.255, neck=1.412, arm=.555,
                 tints=dict(cast["TINTS"], body=0x80898a, pale=0xbbc1bd, coat=0xb54335)),
}


def face(neck, seal):
    head = Piece("head", (0, neck, .02))
    r = .235 if seal else .207
    cy = neck + .83*r
    def at(x, y, z):
        return (x*r, cy+y*r, .035+z*r)

    skull = [hull((at(0, 0, 0), (r, .93*r, .96*r), 3)),
             hull((at(0, -.53, .33), (.68*r, .41*r, .61*r)),
                  (at(0, -.54, .79), (.35*r, .26*r, .26*r)))]
    for s in (-1, 1):
        skull.append(hull((at(s*.55, -.32, .27), (.44*r, .4*r, .47*r))))
        if not seal:
            skull.append(hull((at(s*.92, .36, -.16), (.24*r, .245*r, .16*r))))
            head.put(hull((at(s*.97, .38, -.056), (.155*r, .155*r, .083*r))), "hex:51332e")
    head.put(melt(skull, .009, 1550), FUR)
    head.put(hull((at(0, -.592, .87), (.483*r, .272*r, .261*r), 3)), CREAM)
    # Two soft whisker pads, a split smile and a nose narrowing to the lip.
    for s in (-1, 1):
        head.put(hull((at(s*.197, -.395, 1.00), (.31*r, .232*r, .285*r), 3)), CREAM)
        head.put(hull((at(0, -.544, 1.195), .007), (at(s*.18, -.60, 1.15), .009),
                      (at(s*.37, -.48, 1.138), .007)), INK)
        for j in range(3):
            p = at(s*(.32+j*.04), -.35-j*.077, 1.248-j*.034)
            end = at(s*(1.16-j*.075), -.27-j*.22, 1.15-j*.105)
            head.put(hull((p, .005), (end, .0013)), WHITE if seal else "hex:48312b")
    head.put(hull((at(0, -.214, 1.215), (.202*r, .096*r, .119*r)),
                  (at(0, -.34, 1.275), (.07*r, .044*r, .052*r))), INK)
    for s in (-1, 1):
        # A bright reflection high on the same side of both pupils.
        # Keep each layer curved around the skull, even at the outer corner.
        w = .272 if seal else .253
        h = .303 if seal else .246
        def lens(color, dx, dy, a, b, depth):
            verts, faces = [], []
            for j in range(4):
                t = j/3
                for i in range(20 if j else 1):
                    angle = math.tau*i/20
                    u = dx + a*t*math.cos(angle)
                    v = dy + b*t*math.sin(angle)
                    x = s*.456 + u*w
                    y = .074 + (v + s*u*.105 - max(0, v-.35)**2 * (.22 if seal else .52))*h
                    z = .96*math.sqrt(1-x*x-(y/.93)**2) + .067 - .041*(u*u+v*v)
                    verts.append(to_b(at(x, y, z+depth)))
                    k = (j-1)*20+1
                    m, n = k+i, k+(i+1)%20
                    if j == 1:
                        faces.append((0, m, n))
                    elif j > 1:
                        faces.append((m-20, m, n, n-20))
            me = bpy.data.meshes.new("lens")
            me.from_pydata(verts, [], faces)
            head.put(me, color)
        lens(INK, 0, .04, 1.1, 1.12, 0)
        lens(WHITE, 0, -.02, 1, 1, .014)
        lens("hex:407f94" if seal else "hex:d58b38", -s*.10, -.01, .83, .96, .028)
        lens(INK, -s*.13, .125, .61, .75, .042)
        lens(WHITE, -.29-s*.1, .42, .207, .18, .056)
        head.put(hull((at(s*.32, .46, .794), .011), (at(s*.5, .52, .68), .015),
                      (at(s*.68, .46, .57), .005)), CREAM if seal else INK)
    if seal:
        # Watch cap, rolled brim, and a folded yellow tag.
        head.put(loft([(cy+y*r, x*r, .024, a*r, a*r) for y, x, a in
                       [(.48, 0, .87), (.79, 0, .82), (1.02, .045, .69), (1.19, .14, .48), (1.24, .23, .19)]]), BIB)
        head.put(loft([(cy+y*r, 0, .029, a*r, a*r) for y, a in
                       [(.54, .81), (.52, .923), (.59, .98), (.815, .93), (.84, .85), (.78, .77)]]), COAT)
        head.put(hull((at(-.46, .63, .814), (.025, .034, .014))), BRASS)
    else:
        curls = [hull((at(-.06, .68, -.16), (.806*r, .41*r, .82*r)))]
        for x, y, z in [(-.93, .17, .56), (-.78, .35, .75), (-.35, .35, 1.01), (.18, .5, .94),
                      (.92, .04, .535), (.86, 1.19, -.4), (.53, 1.36, -.53)]:
            curls.append(hull((at(.24, .76, .14), .081),
                              (at(x*.63+.14, .85-abs(x)*.3, z*.81), .043), (at(x, y, z), .009)))
        head.put(melt(curls, .009, 950), "hex:512f25")
    return head


def figure(key, d):
    seal = key == "seal"
    hip, hx, sy, sx, ny, arm = (d[k] for k in ("hip", "stance", "shoulder", "span", "neck", "arm"))
    body = Piece("body", (0, 0, 0))
    pieces = dict(body=body, head=face(ny, seal))
    width = sx*.94
    depth = .182 if seal else .133
    def band(piece, color, rings, x=0, z=0):
        piece.put(loft([(y, x, z, a, b) for y, a, b in rings]), color)

    band(body, BIB, [(hip-.133, .066, .068), (hip-.09, width*.91, depth*.76),
                     (hip, width, depth*.98), (hip+.12, width*.88, depth*.88)])
    # A quilted pullover for the seal, a zip-front deck jacket for the otter.
    band(body, COAT, [(hip+.02, width*.89, depth*.92), (hip+.04, width, depth),
                      (hip+.13, width*1.04, depth*1.07), (hip+.26, width*(1.03 if seal else .91), depth*(1.04 if seal else .945)),
                      (sy-.1, width, depth), (sy, width*1.04, depth*.94), (sy+.052, width*.87, depth*.82), (sy+.082, .133, .104),
                      (ny, .105, .096)])
    band(body, FUR, [(ny-.06, .093, .084), (ny+.1, .105, .105)])
    if seal:
        band(body, BIB, [(sy+.018, .172, .152), (sy+.062, .207, .176),
                         (ny-.016, .18, .159), (ny+.018, .133, .123)])
        band(body, WHITE, [(hip+.08, width*1.03, depth*1.05), (hip+.12, width*1.05, depth*1.07)])
    else:
        band(body, BIB, [(sy+.01, .156, .129), (ny, .174, .16), (ny+.024, .105, .103)])
        body.put(hull(((0, hip+.055, depth), .009), ((0, hip+.137, depth*1.07), .009),
                      ((0, sy+.043, depth*.91), .009)), BIB)
        body.put(hull(((0, sy-.032, depth), (.015, .035, .011))), BRASS)
    for s, suffix in ((1, "_p"), (-1, "_n")):
        a = .084 if seal else .069
        sleeve = pieces["arm"+suffix] = Piece("arm"+suffix, (s*sx, sy, 0))
        py = sy-arm
        band(sleeve, COAT, [(sy+.069, .021, .023), (sy+.055, a*.74, a*.77), (sy+.022, a, a), (sy-.1, a*1.08, a*1.11),
                            (sy-arm*.5, a*.94, a), (py+.17, a*1.04, a*1.05), (py+.108, a*.89, a*.91)],
             s*sx)
        band(sleeve, BIB, [(py+.143, a, a), (py+.095, a*.85, a*.88)], s*sx)
        hand = [hull(((sx, py+.128, 0), .049), ((sx, py, .03), (.046, .053, a)))]
        for j in (-1, 0, 1):
            hand.append(hull(((sx, py, .03+j*.036), .031),
                             ((sx-.016, py-.092+abs(j)*.014, .034+j*.042), .024)))
        hand.append(hull(((sx, py+.032, .058), .034), ((sx-.058, py-.023, .102), .022)))
        paw = melt(hand, .008, 420)
        sleeve.put(paw if s>0 else mirrored(paw), FUR)
        leg = pieces["leg"+suffix] = Piece("leg"+suffix, (s*hx, hip, 0))
        band(leg, BIB, [(hip+.05, hx*.72, hx*.8), (hip, hx*.99, hx*1.16),
                      (hip-.145, hx, hx*1.1), (hip*.52, hx*.79, hx*.89),
                      (.245, hx*.78, hx*.83), (.17, .068, .069)], s*hx)
        # Low rubber boots with a raised toe and contrasting welt.
        band(leg, INK, [(.058, .072, .083), (.15, .078, .079), (.22, .097, .098)], s*hx)
        band(leg, COAT, [(.193, .095, .097), (.225, .098, .10)], s*hx)
        band(leg, INK, [(.019, .091, .154), (.072, .096, .154), (.105, .081, .122),
                      (.117, .054, .073)], s*hx, .064)
        band(leg, "hex:9e6538", [(0, .089, .149), (.012, .096, .16), (.034, .096, .16)], s*hx, .064)
    tail = pieces["tail"] = Piece("tail", (0, hip, -depth*.86))
    if seal:
        tail.put(hull(((0, hip, -.14), .07), ((0, hip-.106, -.225), .024)), FUR)
    else:
        points = [(0, 0, .116), (.18, -.14, .108), (.391, -.35, .075), (.66, -.52, .044), (.82, -.555, .031), (.99, -.56, .013)]
        beads = [((0, hip+y, tail.pivot[2]-z), rad) for z, y, rad in points]
        tail.put(melt([hull(a, b) for a, b in zip(beads, beads[1:])], .012, 460), FUR)
    objects = {name: part.build(key, d["tints"]) for name, part in pieces.items()}
    bpy.context.view_layer.update()
    heights = [(o.matrix_world @ Vector(c)).z for o in objects.values() for c in o.bound_box]
    return pieces, objects, dict(top=max(heights), low=min(heights), hand=[0, -arm, .03], back=-depth)


cast["main"](designs, figure)
