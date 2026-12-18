import numpy as np
from PIL import Image
from scipy import ndimage as nd
g=np.load('/tmp/fx4/t/grid.npy'); r,gg,b=g[...,0],g[...,1],g[...,2]
white=(r>=gg-12)&(b>=gg-6)&(r>150)
navy=(b>gg+6)&(r<100)&(gg<85)&(gg<r+18)
blue=(b>gg+20)&(b>r+20)
red=(r>gg+30)
gold=(r>gg)&(gg>b+45)&(r>150)&(gg<215)
m=white|navy|blue|red|gold
lab,n=nd.label(m)
k=lab[100,100]  # chest
print('chest label',k, g[100,100])
f=lab==k
f=nd.binary_fill_holes(f)
ys,xs=np.where(f); print(f.sum(), ys.min(),ys.max(),xs.min(),xs.max())
out=np.zeros(g.shape[:2]+(4,),np.uint8); out[...,:3]=g; out[...,3]=f*255
Image.fromarray(out).save('/tmp/fx4/t/fox_raw.png')
show=np.full(g.shape,(40,44,60.)); show[f]=g[f]
Image.fromarray(show.astype(np.uint8)).resize((156*5,156*5),Image.NEAREST).save('/tmp/fx4/t/seg.png')
