# frames dir + meta.json -> frames.bin (ZFF1). Each frame cropped to its alpha box,
# offset stored relative to the animation's anchor (frame 0: box centre x, feet y).
import sys, json, struct, zlib, numpy as np
from PIL import Image
D,OUT=sys.argv[1],sys.argv[2]
m=json.load(open(D+'/meta.json'))
blob=b'ZFF1'+struct.pack('<H',len(m))
for name,v in m.items():
    fr=[np.asarray(Image.open(f'{D}/{name}_{k}.png').convert('RGBA')) for k in range(v['n'])]
    A=fr[0][...,3]>128; xs=np.where(A.any(0))[0]; ys=np.where(A.any(1))[0]
    ax,ay=(xs[0]+xs[-1])//2, ys[-1]+1
    blob+=struct.pack('<B',len(name))+name.encode()+struct.pack('<BB',v['fps'],v['n'])
    for f in fr:
        f=f.copy(); f[f[...,3]<8]=0
        al=f[...,3]>0; xs=np.where(al.any(0))[0]; ys=np.where(al.any(1))[0]
        c=f[ys[0]:ys[-1]+1,xs[0]:xs[-1]+1]
        z=zlib.compress(np.ascontiguousarray(c).tobytes(),9)
        blob+=struct.pack('<hhHHI',int(xs[0]-ax),int(ys[0]-ay),c.shape[1],c.shape[0],len(z))+z
open(OUT,'wb').write(blob); print(OUT,len(blob))
