import sys; sys.path.insert(0,'/tmp/s3w')
from conv import part
import numpy as np
tgt=np.load('p2.npy').astype(float)
best=None
for s in np.arange(0.30,0.46,0.01):
    h=part(14,s).astype(float); hh,hw=h.shape[:2]; m=h[...,3]>0
    for oy in range(-6,20):
        for ox in range(40,tgt.shape[1]-hw+8):
            y0,x0=oy,ox
            ys=slice(max(0,y0),min(tgt.shape[0],y0+hh)); xs=slice(max(0,x0),min(tgt.shape[1],x0+hw))
            hy=slice(ys.start-y0,ys.stop-y0); hx=slice(xs.start-x0,xs.stop-x0)
            mm=m[hy,hx]&(tgt[ys,xs,3]>0)
            if mm.sum()<0.6*m.sum(): continue
            d=((tgt[ys,xs,:3]-h[hy,hx,:3])**2).sum(-1)[mm].mean()
            if best is None or d<best[0]: best=(d,s,ox,oy,hw,hh)
print(best)
