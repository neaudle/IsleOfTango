"""Rebuild both dragon skins in place with Python 3, retaining the GLBs'
armatures, inverse bind matrices, material slots and animation tracks.
Coordinates in centimetres, Y up, +Z forward. Each section gives the
centre, half width and half depth of a ring, optionally its bone weights.
"""
import json
import struct
from math import cos, sin, tau, sqrt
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
            v = unit(cross(tangent,axis))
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

    def write(self,path):
        raw = path.read_bytes()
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
        data.extend(raw[28+length+offset:])
        doc['buffers'][0]['byteLength'] = len(data)
        header = json.dumps(doc,separators=(',',':')).encode()
        header += b' '*(-len(header)%4)
        path.write_bytes(struct.pack('<4sIII4s',b'glTF',2,28+len(header)+len(data),len(header),b'JSON')
                         +header+struct.pack('<I4s',len(data),b'BIN\0')+data)


def sculpt(swept):
    skin = Skin()
    loft = skin.loft
    hip,spine,chest,neck,head = 'pelvis','spine','chest','neck','head'
    bulk = 0 if swept else 2
    loft(PANTS,hip,[(0,71,-3,12,10),(0,75,-3,22,16),(0,84,-3,28,20),
                    (0,93,0,26,18),(0,102,2,18,14)],20,direction=Y)
    low = blend(hip,spine,.32)
    mid = blend(spine,chest,.5)
    # Short insulated jacket and a tall folded collar.
    loft(lambda i,a: PANTS if i==0 or (swept and i>6) else COAT,spine,[
        (0,94,1,26,20,low),(0,98,1,26,20,low),(0,100,2,27,20,low),
        (0,106,3,23,17),(0,114,6,18+bulk,15+bulk,mid),
        (0,122,8,18+bulk,15+bulk,chest),(0,134,12,21+bulk,17+bulk,chest),
        (0,141,13,24+bulk,16+bulk,chest),(0,146,14,22,15,chest),
        (0,151,16,13,11,chest)],24,direction=Y)
    loft(lambda i,a: PALE if sin(a)<-.6 else BODY,neck,[
        (0,142,14,13,12,chest),(0,153,17,13,12,blend(chest,neck,.6)),
        (0,164,22,11,12),(0,176,27,12,13,blend(neck,head,.35)),
        (0,187,30,15,14,head)],16,direction=Y)
    loft(lambda i,a: [PANTS,COAT,COAT,PALE,COAT,PANTS][i],blend(chest,neck,.4),[
        (0,140,14,19,18),(0,144,15,23,19),(0,151,16,19,18),
        (0,155,17,20,19),(0,157,17,20,19),(0,161,18,17,16),(0,161,19,11,10)],20,direction=Y)
    if swept:
        # Storm cape over the jacket, cut high enough to clear the elbows.
        loft(lambda i,a: [PANTS,PALE,PANTS,PANTS,PANTS][i],chest,[
            (0,129,11,34,21),(0,131,11,35,22),(0,133,11,35,22),
            (0,143,13,34,21),(0,149,14,28,19),(0,154,16,16,16)],24,direction=Y)
    else:
        # Contrasting storm flap along the fastening.
        loft(PANTS,spine,[(0,96,21,2,.6,low),(0,100,22,2,.6,low),
                          (0,106,20,2,.6),(0,114,23,2,.6,mid),
                          (0,122,25,2,.6,chest),(0,134,31,2,.6,chest),
                          (0,143,31,2,.6,chest)],8,direction=Y)
    for s,side in [(-1,'.L'),(1,'.R')]:
        thigh,shin,hock,foot = [name+side for name in ('thigh','shin','hock','foot')]
        # A continuous leg from the seat through the bent hock.
        loft(lambda i,a: PANTS if i<6 else (COAT if i==6 else BODY),thigh,[
            (16*s,96,-2,9,10,hip),(17*s,91,-2,14,16,blend(hip,thigh,.32)),
            (18*s,85,-1,16,18+bulk,blend(hip,thigh,.72)),
            (18*s,78,2,16,18+bulk),(18*s,70,6,15,17+bulk),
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
        loft(lambda i,a: (COAT if i<5 else PANTS if i<7 else BODY),upper,[
            (20*s,150,14,4,4,chest),(22*s,147,14,9,9,blend(chest,upper,.65)),
            (24*s,141,14,10+bulk,10+bulk),(26*s,133,13,10,10),
            (27*s,123,12,9,9,blend(upper,elbow,.12)),
            (27*s,117,12,10,10,blend(upper,elbow,.46)),
            (27*s,113,13,9,10,blend(upper,elbow,.73)),
            (27*s,110,15,8,9,elbow),(26*s,105,18,6,7,elbow),
            (24*s,98,23,4,5,blend(elbow,hand,.25)),(23*s,94,25,4,5,hand),
            (23*s,89,28,4,6,hand),(23*s,86,29,3,5,hand)],12)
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
        return cos(a)*(1+.22*y), y if y<0 else y*(1.25-.52*y*y)
    a,b,c,d = ['tail.0'+str(i) for i in range(1,5)]
    loft(lambda i,t: PALE if sin(t)>.62 else BODY,a,[
        (0,86,-7,19,18,hip),(0,83,-18,25,24,blend(hip,a,.5)),
        (0,76,-30,25,25),(0,64,-44,24,24),(0,51,-60,21,22,blend(a,b,.13)),
        (0,39,-79,19,20,blend(a,b,.5)),(1,29,-97,17,18,blend(a,b,.86)),
        (2,21,-118,15,16,b),(4,16,-135,13,14,blend(b,c,.22)),
        (7,13,-150,11,12,blend(b,c,.5)),(11,12,-165,10,11,blend(b,c,.83)),
        (17,11,-181,9,10,c),(24,12,-195,8,9,blend(c,d,.25)),
        (33,15,-208,7,8,blend(c,d,.5)),(44,20,-219,6,7,d),
        (55,28,-226,5,5,d),(64,39,-229,3,3,d),(70,52,-228,.3,.3,d)],20,shape=section)
    if not swept:
        loft(GOLD,d,[(42,20,-219,3,4),(53,30,-225,5,11),(61,40,-229,5,13),
                     (68,52,-229,3,8),(70,66,-225,.3,.3)],10,axis=Z)
    # Skull to nose bridge, with the lips and chin sharing the same loft.
    loft(lambda i,a: PALE if sin(a)<(-.32 if i<6 else -.12) else BODY,head,[
        (0,194,9,6,7),(0,194,13,15,15),(0,194,20,21,20),
        (0,194,30,23,22),(0,193,39,22,21),(0,192,46,19,18),
        (0,189,51,16,14),(0,186,56,13,10),(0,185,63,11,8),
        (0,185,68,9,7),(0,185,71,6,5),(0,185,72,3,3)],24,direction=Z)
    for s,side in [(-1,'.L'),(1,'.R')]:
        horn = 'horn'+side
        if swept:
            rows = [(12*s,209,24,6,6),(15*s,217,18,5,5),(18*s,222,7,4,4),
                    (23*s,227,-5,3,3),(27*s,234,-14,2,2),(30*s,244,-19,.2,.2)]
        else:
            rows = [(12*s,209,26,6,6),(16*s,217,23,5,5),(18*s,226,19,4,4),
                    (17*s,233,15,3,3),(13*s,239,13,2,2),(9*s,245,14,.2,.2)]
        loft(lambda i,a: GOLD if i>=4 else MANE,horn,rows)
        rise = 6 if swept else 20
        loft(lambda i,a: RED if sin(a)*s>.47 and i>0 else BODY,head,[
            (17*s,201,26,4,4),(23*s,203,23,7,5),(30*s,203+rise*.32,19,8,5),
            (38*s,203+rise*.68,13,5,3),(44*s,203+rise,7,.3,.3)],14,axis=Y)
        for j in range(2):
            loft(PALE,head,[(13*s,185+5*j,43,5,5),(19*s,183+6*j,37,6,6),
                            ((29+4*j)*s,177+10*j,25,.3,.3)],10,axis=Y)
        # Swept cheek locks.
        for j in range(3):
            end = (145 if swept else 172)+j*7
            loft(MANE,head,[(13*s,208,24+5*j,6,6),(20*s,202,17+6*j,7,7),
                            (23*s,193,15+6*j,6,7),(24*s,(193+end)/2,10+6*j,5,6),
                            ((21+j*5)*s,end,1+7*j,.25,.25)],10)
        loft(INK,head,[(4*s,188,70,1,1),(6*s,188.6,69,1.3,1.3),(8*s,190,67,.2,.2)],9,axis=Y)
        loft(INK,head,[(0,183,72,.45,.45),(6*s,182.7,71.1,.52,.52),
                       (9*s,182.5,68,.53,.53),(11*s,182.5,63,.55,.55),
                       (13*s,183,56,.65,.65),(15*s,187 if swept else 184,52,.3,.3)],7,axis=Y)
        # Layer the eyes on an oblique plane wrapping around the temples.
        def eye(u,v,r,h,depth=0):
            return ((12+.78*u+.625*depth)*s,198+v+(.17 if swept else .07)*u,48-.625*u+.78*depth,r,h)
        axis = (.625*s,0,.78)
        tilt = 1 if swept else 0
        loft(INK,head,[eye(-8,-1,.3,.3),eye(-5,0,2,3.6),eye(0,0,3,5.3-tilt),
                       eye(5,0,2,4.5-tilt),eye(10,3,.15,.15)],14,axis=axis)
        loft(PALE,head,[eye(-7,-1,.2,.2,1),eye(-4,-.5,1.9,2.9,1),
                        eye(0,-.6,2.5,4-tilt,1),eye(4,-.5,2,3-tilt,1),
                        eye(7,1,.2,.2,1)],14,axis=axis)
        for mat,u,v,r,h,t in [(JADE,-.7,.1,3.25,3.6-tilt,2.96),(INK,-1,.25,1.6,2.98-tilt,3.32),
                              (PALE,-1.9,1.2-tilt,.7,.7,4.18)]:
            loft(mat,head,[eye(u-r,v,.1,.1,t),eye(u-.7*r,v,.65,h*.73,t),
                           eye(u,v,.9,h,t),eye(u+.7*r,v,.65,h*.73,t),
                           eye(u+r,v,.1,.1,t)],12,axis=axis)
        loft(MANE,head,[eye(-7,8,.4,.4),eye(-3,8,2,1.6),eye(2,7,2,1.5),eye(7,5,.2,.2)],9,axis=axis)
    loft(MANE,head,[(0,199,9,14,12),(0,207,20,22,19),(0,214,27,20,20),
                    (0,220,29,11,11),(0,221,29,3,3)],18,direction=Y)
    # The long mane fans across the nape and ends over the shoulders.
    for j in range(-2,3):
        end = (150 if swept else 181)+3*abs(j)
        loft(MANE,head,[(6*j,213,22,7,6),(7*j,205,13,9,8),
                        (8*j,192,10+abs(j)*2,8,7),
                        (9*j,(192+end)/2,8+abs(j)*2,7,6),
                        (10*j+3,end,4+abs(j)*2,.25,.25)],10)
    for j in range(-2,3):
        x = j*7
        z = 48-abs(j)*2
        sign = -1 if swept else 1
        loft(MANE,head,[(x*.6,217,27,6,4),(x,216,39,7,5),(x+sign*(6-j),211,z,7,4),
                        (x+sign*(7-j),208+j,z+3,4,3),(x+sign*(2-j),194 if j==0 else 204+j,z+6,.2,.2)],10)
    return skin


if __name__ == '__main__':
    folder = Path(__file__).resolve().parents[1]/'assets/models/tango/cast'
    for variant in ('','-swept'):
        sculpt(bool(variant)).write(folder/f'dragon{variant}-rigged.glb')

