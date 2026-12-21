#!/usr/bin/env python3
"""Canonicalize DXIL main bodies after applying only the proven local cast rewrite."""
import collections, math, pathlib, re, struct

def parse(path):
 s=path.read_text().splitlines()
 i=next(i for i,l in enumerate(s) if l.startswith('define void @main() {'))
 out=[]
 for l in s[i+1:]:
  if l=='}': break
  m=re.match(r'; <label>:(\d+)',l)
  if m: out.append(('label','%'+m[1])); continue
  l=l.split(';')[0].strip()
  if not l:continue
  out.append(('row', l))
 return out

def constant(s):
 try:
  return struct.unpack('>d', bytes.fromhex(s[2:]))[0] if s.startswith("0x") else float(s)
 except ValueError:return None

def rewrite(rows):
 defs={}
 for kind,s in rows:
  m=re.match(r'(%\d+) = (.*)',s)
  if kind=='row' and m:defs[m[1]]=m[2]
 extra_dead=set(); changes={}
 for id,s in defs.items():
  cast=re.fullmatch(r'(fpto(?:ui|si)) float (%\d+) to i32',s)
  if not cast:continue
  guard=cast[2];match=re.fullmatch(r'select i1 (%\d+), float 0.000000e\+00, float (%\d+)',defs.get(guard,''))
  if not match:continue
  cond,mul=match.groups()
  comp=re.fullmatch(r'fcmp oeq float (.*), (.*)',defs.get(cond,''))
  if not comp:continue
  if comp[1]=='0.000000e+00':x=comp[2]
  elif comp[2]=='0.000000e+00':x=comp[1]
  else:continue
  product=re.fullmatch(r'fmul float (.*), (.*)',defs.get(mul,''))
  if not product:continue
  if product[1]==x:k=constant(product[2])
  elif product[2]==x:k=constant(product[1])
  else:continue
  if k is None or not math.isfinite(k) or not 2**-126<=abs(k)<=2**32:continue
  changes[id]=id+' = '+cast[1]+' float '+mul+' to i32'
  extra_dead.update([guard,cond])
 for i,(kind,s) in enumerate(rows):
  if kind=='row' and s.split(' = ')[0] in changes:rows[i]=(kind,changes[s.split(' = ')[0]])
 # Delete only recognized guards and their comparators if they are dead.
 removed=0
 while True:
  counts=collections.Counter()
  for kind,s in rows:
   if kind=='row':counts.update(re.findall(r'%\d+',s.split(' = ',1)[-1]))
  newrows=[]
  for kind,s in rows:
   id=s.split(' = ')[0]
   if kind=='row' and id in extra_dead and counts[id]==0:removed+=1;continue
   newrows.append((kind,s))
  if len(newrows)==len(rows):break
  rows=newrows
 return rows,len(changes),removed

def norm(rows):
 renumber={'%0':'B0'}
 ni=0; nb=1
 for kind,row in rows:
  if kind=='label':renumber[row]='B'+str(nb);nb+=1
  elif (m:=re.match(r'(%\d+) = ',row)):
   renumber[m[1]]='I'+str(ni);ni+=1
 return [(kind,re.sub(r'%\d+',lambda m:renumber.get(m[0],m[0]),row)) for kind,row in rows]

if __name__=='__main__':
 for orig,candidate in [('baseline','candidate'),('baseline-hot','candidate-hot')]:
  for p in sorted(pathlib.Path(orig).glob('*.asm')):
   base,n,dead=rewrite(parse(p));new=parse(pathlib.Path(candidate)/p.name)
   a,b=norm(base),norm(new)
   ok=a==b
   print(orig,p.name,n,dead,'MATCH' if ok else 'DIFF', len(a),len(b))
   if not ok:
    import difflib
    name=f'{orig}-{p.name}.diff'
    pathlib.Path(name).write_text('\n'.join(difflib.unified_diff([repr(x) for x in a],[repr(x) for x in b],n=1)))
