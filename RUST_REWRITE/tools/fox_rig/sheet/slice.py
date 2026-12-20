import sys
from PIL import Image
import numpy as np
from scipy import ndimage
im=np.array(Image.open(sys.argv[1]).convert('RGB')).astype(int)
r,g,b=im[...,0],im[...,1],im[...,2]
green=(g>150)&(r<120)&(b<120)
fg=~green
lab,n=ndimage.label(ndimage.binary_closing(fg,iterations=2))
objs=ndimage.find_objects(lab)
out=[]
for i,s in enumerate(objs):
    h=s[0].stop-s[0].start;w=s[1].stop-s[1].start
    if h*w<300: continue
    out.append((s[0].start,s[1].start,w,h,i+1))
out.sort()
for o in out: print(o)
np.save('/tmp/sheet3/lab.npy',lab); np.save('/tmp/sheet3/fg.npy',fg)
