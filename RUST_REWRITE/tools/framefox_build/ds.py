import numpy as np
from PIL import Image
a=np.asarray(Image.open('/tmp/fx4/in/a535ec67-image.png').convert('RGB')).astype(float)
def centers(ph,p,n):
    c=[]; k=-1
    while True:
        x=ph+1+p*k+p/2
        if x>=n-2: break
        if x>=2: c.append(x)
        k+=1
    return np.array(c)
cy=centers(7.5,8.035,a.shape[0]); cx=centers(7.0,8.04,a.shape[1])
g=np.zeros((len(cy),len(cx),3))
for i,y in enumerate(cy):
    for j,x in enumerate(cx):
        y0,x0=int(round(y))-2,int(round(x))-2
        blk=a[max(0,y0):y0+4,max(0,x0):x0+4].reshape(-1,3)
        g[i,j]=np.median(blk,0)
print(g.shape)
np.save('/tmp/fx4/t/grid.npy',g)
Image.fromarray(g.astype(np.uint8)).save('/tmp/fx4/t/small.png')
Image.fromarray(g.astype(np.uint8)).resize((g.shape[1]*8,g.shape[0]*8),Image.NEAREST).save('/tmp/fx4/t/back.png')
