import sys; sys.path.insert(0,"/tmp/s3w")
from srig import *
P1,O1=place(1)
F0=P1
# leg masks (pose-1 coordinates)
BN=box(F0,O1,48,69,74,93)
BF=box(F0,O1,69,93,67,93)&~BN
R=box(F0,O1,95,124,70,93)
ox,oy=O1
X=np.arange(CW)[None,:]-ox; Yy=np.arange(CH)[:,None]-oy
strip=R&(X>=112)&(Yy<85)
FN=R&~strip
FF=np.zeros_like(FN)                     # far foreleg: drawn from the near one, darker, behind
pal=np.unique(F0[F0[...,3]>0][:,:3],axis=0).astype(float)
FFsrc=F0.copy()
ys,xs=np.where(FN)
for y,x in zip(ys,xs):
    c=F0[y,x,:3].astype(float)
    if lum(F0[y,x][None])[0]>=70:
        t=c*np.array([0.74,0.74,0.86]); c=pal[np.argmin(((pal-t)**2).sum(1))]
    FFsrc[y,x,:3]=c
F0=F0.copy(); F0[strip]=0
LEGS={'BN':BN,'BF':BF,'FN':FN,'FF':FN}
SRC={'FF':FFsrc}
OFF={'FF':5}
BODY=(F0[...,3]>0)&~BN&~BF&~FN
HIP={'BN':74+oy,'BF':70+oy,'FN':70+oy,'FF':70+oy}; FOOT=BASE-1
HEAD=box(F0,O1,84,140,0,52)
TAIL=box(F0,O1,0,62,0,80)&~BN
def stand_frame(t,legs,by=0,hy=0,hx=0,tail_amp=2,tail_speed=0.5,bx=0,ears=0):
    """legs: {name:(dx_foot,lift)}"""
    F=np.zeros_like(F0)
    body=F0.copy(); body[~BODY]=0
    body=wave(body,TAIL&BODY,tail_amp,62+ox,0+ox,0,t,tail_speed)
    for n in ('BF','FF'):
        L,M=leg(SRC.get(n,F0),LEGS[n],HIP[n],FOOT,*legs.get(n,(0,0))); paste(F,L,M,bx+OFF.get(n,0),0)
    b=body.copy(); 
    if hx or hy:
        hm=HEAD&BODY; b=shift(b,hm,hx,hy)
        vac=hm&(b[...,3]==0); b[vac]=body[vac]
    paste(F,b,b[...,3]>0,bx,by)
    for n in ('BN','FN'):
        L,M=leg(F0,LEGS[n],HIP[n],FOOT,*legs.get(n,(0,0))); paste(F,L,M,bx,0)
    return outline(clean(F))
def walk(t,amp=4,lift=2,speed=1.0):
    ph={'BN':0.0,'FN':0.25,'BF':0.5,'FF':0.75}
    legs={}
    for n,p in ph.items():
        a=2*math.pi*(t*speed+p)
        legs[n]=(int(round(amp*math.sin(a))), int(round(lift*max(0,math.cos(a)))) )
    hy=-1 if math.sin(4*math.pi*t*speed)>0.3 else 0
    return stand_frame(t,legs,hy=hy,tail_amp=2,tail_speed=speed)
if __name__=='__main__':
    from grid import show
    fr=[walk(i/8) for i in range(8)]
    show([f[20:,30:] for f in fr[:4]],'walk_a.png',4); show([f[20:,30:] for f in fr[4:]],'walk_b.png',4)
