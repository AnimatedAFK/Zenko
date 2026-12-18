import sys, json, os, math, numpy as np
sys.path.insert(0,'/tmp/rig/t')
from rig import *
from PIL import Image
DEF=dict(hx=0,hy=0,by=0,bx=0,t1=0,t2=0,t3=0,earL=(0,0),earR=(0,0),eyes='open',mouth='closed',blush=False)
def P(**k): d=dict(DEF); d.update(k); return d
FPS=12
# effects: the parts pack's little icons, shrunk to her pixel size (pack used for effects only)
def fx(name,s):
    im=Image.open(f'/tmp/pk/zenko_modular_parts/{name}.png').convert('RGBA'); a=np.asarray(im).astype(float)
    a[...,3]*=((a[...,1]-np.maximum(a[...,0],a[...,2]))<40); a[...,:3]*=a[...,3:]/255
    w,h=max(1,round(im.width*s)),max(1,round(im.height*s))
    q=np.dstack([np.asarray(Image.fromarray(a[...,c].astype(np.float32)).resize((w,h),Image.BOX)) for c in range(4)])
    al=q[...,3]>110; rgb=np.where(al[...,None],q[...,:3]/np.maximum(q[...,3:],1)*255,0)
    return np.dstack([rgb,al*255]).clip(0,255).astype(np.uint8)
# (the pack's file names are mixed up: fx_extra is the heart, fx_exclamation the pink marks; fx_heart/fx_surprise are paws)
FX={'heart':fx('fx_extra',0.13),'sparkle':fx('fx_sparkle',0.11),'note':fx('fx_music_note',0.13),'marks':fx('fx_exclamation',0.12)}
def stamp(F,name,x,y):
    g=FX[name]; h,w=g.shape[:2]
    for j in range(h):
        for i in range(w):
            if g[j,i,3] and 0<=y+j<F.shape[0] and 0<=x+i<F.shape[1]: F[y+j,x+i]=g[j,i]
def tails(t,speed=1.0,amp=1.0):
    w=2*math.pi*t/4.0*speed
    return dict(t1=int(round(1.0*amp*math.sin(w))),t2=int(round(1.4*amp*math.sin(w-1.3))),t3=int(round(1.6*amp*math.sin(w-2.6))))
def loop(n,f):   # n frames, f(t)->pose
    return [f(i/FPS) for i in range(n)]
C={}; FXT={}
# idle family (4 s loops, tails out of step, breathing)
def idle_pose(t,eyes='open',**k):
    p=P(hy=-(1 if (t%2.0)<1.0 else 0),eyes=eyes,**tails(t)); p.update(k); return p
def idle_f(t):
    p=idle_pose(t)
    if 1.5<=t<1.75: p['eyes']='shut' if 1.58<=t<1.67 else 'half'
    if 2.5<=t<2.84: p['earL']=(0,1) if t<2.67 else (0,0)
    if 3.17<=t<3.5: p['earR']=(0,1) if t<3.34 else (-1,1)
    return p
C['idle']=loop(48,idle_f)
C['blink']=[P(eyes=e) for e in ('half','shut','shut','half')]
C['flick']=[P(earR=e) for e in ((0,1),(-1,1),(-1,1),(0,1))]
for d in ('L','R','U'): C['look'+d]=loop(48,lambda t,d=d:idle_pose(t,'look'+d,hx=-1 if d=='L' else (1 if d=='R' else 0)))
C['focus']=loop(48,lambda t:idle_pose(t*0.6,'focus',earL=(0,-1) if False else (0,0)))
C['sleepy']=loop(48,lambda t:idle_pose(t*0.4,'shut',hy=1,earL=(0,1),earR=(-1,1)))
C['sad']=loop(48,lambda t:P(eyes='sad',mouth='frown',hy=1,earL=(-1,2),earR=(-2,2),**tails(t,0.5,0.6)))
C['happy']=loop(24,lambda t:P(eyes='happy',mouth='smile',blush=True,hx=(1 if int(t*6)%2 else -1),earL=(0,-1),**tails(t,2.0)))
FXT['happy']=[('sparkle',112,16),('heart',100,6)]
C['alert']=loop(24,lambda t:P(eyes='annoyed',mouth='wide' if int(t*3)%2 else 'small',bx=(1 if int(t*12)%2 else -1),earL=(-1,1),earR=(-2,1),**tails(t,3.0)))
FXT['alert']=[('marks',112,10)]
C['curious']=loop(36,lambda t:idle_pose(t,'curious',hx=-1,earL=(0,-1),earR=(1,0)))
C['excited']=loop(24,lambda t:P(eyes='surprised',mouth='smile',blush=True,hy=-1-(1 if int(t*4)%2 else 0),earL=(0,-1),earR=(0,-1),**tails(t,2.5)))
FXT['excited']=[('sparkle',112,12),('sparkle',98,2)]
C['surprised']=clip([(0,P()),(0.15,P(eyes='surprised',mouth='small',hy=-2,earL=(0,-1),earR=(0,-1))),(1.0,P(eyes='surprised',mouth='small',hy=-1,earL=(0,-1),earR=(0,-1))),(1.4,P())],FPS)
FXT['surprised']=[('sparkle',112,8)]
C['affection']=clip([(0,P()),(0.4,P(eyes='happy',blush=True,hy=1,hx=-1,earL=(0,1),earR=(-1,1))),(1.8,P(eyes='happy',blush=True,hy=1,hx=-1,earL=(0,1),earR=(-1,1))),(2.2,P())],FPS)
C['pet']=clip([(0,P()),(0.35,P(hy=1,earL=(0,1),earR=(0,1),eyes='happy',blush=True)),
          (0.7,P(hy=2,hx=-1,earL=(0,1),earR=(-1,1),eyes='happy',blush=True,t1=1,t2=-1,t3=1)),
          (1.05,P(hy=1,earL=(0,1),earR=(0,1),eyes='happy',blush=True,t1=-1,t2=1,t3=-1)),
          (1.4,P(hy=2,hx=-1,earL=(0,1),earR=(-1,1),eyes='happy',blush=True,t1=1,t2=-1,t3=1)),
          (1.75,P(hy=1,earL=(0,1),earR=(0,1),eyes='happy',blush=True,t1=-1,t2=1,t3=-1)),(2.3,P())],FPS)
FXT['pet']=[('heart',110,0,'rise'),('heart',100,0.5,'rise'),('heart',116,1.0,'rise')]
C['giggle']=loop(24,lambda t:P(eyes='happy',mouth='smile',blush=True,bx=(1 if int(t*8)%2 else 0),hx=(1 if int(t*8)%2 else -1),**tails(t,3.0)))
FXT['giggle']=[('sparkle',112,14),('sparkle',96,4)]
C['boop']=clip([(0,P()),(0.1,P(eyes='shut',hy=1,hx=-1,earL=(0,1),earR=(-1,1))),(0.6,P(eyes='shut',hy=1,hx=-1,earL=(0,1),earR=(-1,1))),(0.8,P(eyes='happy',mouth='smile',blush=True)),(1.4,P(eyes='happy',mouth='smile',blush=True)),(1.7,P())],FPS)
FXT['boop']=[('sparkle',112,8,'early')]
C['sing']=loop(24,lambda t:P(eyes='happy' if int(t*2)%2 else 'shut',mouth='small' if int(t*4)%2 else 'smile',hy=-(1 if int(t*4)%2 else 0),hx=(1 if int(t*2)%2 else 0),**tails(t,2.0)))
FXT['sing']=[('note',110,0,'rise'),('note',100,0.7,'rise')]
C['sulk']=loop(36,lambda t:P(eyes='sulk',mouth='frown',hx=1,earL=(-1,1),earR=(-2,1),**tails(t,0.5,0.5)))
FXT['sulk']=[('marks',112,12)]
C['yawn']=clip([(0,P()),(0.3,P(hy=-1,eyes='half')),(0.6,P(hy=-1,hx=1,eyes='shut',mouth='small',earL=(0,1),earR=(-1,1))),
           (1.2,P(hy=-1,hx=1,eyes='shut',mouth='wide',earL=(0,1),earR=(-1,1))),(1.6,P(hy=-1,eyes='shut',mouth='small')),(1.9,P(eyes='half')),(2.2,P())],FPS)
def render(name,poses):
    out=[]
    for i,p in enumerate(poses):
        F=pose(p); t=i/FPS
        for e in FXT.get(name,[]):
            g,x,y=e[0],e[1],e[2]; mode=e[3] if len(e)>3 else 'bob'
            if mode=='rise':
                u=(t-y)%2.0
                if u<1.2: stamp(F,g,x+int(round(math.sin(u*6))),24-int(u*20))
            elif mode=='early':
                if t<0.7: stamp(F,g,x,y)
            else: stamp(F,g,x,y-(1 if int(t*4)%2 else 0))
        out.append(F)
    return out
ONE={'blink','flick','surprised','affection','pet','boop','yawn'}
if __name__=='__main__':
    D='/tmp/rig/fr2'; os.makedirs(D,exist_ok=True); meta={}
    for n,ps in C.items():
        fr=render(n,ps)
        for i,f in enumerate(fr): Image.fromarray(f).save(f'{D}/{n}_{i}.png')
        meta[n]=dict(n=len(fr),fps=FPS if n not in ('blink','flick') else 16)
    json.dump(meta,open(D+'/meta.json','w')); print({k:v['n'] for k,v in meta.items()})
