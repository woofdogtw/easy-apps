"""The icons of EVB, with the same proportions as those of ECA and EHR.
python3 make_icon.py  writes the icons into the project."""
import zlib,struct
def load(p):
    d=open(p,'rb').read();i=8;z=b'';pal=trns=None
    while i<len(d):
        n,=struct.unpack('>I',d[i:i+4]);t=d[i+4:i+8];c=d[i+8:i+8+n];i+=12+n
        if t==b'IHDR':w,h,bd,ct,_,_,il=struct.unpack('>IIBBBBB',c)
        elif t==b'PLTE':pal=c
        elif t==b'tRNS':trns=c
        elif t==b'IDAT':z+=c
    ch={0:1,2:3,3:1,4:2,6:4}[ct];assert bd==8 and not il,(p,bd,ct,il)
    r=zlib.decompress(z);s=w*ch;prev=bytearray(s);rows=[];o=0
    for _ in range(h):
        f=r[o];l=bytearray(r[o+1:o+1+s]);o+=1+s
        for x in range(s):
            a=l[x-ch] if x>=ch else 0;b=prev[x];c=prev[x-ch] if x>=ch else 0
            if f==1:v=a
            elif f==2:v=b
            elif f==3:v=(a+b)>>1
            elif f==4:
                q=a+b-c;pa,pb,pc=abs(q-a),abs(q-b),abs(q-c);v=a if pa<=pb and pa<=pc else b if pb<=pc else c
            else:v=0
            l[x]=(l[x]+v)&255
        rows.append(l);prev=l
    def px(x,y):
        q=rows[y][x*ch:x*ch+ch]
        if ct==6:return tuple(q)
        if ct==2:return tuple(q)+(255,)
        if ct==0:return (q[0],)*3+(255,)
        if ct==4:return (q[0],)*3+(q[1],)
        k=q[0];return tuple(pal[k*3:k*3+3])+((trns[k] if trns and k<len(trns) else 255),)
    return w,h,[[px(x,y) for x in range(w)] for y in range(h)]
import os
D=os.path.dirname(os.path.abspath(__file__))+'/'
R=D+'../../../rust/apps/easyvocabook/'; BG=(0xFF,0xB9,0)
w,h,P=load(D+'original.png')
L,T,W,H=1,41,w-1-94,h-41-112
# The coverage of the white drawing. Its cut-out parts have a dark hairline, which counts as half.
M=[[0 if q[3]==0 else (q[3]/255 if min(q[:3])>127 else .5) for q in r[L:L+W]] for r in P[T:T+H]]
def shrink(rows,n,stops=None):   # area average along x, then transposed
    k=len(rows[0])/n;out=[]
    spans=[]
    def at(i):                    # stops: (target, source) pairs, linear in between
        if not stops:return i*k
        for (t0,s0),(t1,s1) in zip(stops,stops[1:]):
            if i<=t1:return s0+(i-t0)*(s1-s0)/(t1-t0)
    for i in range(n):
        a,b=at(i),at(i+1);s=[]
        x=int(a)
        while x<b-1e-9 and x<len(rows[0]):s.append((x,min(b,x+1)-max(a,x)));x+=1
        spans.append(s)
    for r in rows:out.append([sum(r[x]*f for x,f in s)/sum(f for _,f in s) for s in spans])
    return [list(c) for c in zip(*out)]
# The narrow gap between the spine and the cover, in the row with the least other drawing.
row=M[H//20];gaps=[];x=W-1
while row[x]<.5:x-=1
while row[x]>=.5:x-=1
G1=x+1
while row[x]<.5:x-=1
G0=x+1
def stops(n):
    a,b=G0*n/W,G1*n/W;t=round(a) if round(a)+1<=n else n-2;u=max(t+1,round(b))
    return [(0,0),(t,G0),(u,G1),(n,W)]
def icon(s,ratio=None):
    even=lambda v:s-2*int((s-v)/2+.39)   # the same margin on both sides
    # Small ones need the room for the drawing.
    cw=even((ratio or (.75 if s>=64 else .85))*s);ch=even(cw*H/W);x0=(s-cw)//2;y0=(s-ch)//2
    m=shrink(shrink(M,cw,stops(cw) if s<=48 else None),ch)
    px=[[BG]*s for _ in range(s)]
    for y in range(ch):
        for x in range(cw):
            a=m[y][x];px[y0+y][x0+x]=tuple(round(b+(255-b)*a) for b in BG)
    return px
def png(px):
    s=len(px);raw=b''.join(b'\0'+bytes(v for p in r for v in p+(255,)) for r in px)
    c=lambda t,d:struct.pack('>I',len(d))+t+d+struct.pack('>I',zlib.crc32(t+d))
    return b'\x89PNG\r\n\x1a\n'+c(b'IHDR',struct.pack('>IIBBBBB',s,s,8,6,0,0,0))+c(b'IDAT',zlib.compress(raw,9))+c(b'IEND',b'')
def dib(px):
    s=len(px);d=struct.pack('<IiiHHIIiiII',40,s,2*s,1,32,0,0,0,0,0,0)
    d+=b''.join(bytes((b,g,r,255)) for row in reversed(px) for r,g,b in row)
    return d+bytes(((s+31)//32*4)*s)
sizes=[16,20,24,28,30,32,36,40,42,48,60,64,72,80,96,112,128,256]
I={s:icon(s) for s in sizes}
for s in (16,20,24,28,32,40,48,64,80,96,112,128):open(R+f'images/icon-{s}.png','wb').write(png(I[s]))
open(R+'linux/easyvocabook.png','wb').write(png(I[256]))
D=[(s,png(I[s]) if s>=64 else dib(I[s])) for s in sizes]
o=6+16*len(D);head=struct.pack('<HHH',0,1,len(D));body=b''
for s,d in D:head+=struct.pack('<BBBBHHII',s%256,s%256,0,0,1,32,len(d),o+len(body));body+=d
open(R+'windows/app.ico','wb').write(head+body)
# The MSIX package: the tiles drawn for UWP, by size, and the Store logo, which ECA and EHR draw at
# 75% on the background colour at every size.
A=R+'windows/msix/Assets/';os.makedirs(A,exist_ok=True)
S=os.path.dirname(os.path.abspath(__file__))+'/'
scales=(100,125,150,200,400);up=lambda v,k:int(v*k/100+.5)
tiles={'Square44x44Logo':(44,44),'Square71x71Logo':(71,71),'Square150x150Logo':(150,150),
       'Square310x310Logo':(310,310),'Wide310x150Logo':(310,150)}
for name,(w,h) in tiles.items():
    for k in scales:
        f=f'{up(w,k)}x{up(h,k)}.png'
        open(A+f'{name}.scale-{k}.png','wb').write(open(S+f,'rb').read())
for s in (16,24,48,256):
    for kind,alt in (('plated',''),('unplated','_altform-unplated')):
        f=A+f'Square44x44Logo.targetsize-{s}{alt}.png'
        open(f,'wb').write(open(S+f'{s}x{s}-{kind}.png','rb').read())
for k in scales:open(A+f'StoreLogo.scale-{k}.png','wb').write(png(icon(up(50,k),.75)))
