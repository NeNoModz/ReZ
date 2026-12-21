"""Inspect an existing converted drawable's texture bindings; no asset generation."""
from pathlib import Path
from o6_dictionary import open_part
import argparse, struct, json
def inspect(path):
    r, models=open_part(path.read_bytes())
    group=r.readv(models[0]['drawable']+16,32)
    shader=r.readv(r.readv(group+16,8),40)
    layout,values=r.readv(shader+32,8),r.readv(shader+16)
    parameters={}
    for i in range(r.virtual[layout+1]):
        slot=r.u32(layout+8+8*i)
        if not r.u32(values+8*i):continue
        ref=r.readv(values+8*i,56)
        rec=r.readv(ref+48,16)
        tag=struct.unpack_from('<Q',r.virtual,rec)[0]
        if tag&7!=5: continue
        h=(tag&~7)-0x50000000
        parameters[f'{slot:08x}']={'key':f'{r.u32(h+8):08x}','name':f'{struct.unpack_from("<Q",r.virtual,rec+8)[0]:016x}'}
    entries=set()
    if r.u32(group+8):
        dic=r.readv(group+8,64)
        n=r.u32(dic+24)
        keys=r.readv(dic+32,n*4)
        entries={f'{r.u32(keys+i*4):08x}' for i in range(n)}
    for p in parameters.values():p['embedded']=p['key'] in entries
    return parameters
if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('folder',type=Path)
    args=p.parse_args()
    print(json.dumps({f.name:inspect(f) for f in sorted(args.folder.rglob('*.zdd'))},indent=2))
