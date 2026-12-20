# 2026-12-14: user's sleep/happy sheet (upload 2607ce4e, 8x8). Needs rows() from tools/framefox_sheets.py on sys.path and the handmade idle frames (idle/blink/flick from bd857d0).
# Rows: 0 lie down, 1 sleep, 2 wake, 3[4:] yawn+stretch, 5 petted (lying smile), 6 happy (sitting). Scale 0.78.
import sys, os, json, numpy as np
from PIL import Image
from scipy import ndimage as nd
sys.path.insert(0,'/tmp/gpt/t'); from rows import rows
OUT='/tmp/s3/fr'; os.makedirs(OUT,exist_ok=True)
S_=rows('/tmp/s3/in/s.png')
def cut(S,b,m=8):
    a,lab,_=S; y0,y1,x0,x1,i=b
    y0=max(0,y0-m);x0=max(0,x0-m);y1=min(a.shape[0],y1+m);x1=min(a.shape[1],x1+m)
    c=a[y0:y1,x0:x1].astype(float); r,g,bb=c[...,0],c[...,1],c[...,2]
    gx=g-np.maximum(r,bb)
    fg=gx<55
    own=nd.binary_dilation(lab[y0:y1,x0:x1]==i,iterations=3)
    fg&=own
    l,n=nd.label(fg)
    if n>1:
        sz=nd.sum(fg,l,range(1,n+1)); fg=np.isin(l,1+np.where(sz>=40)[0])
    fg=nd.binary_fill_holes(fg)
    g2=np.where(gx>0,np.maximum(r,bb),g)          # only removes green spill, never tints
    o=np.dstack([r,g2,bb,fg*255]).clip(0,255).astype(np.uint8)
    return o
def scale(o,s,smooth=False):
    if s==1: return o
    im=Image.fromarray(o); w,h=round(im.width*s),round(im.height*s)
    if not smooth: return np.asarray(im.resize((w,h),Image.NEAREST))
    p=o.astype(float); p[...,:3]*=p[...,3:]/255
    q=np.dstack([np.asarray(Image.fromarray(p[...,c].astype(np.float32)).resize((w,h),Image.BOX)) for c in range(4)])
    al=q[...,3]>128; rgb=np.where(al[...,None],q[...,:3]/np.maximum(q[...,3:],1)*255,0)
    return np.dstack([rgb,al*255]).clip(0,255).astype(np.uint8)
def align(fr):
    sh=[(0,0)]; ref=fr[0][...,3]>0
    for f in fr[1:]:
        A=f[...,3]>0; h=max(ref.shape[0],A.shape[0]); w=max(ref.shape[1],A.shape[1])
        R=np.zeros((h,w),bool); R[:ref.shape[0],:ref.shape[1]]=ref
        Q=np.zeros((h,w),bool); Q[:A.shape[0],:A.shape[1]]=A
        best=(-1,0,0)
        for dx in range(-14,15):
            for dy in range(-8,9):
                v=(np.roll(np.roll(Q,dy,0),dx,1)&R).sum()
                if v>best[0]: best=(v,dx,dy)
        sh.append(best[1:])
    return sh
def clip(name,S,ri,idx,s,fps,mode='feet',smooth=True):
    R=S[2][ri]; bs=[R[k] for k in idx]
    fr=[scale(cut(S,b),s,smooth) for b in bs]
    sh=align(fr)
    W=max(f.shape[1] for f in fr)+60; H=max(f.shape[0] for f in fr)+60
    t0=min(b[0] for b in bs); bot=[np.where(f[...,3].any(1))[0][-1] for f in fr]
    for k,(f,(dx,dy)) in enumerate(zip(fr,sh)):
        c=np.zeros((H,W,4),np.uint8)
        if mode=='feet': y=H-10-bot[k]-1
        else: y=round((bs[k][0]-t0)*s)+20                    # hop: keep the sheet's height
        x=30+dx
        c[y:y+f.shape[0],x:x+f.shape[1]]=f
        Image.fromarray(c).save(f'{OUT}/{name}_{k}.png')
    if mode!='feet':   # put the landing frame's feet on the same baseline as the others
        pass
    meta[name]=dict(n=len(fr),fps=fps)
meta={}
import shutil
for n,c,fps in (('idle',8,6),('blink',4,20),('flick',4,11)):
    for k in range(c): shutil.copy(f'/tmp/fx4/fr/{n}_{k}.png',f'{OUT}/{n}_{k}.png')
    meta[n]=dict(n=c,fps=fps)
SC=0.78
clip('liedown',S_,0,list(range(8)),SC,6)
clip('sleep',S_,1,list(range(8)),SC,3)
clip('wake',S_,2,list(range(8))+[],SC,6)
clip('yawn',S_,3,[4,5,6,7,7,6],SC,6)
clip('happy',S_,6,list(range(8)),SC,8)
clip('pet',S_,5,list(range(8)),SC,8)
json.dump(meta,open(OUT+'/meta.json','w')); print(meta)
