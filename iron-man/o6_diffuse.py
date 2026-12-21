"""Offline single-mip BGRA8 diffuse study, no pack registration.
Based on the OpenSix MIT format reference, see OPENSIX_FORMAT_REFERENCE_LICENSE.txt.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import struct
import subprocess

import numpy as np
from o6_dictionary import open_part, require, SLOTS
from o6_textures import validate


def tile(data, width, height):
    require(len(data)==width*height*4 and 0<width<=2048 and 0<height<=2048, 'Invalid BGRA')
    # 32x32 texels per 4096-byte block. Destination index in 32-bit units.
    x = np.arange(32)
    y = x[:,None]
    order = (x&3) | (y&7)<<2 | (x&4)<<3 | (y&8)<<3 | (x&8)<<4 | (y&16)<<4 | (x&16)<<5
    w,h = (width+31)//32,(height+31)//32
    linear = np.zeros((h*32,w*32),dtype='<u4')
    linear[:height,:width] = np.frombuffer(data,'<u4').reshape(height,width)
    tiled = np.empty((h,w,1024),dtype='<u4')
    tiled[:,:,order] = linear.reshape(h,32,w,32).transpose(0,2,1,3)
    return tiled.tobytes()


def untile(data, width, height):
    # Independent inverse: axis permutation from physical block order to y,x.
    w,h = (width+31)//32,(height+31)//32
    bits = np.frombuffer(data,'<u4').reshape(h,w,*([2]*10))
    rows = bits.transpose(0,3,5,7,8,9,1,2,4,6,10,11).reshape(h*32,w*32)
    return rows[:height,:width].tobytes()


def references(r, d):
    group = r.readv(d+16,32)
    shader = r.readv(r.readv(group+16,8),40)
    layout, values = r.readv(shader+32,8), r.readv(shader+16)
    found = []
    for i in range(r.virtual[layout+1]):
        if r.u32(layout+8+8*i)==0xc8e8c282:
            ref = r.readv(values+8*i,56)
            rec = r.readv(ref+48,16)
            tag, = struct.unpack_from('<Q', r.virtual, rec)
            require(tag&7==5 and 0x50000000<=tag<0x50000000+len(r.virtual)-10, 'Unknown texture record')
            found.append(((tag&~7)-0x50000000,rec))
    require(len(found)==1,'Expected exactly one diffuse parameter')
    return group,found[0]


def embed(blob, pixels, width, height, key, name64):
    r,models = open_part(blob)
    group,(head,rec) = references(r,models[0]['drawable'])
    require(not r.u32(group+8),'Existing embedded textures')
    def patch(at,fmt,*args):
        payload = struct.pack('<'+fmt,*args)
        r.allow_patch(at,len(payload))
        r.patch_virtual(at,payload)
    patch(head+8,'I',key)
    patch(rec+8,'Q',name64)
    r.physical.extend(bytes(-len(r.physical)%4096))
    tiled = tile(pixels,width,height)
    ptr = r.append_physical(tiled)
    r.physical.extend(bytes(-len(r.physical)%65536))
    name = 0x50000000+len(r.virtual)
    r.append_virtual(struct.pack('<QIIQQ',6,key,0,name|5,name64))
    at = 0x50000000+len(r.virtual)
    block = bytearray(112)
    struct.pack_into('<IHHI',block,8,len(tiled)//4,4,8,0x980)
    struct.pack_into('<Q',block,24,ptr)
    struct.pack_into('<QQHHHBBBBB',block,40,at+80,name+16,width,height,1,1,91,5,0,1)
    struct.pack_into('<I',block,68,65536)
    struct.pack_into('<I',block,76,2)
    struct.pack_into('<Q',block,96,0xffffffffffff0241)
    r.append_virtual(block)
    pointers = r.append_virtual(struct.pack('<Q',at))
    keys = r.append_virtual(struct.pack('<I',key))
    dictionary = r.append_virtual(bytes(24)+struct.pack('<QQQQQ',1,keys,65537,pointers,65537))
    patch(group+8,'Q',dictionary)
    require(len(r.virtual)<=65536,'Virtual section exceeds one chunk')
    patch(r.readv(8,10)+8,'BB',1,1)
    result = r.serialize()
    check(result,pixels,width,height,key,name64)
    return result


def check(blob,pixels,width,height,key,name64):
    r,models = open_part(blob)
    group,(head,rec) = references(r,models[0]['drawable'])
    dic = r.readv(group+8,64)
    block = r.readv(r.readv(dic+48,8),112)
    name = r.readv(block+48,16)
    require(r.u32(head+8)==r.u32(r.readv(dic+32,4))==r.u32(name-8)==key,'Texture key mismatch')
    require(all(struct.unpack_from('<Q',r.virtual,i+8)[0]==name64 for i in (rec,name)), 'Name mismatch')
    require(struct.unpack_from('<HHHBBBBB',r.virtual,block+56)==(width,height,1,1,91,5,0,1),'Format mismatch')
    size = r.u32(block+8)*4
    start = r.readp(block+24,size,4096)
    require(untile(r.physical[start:start+size],width,height)==pixels,'Texture roundtrip failed')


def run(source,textures,vicerpf,output):
    manifest = json.loads((textures/'texture-manifest.json').read_text())
    stage = json.loads((source/'offline.json').read_text())
    require(stage['source_glb_sha256']==manifest['source_glb_sha256'],'Different GLBs')
    validate(textures,manifest)
    output.mkdir(parents=True,exist_ok=False)
    maps = {}
    for m in manifest['materials']:
        t = m['roles']['albedo']
        require(re.fullmatch('[a-z0-9_]+',t['name']),'Invalid texture name')
        hashes = [int(subprocess.check_output([str(vicerpf.resolve()),'hash',mode,t['name']]),16)
                  for mode in ('joaat','name64')]
        maps[m['name']] = ((textures/t['file']).read_bytes(),t['width'],t['height'],*hashes)
    for item in stage['entries']:
        name = item['file']
        require(name in [SLOTS[item['material']]+suffix+'.zdd.study' for suffix in ('','+hi','+lo')],'Unexpected path')
        blob = (source/name).read_bytes()
        require(hashlib.sha256(blob).hexdigest()==item['sha256'],'Changed geometry')
        result = embed(blob,*maps[item['material']])
        (output/name).write_bytes(result)
        item['sha256'] = hashlib.sha256(result).hexdigest()
    stage['single_mip_diffuse'] = True
    (output/'offline.json').write_text(json.dumps(stage,indent=2),encoding='utf8')


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    for arg in ('source','textures','vicerpf','output'):
        parser.add_argument(arg,type=Path)
    run(**vars(parser.parse_args()))
