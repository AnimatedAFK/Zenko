import sys, numpy as np
from PIL import Image
from scipy import ndimage
lab=np.load('/tmp/sheet3/lab.npy'); fg=np.load('/tmp/sheet3/fg.npy')
sheet=np.array(Image.open('/tmp/sheet3/in/sheet.png').convert('RGB')).astype(float)
master=np.array(Image.open('/home/user/zenko/RUST_REWRITE/assets/framefox/master.png').convert('RGBA'))
mp=master[master[...,3]>0][:,:3]
pal=np.unique(mp,axis=0).astype(float)
dark=pal[np.argmin(pal.sum(1))]
def part(idx,scale):
    sl=ndimage.find_objects(lab)[idx-1]
    m=(lab[sl]==idx)&fg[sl]
    m=ndimage.binary_fill_holes(m)
    rgb=sheet[sl].copy()
    H,W=m.shape; w=max(1,round(W*scale)); h=max(1,round(H*scale))
    # premultiplied box downscale
    a=Image.fromarray((m*255).astype(np.uint8)).resize((w,h),Image.BOX)
    A=np.array(a).astype(float)/255
    cols=[]
    for c in range(3):
        ch=Image.fromarray(np.where(m,rgb[...,c],0).astype(np.float32),'F').resize((w,h),Image.BOX)
        cols.append(np.array(ch))
    C=np.stack(cols,-1)/np.maximum(A[...,None],1e-6)
    M=A>0.5
    # palette snap (weighted)
    d=((C[...,None,:]-pal[None,None])**2).sum(-1)
    out=pal[np.argmin(d,-1)]
    # outline: silhouette boundary = dark; interior dark pixels thinned
    er=ndimage.binary_erosion(M)
    isdark=np.all(out==dark,-1)
    edge=M&~er
    out[edge]=dark
    # interior dark that touches edge dark -> lighten (thin double outline)
    inner=er&isdark
    nb=ndimage.binary_dilation(edge)&inner
    # keep interior dark lines only if not adjacent to the outer edge
    if nb.any():
        # replace with nearest non-dark neighbour colour
        for y,x in zip(*np.nonzero(nb)):
            ys=slice(max(0,y-1),y+2); xs=slice(max(0,x-1),x+2)
            blk=out[ys,xs].reshape(-1,3); mk=(M[ys,xs].reshape(-1))&~np.all(blk==dark,-1)
            if mk.any(): out[y,x]=blk[mk][0]
    rgba=np.zeros((h,w,4),np.uint8); rgba[...,:3]=out; rgba[...,3]=M*255
    return rgba
if __name__=='__main__':
    scale=float(sys.argv[1]); ids=[int(x) for x in sys.argv[2].split(',')]
    ims=[Image.fromarray(master)]+[Image.fromarray(part(i,scale)) for i in ids]
    W=sum(i.width for i in ims)+8*len(ims); H=max(i.height for i in ims)
    can=Image.new('RGBA',(W,H),(200,230,200,255)); x=0
    for i in ims: can.alpha_composite(i,(x,H-i.height)); x+=i.width+8
    can.resize((W*4,H*4),Image.NEAREST).save(sys.argv[3])
