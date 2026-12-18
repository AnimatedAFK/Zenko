import sys; sys.path.insert(0,'/tmp/s3w')
from srig import *
import walk as W
import json, os
FPS=12
# ---------- effects (the parts pack's icons, as in anim2.py) ----------
def fx(name,s):
    im=Image.open(f'/tmp/pk/zenko_modular_parts/{name}.png').convert('RGBA'); a=np.asarray(im).astype(float)
    a[...,3]*=((a[...,1]-np.maximum(a[...,0],a[...,2]))<40); a[...,:3]*=a[...,3:]/255
    w,h=max(1,round(im.width*s)),max(1,round(im.height*s))
    q=np.dstack([np.asarray(Image.fromarray(a[...,c].astype(np.float32)).resize((w,h),Image.BOX)) for c in range(4)])
    al=q[...,3]>110; rgb=np.where(al[...,None],q[...,:3]/np.maximum(q[...,3:],1)*255,0)
    return np.dstack([rgb,al*255]).clip(0,255).astype(np.uint8)
FX={'heart':fx('fx_extra',0.13),'sparkle':fx('fx_sparkle',0.11),'note':fx('fx_music_note',0.13),'marks':fx('fx_exclamation',0.12)}
def stamp(F,name,x,y):
    g=FX[name]; h,w=g.shape[:2]
    for j in range(h):
        for i in range(w):
            if g[j,i,3] and 0<=y+j<CH and 0<=x+i<CW: F[y+j,x+i]=g[j,i]
# ---------- per-pose masks (pose coordinates) ----------
def X_(org): return np.arange(CW)[None,:]-org[0]
def Y_(org): return np.arange(CH)[:,None]-org[1]
TAILM={2:lambda x,y:(x<45)|((x<56)&(y<62)), 4:lambda x,y:(x<58), 5:lambda x,y:(x<56)&(y<50),
       11:lambda x,y:(x<50)&(y<48), 7:lambda x,y:(x<55)&(y<50), 3:lambda x,y:(x<55)&(y<66),
       6:lambda x,y:(x<60)&(y>30)}
TROOT={2:56,4:58,5:56,11:50,7:55,3:55,6:60}
def tails(F,org,i,t,amp=2,speed=0.5,phase=0.0):
    m=TAILM[i](X_(org),Y_(org))&(F[...,3]>0)
    return wave(F,m,amp,TROOT[i]+org[0],org[0],phase,t,speed)
def breathe(F,org,i,up,x0=None):
    """rows above the middle of her body rise by `up` pixels (the row under them repeats)"""
    if not up: return F
    h=POSE[i].shape[0]; cut=org[1]+int(h*0.55)
    m=np.zeros(F.shape[:2],bool); m[:cut]=True; m&=F[...,3]>0
    if x0 is not None: m&=(X_(org)>=x0)
    out=shift(F,m,0,-up); vac=m&(out[...,3]==0); out[vac]=F[vac]; return out
EYEY={2:(22,48),1:(24,46)}
def eyes_closed(F,org,i,style='happy'):
    """close her own sheet eyes: iris/pupil -> face white (never the silhouette edge), then a lash arc"""
    y0,y1=EYEY[i]
    Xa,Ya=X_(org),Y_(org); a=F[...,3]>0; inner=nd.binary_erosion(a,iterations=2)
    r,g,b=[F[...,c].astype(int) for c in range(3)]
    gold=a&(r>140)&(g>70)&(b<110)&(r-b>70)&(Ya>=y0)&(Ya<=y1)
    lab,n=nd.label(nd.binary_dilation(gold,iterations=1))
    WHITE=np.array([245,247,251,255],np.uint8)
    for k in range(1,n+1):
        m=lab==k
        if m.sum()<30: continue
        ys,xs=np.where(m); cy0,cy1,cx0,cx1=ys.min(),ys.max(),xs.min(),xs.max()
        bx=np.zeros_like(m); bx[cy0-1:cy1+2,cx0-1:cx1+2]=True
        dark=bx&a&(lum(F)<200)&inner
        F[(dark|(bx&gold))&inner]=WHITE
        cx=(cx0+cx1)/2; hw=max(1,(cx1-cx0)/2); base=cy0+(cy1-cy0)*0.62
        for x in range(cx0,cx1+1):
            u=(x-cx)/max(1,hw)
            dy=-round(2.5*(1-u*u)) if style=='happy' else round(1.2*(1-u*u))
            yy=int(round(base+dy))
            if 0<=yy<CH and inner[yy,x]: F[yy,x]=NAVY
    return F
def P(i,dx=0,dy=0): return place(i,dx,dy)
def hold(F,n): return [F.copy() for _ in range(n)]
def dis(A,B,n=3): return [dither(A,B,(k+1)/(n+1)) for k in range(n)]
C={}; META={}
def add(name,frames,fps=FPS,one=False):
    C[name]=frames; META[name]=dict(n=len(frames),fps=fps,one=one)
# ---------- standing family ----------
add('walk',[W.walk(k/8) for k in range(8)],10)
def run(t):
    ph={'BN':0.0,'BF':0.12,'FN':0.5,'FF':0.62}; legs={}
    for n,p in ph.items():
        a=2*math.pi*(t+p); legs[n]=(int(round(6*math.sin(a))),int(round(3*max(0,math.cos(a)))))
    F=W.stand_frame(t,legs,tail_amp=3,tail_speed=1.0,hy=-1 if (t*2)%1<0.5 else 0)
    if (t*2)%1<0.5: F=shift(F,F[...,3]>0,0,-1)     # whole body off the ground at the gathered beat
    return F
add('run',[run(k/6) for k in range(6)],14)
def stand_t(t,blink=False):
    F=W.stand_frame(t,{},tail_amp=2,tail_speed=0.5,hy=-1 if (t%2)<1 else 0)
    if blink: F=eyes_closed(F,W.O1,1,'sleepy')
    return F
add('stand',[stand_t(k/FPS,blink=(k in (30,31))) for k in range(48)])
def sniff(t):
    k=int(t*FPS)
    hy=2+(1 if k%4<2 else 0); hx=1
    return W.stand_frame(t,{},tail_amp=2,tail_speed=0.8,hx=hx,hy=hy)
add('sniff',[sniff(k/FPS) for k in range(16)])
def shake(t):
    k=int(t*16); s=1 if k%2 else -1
    F=W.stand_frame(t,{},tail_amp=4,tail_speed=4.0,hx=-s,bx=s)
    return F
add('shake',[shake(k/16) for k in range(8)],16)
def leapf(k):
    legs={'FN':(5,3),'FF':(5,3),'BN':(-5,0),'BF':(-5,0)}
    return W.stand_frame(k/FPS,legs,tail_amp=3,tail_speed=1.5,hy=-1)
add('leap',[leapf(k) for k in range(4)],12,True)
def poseloop(i,n,amp=2,speed=0.5,breath=0,period=2.0,post=None,dx=0):
    out=[]
    for k in range(n):
        t=k/FPS; F,org=P(i,dx); F=tails(F,org,i,t,amp,speed)
        if breath: F=breathe(F,org,i,breath if (t%period)<period/2 else 0)
        if post: F=post(F,org,k)
        out.append(outline(clean(F)))
    return out
add('crouch',[outline(clean(shift(f,f[...,3]>0,(1 if k%4<2 else -1)*0,0))) for k,f in enumerate(poseloop(4,8,amp=3,speed=3.0))],12)
add('rear',[shift(f,f[...,3]>0,0,-1) for f in poseloop(4,3,amp=2,speed=1.0)],12,True)
add('dive',poseloop(3,3,amp=3,speed=1.5),12,True)
add('land',poseloop(3,16,amp=2,speed=0.8))
add('playbow',poseloop(7,16,amp=3,speed=2.0))
add('stretch',poseloop(7,24,amp=1,speed=0.4))
add('stretchb',poseloop(3,24,amp=1,speed=0.4))
add('lie',poseloop(4,30,amp=1,speed=0.3,breath=1,period=2.5))
add('doze',poseloop(11,30,amp=1,speed=0.25,breath=1,period=2.5))
# ---------- sleep flow (curled when away / on breaks) ----------
def frame(i,t=0,dx=0,dy=0,amp=1,speed=0.4,breath=0):
    F,org=P(i,dx,dy); F=tails(F,org,i,t,amp,speed)
    if breath: F=breathe(F,org,i,breath)
    return outline(clean(F))
sit=frame(2); crouch=frame(4); lieC=frame(5); sleep0=frame(11)
ld=[frame(4,0,0,-2),frame(4,0,0,-1)]+hold(crouch,3)+dis(crouch,lieC)+[frame(5,k/FPS) for k in range(5)]+dis(lieC,sleep0)+hold(sleep0,2)
add('liedown',ld,12,True)
add('sleep',[frame(11,k/FPS,amp=1,speed=0.25,breath=1 if (k%30)<15 else 0) for k in range(30)],12)
bow=frame(7); stand0=W.stand_frame(0,{})
wk=hold(sleep0,3)+dis(sleep0,lieC)+hold(lieC,3)+dis(lieC,crouch)+[frame(4,k/FPS,amp=2,speed=1.0) for k in range(6)] \
   +dis(crouch,bow)+[frame(7,k/FPS,amp=3,speed=1.5) for k in range(10)]+dis(bow,stand0)+[stand_t(k/FPS) for k in range(4)] \
   +dis(stand0,sit)+[frame(2,k/FPS) for k in range(3)]
add('wake',wk,12,True)
# ---------- sitting family (sheet sitting pose) ----------
PAW=np.load('/tmp/s3w/leg21.npy'); PALM=np.load('/tmp/s3w/leg45.npy')
def put(F,piece,x,y,rows=None):
    h,w=piece.shape[:2]; rows=h if rows is None else rows
    for j in range(rows):
        for i in range(w):
            if piece[j,i,3] and 0<=y+j<CH and 0<=x+i<CW: F[y+j,x+i]=piece[j,i]
    # close the open end with outline so the forearm tucks into her chest cleanly
    return F
def sitf(t,amp=2,speed=0.6,head=(0,0),closed=None,paw=None,tongue=False,ex=None):
    F,org=P(2); F=tails(F,org,2,t,amp,speed)
    if head!=(0,0):
        hm=(X_(org)>=58)&(Y_(org)<50)&(F[...,3]>0); src=F.copy(); F=shift(F,hm,*head); vac=hm&(F[...,3]==0); F[vac]=src[vac]
    if closed: F=eyes_closed(F,org,2,closed)
    if paw is not None:
        px_,py_=paw; put(F,PAW,org[0]+px_,org[1]+py_,rows=18)
    if tongue:
        for (x,y) in [(100,43),(101,43),(100,44)]:
            F[org[1]+y+head[1],org[0]+x+head[0]]=np.array([232,89,114,255],np.uint8)
    F=outline(clean(F))
    if ex: ex(F,org)
    return F
# groom: raise paw, lick (paw bobs, tongue), wipe face, lower, back to sitting
g=[]
for k,py in enumerate([60,52,45,40]): g.append(sitf(k/FPS,paw=(90,py)))
for k in range(12):
    up=k%2; g.append(sitf((4+k)/FPS,head=(0,1),closed='happy',paw=(91,39-up),tongue=(k%2==0)))
for k,(px_,py_) in enumerate([(93,34),(96,30),(98,28),(96,30),(93,34)]): g.append(sitf((16+k)/FPS,head=(0,1),closed='happy',paw=(px_,py_)))
for k,py in enumerate([40,46,54]): g.append(sitf((21+k)/FPS,paw=(90,py)))
g+= [sitf((24+k)/FPS) for k in range(4)]
add('groom',g,12)
# high-five: paw goes up high, sparkle on contact, comes down
hf=[]
for k,(px_,py_) in enumerate([(92,58),(96,44),(100,30),(102,20),(102,18),(102,18)]):
    hf.append(sitf(k/FPS,paw=(px_,py_),closed='happy' if k>=3 else None,amp=3,speed=2.0,
                   ex=(lambda F,org:stamp(F,'sparkle',org[0]+108,org[1]+8)) if k>=4 else None))
hf+= [sitf((6+k)/FPS,paw=(102,18),closed='happy',amp=3,speed=2.0,ex=lambda F,org:stamp(F,'sparkle',org[0]+108,org[1]+6)) for k in range(6)]
for k,(px_,py_) in enumerate([(100,30),(96,44),(92,58)]): hf.append(sitf((12+k)/FPS,paw=(px_,py_),closed='happy'))
hf+=[sitf((15+k)/FPS) for k in range(3)]
add('highfive',hf,12,True)
# treat: little chewing bobs with happy eyes
add('munch',[sitf(k/FPS,head=(0,1 if k%4<2 else 0),closed='happy',amp=2,speed=1.5) for k in range(16)],12)
# sulk: she turns her back (the sheet's back view), tails flick now and then
def sulkf(k):
    F,org=P(6); F=tails(F,org,6,k/FPS,2,0.4); F=outline(clean(F))
    if (k//6)%2==0: stamp(F,'marks',org[0]+70,org[1]+0)
    return F
add('sulk',[sulkf(k) for k in range(36)],12)
if __name__=='__main__':
    D='/tmp/s3w/fr'; os.makedirs(D,exist_ok=True)
    for f in os.listdir(D): os.remove(os.path.join(D,f))
    for n,fr in C.items():
        for k,f in enumerate(fr): Image.fromarray(f).save(f'{D}/{n}_{k}.png')
    META['_anchor']=list(ANCHOR)
    json.dump(META,open(D+'/meta.json','w')); print({k:v['n'] for k,v in META.items() if k[0]!='_'})
