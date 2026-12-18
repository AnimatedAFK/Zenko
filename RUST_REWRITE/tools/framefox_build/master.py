import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage as nd
from scipy.cluster.vq import kmeans2
g=np.load('/tmp/fx4/t/grid.npy'); r,gg,b=g[...,0],g[...,1],g[...,2]
white=(r>=gg-12)&(b>=gg-6)&(r>150)
navy=(b>gg+6)&(r<100)&(gg<85)&(gg<r+18)
blue=(b>gg+20)&(b>r+20)
red=(r>gg+30)
gold=(r>gg)&(gg>b+45)&(r>150)&(gg<215)
m=white|navy|blue|red|gold
m[95:,124:]=False
lab,n=nd.label(m); f=nd.binary_fill_holes(lab==lab[100,100])
ys,xs=np.where(f); y0,y1,x0,x1=ys.min(),ys.max()+1,xs.min(),xs.max()+1
c=g[y0:y1,x0:x1].copy(); f=f[y0:y1,x0:x1]
np.random.seed(1)
pts=c[f]
cent,lbl=kmeans2(pts,24,minit='++',seed=3,iter=40)
q=np.zeros_like(c); q[f]=cent[lbl]
out=np.zeros(c.shape[:2]+(4,),np.uint8); out[...,:3]=q.round(); out[...,3]=f*255
Image.fromarray(out).save('/tmp/fx4/t/master.png')
print(out.shape, (y0,x0))
# zoomed with coordinate grid
Z=8; big=Image.new('RGB',(out.shape[1]*Z+30,out.shape[0]*Z+30),(40,44,60))
im=Image.fromarray(out).resize((out.shape[1]*Z,out.shape[0]*Z),Image.NEAREST)
big.paste(im,(30,30),im); d=ImageDraw.Draw(big)
for i in range(0,out.shape[1],5):
    d.line([(30+i*Z,30),(30+i*Z,big.height)],fill=(90,90,110) if i%10 else (160,160,90)); 
    if i%10==0: d.text((30+i*Z,2),str(i),fill=(255,255,0))
for j in range(0,out.shape[0],5):
    d.line([(30,30+j*Z),(big.width,30+j*Z)],fill=(90,90,110) if j%10 else (160,160,90))
    if j%10==0: d.text((2,30+j*Z),str(j),fill=(255,255,0))
big.save('/tmp/fx4/t/master_grid.png')
