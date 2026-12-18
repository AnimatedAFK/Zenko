import numpy as np
from PIL import Image
from scipy import ndimage as nd
exec(open('/tmp/fx4/t/walk2.py').read().split("walkframes('walk'")[0])
walkframes('walk',STEP,(0,2,4,6),[0,0,-1,-1,0,0,-1,-1])
RUN=[(9,0),(5,0),(0,1),(-5,2),(-9,5),(-4,7),(2,7),(7,4)]
walkframes('run',RUN,(0,4,1,5),[0,-1,-2,-1,0,-1,-2,-1],tailamp=1)
# ---- sitting edits (the idle method) ----
F=open('/tmp/fx4/t/frames.py').read()
F=F.split("SW=[0,1,1,1,0,-1,-1,-1]")[0]
ns={}; exec(F,ns)
SM=ns['M']; outline=ns['outline']; eyes=ns['eyes']; move=ns['move']; headS=ns['head']; AS=ns['A']
Ys,Xs=np.mgrid[0:SM.shape[0],0:SM.shape[1]]
def onc(F,w,h,dx,dy):
    C=np.zeros((h,w,4),np.uint8); a=F[...,3]>0; ys,xs=np.where(a)
    ny,nx=ys+dy,xs+dx; ok=(ny>=0)&(ny<h)&(nx>=0)&(nx<w); C[ny[ok],nx[ok]]=F[ys[ok],xs[ok]]; return C
def save(name,frames):
    for i,f in enumerate(frames): Image.fromarray(f).save(f'/tmp/fx4/fr/{name}_{i}.png')
# happy hop: crouch, spring up, float with closed happy eyes, land
HOP=[(0,0,0),(2,1,0),(-3,0,2),(-7,0,2),(-9,0,2),(-7,0,2),(-3,0,2),(1,1,0)]
hop=[]
for dy,crouch,e in HOP:
    f=SM.copy()
    if crouch: f=move(f,headS,lambda x:1)
    f=outline(eyes(f,e))
    hop.append(onc(f,114,106,0,10+dy))
save('happy',hop)
# groom: eyes shut, head dips, near front paw comes up to the mouth and back
groom=[]
legR=AS&(Xs>=80)&(Xs<=91)&(Ys>=79)
FARS=SM[79:96,90:100].copy()
PAW=[(0,0),(-8,0),(-16,1),(-22,2),(-23,2),(-22,2),(-16,1),(-8,0)]
for i,(py,dip) in enumerate(PAW):
    f=SM.copy()
    if dip: f=move(f,headS,lambda x:dip)
    f=eyes(f,2 if py<-10 else 0)
    if py:
        f[legR]=0
        # the far leg shows where the near one was
        for y in range(FARS.shape[0]):
            for x in range(FARS.shape[1]):
                if FARS[y,x,3]: f[79+y,82+x]=(FARS[y,x].astype(int)*[0.85,0.85,0.92,1]).astype(np.uint8)
        src=SM[79:96,80:92]; m=src[...,3]>0
        for y in range(src.shape[0]):
            for x in range(src.shape[1]):
                yy,xx=79+y+py,80+x-1
                if m[y,x] and 0<=yy<96: f[yy,xx]=src[y,x]
        if py<=-22 and i%2==0:
            f[40+dip,82]=(232,89,114,255); f[41+dip,82]=(232,89,114,255)   # little tongue
    groom.append(outline(f))
save('groom',groom)
# sleep: curled up on the ground, tails wrapped round the front, head resting, slow breaths
tailS=AS&(Xs<50)
haunchS=AS&(Xs>=50)&(Xs<=80)&(Ys>=60)
def curl(br,ey=2,headdy=26,tailx=48):
    C=np.zeros((96,114,4),np.uint8)
    def put(mask,src,dx,dy,flip=False):
        ys,xs=np.where(mask)
        for y,x in zip(ys,xs):
            X=(113-x if flip else x)+dx; Y=y+dy
            if 0<=X<114 and 0<=Y<96: C[Y,X]=src[y,x]
    put(tailS,SM,0,2)                      # tails behind
    put(haunchS,SM,0,2+br)                 # her curled body
    hd=eyes(SM.copy(),ey)
    put(headS&(Ys<=46),hd,-14,headdy+br)   # head down on her paws
    put(tailS&(Ys>=66),SM,tailx-113+50,4,flip=True)   # the bottom tail wraps round the front
    return outline(C)
sleep=[curl(b) for b in (0,0,1,1,1,1,0,0)]
save('sleep',sleep)
# lie down / wake: the same pixels stepping between sitting and curled (held frames)
def sit(e=0): return outline(eyes(SM.copy(),e))
def low(d,e):
    f=SM.copy(); f=move(f,headS,lambda x:d); return outline(eyes(f,e))
lie=[sit(0),sit(1),low(1,1),low(2,1),low(2,2),curl(0,1),curl(0,2),curl(1,2)]
save('liedown',lie)
def yawn(f):
    f=f.copy()
    for (x,y) in [(79,38),(80,38),(79,39),(80,39),(81,39)]: f[y,x]=(171,41,72,255)
    f[38,81]=(91,35,65,255); return f
wake=[curl(0,2),curl(0,1),curl(0,0),low(2,1),yawn(low(1,2)),yawn(low(1,2)),sit(1),sit(0)]
save('wake',wake)
print('ok')
