"""Diagnostic for a user-converted drawable: neutralize only inherited COLOR0.
No shader or geometric changes; no assumption about undocumented material masks.
"""
from pathlib import Path
from o6_dictionary import open_part, require
import struct, hashlib, json, argparse
def change(blob):
    r,models=open_part(blob)
    vs=struct.unpack_from('<I',blob,8)[0]&0x7ffffff0
    ranges=[]
    result=bytearray(blob)
    for model in models:
        for geo in model['geos']:
            d=geo['decl']; n=r.u32(d+312)>>10
            size=r.virtual[d+208+24]; kind=r.virtual[d+260+24]
            if not size:continue
            require(size==4 and kind==28 and n>0,'Unexpected COLOR0 format')
            offset=r.u32(d+24*4)
            require(offset>=128 and offset+n*4<=geo['vertex_bytes'],'COLOR0 bounds')
            start=16+vs+geo['vertex_data']+offset
            old=blob[start:start+4*n]
            require(len(old)==4*n and old==old[:4]*n and old[3]==255,'Unexpected source color')
            if old[:4]==b'\xff'*4:continue
            result[start:start+4*n]=b'\xff'*(4*n)
            ranges.append(dict(offset=start,length=4*n,old=old[:4].hex()))
    ranges.sort(key=lambda r:r['offset'])
    for a,b in zip(ranges,ranges[1:]):require(a['offset']+a['length']<=b['offset'],'Overlapping streams')
    return bytes(result),ranges
def sha(b):return hashlib.sha256(b).hexdigest()
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('source',type=Path);p.add_argument('output',type=Path);args=p.parse_args()
    args.output.mkdir(exist_ok=True,parents=True)
    rows=[]
    for path in sorted(args.source.glob('*.zdd')):
        old=path.read_bytes();new,ranges=change(old)
        if not ranges:continue
        (args.output/path.name).write_bytes(new)
        rows.append(dict(name=path.name,old=sha(old),new=sha(new),ranges=ranges))
    (args.output/'tint.json').write_text(json.dumps(rows,indent=2))
