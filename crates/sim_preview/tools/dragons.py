"""Rebuild the dragon skins in place with Python 3, retaining the GLBs'
armatures, inverse bind matrices, materials, Walk and Turn. Repose Sit.
Coordinates in centimetres, Y up, +Z forward. Each section gives the
centre, half width and half depth of a ring, optionally its bone weights.
"""
import json
import struct
from math import acos, atan2, cos, sin, tau, sqrt
from pathlib import Path

BODY, PANTS, COAT, INK, PALE, MANE, JADE, RED, GOLD = range(9)
X, Y, Z = (1,0,0), (0,1,0), (0,0,1)


def add(a,b):
    return tuple(x+y for x,y in zip(a,b))


def mul(a,k):
    return tuple(x*k for x in a)


def delta(a,b):
    return add(b,mul(a,-1))


def cross(a,b):
    x,y,z = a
    u,v,w = b
    return y*w-z*v, z*u-x*w, x*v-y*u


def unit(a):
    return mul(a,1/sqrt(sum(x*x for x in a)))


def blend(a,b,t):
    return {a:1-t,b:t}


class Skin:
    def __init__(self):
        self.points = []
        self.normals = []
        self.weights = []
        self.groups = [[] for _ in range(9)]

    def face(self,m,a,b,c):
        p,q,r = (self.points[i] for i in (a,b,c))
        normal = cross(delta(p,q),delta(p,r))
        for i in (a,b,c):
            self.normals[i] = add(self.normals[i],normal)
        self.groups[m].extend((a,b,c))

    def loft(self,m,bone,rows,n=12,axis=X,direction=None,shape=None):
        start = len(self.points)
        for i,row in enumerate(rows):
            center = row[:3]
            tangent = direction or delta(rows[max(i-1,0)][:3],rows[min(i+1,len(rows)-1)][:3])
            # For a lateral curl, keep the belly down through the turn.
            across = cross(tangent,Y) if axis is None else axis
            v = unit(cross(tangent,across))
            u = unit(cross(v,tangent))
            w = row[5] if len(row)>5 else bone
            for j in range(n):
                a = tau*j/n
                x,y = shape(a) if shape else (cos(a),sin(a))
                self.points.append(add(center,add(mul(u,x*row[3]),mul(v,y*row[4]))))
                self.weights.append({w:1} if isinstance(w,str) else w)
                self.normals.append((0,0,0))
        for i in range(len(rows)-1):
            for j in range(n):
                k = start+i*n
                a,b = k+j,k+(j+1)%n
                mat = m(i,tau*(j+.5)/n) if callable(m) else m
                self.face(mat,a,b,b+n)
                self.face(mat,a,b+n,a+n)
        for j in range(1,n-1):
            k = start+(len(rows)-1)*n
            self.face(m(0,0) if callable(m) else m,start,start+j+1,start+j)
            self.face(m(len(rows)-2,0) if callable(m) else m,k,k+j,k+j+1)

    def write(self,path,template=None):
        raw = (template or path).read_bytes()
        length = struct.unpack_from('<I',raw,12)[0]
        doc = json.loads(raw[20:20+length])
        # Only replace the original nine primitives. Refuse to rewrite a
        # re-export with a different layout or interleaved animation data.
        views = doc['bufferViews']
        primitives = doc['meshes'][0]['primitives']
        if len(primitives) != 9 or doc['skins'][0]['inverseBindMatrices'] != 45:
            raise ValueError(f"Unexpected rig layout in {path}")
        for i,primitive in enumerate(primitives):
            attrs = primitive['attributes']
            ids = [attrs[k] for k in ('POSITION','NORMAL','JOINTS_0','WEIGHTS_0')]
            if ids+[primitive['indices']] != list(range(i*5,i*5+5)):
                raise ValueError(f"Unexpected mesh layout in {path}")
        if any(v['byteOffset'] < views[45]['byteOffset'] for v in views[45:]):
            raise ValueError(f"Interleaved rig in {path}")
        rig = bytearray(raw[28+length+views[45]['byteOffset']:])
        add_face_joints(doc,rig)
        joints = [doc['nodes'][i]['name'] for i in doc['skins'][0]['joints']]
        data = bytearray()

        def emit(idx,values):
            acc = doc['accessors'][idx]
            if acc['bufferView'] != idx or acc.get('byteOffset',0) or 'byteStride' in views[idx]:
                raise ValueError(f"Unexpected accessor {idx} in {path}")
            view = views[idx]
            fmt = {5126:'f',5121:'B',5123:'H'}[acc['componentType']]
            block = b''.join(struct.pack('<'+fmt*len(v),*v) for v in values)
            acc['count'] = len(values)
            if 'max' in acc:
                acc['max'] = list(map(max,zip(*values)))
                acc['min'] = list(map(min,zip(*values)))
            view.update(byteOffset=len(data),byteLength=len(block))
            data.extend(block)
            data.extend(bytes(-len(data)%4))

        for weights in self.weights:
            if len(weights)>4 or min(weights.values())<0 or abs(sum(weights.values())-1)>1e-6:
                raise ValueError(f"Invalid skin weights {weights}")
        for i,indices in enumerate(self.groups):
            ids = dict.fromkeys(indices)
            lookup = {j:k for k,j in enumerate(ids)}
            emit(5*i,[mul(self.points[j],.01) for j in ids])
            emit(5*i+1,[unit(self.normals[j]) for j in ids])
            emit(5*i+2,[(list(map(joints.index,self.weights[j]))+[0]*4)[:4] for j in ids])
            emit(5*i+3,[(list(self.weights[j].values())+[0]*4)[:4] for j in ids])
            emit(5*i+4,[(lookup[j],) for j in indices])
        offset = views[45]['byteOffset']
        shift = len(data)-offset
        for v in views[45:]:
            v['byteOffset'] += shift
        data.extend(rig)
        fit_chair(doc,data)
        doc['buffers'][0]['byteLength'] = len(data)
        header = json.dumps(doc,separators=(',',':')).encode()
        header += b' '*(-len(header)%4)
        path.write_bytes(struct.pack('<4sIII4s',b'glTF',2,28+len(header)+len(data),len(header),b'JSON')
                         +header+struct.pack('<I4s',len(data),b'BIN\0')+data)


def add_face_joints(doc,rig):
    # Transform the hinge into head space, keeping its axes parallel to
    # the mesh so local X opens the mouth and local Y closes the lids.
    skin = doc['skins'][0]
    nodes = doc['nodes']
    head = next(i for i in skin['joints'] if nodes[i]['name']=='head')
    view = doc['bufferViews'][45]
    m = struct.unpack_from('<16f',rig,64*skin['joints'].index(head))
    w = sqrt(1+m[0]+m[5]+m[10])/2
    rotation = [(m[6]-m[9])/(4*w),(m[8]-m[2])/(4*w),(m[1]-m[4])/(4*w),w]
    hinges = [('jaw',(0,1.835,.465)),('eyes',(0,1.98,.48)),('lash',(0,1.98,.48))]
    # Both original ear bones pivot on the same side of the skull.
    # Place mirrored hinges at the roots, in the same frame as the eyes.
    for side,sign in [('.L',-1),('.R',1)]:
        hinges.extend([('pinna'+side,(.17*sign,2.03,.26)),
                       ('brow'+side,(.146*sign,2.056,.50))])
    for name,point in hinges:
        if any(nodes[i]['name']==name for i in skin['joints']):
            continue
        index = len(nodes)
        nodes[head]['children'].append(index)
        skin['joints'].append(index)
        at = [sum(m[4*j+i]*x for j,x in enumerate((*point,1))) for i in range(3)]
        nodes.append(dict(name=name,translation=at,rotation=rotation))
        end = view['byteLength']
        rig[end:end] = struct.pack('<16f',1,0,0,0,0,1,0,0,0,0,1,0,*mul(point,-1),1)
        view['byteLength'] += 64
        doc['accessors'][45]['count'] += 1
        for other in doc['bufferViews'][46:]:
            other['byteOffset'] += 64


def fit_chair(doc,data):
    """Repose the Sit track for a cushion 42 cm above the soles.
    Work from the standing sample each time so repeated builds agree.
    The other clips and the armature's local frames stay unchanged.
    """
    sit = next(a for a in doc['animations'] if a['name']=='Sit')
    tracks = {}
    for channel in sit['channels']:
        target = channel['target']
        name = doc['nodes'][target['node']]['name']
        kind = target['path']
        sampler = sit['samplers'][channel['sampler']]
        a = doc['accessors'][sampler['output']]
        if kind=='scale' or a['count']!=37:
            continue
        fmt = struct.Struct('<4f' if kind=='rotation' else '<3f')
        offset = doc['bufferViews'][a['bufferView']]['byteOffset']
        tracks[name,kind] = (fmt,offset,fmt.unpack_from(data,offset))

    def key(name,j,value,kind='rotation'):
        fmt,offset,_ = tracks[name,kind]
        fmt.pack_into(data,offset+j*fmt.size,*value)

    def pitch(name):
        x,_,_,w = tracks[name,'rotation'][2]
        return 2*atan2(x,w)

    # Centre the thick root between the posts (48 cm apart). Start the
    # sideways curl only after the tail clears the backrest.
    rotations = {
        'tail.01':(-.745,0,0,.667),
        'tail.02':(-.307,.03,-.28,.91),
        'tail.03':(.25,.04,-.39,.88),
        'tail.04':(.165,-.01,-.38,.92),
        # Keep the drinking arm free and lower the other hand just above the table.
        'forearm.R':(-.827,-.123,.092,.54),
        'forearm.L':(-.485,.143,-.048,.86),
    }
    for j in range(1,37):
        t = min(1,j/24)
        t = t*t*(3-2*t)
        start = tracks['pelvis','translation'][2]
        # At 0.92 scale, the underside of the thigh is just below the
        # cushion surface (0.575 m above room origin, floor at 0.19 m).
        hip = add(mul(start,1-t),mul((0,.484,.133),t))
        key('pelvis',j,hip,'translation')
        for name,end in rotations.items():
            start = tracks[name,'rotation'][2]
            key(name,j,unit(add(mul(start,1-t),mul(end,t))))
        # Keep the toes level and solve the heel angle at every sample
        # instead of shortening the ankle as the knee comes forward.
        pelvis = pitch('pelvis')*(1-t)+.083*t
        key('pelvis',j,(sin(pelvis/2),0,0,cos(pelvis/2)))
        for side in ('.L','.R'):
            thigh,shin,hock,foot = [k+side for k in ('thigh','shin','hock','foot')]
            sole = sum(map(pitch,('pelvis',thigh,shin,hock,foot)))
            upper = pelvis+pitch(thigh)*(1-t)+1.96*t
            lower = upper+pitch(shin)*(1-t)+1.12*t
            knee_y = hip[1]+.192698*cos(pelvis)+.011885*sin(pelvis)+.456946*cos(upper)
            heel_y = knee_y+.380132*cos(lower)
            ankle = acos((.06-heel_y)/.254951)
            key(foot,j,(0,.254951,0),'translation')
            for name,angle in [(thigh,upper-pelvis),(shin,lower-upper),
                               (hock,ankle-lower),(foot,sole-ankle)]:
                key(name,j,(sin(angle/2),0,0,cos(angle/2)))


def sculpt(swept, curled=False):
    skin = Skin()
    loft = skin.loft
    hip,spine,chest,neck,head = 'pelvis','spine','chest','neck','head'
    bulk = 0 if swept else 7 if curled else 4
    loft(PANTS,hip,[(0,71,-3,12,10),(0,75,-3,22,16),(0,84,-3,28,20),
                    (0,93,0,26,18),(0,102,2,18,14)],20,direction=Y)
    low = blend(hip,spine,.32)
    mid = blend(spine,chest,.5)
    # Short insulated jacket and a tall folded collar.
    def jacket(i,a):
        if curled:
            return [PANTS,PALE,COAT,COAT,PALE,COAT,PANTS,PANTS,PANTS][i]
        return PANTS if i==0 or (swept and i>6) else COAT
    loft(jacket,spine,[
        (0,94,1,26,20,low),(0,98,1,26,20,low),(0,100,2,27,20,low),
        (0,106,3,22+bulk,17+bulk),(0,114,6,18+bulk,15+bulk,mid),
        (0,122,8,18+bulk,15+bulk,chest),(0,134,12,21+bulk,17+bulk,chest),
        (0,141,13,24+bulk,16+bulk,chest),(0,146,14,22,15,chest),
        (0,151,16,13,11,chest)],24,direction=Y)
    loft(lambda i,a: PALE if sin(a)<-.6 else BODY,neck,[
        (0,142,14,18,14,chest),(0,153,17,17,14,blend(chest,neck,.6)),
        (0,161,20,13+bulk*.4,13),(0,167,24,12+bulk*.4,13),
        (0,176,27,15,15,blend(neck,head,.35)),(0,187,30,16,15,head)],20,direction=Y)
    # Layer the throat down over the collar. The roots follow the head,
    # the ends settle on the chest as the chin turns away.
    for j in range(-2,3):
        x = j*6
        flare = 1.1 if swept else 1.85 if curled else 1.5
        end = (156 if swept else 146 if curled else 154)+abs(j)*4
        loft(PALE,neck,[
            (x*.6,183,32,5,6,blend(neck,head,.6)),
            (x,176,34-abs(j),8,9,blend(neck,head,.32)),
            (x*1.22,168,36-j*j,7.5,7),
            (x*flare,(168+end)/2,39-j*j,5,5,blend(neck,chest,.4)),
            (x*flare+3,end,44-j*j,.2,.2,blend(neck,chest,.72))],12,direction=(0,-1,0))
    loft(lambda i,a: [PANTS,COAT,COAT,PALE,COAT,PANTS][i],blend(chest,neck,.4),[
        (0,140,14,19,18),(0,144,15,23,19),(0,151,16,19,18),
        (0,155,17,20,19),(0,157,17,20,19),(0,161,18,17,16),(0,161,19,11,10)],20,direction=Y)
    if swept:
        # Storm cape over the jacket, cut high enough to clear the elbows.
        loft(lambda i,a: [PANTS,PALE,PANTS,PANTS,PANTS][i],chest,[
            (0,129,11,40,21),(0,131,11,41,22),(0,133,11,41,22),
            (0,143,13,40,24),(0,149,14,35,23),(0,155,16,15,16)],24,direction=Y)
    elif not curled:
        # Contrasting storm flap along the fastening.
        loft(PANTS,spine,[(0,96,21,2,.6,low),(0,100,22,2,.6,low),
                          (0,106,24,2,.6),(0,114,25,2,.6,mid),
                          (0,122,27,2,.6,chest),(0,134,33,2,.6,chest),
                          (0,141,33,2,.6,chest)],8,direction=Y)
    for s,side in [(-1,'.L'),(1,'.R')]:
        thigh,shin,hock,foot = [name+side for name in ('thigh','shin','hock','foot')]
        haunch = 13 if swept else 18 if curled else 16
        # A continuous leg from the seat through the bent hock.
        loft(lambda i,a: PANTS if i<6 else (COAT if i==6 else BODY),thigh,[
            (16*s,96,-2,9,10,hip),(17*s,91,-2,14,16,blend(hip,thigh,.32)),
            (18*s,85,-1,haunch,17+bulk,blend(hip,thigh,.72)),
            (18*s,78,2,haunch,17+bulk),(18*s,70,6,haunch-1,16+bulk),
            (18*s,64,9,13,15),(18*s,61,11,13,15),(18*s,58,12,12,14),
            (19*s,53,15,10,12,blend(thigh,shin,.14)),
            (19*s,47,16,9,11,blend(thigh,shin,.5)),
            (19*s,42,12,9,12,blend(thigh,shin,.87)),
            (19*s,38,6,9,13,shin),(19*s,34,-2,8,13,shin),
            (19*s,30,-9,6,10,blend(shin,hock,.18)),
            (19*s,25,-12,5,7,blend(shin,hock,.52)),
            (19*s,20,-9,5,6,hock),(19*s,13,-4,6,7,hock),
            (19*s,9,1,7,8,blend(hock,foot,.52)),(19*s,4,4,7,8,foot)],16,direction=(0,-1,0))
        loft(BODY,foot,[(19*s,.5,6,7,8),(19*s,2,6,9,10),(19*s,6,6,9,10),
                        (19*s,10,4,7,7),(19*s,12,1,4,4)],direction=Y)
        for j in (-1,0,1):
            x = (20+5*j)*s
            z = 18-2*abs(j)
            loft(PALE,foot,[(x,.4,z-3,2.5,5),(x,2,z-3,3.5,6),(x,6,z-4,3.4,6),
                            (x,8,z-6,2.7,5),(x,9,z-7,1,2)],8,direction=Y)
            loft(MANE,foot,[(x,4,z,2.1,2.3),(x,4,z+3,1.6,1.6),(x,2,z+6,.2,.2)],8)
        upper,elbow,hand = [name+side for name in ('upper_arm','forearm','hand')]
        # Let the elbow fall outside the hip and behind the wrist. Keep
        # the palm on the grip socket across all three sleeve cuts.
        bow = 2 if swept else 7 if curled else 5
        reach = 30+bow
        def sleeve(i,a):
            cuff = 4 if swept else 8 if curled else 6
            if swept:
                return PANTS if i<cuff+2 else BODY
            return COAT if i<cuff else PANTS if i<cuff+2 else BODY
        loft(sleeve,upper,[
            (16*s,147,14,5,6,chest),(21*s,146,14,8,9,blend(chest,upper,.56)),
            (25*s,142,13,10+bulk*.5,11+bulk*.6),
            ((27+bow*.5)*s,136,11,10+bulk*.6,11+bulk*.6),
            ((28+bow*.76)*s,128,9,9+bulk*.54,10+bulk*.54),
            ((29+bow*.88)*s,123,8,8+bulk*.54,9+bulk*.54,blend(upper,elbow,.12)),
            (reach*s,119,9,8+bulk*.55,9+bulk*.55,blend(upper,elbow,.36)),
            (reach*s,116,10,8+bulk*.42,9+bulk*.42,blend(upper,elbow,.64)),
            ((reach-1)*s,113,12,8+bulk*.42,9+bulk*.42,blend(upper,elbow,.86)),
            ((reach-3)*s,109,15,8+bulk*.28,9+bulk*.28,elbow),
            ((26+bow*.54)*s,105,18,7,8,elbow),
            (25*s,99,22,4.7,5.5,blend(elbow,hand,.15)),
            (23*s,95,25,4.3,5.3,blend(elbow,hand,.7)),
            (23*s,91,27,5,7,hand),(23*s,87,29,4,6,hand),(23*s,85,29,2,5,hand)],16)
        for j in (-1,0,1):
            z = 29+3.5*j
            y = 79+abs(j)*1.5
            loft(BODY,hand,[(24*s,90,z,2,2),(24*s,85,z,2,2),(23*s,y+2,z,1.6,1.6),
                            (21*s,y,z,1,1)],8,axis=Z)
            loft(MANE,hand,[(22*s,y+1,z,1.2,1.2),(20*s,y,z,1,1),(19*s,y+1,z,.1,.1)],7,axis=Z)
        loft(BODY,hand,[(23*s,93,30,2,2),(20*s,91,33,2.4,2.4),(18*s,87,34,1,1)],8)
        wing = 'wing'+side
        # Folded sails nested against the back.
        spread = 5 if swept else 0
        loft(lambda i,a: MANE if abs(cos(a))>.84 or i<2 else RED,wing,[
            (32*s,166+spread,-8,1,1),(32*s,162+spread,-8,3,3),
            (28*s,151,-9,8,5),(23*s,140,-11,14,8),
            (22*s,125,-14,15,8),(24*s,108,-18,12,6),
            ((28+spread)*s,91,-27,6,3),((31+spread)*s,75,-31,.4,.4)],14,direction=(0,-1,0))
        loft(MANE,wing,[(9*s,135,-1,5,5),(17*s,143,-6,5,5),(31*s,161,-8,2,2)],9,axis=Z)
    # Broad underside with a slight central channel. Blend the four tail
    # joints over several stations on either side of each bend.
    def section(a):
        y = sin(a)
        return cos(a)*(1+.31*y), y*(1+.23*y) if y<0 else y*(1.37-.59*y*y)
    a,b,c,d = ['tail.0'+str(i) for i in range(1,5)]
    tail = [
        (0,86,-7,19,18,hip),(0,83,-18,25,21,blend(hip,a,.5)),
        (0,76,-30,23,22),(0,64,-44,22,22),(0,51,-60,23,22,blend(a,b,.13)),
        (0,39,-79,21,20,blend(a,b,.5)),(1,29,-97,17,18,blend(a,b,.86)),
        (2,21,-118,15,16,b),(4,16,-135,13,14,blend(b,c,.22)),
        (7,13,-150,11,12,blend(b,c,.5)),(11,12,-165,10,11,blend(b,c,.83)),
        (17,11,-181,9,10,c),(24,12,-195,8,9,blend(c,d,.25)),
        (33,15,-208,7,8,blend(c,d,.5)),(44,20,-219,6,7,d),
        (55,28,-226,5,5,d),(64,39,-229,3,3,d),(70,52,-228,.3,.3,d)]
    if swept:
        # This armature curves sharply from the second joint. Follow it
        # around the hip and lift the tapered end beside the outside foot.
        tail[4:] = [
            (1,52,-59,22,21,blend(a,b,.13)),(4.5,41,-76,20,19,blend(a,b,.5)),
            (10,31,-91,18,18,blend(a,b,.86)),(18,23,-105,16,17,b),
            (28,18,-116,15,15,blend(b,c,.22)),(40,16,-125,14,14,blend(b,c,.5)),
            (52,15,-131,13,13,blend(b,c,.83)),(65,16,-135,12,12,c),
            (76,19,-137,11,11,blend(c,d,.25)),(86,23,-136,10,10,blend(c,d,.5)),
            (96,28,-132,9,9,d),(105,35,-125,8,8,d),
            (111,44,-116,6,6,d),(115,54,-105,4,5,d),(117,65,-92,.3,.3,d)]
    loft(lambda i,t: PALE if sin(t)>.62 else BODY,a,tail,20,axis=None,shape=section)
    if not swept:
        loft(GOLD,d,[(42,20,-219,3,4),(53,30,-225,5,11),(61,40,-229,5,13),
                     (68,52,-229,3,8),(70,66,-225,.3,.3)],10,axis=Z)
    # The upper snout arches over a small inset chin. Carry the lip
    # down around its tip so the mouth reads from either side.
    loft(lambda i,a: PALE if sin(a)<-.3 else BODY,head,[
        (0,194,7,7,9),(0,194,12,16,16),(0,194,20,22,21),
        (0,194,30,24,23),(0,193,39,23,21),(0,192,46,20,18),
        (0,190,51,16,14),(0,188,55,12,10),(0,186,59,7,6)],24,direction=Z)
    tip = 76 if swept else 69
    width = 9 if swept else 12
    loft(BODY,head,[(0,190,47,18,13),(0,190,52,16,10),
                    (0,189,57,width+2,7),(0,189,tip-7,width,6.4),
                    (0,189,tip-3,width*.81,5.6),(0,187.5,tip-1,width*.54,4.35),
                    (0,185,tip,2,1.65)],24,direction=Z)
    loft(PALE,'jaw',[(0,183,46,17,8),(0,182,53,14,6),
                    (0,182,58,width+1,5),(0,182,tip-7,width-.5,4),
                    (0,182,tip-4,width*.75,3.3),(0,183,tip-2,width*.4,1.3)],20,direction=Z)
    for s,side in [(-1,'.L'),(1,'.R')]:
        horn = 'horn'+side
        if curled:
            # Curl out from the temples, then turn forward above the ears.
            rows = [(13*s,210,29,7,7),(18*s,222,31,8,8)]
            for j in range(21):
                angle = .48 + j*.248
                r = 17 - .42*j
                thickness = 7.5 - .23*j - max(0,j-16)*.65
                rows.append(((19+.88*j)*s,221+r*sin(angle),17+r*cos(angle),
                             thickness,thickness))
            loft(lambda i,a: GOLD if i in (5,6,12,19,20,21) else MANE,horn,rows,16)
        elif swept:
            rows = [(12*s,209,24,6,6),(15*s,217,18,5,5),(18*s,222,7,4,4),
                    (23*s,227,-5,3,3),(27*s,234,-14,2,2),(30*s,244,-19,.2,.2)]
        else:
            rows = [(12*s,209,26,6,6),(16*s,217,23,5,5),(18*s,226,19,4,4),
                    (17*s,233,15,3,3),(13*s,239,13,2,2),(9*s,245,14,.2,.2)]
        if not curled:
            loft(lambda i,a: GOLD if i>=4 else MANE,horn,rows)
        rise = 1 if swept else -19 if curled else 24
        loft(lambda i,a: RED if sin(a)*s>.47 and i>0 else BODY,'pinna'+side,[
            (17*s,201,26,4,4),(23*s,203,23,7,5),(30*s,203+rise*.32,19,10,6),
            (40*s,203+rise*.68,13,7,4),((54 if swept else 47)*s,203+rise,6,.3,.3)],14,axis=Y)
        for j in range(2):
            flare = 2 if swept else 10 if curled else 6
            loft(PALE,head,[(12*s,185+5*j,43,5,5),(18*s,183+6*j,39,7,7),
                           (23*s,181+7*j,34,7,6),((25+flare*.5)*s,180+8*j,27,5,4),
                           ((26+flare+3*j)*s,182+10*j,17,.2,.2)],12,axis=Y)
        # Swept cheek locks.
        for j in range(3):
            end = 161+4*j if curled else (145 if swept else 172)+j*7
            loft(MANE,head,[(13*s,208,24+5*j,6,6),(20*s,202,17+6*j,7,7),
                            (23*s,193,15+6*j,6,7),(24*s,(193+end)/2,10+6*j,5,6),
                            ((21+j*5)*s,end,1+7*j,.25,.25)],10)
        loft(INK,head,[(.43*width*s,192,tip-1.35,.6,.6),
                       (.58*width*s,192.6,tip-2,1.45,1.15),
                       (.72*width*s,193.5,tip-4,.2,.2)],9,axis=Y)
        loft(INK,head,[(0,183.4,tip-.4,.52,.52),(.48*width*s,183.1,tip-1.5,.6,.6),
                       (.81*width*s,182.8,tip-4,.6,.6),((width-.4)*s,182.8,tip-7,.65,.65),
                       ((width+1)*s,183.3,58,.65,.65),(15*s,184,53,.75,.75),
                       (17.5*s,188 if swept else 184,49,.32,.32)],8,axis=Y)
        # Layer the eyes on an oblique plane wrapping around the temples.
        def eye(u,v,r,h,depth=0):
            tilt = .21 if swept else -.11 if curled else .065
            return ((13+.78*u+.625*depth)*s,198+v+tilt*u,48-.625*u+.78*depth,r,h)
        axis = (.625*s,0,.78)
        # A broad upper lash over a small, bright lower rim.
        h = 4.65 if swept else 5.6 if curled else 6.4
        loft(INK,'lash',[eye(-10,-1,.3,.3),eye(-6,0,2,h*.75),eye(0,0,3.2,h),
                       eye(6,0,2,h*.82),eye(12,4,.15,.15)],16,axis=axis)
        loft(PALE,'eyes',[eye(-9,-1,.2,.2,1),eye(-5,-.8,2,h*.65,1),
                        eye(0,-.8,2.6,h-1.25,1),eye(5,-.8,2,h*.62,1),
                        eye(9,1,.2,.2,1)],16,axis=axis)
        for mat,u,v,r,ry,t in [(JADE,-1,-.35,4.3,h-1.1,3.02),(INK,-1.4,.35,2.35,h-1.85,3.38),
                               (PALE,-2.6,1.3,1,1,4.43)]:
            loft(mat,'eyes',[eye(u-r,v,.1,.1,t),eye(u-.7*r,v,.65,ry*.73,t),
                           eye(u,v,.9,ry,t),eye(u+.7*r,v,.65,ry*.73,t),
                           eye(u+r,v,.1,.1,t)],12,axis=axis)
        slope = 1 if curled or (swept and s<0) else -1
        loft(MANE,'brow'+side,[eye(-7,7-slope,.4,.4,2.6),eye(-4,7.6,2,1.65,2.6),
                        eye(2,7.6+slope,2,1.5,2.6),eye(8,7+2*slope,.2,.2,2.6)],9,axis=axis)
    loft(MANE,head,[(0,199,9,14,12),(0,207,20,22,19),(0,214,27,20,20),
                    (0,220,29,11,11),(0,221,29,3,3)],18,direction=Y)
    # The long mane fans across the nape and ends over the shoulders.
    for j in range(-2,3):
        end = (150 if swept else 181)+3*abs(j)
        loft(MANE,head,[(6*j,213,22,7,6),(7*j,205,13,9,8),
                        (8*j,192,10+abs(j)*2,8,7),
                        (9*j,(192+end)/2,8+abs(j)*2,7,6),
                        (10*j+3,end,4+abs(j)*2,.25,.25)],10)
    # Side part with a long curl over one temple, or a high windblown crop.
    if curled:
        # A soft fringe parted off centre, tucked inside the horns.
        for j in range(-2,3):
            x = 7*j
            loft(MANE,head,[(x*.5,213,26,7,7),(x*.7,219,37,8,8),
                            (x,216,45-abs(j)*2,7,7),(x+3,211,49-abs(j)*2,6,5),
                            (x+7,203+abs(j)*2,55-abs(j)*3,.25,.25)],12)
    elif swept:
        for j in range(4):
            loft(MANE,head,[(-12+4*j,215,29,7,7),(-7+6*j,218,41,9,7),
                            (3+6*j,212,50-j*3,9,6),(16+4*j,202,51-j*4,7,5),
                            (23+3*j,190-j*4,44-j*3,5,4),
                            (13+4*j,180-j*6,41-j*3,.25,.25)],12)
        loft(MANE,head,[(-5,216,32,10,8),(-12,212,43,7,6),
                        (-21,204,46,5,4),(-26,193,39,.25,.25)],12)
    else:
        for j in range(-2,3):
            x = 7*j
            loft(MANE,head,[(x,206,35,7,7),(x,213,43-2*abs(j),8,8),
                            (x+3,220-abs(j),42-3*abs(j),7,6),
                            (x+8,227-3*abs(j),34-3*abs(j),4,5),
                            (x+10,230-4*abs(j),23,.2,.2)],11)
        loft(MANE,head,[(-9,218,39,7,6),(-12,213,46,7,5),
                        (-8,207,52,5,4),(-3,199,56,.2,.2)],11)
    return skin


if __name__ == '__main__':
    folder = Path(__file__).resolve().parents[1]/'assets/models/tango/cast'
    for variant in ('','-swept'):
        sculpt(bool(variant)).write(folder/f'dragon{variant}-rigged.glb')

    sculpt(False, curled=True).write(folder/'dragon-curled-rigged.glb',folder/'dragon-rigged.glb')
