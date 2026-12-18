"""Zenko cut-out rig on her forest master (114x96). Parts are masks of the master; every pose is
whole-pixel moves of parts (no rotation, no resampling) + expression patches drawn in her palette."""
import numpy as np, math
from PIL import Image
from scipy import ndimage as nd
M0=np.asarray(Image.open('/tmp/fx4/t/master.png')).copy()
H0,W0=M0.shape[:2]
PAD=10                                    # room above/left for lifted heads and effects
M=np.zeros((H0+PAD,W0+PAD,4),np.uint8); M[PAD:,PAD:]=M0
H,W=M.shape[:2]; A=M[...,3]>0
low=np.zeros_like(A); low[PAD+60:,PAD+95:]=True
keep=nd.binary_opening(A,structure=np.ones((2,2))); M[low&A&~keep]=0; A=M[...,3]>0
Y,X=np.mgrid[0:H,0:W]; x_=X-PAD; y_=Y-PAD   # master coordinates
NAVY=np.array([38,36,64,255],np.uint8)
WHITE=M[PAD+30,PAD+80].copy()
PINK=np.array([248,171,189,255],np.uint8); RED=np.array([171,41,72,255],np.uint8); DPINK=np.array([232,89,114,255],np.uint8)
def lum(p): return p[...,0]*.3+p[...,1]*.59+p[...,2]*.11
# ---- parts (masks on the master) ----
PART={}
PART['tail1']=A&(x_<58)&(y_<50)&(x_>=26)                    # top tail
PART['tail3']=A&(x_<32)&(y_>=70)                             # bottom tail
PART['tail2']=A&(x_<40)&~PART['tail1']&~PART['tail3']&(y_>=46) # middle tail
PART['head']=A&(x_>=58)&(y_<=44)
PART['earL']=A&(x_>=68)&(x_<=84)&(y_<=16)                    # tall ear (viewer left)
PART['earR']=A&(x_>=99)&(y_<=26)&(y_-13<=(x_-99)*3)          # big ear (viewer right)
PART['body']=A&~PART['head']&~PART['tail1']&~PART['tail2']&~PART['tail3']
def outline(F):
    a=F[...,3]>0; edge=a&~nd.binary_erosion(a); F[edge&(lum(F.astype(float))>110)]=NAVY; return F
def move(F,src,region,dx,dy,fill_all=False):
    """region's pixels (from src) shifted by whole pixels; vacated pixels next to still parts are
    refilled from src so joins never open"""
    if dx==0 and dy==0: return F
    out=F.copy(); out[region]=0
    ys,xs=np.where(region); ny,nx=ys+dy,xs+dx
    ok=(ny>=0)&(ny<H)&(nx>=0)&(nx<W)
    out[ny[ok],nx[ok]]=src[ys[ok],xs[ok]]
    vac=region&(out[...,3]==0); static=(src[...,3]>0)&~region
    near=(nd.binary_dilation(static,iterations=1)|(fill_all&(y_>=38)))&vac; out[near]=src[near]
    return out
def sway(F,src,region,amp,root_x,tip_x):
    """tail swing: vertical whole-pixel offset growing from root to tip (column by column)"""
    out=F.copy(); out[region]=0
    ys,xs=np.where(region)
    k=np.clip((root_x-(xs-PAD))/max(1,root_x-tip_x),0,1)
    dy=np.round(amp*k).astype(int)
    out[ys+dy,xs]=src[ys,xs]
    vac=region&(out[...,3]==0); static=(src[...,3]>0)&~region
    near=nd.binary_dilation(static)&vac; out[near]=src[near]
    return out
# ---- expressions (patches in master coordinates, applied after the head moved by (hx,hy)) ----
EYES={'near':(83,93,31,41),'far':(70,74,27,36)}
def iswhite(p): p=p[:3].astype(int); return p.min()>165 and p.max()-p.min()<45
def lid(F,box,hx,hy):
    x0,x1,y0,y1=box
    for y in range(y0,y1+1):
        for x in range(x0,x1+1):
            Yy,Xx=y+PAD+hy,x+PAD+hx
            if F[Yy,Xx,3] and not iswhite(F[Yy,Xx]): F[Yy,Xx]=WHITE
def px(F,x,y,c,hx,hy): F[y+PAD+hy,x+PAD+hx]=c
def eyes(F,state,hx,hy):
    if state=='open': return
    if state=='half':
        for k,b in EYES.items():
            x0,x1,y0,y1=b; ym=(y0+y1)//2
            for y in range(y0,ym):
                for x in range(x0,x1+1):
                    Yy,Xx=y+PAD+hy,x+PAD+hx
                    if F[Yy,Xx,3] and not iswhite(F[Yy,Xx]): F[Yy,Xx]=WHITE
            for x in range(x0,x1+1): px(F,x,ym,NAVY,hx,hy)
        return
    for b in EYES.values(): lid(F,b,hx,hy)
    if state=='shut':     # soft downward lash lines (as in her blink)
        for (x,y) in [(84,38),(85,39),(86,39),(87,40),(88,40),(89,40),(90,39),(91,38),(92,37),(69,33),(70,34),(71,34),(72,33),(73,33)]: px(F,x,y,NAVY,hx,hy)
    if state=='happy':    # ^ ^ smiling eyes
        for (x,y) in [(84,37),(85,36),(86,35),(87,34),(88,34),(89,34),(90,35),(91,36),(92,37),(69,32),(70,31),(71,30),(72,30),(73,31)]: px(F,x,y,NAVY,hx,hy)
def mouth(F,state,hx,hy):
    if state=='closed': return
    n={'small':1,'open':2,'wide':3}[state]
    # open mouth under her snout: navy rim, dark red inside, pink tongue
    # small open mouth under her snout: dark red inside, pink tongue at the bottom, navy rim
    x0,y0=74,38
    for dx in range(0,3):
        for dy in range(0,n):
            px(F,x0+dx,y0+dy,DPINK if (dy==n-1 and n>1) else RED,hx,hy)
    for dx in range(0,3): px(F,x0+dx,y0-1,NAVY,hx,hy)
    px(F,x0-1,y0,NAVY,hx,hy); px(F,x0+3,y0,NAVY,hx,hy)
def blush(F,hx,hy):
    for (x,y) in [(86,43),(87,43),(88,43),(66,36),(67,36)]: px(F,x,y,DPINK,hx,hy)
# ---- one pose ----
def pose(p):
    """p: dict with whole-pixel offsets/amplitudes: head (hx,hy), earL/earR dy, body dy (breath),
    tails amp t1,t2,t3, eyes, mouth, blush"""
    src=M; F=M.copy()
    F=sway(F,src,PART['tail1'],p.get('t1',0),58,30)
    F=sway(F,F.copy(),PART['tail2'],p.get('t2',0),40,8)
    F=sway(F,F.copy(),PART['tail3'],p.get('t3',0),32,0)
    by=p.get('by',0)
    if by: F=move(F,F.copy(),PART['body']&(y_<70),0,by)
    hx,hy=p.get('hx',0),p.get('hy',0)+by
    base=F.copy()
    F=move(F,base,PART['head'],hx,hy,fill_all=True)
    for e in ('earL','earR'):
        ex,ey=p.get(e,(0,0))
        if ex or ey:
            reg=np.roll(np.roll(PART[e],hy,0),hx,1)
            F=move(F,F.copy(),reg,ex,ey)
    eyes(F,p.get('eyes','open'),hx,hy)
    # wipe outline specks the move left floating outside her (lone navy pixels)
    a=F[...,3]>0; nb=nd.convolve(a.astype(int),np.ones((3,3)),mode='constant')-a
    F[a&(nb<=1)]=0; mouth(F,p.get('mouth','closed'),hx,hy)
    if p.get('blush'): blush(F,hx,hy)
    return outline(F)
# ---- controller: key poses + easing, sampled to whole pixels ----
def ease(t): return t*t*(3-2*t)
NUM=('hx','hy','by','t1','t2','t3')
def lerp_pose(a,b,t):
    p={}
    for k in set(a)|set(b):
        va,vb=a.get(k,0 if k in NUM else (0,0) if k in ('earL','earR') else None),b.get(k,0 if k in NUM else (0,0) if k in ('earL','earR') else None)
        if k in NUM: p[k]=int(round(va+(vb-va)*ease(t)))
        elif k in ('earL','earR'): p[k]=tuple(int(round(va[i]+(vb[i]-va[i])*ease(t))) for i in (0,1))
        else: p[k]=vb if t>=0.5 else va       # expressions switch at the midpoint
    return p
def clip(keys,fps=12,loop=False):
    """keys: [(time_s, pose)], returns frames at fps"""
    T=keys[-1][0]; n=int(round(T*fps)); out=[]
    for i in range(n if loop else n+1):
        t=i/fps
        for j in range(len(keys)-1):
            if keys[j][0]<=t<=keys[j+1][0]:
                a,b=keys[j],keys[j+1]; u=(t-a[0])/max(1e-6,b[0]-a[0]); out.append(lerp_pose(a[1],b[1],u)); break
    return out

# ---- round 2: hand-drawn expression set on her own eyes (master coordinates) ----
INTER={'near':{34:(85,91),35:(84,92),36:(84,92),37:(84,91),38:(84,91),39:(85,90)},
       'far':{28:(71,73),29:(71,73),30:(71,73),31:(70,73),32:(70,73),33:(71,73),34:(71,72)}}
BROWN=np.array([0x89,0x5d,0x3e,255],np.uint8); AMBER=np.array([0xc0,0x87,0x3d,255],np.uint8)
GOLD=np.array([0xf5,0xd1,0x5c,255],np.uint8); HL=np.array([0xf5,0xf7,0xfb,255],np.uint8)
def _rowcol(k,y):
    if k=='near': return BROWN if y<=35 else AMBER if y==36 else GOLD
    return BROWN if y<=30 else AMBER if y==31 else GOLD
def _cells(k):
    for y,(a,b) in INTER[k].items():
        for x in range(a,b+1): yield x,y
def pupil(F,k,hx,hy,dx=0,dy=0,small=False):
    """move (or shrink) the dark pupil + its highlight inside the iris"""
    get=lambda x,y:F[y+PAD+hy,x+PAD+hx]
    cells=list(_cells(k)); S=set(cells)
    pup={(x,y):get(x,y).copy() for x,y in cells if lum(get(x,y)[None].astype(float))[0]<80 or tuple(get(x,y)[:3])==tuple(HL[:3])}
    for (x,y) in pup: px(F,x,y,_rowcol(k,y),hx,hy)
    if small:
        cx=round(np.mean([p[0] for p in pup])); cy=round(np.mean([p[1] for p in pup]))
        px(F,cx,cy,NAVY,hx,hy); px(F,cx+1,cy-1,HL,hx,hy) if (cx+1,cy-1) in S else None
        return
    for (x,y),c in pup.items():
        if (x+dx,y+dy) in S: px(F,x+dx,y+dy,c,hx,hy)
def lidline(F,k,hx,hy,f):
    """close the eye above line y=f(x): face white above, navy lid line on it"""
    for x,y in _cells(k):
        ly=f(x)
        if y<ly: px(F,x,y,WHITE,hx,hy)
        elif y==ly: px(F,x,y,NAVY,hx,hy)
    # the old top rim above the iris becomes face white too
    rows=INTER[k]; top=min(rows)
    for x in range(rows[top][0],rows[top][1]+1):
        for y in (top-1,top-2):
            if f(x)>top: px(F,x,y,WHITE,hx,hy)
EYEFX={
 'sad':      lambda F,hx,hy:(pupil(F,'near',hx,hy,0,1),pupil(F,'far',hx,hy,0,1),
                             lidline(F,'near',hx,hy,lambda x:34+(x-84)//3),lidline(F,'far',hx,hy,lambda x:29+(x-70)//2)),
 'annoyed':  lambda F,hx,hy:(lidline(F,'near',hx,hy,lambda x:36),lidline(F,'far',hx,hy,lambda x:31),
                             pupil(F,'near',hx,hy,-1,0),pupil(F,'far',hx,hy,-1,0)),
 'surprised':lambda F,hx,hy:(pupil(F,'near',hx,hy,small=True),pupil(F,'far',hx,hy,small=True)),
 'curious':  lambda F,hx,hy:(pupil(F,'near',hx,hy,-1,-1),pupil(F,'far',hx,hy,-1,-1)),
 'sleepy':   lambda F,hx,hy:(lidline(F,'near',hx,hy,lambda x:37),lidline(F,'far',hx,hy,lambda x:32)),
}
_eyes_old=eyes
def eyes(F,state,hx,hy):
    if state in EYEFX: EYEFX[state](F,hx,hy); return
    _eyes_old(F,state,hx,hy)
_mouth_old=mouth
def mouth(F,state,hx,hy):
    if state=='frown':
        for (x,y) in [(73,40),(74,39),(75,39),(76,40)]: px(F,x,y,NAVY,hx,hy)
    elif state=='o':
        for (x,y) in [(74,39),(75,39)]: px(F,x,y,NAVY,hx,hy)
        for (x,y) in [(74,40),(75,40)]: px(F,x,y,RED,hx,hy)
        for (x,y) in [(74,41),(75,41)]: px(F,x,y,NAVY,hx,hy)
    elif state=='smile':
        for (x,y) in [(73,39),(74,40),(75,40),(76,39)]: px(F,x,y,NAVY,hx,hy)
        px(F,74,39,DPINK,hx,hy); px(F,75,39,DPINK,hx,hy)
    elif state=='wide':
        x0,y0=73,38
        for dx in range(0,4):
            for dy in range(0,4):
                c=DPINK if dy>=2 and 0<dx<3 else RED
                px(F,x0+dx,y0+dy,c,hx,hy)
        for dx in range(0,4): px(F,x0+dx,y0-1,NAVY,hx,hy); px(F,x0+dx,y0+4,NAVY,hx,hy)
        for dy in range(0,4): px(F,x0-1,y0+dy,NAVY,hx,hy); px(F,x0+4,y0+dy,NAVY,hx,hy)
    else: _mouth_old(F,state,hx,hy)
# round 2b: mouths shaped like the parts sheet's heads (cat 'w' smile, round open yawn)
_mouth2=mouth
def mouth(F,state,hx,hy):
    if state=='smile':
        for (x,y) in [(72,40),(73,41),(74,40),(75,41),(76,40)]: px(F,x,y,NAVY,hx,hy)
    elif state=='wide':
        rows=[".NNN.","NRRRN","NRRRN","NPPPN",".NNN."]
        for j,r in enumerate(rows):
            for i,ch in enumerate(r):
                if ch!='.': px(F,72+i,38+j,{'N':NAVY,'R':RED,'P':DPINK}[ch],hx,hy)
    elif state=='small':
        rows=[".NN.","NRRN",".NN."]
        for j,r in enumerate(rows):
            for i,ch in enumerate(r):
                if ch!='.': px(F,73+i,38+j,{'N':NAVY,'R':RED}[ch],hx,hy)
    else: _mouth2(F,state,hx,hy)
# ---- round 3: look directions, focus lids, whole-body shake ----
EYEFX['lookL']=lambda F,hx,hy:(pupil(F,'near',hx,hy,-1,0),pupil(F,'far',hx,hy,-1,0))
EYEFX['lookR']=lambda F,hx,hy:(pupil(F,'near',hx,hy,1,0),pupil(F,'far',hx,hy,1,0))
EYEFX['lookU']=lambda F,hx,hy:(pupil(F,'near',hx,hy,0,-1),pupil(F,'far',hx,hy,0,-1))
EYEFX['focus']=lambda F,hx,hy:(lidline(F,'near',hx,hy,lambda x:35),lidline(F,'far',hx,hy,lambda x:30))
EYEFX['sulk']=lambda F,hx,hy:(lidline(F,'near',hx,hy,lambda x:36),lidline(F,'far',hx,hy,lambda x:31),pupil(F,'near',hx,hy,1,0),pupil(F,'far',hx,hy,1,0))
_pose1=pose
def pose(p):
    F=_pose1(p); bx=p.get('bx',0)
    if bx: F=np.roll(F,bx,1)
    return F
