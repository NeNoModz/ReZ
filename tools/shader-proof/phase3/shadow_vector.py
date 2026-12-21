"""Combine consecutive read-only raw dwords of an existing shader.
Only bounded cbv_at/raw_at expressions, no arithmetic or resource changes.
"""
import argparse,collections,re,hashlib
from pathlib import Path

BLOCK=re.compile(r"\{ uint2 w = ((?:cbv_at|raw_at)\([^;]+\)); ([^{}]+)\}")
ASSIGN=re.compile(r"(\w+) = view_dword\(w, (\d+)u\);")
def rewrite(src):
    stats=collections.Counter()
    def replace(m):
        expr,body=m.groups()
        items=ASSIGN.findall(body)
        if len(items)<2 or [int(i) for _,i in items]!=list(range(len(items))):
            return m[0]
        if ASSIGN.sub("",body).strip():return m[0]
        # w.y <= MAX_BYTE>>2 for raw_at; cbv_at's unplaced small literal
        # offsets are checked. Largest 16 dwords do not wrap byte addresses.
        if len(items)>16:raise ValueError("Too many dwords")
        if expr.startswith("cbv_at("):
            off=re.search(r", (\d+)u\)$",expr)
            if not off or int(off[1])>1856:raise ValueError("Unexpected CBV offset")
        code=["{ uint2 w = "+expr+";"]
        for start in range(0,len(items),4):
            chunk=items[start:start+4]
            n=len(chunk)
            if n==1:
                code.append(f"{chunk[0][0]} = view_dword(w, {start}u);")
                continue
            code.append(f"uint{n} rez_words_{start} = heap_bab(w.x).Load{n}((w.y + {start}u) << 2u);")
            for j,(name,_) in enumerate(chunk):
                code.append(f"{name} = rez_words_{start}.{'xyzw'[j]};")
            stats[n]+=1
        return " ".join(code)+" }"
    result=BLOCK.sub(replace,src)
    if not stats:raise ValueError("No bounded vectorization matches")
    return result,dict(stats)

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("source",type=Path)
    p.add_argument("output",type=Path)
    a=p.parse_args()
    expected="2cbbda5cf0409753ea184c27b2a188a021b4837d040724c9e2f124fe2f78639e"
    if hashlib.sha256(a.source.read_bytes()).hexdigest()!=expected:
        raise SystemExit("Unknown source bytes; re-review before applying")
    out,stats=rewrite(a.source.read_text(encoding="utf8"))
    with a.output.open("x",encoding="utf8",newline="\n") as f:f.write(out)
    print("vector groups by width",stats)
