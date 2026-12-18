# Pack the forest rig clips (one shared anchor: idle frame 0's centre x and feet) plus extra clips
# from other folders (each anchored on its own frame 0) into ZFF1 frames.bin.
# usage: framefox_pack2.py RIG_DIR OUT [EXTRA_DIR:clip,clip ... | EXTRA_DIR:*]
# An extra dir whose meta.json has "_anchor": [x, y] uses that one anchor for all its clips (so
# its poses line up with each other and with the rig); a clip there replaces a rig clip of that name.
import sys, json, struct, zlib, numpy as np
from PIL import Image
rig,OUT=sys.argv[1],sys.argv[2]
def load(D,n,k): return np.asarray(Image.open(f'{D}/{n}_{k}.png').convert('RGBA'))
def anchor(f):
    A=f[...,3]>128; xs=np.where(A.any(0))[0]; ys=np.where(A.any(1))[0]; return (xs[0]+xs[-1])//2, ys[-1]+1
jobs=[]
m=json.load(open(rig+'/meta.json')); ra=anchor(load(rig,'idle',0))
for n,v in m.items(): jobs.append((rig,n,v,ra))
for arg in sys.argv[3:]:
    D,names=arg.split(':'); mm=json.load(open(D+'/meta.json'))
    fixed=tuple(mm['_anchor']) if '_anchor' in mm else None
    names=[k for k in mm if not k.startswith('_')] if names=='*' else names.split(',')
    for n in names:
        jobs=[j for j in jobs if j[1]!=n]
        jobs.append((D,n,mm[n],fixed or anchor(load(D,n,0))))
blob=b'ZFF1'+struct.pack('<H',len(jobs))
for D,name,v,(ax,ay) in jobs:
    blob+=struct.pack('<B',len(name))+name.encode()+struct.pack('<BB',v['fps'],v['n'])
    for k in range(v['n']):
        f=load(D,name,k).copy(); f[f[...,3]<8]=0
        al=f[...,3]>0; xs=np.where(al.any(0))[0]; ys=np.where(al.any(1))[0]
        c=f[ys[0]:ys[-1]+1,xs[0]:xs[-1]+1]
        z=zlib.compress(np.ascontiguousarray(c).tobytes(),9)
        blob+=struct.pack('<hhHHI',int(xs[0]-ax),int(ys[0]-ay),c.shape[1],c.shape[0],len(z))+z
open(OUT,'wb').write(blob); print(OUT,len(blob),len(jobs),'clips')
