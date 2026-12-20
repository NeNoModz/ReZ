"""Private ZDD geometry trial for verified Mark 85 templates. Never install these files.
Layout references: OpenSix Gta6GeometryWriter and Gta6PedPartConverter, see
OPENSIX_FORMAT_REFERENCE_LICENSE.txt. Keep donor material and page data unverified.
"""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import tempfile
import zipfile

import numpy as np
from native_resource import Resource, _geometry
from native_import import build_resource, load_parts, load_rig, require
from native_donor_vertices import _positions
from native_vertices import encode_vertices
from o6_parts import split_materials


def open_part(blob):
    magic, ver, v, p = struct.unpack_from('<4sIII', blob)
    require(magic == b'RSC8' and ver & 255 == 0xb1, 'Expected a decoded dictionary')
    # Share the arena bounds checker by normalizing only its internal version.
    h = bytearray(blob[:16])
    h[4] = 0x62
    r = Resource(h, blob[16:16+(v & 0x7ffffff0)], blob[16+(v & 0x7ffffff0):])
    r.header = blob[:16]
    require(r.u16(0x38) == 1, 'Expected a single drawable')
    d = r.readv(r.readv(0x30,8), 0x90,16)
    sg = r.readv(d+0x10,32)
    require(r.u16(sg+24) == 1, 'Unexpected shader count')
    shader = r.u32(r.readv(r.readv(sg+16,8),4))
    models = []
    for lod in range(4):
        field = d+80+8*lod
        if not r.u32(field):
            continue
        a = r.readv(field,16)
        require(r.u16(a+8) == 1,'Multi-model LOD')
        m = r.readv(r.readv(a,8),64)
        count = r.u16(m+54)
        require(0 < count <= 64 and count == r.u16(m+16) == r.u16(m+18), 'Geometry count')
        ga = r.readv(m+8,8*count)
        geos = [_geometry(r,ga+8*i) for i in range(count)]
        require(r.u32(m+48)&0x400 and r.u16(m+20) == r.u32(m+48)&255,'Unexpected palette')
        models.append(dict(drawable=d,model=m,lod=lod,shader=hex(shader),geos=geos,**geos[0]))
    require(models and models[0]['lod']==0,'No main LOD')
    return r,models


def frames(part):
    pos, uv, n = [np.asarray(part[k],dtype=float) for k in ('positions','uvs','normals')]
    n /= np.linalg.norm(n,axis=1)[:,None]
    tri = np.asarray(part['triangles'])
    a,b,c = tri.T
    e,f = pos[b]-pos[a],pos[c]-pos[a]
    u,v = uv[b]-uv[a],uv[c]-uv[a]
    det = u[:,0]*v[:,1]-v[:,0]*u[:,1]
    inv = np.divide(1.,det,out=np.zeros_like(det),where=abs(det)>1e-12)[:,None]
    t,h = np.zeros_like(n),np.zeros_like(n)
    for i in tri.T:
        np.add.at(t,i,(e*v[:,1:]-f*u[:,1:])*inv)
        np.add.at(h,i,(f*u[:,:1]-e*v[:,:1])*inv)
    t -= n*np.sum(n*t,axis=1)[:,None]
    bad = np.linalg.norm(t,axis=1)<1e-9
    t[bad] = np.cross(n[bad],np.eye(3)[np.argmin(abs(n[bad]),axis=1)])
    t /= np.linalg.norm(t,axis=1)[:,None]
    sign = (np.sum(np.cross(n,t)*h,axis=1)<0).astype('<u4')

    def octcode(vec,bits):
        vec = vec/np.sum(abs(vec),axis=1)[:,None]
        xy = vec[:,:2]
        xy = np.where(vec[:,2:]<0,(1-abs(xy[:,::-1]))*np.where(xy>=0,1,-1),xy)
        x,y = np.rint((xy+1)*((1<<bits)-1)/2).astype('<u4').T
        return x | y<<bits

    packed = octcode(n,8) | octcode(t,7)<<16 | sign<<30
    x,y,z = np.rint((t+1)*511.5).astype('<u4').T
    tangent = x | y<<10 | z<<20 | ((1-sign)*3)<<30
    return packed.astype('<u4').tobytes(),tangent.astype('<u4').tobytes()


def encode(part,joints,r,g):
    n = len(joints)
    raw = encode_vertices(part['positions'],part['normals'],part['uvs'],joints,part['weights'],bytes(128))
    s,buf = raw['stream_offsets'],raw['data']
    normal,tangent = frames(part)
    uv = np.rint(np.asarray(part['uvs'])*8192)
    require(uv.min()>=-32768 and uv.max()<32768,'UV overflow')
    streams = {4:normal,10:tangent,16:buf[s[16]:s[20]],17:bytes(4*n),
               20:buf[s[20]:s[28]:2],21:bytes(4*n),28:uv.astype('<i2').tobytes()}
    start = g['vertex_data']
    src = bytes(r.physical[start:start+g['vertex_bytes']])
    data = bytearray(src[:128])
    decl = bytearray(r.virtual[g['decl']:g['decl']+316])
    old = struct.unpack_from('<I',decl,312)[0]
    count = old>>10
    struct.pack_into('<I',decl,312,n<<10 | old&1023)
    old_to_new = {}
    for slot in range(52):
        size = decl[208+slot]
        if not size:
            continue
        offset = struct.unpack_from('<I',decl,4*slot)[0]
        require(offset>=128 and offset+size*count<=len(src) and count>0,'Invalid template stream')
        old_to_new[offset] = len(data)
        struct.pack_into('<I',decl,4*slot,len(data))
        if slot==0:
            require(size==8 and decl[260]==16,'Packed positions required')
            struct.pack_into('<I',data,108,2)
            _positions(data,part['positions'])
        elif slot in streams:
            require(decl[260+slot]=={4:41,10:24,16:28,17:28,20:30,21:30,28:38}[slot]
                    and len(streams[slot])==size*n,'Unsupported vertex format')
            data.extend(streams[slot])
        else:
            require(slot in (24,25,26,29,30,31,33),'Unexpected auxiliary channel')
            common = Counter(src[i:i+size] for i in range(offset,offset+size*count,size)).most_common(1)
            data.extend(common[0][0]*n)
    for at in range(0,92,4):
        word = struct.unpack_from('<I',data,at)[0]
        if word:
            new = old_to_new[(word>>8)*2]
            struct.pack_into('<I',data,at,(new//2)<<8 | word&255)
    return dict(data=data,declaration=decl)


def convert(blob,parts,rig):
    r,models = open_part(blob)
    # Preserve the observed drawable-to-model offset instead of moving the suit down a metre.
    d = models[0]['drawable']
    base = r.readv(models[0]['model']+24,32)
    def vec(off):
        return np.array(struct.unpack_from('<3f',r.virtual,off))
    shifts = [vec(d+48+i)-vec(base+i) for i in (0,16)]
    for g in models:
        build_resource(r,g,parts,rig,'donor-packed',part_encoder=encode)
    lo,hi = [vec(d+48+i*16)+shifts[i] for i in range(2)]
    center = (lo+hi)/2
    struct.pack_into('<4f',r.virtual,d+32,*center,np.linalg.norm(hi-lo)/2)
    struct.pack_into('<3f',r.virtual,d+48,*lo)
    struct.pack_into('<3f',r.virtual,d+64,*hi)
    require(len(r.virtual)<=65536,'System section too large')
    return r.serialize()


def inspect_archive(path):
    result = {}
    with zipfile.ZipFile(path) as z:
        require(len(z.infolist())==23 and sum(x.file_size for x in z.infolist())<64<<20,'Unexpected export size')
        for row in json.loads(z.read('parts.json').decode('utf-8-sig')):
            name = row['name']
            blob = z.read(name+'.zdd')
            require(row['available'] and name not in result and len(blob)==row['bytes'] and
                    hashlib.sha256(blob).hexdigest()==row['sha256'].lower(),'Invalid donor entry')
            open_part(blob)
            result[name] = blob
    require(len(result)==22,'Missing donor templates')
    return result


def verify(blob, parts, rig, reader):
    """Adapt a temporary copy for the pinned fragment reader, preserving geometry bytes."""
    from native_skin_palette import build_palette
    pal = build_palette(rig, [j for p in parts for j in p['joints']],
                        [w for p in parts for w in p['weights']])
    r, models = open_part(blob)
    errors = []
    for info in models:
        d, m = info['drawable'], info['model']
        count = r.u16(m+20)
        table = r.readv(m+40,4*count,4)
        hashes = list(struct.unpack_from(f'<{count}I',r.virtual,table))
        require(hashes == pal['hashes'], 'Palette mismatch')
        for geo,src in zip(info['geos'],parts):
            # Joint numbering in the reader is first-use order. Independently verify
            # actual palette hashes so a permutation cannot pass that comparison.
            n = len(src['positions'])
            start = geo['vertex_data']
            def stream(slot):
                offset = r.u32(geo['decl']+4*slot)
                require(128 <= offset <= geo['vertex_bytes']-4*n,'Truncated skin stream')
                return np.frombuffer(r.physical, dtype='u1', count=4*n, offset=start+offset).reshape(n,4)
            w, j = stream(16), stream(20)
            require(j.max()<len(hashes),'Out of bounds palette index')
            expected = np.asarray([b['name_hash'] for b in rig['bones']])[np.asarray(src['joints'])]
            require(np.all((w==0) | (np.asarray(hashes)[j]==expected)),'Joint hash changed')
        data = bytearray(blob)
        data[4] = 0x62
        struct.pack_into('<Q',data,40,0x50000000+d)
        struct.pack_into('<Q',data,d+96,0x50000000+r.readv(d+80+info['lod']*8))
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp)/'reader-only.zft'
            path.write_bytes(data)
            decoded = json.loads(subprocess.check_output([str(reader.resolve()),str(path)]))
        require(len(decoded['geometries']) == len(parts), 'Wrong geometry count')
        # Upstream enumerates previously unseen hashes in first-use order.
        order = {}
        worst = 0.
        for part, geo in zip(parts, decoded['geometries']):
            require(np.array_equal(np.asarray(geo['indices']).reshape(-1,3),part['triangles']), 'Topology changed')
            for field, tolerance in [('positions',1e-4),('uvs',1/8192)]:
                a,b = np.asarray(geo[field]),np.asarray(part[field])
                require(a.shape==b.shape and np.max(abs(a-b)) < tolerance, field+' mismatch')
            a,b = np.asarray(geo['normals']),np.asarray(part['normals'])
            require(a.shape==b.shape and np.all(np.isfinite(a)), 'Invalid normals')
            dot = (a*b).sum(1)/(np.linalg.norm(a,axis=1)*np.linalg.norm(b,axis=1))
            require(np.all(dot>0.9998),'Normal mismatch')
            worst = max(worst,float(np.degrees(np.arccos(np.clip(dot.min(),-1,1)))))
            weights = np.asarray(geo['weights'])
            require(not weights[:,4:].any() and np.all(weights.sum(1)==255),'Invalid weights')
            w = np.asarray(part['weights'])
            require(np.max(abs(weights[:,:4]/255-w/w.sum(1)[:,None])) <= 1/255+1e-7,'Weight mismatch')
            for src, dst, row in zip(part['joints'],geo['joints'],geo['weights']):
                for joint,actual,weight in zip(src,dst,row):
                    if weight:
                        if decoded['bone_names'][0]=='FACIAL_C_FacialRoot':
                            require(actual == 43 + order.setdefault(joint,len(order)) and decoded['bone_names'][actual] == '', 'Facial palette mismatch')
                        else:
                            require(order.setdefault(joint,len(order))==actual,'Joint mismatch')
        errors.append(worst)
    return errors


# Material channel trials only. Slot names are not anatomical assignments.
SLOTS = dict(Gold_Part='sc_slow_demon_bodylowergen_mr1_000_o_full',
             Lights='schornsdemon_mr1_000_regular_ws00_full',
             Arc_Reactor='schelmetdemon_mr1_000_regular_ws00_full',
             Red_Part='sc_slow_demon_bodyuppergen_mr1_000_o_full',
             Glass='scloweraccsdemon_mr1_001_regular_ws00_full',
             Silver_Part='scupperaccsdemon_mr1_001_regular_ws00_full')


def run(glb, skeleton, archive, reader, output):
    donors = inspect_archive(archive)
    require(not output.exists(),'Select an unused output directory')
    rig = load_rig(skeleton)
    parts, materials, digest = load_parts(glb,rig)
    require(len(materials)==len(SLOTS) and {m['name'] for m in materials}==set(SLOTS),'Unexpected suit')
    output.mkdir(parents=True)
    report = dict(installable=False, source_glb_sha256=digest, entries=[])
    for mat,group in zip(materials,split_materials(parts,materials)):
        for suffix in ('','+hi','+lo'):
            name = SLOTS[mat['name']]+suffix
            blob = convert(donors[name],group,rig)
            angles = verify(blob,group,rig,reader)
            path = output/(name+'.zdd.study')
            path.write_bytes(blob)
            report['entries'].append(dict(file=path.name,material=mat['name'],max_normal_degrees=angles,
                                          sha256=hashlib.sha256(blob).hexdigest()))
            print(name,angles,flush=True)
    (output/'offline.json').write_text(json.dumps(report,indent=2), encoding='utf8')


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    for arg in ('glb','skeleton','archive','reader','output'):
        parser.add_argument(arg,type=Path)
    run(**vars(parser.parse_args()))
