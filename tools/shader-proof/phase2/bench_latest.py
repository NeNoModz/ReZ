import subprocess,pathlib,re,statistics,json,os,sys,hashlib
root=pathlib.Path('.')
files=sorted(root.glob('*.dxbc'))
candidate=sys.argv[1] if len(sys.argv)>1 else 'alike-pruned'
samples=int(sys.argv[2]) if len(sys.argv)>2 else 4
results=[]
for m in ('off','hot'):
 env=os.environ.copy();env.pop('PROOF_CHECK',None);env.pop('REZ_GENESIS_V',None)
 if m=='hot':env['REZ_GENESIS_V']='hot'
 for i in range(samples):
  for name in (['baseline','candidate'] if i%2==0 else ['candidate','baseline']):
   prog='./latest-baseline' if name=='baseline' else './'+candidate
   p=subprocess.run([prog,*map(str,files)],capture_output=True,text=True,check=True,env=env)
   times={a:int(b) for a,b in re.findall(r'([^\s]+\.dxbc) \w+: \d+ bytes, (\d+) us',p.stdout)}
   assert len(times)==5,p.stdout
   for x in files:
    path=pathlib.Path(str(x)+'.dxil')
    assert path.read_bytes()==(root/'latest-baseline-output'/m/path.name).read_bytes(),(m,name,x)
   result={'mode':m,'run':i,'variant':name,'times_us':times}
   results.append(result)
   print(m,i,name,sum(times.values()),times[files[0].name],flush=True)
out=root/(candidate+'-bench.json')
out.write_text(json.dumps(results,indent=2)+'\n')
for m in ('off','hot'):
 for f in files:
  vals=[statistics.median([r['times_us'][f.name] for r in results if r['mode']==m and r['variant']==v]) for v in ('baseline','candidate')]
  print(m,f.name,*vals,round((1-vals[1]/vals[0])*100,2),flush=True)
