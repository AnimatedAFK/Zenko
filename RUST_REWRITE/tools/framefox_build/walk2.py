exec(open('/tmp/fx4/t/body.py').read())
def lum(p): return p[...,0]*.3+p[...,1]*.59+p[...,2]*.11
G=8   # global x shift on the wider canvas
haunch=A&(X0>=50)&(X0<=80)&(Y0>=60)&~((X0>=77)&(Y0>=74))
chest=A&(X0>=64)&(Y0>=44)&(Y0<=74)&~haunch
head=A&(X0>=60)&(Y0<=52)
belly=A&(X0>=52)&(X0<=96)&(Y0>=56)&(Y0<=74)
def stamp(x0,x1,y0,y1):
    m=A[y0:y1+1,x0:x1+1]; return M[y0:y1+1,x0:x1+1].copy()*m[...,None]
NEAR=stamp(80,91,79,95)   # her near front leg + paw, as drawn
FAR=stamp(90,99,79,95)
def put_leg(C,S,x,y,sx,lift,dark=False):
    """paste a leg stamp with its top at (x,y): rows shear toward sx (integer, more toward the paw)
    and `lift` rows are dropped from the shin, so the paw rises; pixels are never resampled"""
    h=S.shape[0]; rows=list(range(h)); y=y-lift   # a lifted paw slides up behind the body
    for i,r in enumerate(rows):
        dx=int(round(sx*i/max(1,len(rows)-1)))
        for c in range(S.shape[1]):
            p=S[r,c]
            if p[3]==0: continue
            X,Yy=x+c+dx,y+i+lift*0
            if 0<=X<CW and 0<=Yy<CH:
                if dark: p=(p.astype(int)*[0.82,0.82,0.9,1]).astype(np.uint8)
                C[Yy,X]=p
STEP=[(6,0),(3,0),(0,0),(-3,0),(-6,0),(-3,3),(1,4),(4,2)]
def walkframes(name,step,phase,bob,tailamp=2):
    out=[]
    for k in range(8):
        C=canvas(); b=bob[k]
        L={}
        for nm,ph in zip(('LH','LF','RH','RF'),phase):
            L[nm]=step[(k+ph)%8]
        # far legs (behind), a touch darker
        sx,l=L['LH']; put_leg(C,FAR,G+60,79+b,sx,l,True)
        sx,l=L['LF']; put_leg(C,FAR,G+87,79+b,sx,l,True)
        paste_tails(C,k,G-2,-8+b,amp=tailamp)
        sx,l=L['RH']; put_leg(C,NEAR,G+52,79+b,sx,l)
        sx,l=L['RF']; put_leg(C,NEAR,G+79,79+b,sx,l)
        paste(C,M,belly&(Y0+(-8)<=76),G-3,-8+b)
        paste(C,M,haunch,G-6,-14+b)
        paste(C,M,chest,G,0+b)
        paste(C,M,head,G,b)
        a=C[...,3]>0
        # close the underside: in body rows, fill between her front and rear fur (row spans)
        for y in range(50,79+b):
            xs=np.where(a[y,G+44:G+100])[0]
            if len(xs)>1:
                seg=np.zeros(CW,bool); seg[G+44+xs[0]:G+44+xs[-1]+1]=True
                a[y]|=False; C[y,seg&~a[y]]=0; a_row=seg&~a[y]
                for x in np.where(a_row)[0]:
                    C[y,x]=FUR[3 if y<75+b else 4]+(255,)
        a=C[...,3]>0
        full=nd.binary_fill_holes(nd.binary_closing(a,structure=np.ones((3,3)),iterations=2)|a)
        gap=full&~a
        if gap.any():
            # seams between pasted parts: fill with the nearest drawn fur pixel (no new colours)
            _,(iy,ix)=nd.distance_transform_edt(~a|gap&False,return_indices=True)
            dark=lum(C[iy,ix].astype(float))<90
            C[gap]=C[iy[gap],ix[gap]]
        a=C[...,3]>0; ring=nd.binary_dilation(a)&~a
        C[ring]=OUT+(255,)
        out.append(C)
        Image.fromarray(C).save(f'/tmp/fx4/fr/{name}_{k}.png')
    return out
walkframes('walk',STEP,(0,2,4,6),[0,0,-1,-1,0,0,-1,-1])
