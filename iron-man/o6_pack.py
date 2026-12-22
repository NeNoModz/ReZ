"""Build from the fitted user mesh, staged maps and local donor export."""
import json, struct, subprocess, zipfile, sys
from pathlib import Path
import numpy as np
from PIL import Image
from native_import import split_part, load_parts, load_rig
from o6_dictionary import SLOTS, convert, inspect_archive, verify, open_part
from o6_diffuse import embed
from o6_textures import registry_colour

slots=list(SLOTS.values())
fields='positions normals uvs joints weights'.split()

def group_mesh(rig,parts):
    def region(b):
        if 'Head' in b or 'Neck' in b: return 2
        if 'Foot' in b or 'Toe' in b: return 4
        if any(t in b for t in ('Thigh','Calf','Pelvis')): return 0
        return 3
    tags=np.array([region(b['name']) for b in rig['bones']])
    groups=[dict(name='armor',primitive=0,material=0,triangles=[],**{k:[] for k in fields}) for _ in range(6)]
    for p in parts:
        mat=p['material']
        if mat==4: continue
        t=np.array(p['triangles'])
        w=np.array(p['weights'])
        bones=tags[np.array(p['joints'])]
        pick=np.argmax(np.stack([((bones==i)*w).sum(1)[t].sum(1) for i in range(6)]),axis=0)
        if 'Faceplate' in p['name']: pick[:]=1
        if mat==2: pick[:]=5
        for i in np.unique(pick):
            q=groups[i]
            v,tr=np.unique(t[pick==i].flatten(),return_inverse=True)
            q['triangles'].extend(map(tuple,(tr.reshape(-1,3)+len(q['positions'])).tolist()))
            for k in fields:
                a=np.asarray(p[k])[v]
                if k=='uvs' and i!=5:
                    cell=[0,1,3,5].index(mat)
                    a=(a*1023+0.5+np.array([cell%2,cell//2])*1024)/2048
                q[k].extend(a.tolist())
    return [split_part(q) for q in groups]

def build(rig,parts,mats,sha):
    root=Path('o6-textures')
    meta=json.loads((root/'texture-manifest.json').read_text())
    if meta['source_glb_sha256']!=sha: raise ValueError('wrong textures')
    def pic(i):
        t=meta['materials'][i]['roles']['albedo']
        return Image.frombytes('RGBA',(t['width'],t['height']),(root/t['file']).read_bytes(),'raw','BGRA')
    atlas=Image.new('RGBA',(2048,2048))
    for j,i in enumerate([0,1,3,5]):
        atlas.paste(pic(i).resize((1024,1024),Image.Resampling.LANCZOS),(1024*(j%2),1024*(j//2)))
    groups=group_mesh(rig,parts)
    donors=inspect_archive(next(Path('../upload').glob('REZ-Mark85-Parts-*.zip')))
    tool=Path('native-import-tools/vicerpf').resolve()
    reader=tool.parent/'upstream-reader/rez-upstream-reader'
    hidden=sorted(set(k.split('+')[0] for k in donors)-set(slots))
    h=dict(name='hidden',primitive=0,material=0,positions=[[0,0,0],[.001,0,0],[0,0,.001]],normals=[[0,-1,0]]*3,
           uvs=[[0,0],[1,0],[0,1]],joints=[[next(i for i,b in enumerate(rig['bones']) if b['name']=='SKEL_Pelvis'),0,0,0]]*3,
           weights=[[1.,0,0,0]]*3,triangles=[(0,1,2)])
    donor='ex_dtchdt_m_00'
    opts=dict(name='rezmk85',source='',sourceDictionary='',body='male',donor=donor,fitTo='player_story000_01',scale=1,
              parts=[],hide=hidden,fit=dict(retarget=True,poseLimbs=True),
              mesh=dict(cutOut=True,cutOutThreshold=.5,uniformTemplateElements=True,simplify=None,keepToTemplateRegion=False,fitOverTemplate=False,transferWeights=False),
              textures=dict(maxSize=2048,normalMaps='legacy',material='legacy'))
    m=dict(format=1,name='rezmk85',donor=donor,options=opts,parts=[],textures=[],kit=[])
    with zipfile.ZipFile('rezmk85.o6ped','w',zipfile.ZIP_DEFLATED,compresslevel=2) as z:
        for target in hidden+slots:
            group=[h]
            if target in slots:
                i=slots.index(target)
                group=groups[i]
                opts['parts'].append(dict(drawable=['lowr_000_r','berd_000_u','hair_000_u','uppr_000_r','feet_000_r','accs_000_u'][i],variant='a',layers=None,targets=[target],enabled=True))
                im=pic(2).resize((1024,1024)) if i==5 else atlas
                pixels=im.tobytes('raw','BGRA')
                name=target+'_rez85'
                keys=[int(subprocess.check_output([str(tool),'hash',mode,name]),16) for mode in ('joaat','name64')]
                f='textures/'+name+'.bgra'
                z.writestr(f,pixels)
                m['textures'].append(dict(name=name,file=f,width=im.width,height=im.height,normal=False,colour=registry_colour(np.asarray(im)),archive='metapeds_s'))
                m['kit'].append(dict(part=target,albedo=name,normal=None,material='legacy'))
            for entry in sorted(k for k in donors if k.split('+')[0]==target):
                print(entry,flush=True)
                blob=convert(donors[entry],group,rig)
                if target in slots: blob=embed(blob,pixels,*im.size,*keys)
                models=open_part(blob)[1]
                print(verify(blob,group,rig,reader))
                f='parts/'+entry+'.zdd'
                z.writestr(f,blob[16:])
                def total(k): return sum(len(p[k]) for p in group)*len(models)
                m['parts'].append(dict(archive='metapeds_s',entry=entry,file=f,flags=struct.unpack_from('<Q',blob,8)[0],kind=4,vertices=total('positions'),triangles=total('triangles')))
        z.writestr('manifest.json',json.dumps(m,indent=2))
    with zipfile.ZipFile('rezmk85.o6ped') as z:
        if z.testzip() or len(m['parts'])!=22: raise ValueError('bad pack')
    print('PASS')

if __name__=='__main__':
    rig=load_rig(Path(sys.argv[1]))
    build(rig,*load_parts(Path(sys.argv[2]),rig))
