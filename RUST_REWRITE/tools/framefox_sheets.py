# Final fox (2026-12-13): the user's two ChatGPT sheets (714c6c63 = A, c5c02477 = B) + two-pose image e0255bbb.
# Slices, keys the green (spill removed, colours untouched), scales x0.8, aligns, writes frames + meta.json for framefox_pack.py.
# Clips: idle/blink A r0, flick A r7, walk A r1, run A r2, hop A r4, happy A r5, sad B r7, groom B r3, sleep e0255 left.
# rows(): sprite rows/frames on a green sheet
import sys, numpy as np
from PIL import Image
from scipy import ndimage as nd
def rows(path):
    a=np.asarray(Image.open(path).convert('RGB')).astype(int)
    gx=a[...,1]-np.maximum(a[...,0],a[...,2])
    fg=gx<60
    white=(a.sum(-1)>690).mean(1)>0.6; fg[white]=False          # the white divider line between halves
    fg=nd.binary_opening(fg,iterations=1)
    fg=nd.binary_closing(fg,iterations=3)
    lab,n=nd.label(fg); sl=nd.find_objects(lab)
    bx=[]
    for i,s in enumerate(sl):
        if (lab[s]==i+1).sum()>2500: bx.append([s[0].start,s[0].stop,s[1].start,s[1].stop,i+1])
    bx.sort(key=lambda b:(b[0]+b[1])/2)
    R=[]
    for b in bx:
        c=(b[0]+b[1])/2
        if R and abs(c-np.mean([(x[0]+x[1])/2 for x in R[-1]]))<50: R[-1].append(b)
        else: R.append([b])
    for r in R: r.sort(key=lambda b:b[2])
    return a,lab,R

import sys, os, json, numpy as np
from PIL import Image
from scipy import ndimage as nd

OUT='/tmp/gpt/fr'; os.makedirs(OUT,exist_ok=True)
A_=rows('/tmp/gpt/in/714c6c63.png'); B_=rows('/tmp/gpt/in/c5c02477.png'); E_=rows('/tmp/gpt/in/e0255bbb.png')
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
SA=0.8; SB=0.8*115/127
clip('idle', A_,0,[0,1,2,7,7,2,1,0],SA,4)
clip('blink',A_,0,[2,3,4,5],SA,12)
clip('flick',A_,7,list(range(8)),SA,6)
clip('walk', A_,1,list(range(8)),SA,10)
clip('run',  A_,2,list(range(8)),SA,12)
clip('hop',A_,4,list(range(8)),SA,10,mode='hop')
clip('happy',A_,5,list(range(8)),SA,8)
clip('sad',B_,7,list(range(8)),SB,5)
clip('groom',B_,3,list(range(8)),SB,7)
se=100/E_[2][0][1][1]-0 if False else None
# sleep: the left pose of the two-pose image, scaled so her run there matches the sheet's run height
run_h=np.mean([b[1]-b[0] for b in A_[2][2]]); er=[b for b in E_[2][0] if b[3]-b[2]>300]
er.sort(key=lambda b:b[2]); sl,ru=er[0],er[-1]; s=run_h/(ru[1]-ru[0])
for nm,fps in (('liedown',1),('sleep',1),('wake',1)):
    clip(nm,E_,0,[E_[2][0].index(sl)],s,fps,smooth=True)
json.dump(meta,open(OUT+'/meta.json','w'))
print(meta, 'sleep scale',round(s,3))
