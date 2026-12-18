import sys; sys.path.insert(0,'/tmp/s3w')
from conv import part
from PIL import Image, ImageDraw
import numpy as np
def show(arrs,out,S=5):
    ims=[Image.fromarray(a) for a in arrs]
    W=sum(i.width for i in ims)+6*len(ims); H=max(i.height for i in ims)
    can=Image.new('RGBA',(W,H),(120,200,120,255)); x=0; xs=[]
    for i in ims: can.alpha_composite(i,(x,0)); xs.append(x); x+=i.width+6
    big=can.resize((W*S,H*S),Image.NEAREST); d=ImageDraw.Draw(big)
    for x0,i in zip(xs,ims):
        for gx in range(0,i.width,10): d.line([((x0+gx)*S,0),((x0+gx)*S,i.height*S)],fill=(255,0,0,255),width=1)
        for gy in range(0,i.height,10): d.line([(x0*S,gy*S),((x0+i.width)*S,gy*S)],fill=(255,0,0,255),width=1)
    big.save(out)
if __name__=='__main__':
    ids=[int(x) for x in sys.argv[2].split(',')]; sc=float(sys.argv[1])
    arrs=[part(i,sc) for i in ids]
    for i,a in zip(ids,arrs): np.save(f'p{i}.npy',a)
    show(arrs,sys.argv[3])
