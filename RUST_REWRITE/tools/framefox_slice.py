# Cut the user's ChatGPT sprite sheets into keyed, aligned frames (see PROGRESS.md 'Sprite-sheet fox').
# python3 -I tools/framefox_slice.py OUTDIR   (sheet paths are the upload paths at the time; edit SPEC)
# slice sheets -> keyed, aligned RGBA frames (premult-free, straight alpha)
import sys, os, json, numpy as np
from PIL import Image
from scipy import ndimage as nd
OUT=sys.argv[1]
U='/mnt/user-data/uploads/'; I='/tmp/fx3/in/'
def key(a):
    a=a.astype(np.float32); r,g,b=a[...,0],a[...,1],a[...,2]
    gx=g-np.maximum(r,b)
    al=np.clip(1-(gx-30)/80,0,1)
    g2=np.where(gx>0,np.maximum(r,b)+np.minimum(gx,8),g)  # despill
    return np.dstack([r,g2,b,al*255]).clip(0,255)
def rows(path):
    a=np.asarray(Image.open(path).convert('RGB')).astype(int)
    gx=a[...,1]-np.maximum(a[...,0],a[...,2])
    fg=nd.binary_opening(gx<60,iterations=1)
    lab,n=nd.label(fg); sl=nd.find_objects(lab)
    bx=[]
    for i,s in enumerate(sl):
        if (lab[s]==i+1).sum()>1500: bx.append([s[0].start,s[0].stop,s[1].start,s[1].stop,i+1])
    bx.sort(key=lambda b:(b[0]+b[1])/2)
    R=[];
    for b in bx:
        c=(b[0]+b[1])/2
        if R and abs(c-np.mean([(x[0]+x[1])/2 for x in R[-1]]))<45: R[-1].append(b)
        else: R.append([b])
    for r in R: r.sort(key=lambda b:b[2])
    return a,lab,R
def crop(a,lab,b,m=6):
    y0,y1,x0,x1,i=b
    y0=max(0,y0-m);x0=max(0,x0-m);y1=min(a.shape[0],y1+m);x1=min(a.shape[1],x1+m)
    k=key(a[y0:y1,x0:x1])
    # drop alpha from other components & specks: keep dilated own mask
    own=nd.binary_dilation(lab[y0:y1,x0:x1]==i,iterations=4)
    k[...,3]*=own
    return k
def place(fr,sc,W=260,H=200,base=190):
    im=Image.fromarray(fr.astype(np.uint8),'RGBA')
    if sc!=1:
        p=np.asarray(im).astype(np.float32); p[...,:3]*=p[...,3:]/255
        q=np.asarray(Image.fromarray(p.astype(np.uint8),'RGBA').resize((round(im.width*sc),round(im.height*sc)),Image.LANCZOS)).astype(np.float32)
        al=q[...,3:]/255; q[...,:3]=np.where(al>0,q[...,:3]/np.maximum(al,1e-3),0); im=Image.fromarray(q.clip(0,255).astype(np.uint8),'RGBA')
    return im
def align(frames):
    # integer x/y shift of each frame to match first by alpha correlation; feet to baseline
    ref=None; out=[]
    for im in frames:
        A=np.asarray(im)[...,3]>128
        ys=np.where(A.any(1))[0]; bot=ys[-1]
        if ref is None:
            ref=A; rbot=bot; out.append((0,0)); continue
        best=(-1,0,0)
        for dx in range(-14,15):
            for dy in range(-6,7):
                h=min(ref.shape[0],A.shape[0]); w=min(ref.shape[1],A.shape[1])
                s=np.roll(np.roll(A,dy,0),dx,1)[:h,:w]&ref[:h,:w]
                v=s.sum()
                if v>best[0]: best=(v,dx,dy)
        out.append((best[1],best[2]))
    return out
SPEC={ # name: (path, row, frames, scale, fps, align, loop)
 'front':('/tmp/fx3/in2/606af9d4-image.png',6,None,None,5,True),
 'idle': (U+'329a5a29-image.png',0,None,1,6,True),
 'walk': (U+'329a5a29-image.png',1,None,1,10,False),
 'run':  (U+'329a5a29-image.png',2,None,1,12,False),
 'groom':(U+'329a5a29-image.png',3,None,1,7,True),
 'shy':  (U+'329a5a29-image.png',4,None,1,6,True),
 'happy':(U+'52a20e67-image.png',4,None,None,10,False),
 'liedown':(I+'953e5143-709f-4bf6-b006-a165598accd5.png',0,None,None,6,False),
 'sleep':(I+'953e5143-709f-4bf6-b006-a165598accd5.png',1,None,None,3,True),
 'wake': (I+'953e5143-709f-4bf6-b006-a165598accd5.png',2,None,None,6,False),
}
cache={}; meta={}
REFH=150  # 329a sit height
os.makedirs(OUT,exist_ok=True)
for name,(p,ri,sel,sc,fps,al) in SPEC.items():
    if p not in cache: cache[p]=rows(p)
    a,lab,R=cache[p]
    if sc is None:  # scale so first sit frame of row0 height == REFH
        b=R[0][0]; sc=REFH/(b[1]-b[0])
    fr=[place(crop(a,lab,b),sc) for b in R[ri]]
    sh=align(fr)
    W=max(f.width for f in fr)+40; H=max(f.height for f in fr)+30
    base=[]
    for k,(f,(dx,dy)) in enumerate(zip(fr,sh)):
        A=np.asarray(f)[...,3]; ys=np.where(A.max(1)>128)[0]; base.append(ys[-1])
    # feet baseline: align bottoms for non-hop anims; hop keeps sheet y via row box tops
    tops=[b[0] for b in R[ri]]; t0=min(tops)
    for k,(f,(dx,dy)) in enumerate(zip(fr,sh)):
        c=Image.new('RGBA',(W,H))
        if name=='happy': y=round((R[ri][k][0]-t0)*sc)+ (H-30-max(round((b[1]-t0)*sc) for b in R[ri]))+20
        elif False: pass
        else: y=H-10-base[k]-1
        x=20+dx
        c.alpha_composite(f,(x,y)); c.save(f'{OUT}/{name}_{k}.png')
    meta[name]=dict(n=len(fr),fps=fps,w=W,h=H,scale=round(sc,3),src=os.path.basename(p),row=ri,shifts=sh)
    print(name,len(fr),round(sc,3),W,H,sh)
json.dump(meta,open(OUT+'/meta.json','w'),indent=1)
