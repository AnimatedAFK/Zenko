# Hand-built frames from the one master drawing: integer pixel edits only (no resampling).
import numpy as np, json, os
from PIL import Image
from scipy import ndimage as nd
M=np.asarray(Image.open('/tmp/fx4/t/master.png')).copy()
H,W=M.shape[:2]
A=M[...,3]>0
# clear a stray 1px scratch beside her haunch (left over from the forest)
low=np.zeros_like(A); low[60:,95:]=True
keep=nd.binary_opening(A,structure=np.ones((2,2)))
M[low&A&~keep]=0; A=M[...,3]>0
NAVY=np.array([38,36,64,255],np.uint8)
Y,X=np.mgrid[0:H,0:W]
def lum(p): return p[...,0]*.3+p[...,1]*.59+p[...,2]*.11
def outline(F):
    a=F[...,3]>0
    edge=a&~nd.binary_erosion(a)
    light=lum(F.astype(float))>110
    F[edge&light]=NAVY
    return F
def move(F,region,dy_of_x,dx=0):
    """move the pixels of `region` by an integer per-column vertical offset (and dx); vacated pixels
    that touch static parts are refilled from the original so joins never open"""
    src=F.copy(); out=F.copy()
    out[region]=0
    ys,xs=np.where(region)
    ny=ys+np.array([dy_of_x(x) for x in xs]); nx=xs+dx
    ok=(ny>=0)&(ny<H)&(nx>=0)&(nx<W)
    out[ny[ok],nx[ok]]=src[ys[ok],xs[ok]]
    vac=region&(out[...,3]==0)
    static=(src[...,3]>0)&~region
    near=nd.binary_dilation(static)&vac
    out[near]=src[near]
    return out
# regions
tail=A&(X<50)
head=A&(X>=60)&(Y<=46)
ear=A&(X>=99)&(Y<=26)&(Y-13<=(X-99)*3)   # her right (big) ear, above the head line
def iswhite(p):
    p=p[:3].astype(int); return p.min()>165 and p.max()-p.min()<45
def eyes(F,state):
    """state 0 open, 1 half, 2 shut: lids are face white with a navy lash line"""
    if state==0: return F
    F=F.copy(); white=M[30,80].copy()
    for (x0,x1,y0,y1,lash) in [(83,93,31,41,[(84,38),(85,39),(86,39),(87,40),(88,40),(89,40),(90,39),(91,38),(92,37)]),
                               (70,74,27,36,[(69,33),(70,34),(71,34),(72,33),(73,33)])]:
        ymid=(y0+y1)//2 if state==1 else y1+1
        for y in range(y0,min(ymid,y1+1)):
            for x in range(x0,x1+1):
                if F[y,x,3] and not iswhite(F[y,x]): F[y,x]=white
        if state==1:
            for x in range(x0,x1+1): F[ymid,x]=NAVY
        else:
            for y in range(y0,y1+1):
                for x in range(x0,x1+1):
                    if F[y,x,3] and not iswhite(F[y,x]): F[y,x]=white
            for (x,y) in lash: F[y,x]=NAVY
    return F
SW=[0,1,1,1,0,-1,-1,-1]   # tail sway phase per frame (held, 8 frames)
def tailoff(k):
    s=SW[k]
    return lambda x: int(round(s*min(2,(50-x)/16)))
def build(k,eye=0,flick=0,breath=0):
    F=M.copy()
    F=move(F,tail,tailoff(k))
    if breath: F=move(F,head,lambda x:-1)
    if flick:
        e=ear if not breath else np.roll(ear,-1,0)
        F=move(F,e,lambda x:1)
        if flick==2: F=move(F,np.roll(e,1,0)&(Y<=20),lambda x:1,dx=-1)
    F=eyes(F,eye)
    return outline(F)
os.makedirs('/tmp/fx4/fr',exist_ok=True)
clips={}
clips['idle']=[build(k,breath=1 if k in (2,3,4,5) else 0) for k in range(8)]
clips['blink']=[build(0,eye=e) for e in (1,2,2,1)]
clips['flick']=[build(0,flick=f) for f in (1,2,2,1)]
for n,fr in clips.items():
    for i,f in enumerate(fr): Image.fromarray(f).save(f'/tmp/fx4/fr/{n}_{i}.png')
print({n:len(v) for n,v in clips.items()})
