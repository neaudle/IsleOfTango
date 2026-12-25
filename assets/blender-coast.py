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
WHITE, STRIPE = "hex:fff6df", "hex:efe6d2"
designs = {
    "otter": dict(hip=.8, stance=.102, shoulder=1.34, span=.203, neck=1.46, arm=.556,
                  tints=dict(cast["TINTS"], body=0x896347, pale=0xd3b993)),
    "seal": dict(hip=.72, stance=.127, shoulder=1.27, span=.255, neck=1.412, arm=.555,
                 tints=dict(cast["TINTS"], body=0x80898a, pale=0xbbc1bd, coat=0xb54335)),
}


def face(neck, seal):
    head = Piece("head", (0, neck, .02))
    r = .26 if seal else .228
    cy = neck + .83*r
    def at(x, y, z):
        return (x*r, cy+y*r, .035+z*r)

    skull = [hull((at(0, 0, 0), (r, .93*r, .96*r), 3)),
             hull((at(0, -.53, .33), (.68*r, .41*r, .61*r)),
                  (at(0, -.54, .79), (.35*r, .26*r, .26*r)))]
    for s in (-1, 1):
        skull.append(hull((at(s*.55, -.32, .27), (.51*r, .415*r, .50*r))))
        if not seal:
            # Taper the cheek into two swept tufts below the ear.
            for y, z, tip in [(-.25, .24, 1.19), (-.48, .16, 1.08)]:
                skull.append(hull((at(s*.72, y, z), .22*r),
                                  (at(s*tip, y-.115, z-.23), .028*r)))
            skull.append(hull((at(s*.96, .39, -.045), (.307*r, .316*r, .20*r))))
            head.put(hull((at(s*1.012, .4, .097), (.206*r, .204*r, .084*r))), "hex:51332e")
    head.put(melt(skull, .009, 1550), FUR)
    head.put(hull((at(0, -.592, .87), (.483*r, .272*r, .261*r), 3)), CREAM)
    # Two soft whisker pads, a fitted smile in the preview and a nose narrowing to the lip.
    for s in (-1, 1):
        head.put(hull((at(s*.197, -.395, 1.00), (.31*r, .232*r, .285*r), 3)), CREAM)
        for j in range(3):
            p = at(s*(.32+j*.04), -.35-j*.077, 1.248-j*.034)
            end = at(s*(1.34-j*.092), -.27-j*.22, 1.15-j*.105)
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
                      (at(s*.69, .44, .61), .006)), "hex:e1e4da" if seal else "hex:34231d")
    if seal:
        # Watch cap, rolled brim, and a folded yellow tag.
        head.put(loft([(cy+y*r, x*r, .024, a*r, a*r) for y, x, a in
                       [(.55, 0, .86), (.84, 0, .936), (1.06, .06, .863),
                        (1.26, .20, .694), (1.39, .31, .45), (1.45, .37, .21)]]), BIB)
        head.put(loft([(cy+y*r, 0, .029, a*r, a*r) for y, a in
                       [(.60, .80), (.56, .96), (.60, 1.04), (.82, 1.01), (.865, .94), (.86, .84)]]), COAT)
        head.put(hull((at(-.46, .71, .896), (.025, .034, .014))), BRASS)
    else:
        curls = [hull((at(-.06, .68, -.16), (.94*r, .57*r, .88*r)))]
        for x, y, z in [(-.93, .17, .56), (-.82, .45, .75), (-.29, .39, 1.04), (.11, .48, 1.01),
                      (.92, .04, .535), (1.10, 1.12, -.39), (.64, 1.41, -.41), (-.89, .99, -.51)]:
            curls.append(hull((at(.21, .84, .14), .113),
                              (at(x*.63+.14, .93-abs(x)*.28, z*.81), .062), (at(x, y, z), .009)))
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
    if seal:
        # Full belly, tucked hem and a high rolled neck. The stripe is part
        # of the knit so it bends with the torso without breaking through.
        profile = [(.745, .213, .169), (.79, .238, .183), (.83, .244, .19),
                   (.85, .273, .208), (.92, .281, .226), (1.01, .278, .231),
                   (1.144, .26, .21), (1.22, .264, .21), (1.285, .266, .197),
                   (1.34, .21, .162), (1.373, .14, .127)]
        body.put(loft([(y, 0, .017, a, b) for y, a, b in profile]), COAT,
                 lambda p: STRIPE if .79 < p[1] < .83 or 1.144 < p[1] < 1.22 else None)
        band(body, BIB, [(1.31, .155, .15), (1.352, .206, .193),
                         (1.414, .213, .197), (1.445, .165, .166)])
    else:
        # A cropped blouson, drawn in above the hips. Follow the chest
        # with the zip instead of bridging the hollow at the waist.
        profile = [(.816, .192, .134), (.9, .197, .145), (.938, .217, .162),
                   (1.03, .184, .13), (1.11, .165, .125), (1.244, .205, .16),
                   (1.31, .225, .152), (1.38, .193, .129), (1.42, .12, .096)]
        body.put(loft([(y, 0, 0, a, b) for y, a, b in profile]), COAT,
                 lambda p: BIB if p[1] < .9 else None)
        band(body, BIB, [(1.36, .153, .126), (1.415, .185, .172),
                         (1.475, .198, .18), (1.49, .156, .147)])
        body.put(loft([(y, 0, b, .012, .008) for y, _, b in profile]), BIB)
        body.put(hull(((0, 1.313, .164), (.016, .034, .011))), BRASS)
    band(body, FUR, [(ny-.1, .093, .084), (ny+.1, .105, .105)])
    for s, suffix in ((1, "_p"), (-1, "_n")):
        a = .105 if seal else .083
        sleeve = pieces["arm"+suffix] = Piece("arm"+suffix, (s*sx, sy, 0))
        py = sy-arm
        # Inset the sleeve cap into the slope of the shoulder.
        rings = [(sy+.079, -.059, .28), (sy+.059, -.032, .69),
                 (sy+.023, -.008, .91), (sy-.046, .004, 1.05),
                 (sy-.13, .012, 1), (sy-arm*.5, .014, .85),
                 (py+.197, .009, 1.04), (py+.145, .005, .96), (py+.119, 0, .72)]
        sleeve.put(loft([(y, s*(sx+dx), 0, a*w, a*w*1.11) for y, dx, w in rings]), COAT,
                   lambda p: STRIPE if seal and sy-.13 < p[1] < sy-.046 else None)
        band(sleeve, BIB, [(py+.142, a*.78, a*.86), (py+.083, a*.71, a*.76)], s*sx)
        hand = [hull(((sx, py+.128, 0), .049), ((sx, py, .03), (.056, .063, a*.92)))]
        for j in (-1, 0, 1):
            hand.append(hull(((sx, py, .03+j*.043), .037),
                             ((sx-.016, py-.092+abs(j)*.014, .034+j*.052), .029)))
        hand.append(hull(((sx, py+.032, .058), .034), ((sx-.058, py-.023, .102), .022)))
        paw = melt(hand, .008, 420)
        sleeve.put(paw if s>0 else mirrored(paw), FUR)
        leg = pieces["leg"+suffix] = Piece("leg"+suffix, (s*hx, hip, 0))
        band(leg, BIB, [(hip+.05, hx*.72, hx*.8), (hip, hx*1.055, hx*1.245),
                      (hip-.12, hx*1.075, hx*1.24), (hip*.52, hx*.79, hx*.89),
                      (.307, hx*.91, hx*.95), (.19, .078, .079)], s*hx)
        # Low rubber boots with a raised toe and contrasting welt.
        scale = 1.23 if seal else 1.0
        def boot(color, rings, z=0):
            band(leg, color, [(y*scale, a*scale, b*scale) for y, a, b in rings], s*hx, z*scale)
        boot(INK, [(.058, .072, .083), (.15, .078, .079), (.22, .097, .098)])
        boot(COAT, [(.193, .095, .097), (.225, .098, .10)])
        boot(INK, [(.019, .091, .154), (.072, .096, .154), (.105, .081, .122),
                   (.117, .054, .073)], .064)
        boot("hex:9e6538", [(0, .089, .149), (.012, .096, .16), (.034, .096, .16)], .064)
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
