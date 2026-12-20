# Standing / walking body drawn by hand-coded pixel shapes in her palette; head and tails are the
# master's own pixels pasted at integer offsets. Everything lives on a 128x96 canvas, feet on y=95.
import numpy as np
from PIL import Image
from scipy import ndimage as nd
M=np.asarray(Image.open('/tmp/fx4/t/master.png')).copy()
H0,W0=M.shape[:2]
A=M[...,3]>0
low=np.zeros_like(A); low[60:,95:]=True
M[low&A&~nd.binary_opening(A,structure=np.ones((2,2)))]=0; A=M[...,3]>0
Y0,X0=np.mgrid[0:H0,0:W0]
FUR=[(252,252,252),(245,247,251),(223,229,243),(204,210,236),(187,190,227),(174,176,220),(146,150,198),(123,126,177),(95,97,145)]
OUT=(40,41,66)
CW,CH=128,97
def hsh(x,y): return ((x*73856093)^(y*19349663)^0x5bd1e995)%1000/1000.0
def canvas(): return np.zeros((CH,CW,4),np.uint8)
def paste(C,src,mask,dx,dy):
    ys,xs=np.where(mask); ny,nx=ys+dy,xs+dx
    ok=(ny>=0)&(ny<CH)&(nx>=0)&(nx<CW)
    C[ny[ok],nx[ok]]=src[ys[ok],xs[ok]]
def shape(C,mask,shade0,ox,oy,outline=True,dark=0):
    """fill a body-part mask with the fur ramp (light on top, shade below, tufty borders keyed to
    the part's own coordinates so the texture never crawls) and a 1px navy outline"""
    ys,xs=np.where(mask)
    if len(ys)==0: return
    top,bot=ys.min(),ys.max()
    for y,x in zip(ys,xs):
        v=(y-top)/max(1,bot-top)+(hsh(x-ox,y-oy)-0.5)*0.18
        k=shade0+dark+int(min(4,max(0,(v-0.25)*6.5)))
        C[y,x]=FUR[min(8,k)]+(255,)
    if outline:
        ring=nd.binary_dilation(mask)&~mask
        C[ring&(C[...,3]==0)]=OUT+(255,)
def ell(cx,cy,rx,ry):
    Y,X=np.mgrid[0:CH,0:CW]
    return ((X-cx)/rx)**2+((Y-cy)/ry)**2<=1.0
def thick(p0,p1,w):
    Y,X=np.mgrid[0:CH,0:CW]
    (x0,y0),(x1,y1)=p0,p1
    d=np.array([x1-x0,y1-y0],float); L=max(1e-6,(d**2).sum())
    t=np.clip(((X-x0)*d[0]+(Y-y0)*d[1])/L,0,1)
    px,py=x0+t*d[0],y0+t*d[1]
    return (X-px)**2+(Y-py)**2<=(w/2)**2
def leg(hip,knee,paw,w):
    m=thick(hip,knee,w+1)|thick(knee,paw,w)
    px,py=paw
    m|=ell(px+1,py-1,w/2+1.2,2.0)
    return m
def toes(C,paw,w):
    px,py=paw
    for dx in (-1,1):
        x=int(round(px+1+dx)); y=int(round(py-1))
        if 0<=y<CH and 0<=x<CW: C[y,x]=FUR[5]+(255,)
headm=A&(X0>=60)&(Y0<=52)
tailm=A&((X0<50)|((X0<58)&(Y0<56)))
def tail_sway(k,amp):
    s=[0,1,1,1,0,-1,-1,-1][k%8]*amp
    return lambda x:int(round(s*min(2,(50-x)/16)))
def paste_tails(C,k,dx,dy,amp=1):
    f=tail_sway(k,amp)
    ys,xs=np.where(tailm)
    for y,x in zip(ys,xs):
        ny,nx=y+dy+f(x),x+dx
        if 0<=ny<CH and 0<=nx<CW: C[ny,nx]=M[y,x]

def legfill(C,m,base,edge):
    back=m&~np.roll(m,1,1)          # left (rear) edge of the leg
    C[m]=FUR[base]+(255,)
    C[back]=FUR[edge]+(255,)
    ring=nd.binary_dilation(m)&~m
    C[ring&(C[...,3]==0)]=OUT+(255,)
