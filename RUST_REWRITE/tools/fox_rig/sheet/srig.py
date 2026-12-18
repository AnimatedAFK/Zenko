"""Sheet-pose rig: poses from the user's 18 Dec asset sheet, converted to forest-master pixel size
and palette (conv.py). Whole-pixel moves, per-column tail waves, sheared legs from fixed hips."""
import numpy as np, math
from PIL import Image
from scipy import ndimage as nd
import sys; sys.path.insert(0,'/tmp/s3w')
CW,CH=190,128; BASE=124; FRONT=150; ANCHOR=(FRONT-47,BASE)
NAVY=np.array([38,36,64,255],np.uint8)
def lum(a): a=a.astype(float); return a[...,0]*.3+a[...,1]*.59+a[...,2]*.11
POSE={i:np.load(f'/tmp/s3w/p{i}.npy') for i in (1,2,3,4,5,6,7,11)}
def front_x(p):
    a=p[...,3]>0; rows=a[-5:]; xs=np.where(rows.any(0))[0]; return xs[-1]
def place(i,dx=0,dy=0,front=None):
    """pose i on the canvas: feet on BASE, its front-most foot at FRONT (+dx)"""
    p=POSE[i]; h,w=p.shape[:2]; F=np.zeros((CH,CW,4),np.uint8)
    fx=front_x(p) if front is None else front
    x0=FRONT-fx+dx; y0=BASE-h+dy
    ys,xs=np.mgrid[0:h,0:w]; X=xs+x0; Y=ys+y0; ok=(X>=0)&(X<CW)&(Y>=0)&(Y<CH)&(p[...,3]>0)
    F[Y[ok],X[ok]]=p[ok]
    return F,(x0,y0)
def box(F,org,x0,x1,y0,y1):
    """mask of F's pixels inside a pose-coordinate box"""
    m=np.zeros(F.shape[:2],bool); ox,oy=org
    m[max(0,y0+oy):max(0,y1+oy),max(0,x0+ox):max(0,x1+ox)]=True
    return m&(F[...,3]>0)
def shift(F,mask,dx,dy):
    out=F.copy(); out[mask]=0; ys,xs=np.where(mask); ny,nx=ys+dy,xs+dx
    ok=(ny>=0)&(ny<CH)&(nx>=0)&(nx<CW); out[ny[ok],nx[ok]]=F[ys[ok],xs[ok]]; return out
def paste(dst,src,mask,dx=0,dy=0):
    ys,xs=np.where(mask); ny,nx=ys+dy,xs+dx; ok=(ny>=0)&(ny<CH)&(nx>=0)&(nx<CW)
    dst[ny[ok],nx[ok]]=src[ys[ok],xs[ok]]
def wave(F,mask,amp,root_x,tip_x,phase=0.0,t=0.0,speed=1.0,refill=True):
    """tail wave: each column lifts by amp*k*sin(...), k grows root->tip and the phase lags toward
    the tip, so the tip follows through after the root (overlapping motion)"""
    src=F.copy(); out=F.copy(); out[mask]=0
    ys,xs=np.where(mask)
    k=np.clip((root_x-xs)/max(1,root_x-tip_x) if root_x>tip_x else (xs-root_x)/max(1,tip_x-root_x),0,1)
    dy=np.round(amp*k*np.sin(2*math.pi*speed*t+phase-1.6*k)).astype(int)
    ny=np.clip(ys+dy,0,CH-1); out[ny,xs]=src[ys,xs]
    if refill:
        vac=mask&(out[...,3]==0); static=(src[...,3]>0)&~mask
        near=nd.binary_dilation(static)&vac; out[near]=src[near]
    return out
def leg(F,mask,hip,foot,dxf,lift=0):
    """swing a leg from a fixed hip row: rows shear by dxf*(y-hip)/(foot-hip); lift removes rows
    just below the knee so the foot rises while the hip stays put. Returns (pixels, mask) layer."""
    L=np.zeros_like(F); M=np.zeros(F.shape[:2],bool)
    ys,xs=np.where(mask)
    knee=hip+(foot-hip)//2
    for y,x in zip(ys,xs):
        yy=y
        if lift>0 and y>knee: yy=y-lift
        elif lift>0 and knee-lift<y<=knee: continue
        d=int(round(dxf*max(0,yy-hip)/max(1,foot-hip)))
        if 0<=yy<CH and 0<=x+d<CW: L[yy,x+d]=F[y,x]; M[yy,x+d]=True
    return L,M
def outline(F):
    a=F[...,3]>0; e=a&~nd.binary_erosion(a); F[e&(lum(F)>110)]=NAVY; return F
def clean(F):
    a=F[...,3]>0; nb=nd.convolve(a.astype(int),np.ones((3,3)),mode='constant')-a; F[a&(nb<=1)]=0; return F
BAYER=np.array([[0,8,2,10],[12,4,14,6],[3,11,1,9],[15,7,13,5]])/16+1/32
def dither(A,B,k):
    """dissolve A->B: where both have her, colours mix; elsewhere the silhouette switches at k=0.5
    (every pixel stays fully opaque or fully clear, so the desktop colour key never fringes)"""
    a,b=A[...,3]>0,B[...,3]>0
    out=np.zeros_like(A)
    both=a&b
    out[both,:3]=np.round(A[both,:3]*(1-k)+B[both,:3]*k).astype(np.uint8); out[both,3]=255
    only=(a&~b) if k<0.5 else (b&~a)
    src=A if k<0.5 else B
    out[only]=src[only]
    return clean(out)
