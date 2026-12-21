"""Rebind existing converted drawable's BumpTex/SpecularTex to supplied maps.
This is a material compatibility experiment. It does not generate geometry.
Specular uses a neutral diagnostic map since the donor channel meanings are unknown.
"""
import struct, subprocess
from pathlib import Path
from o6_dictionary import open_part, require
from o6_diffuse import tile, untile
from texture_binding_check import inspect

def rebind(blob, maps):
    r, models=open_part(blob)
    group=r.readv(models[0]['drawable']+16,32)
    dic=r.readv(group+8,64)
    require(r.u32(dic+24)==1,'Expected a single embedded base texture')
    ptr=r.readv(dic+48,8)
    keys=r.readv(dic+32,4)
    pairs=[(r.u32(keys),struct.unpack_from('<Q',r.virtual,ptr)[0])]
    shader=r.readv(r.readv(group+16,8),40)
    layout, values=r.readv(shader+32,8),r.readv(shader+16)
    refs={}
    def patch(at,fmt,*args):
        data=struct.pack('<'+fmt,*args)
        r.allow_patch(at,len(data));r.patch_virtual(at,data)
    for i in range(r.virtual[layout+1]):
        slot=r.u32(layout+8+i*8)
        if slot not in maps:continue
        ref=r.readv(values+i*8,56)
        rec=r.readv(ref+48,16)
        tag=struct.unpack_from('<Q',r.virtual,rec)[0]
        require(tag&7==5,'Texture record type')
        refs[slot]=((tag&~7)-0x50000000,rec)
    require(set(refs)==set(maps),'Missing texture binding')
    for slot,(pixels,w,h,key,name64) in maps.items():
        head,rec=refs[slot]
        patch(head+8,'I',key);patch(rec+8,'Q',name64)
        r.physical.extend(bytes(-len(r.physical)%4096))
        tiled=tile(pixels,w,h)
        require(untile(tiled,w,h)==pixels,'Texture swizzle mismatch')
        data=r.append_physical(tiled)
        r.physical.extend(bytes(-len(r.physical)%65536))
        name=0x50000000+len(r.virtual)
        r.append_virtual(struct.pack('<QIIQQ',6,key,0,name|5,name64))
        at=0x50000000+len(r.virtual)
        block=bytearray(112)
        struct.pack_into('<IHHI',block,8,len(tiled)//4,4,8,0x980)
        struct.pack_into('<Q',block,24,data)
        # DXGI 87: linear BGRA8 for non-color maps.
        struct.pack_into('<QQHHHBBBBB',block,40,at+80,name+16,w,h,1,1,87,5,0,1)
        struct.pack_into('<I',block,68,65536)
        struct.pack_into('<I',block,76,2)
        struct.pack_into('<Q',block,96,0xffffffffffff0241)
        r.append_virtual(block)
        pairs.append((key,at))
    pairs.sort()
    ptrs=r.append_virtual(b''.join(struct.pack('<Q',p) for _,p in pairs))
    hashes=r.append_virtual(b''.join(struct.pack('<I',k) for k,_ in pairs))
    n=len(pairs)
    new=r.append_virtual(bytes(24)+struct.pack('<QQQQQ',n,hashes,n|(n<<16),ptrs,n|(n<<16)))
    patch(group+8,'Q',new)
    require(len(r.virtual)<=65536,'Virtual section exceeds one chunk')
    out=r.serialize()
    rr,mm=open_part(out)
    require(len(mm)==len(models),'Changed lods')
    require(rr.physical.startswith(r._p),'Changed geometry payload')
    return out
