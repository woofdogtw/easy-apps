import zlib,struct
import os
D=os.path.dirname(os.path.abspath(__file__))+'/'  # The drawings exported for the UWP version are here.
A=D+'%dx%d-plated.png'
BLUE=(0,0x80,0xC0)
def alpha(n):
    b=open(A%(n,n),'rb').read(); i=8; d=b''
    while i<len(b):
        l,t=struct.unpack('>I4s',b[i:i+8]); c=b[i+8:i+8+l]; i+=12+l
        if t==b'IHDR': w,h,bd,ct,_,_,il=struct.unpack('>IIBBBBB',c)
        if t==b'IDAT': d+=c
    assert (w,h,bd,ct,il)==(n,n,8,6,0)
    r=zlib.decompress(d); s=w*4; prev=bytes(s); k=0; out=[]
    for y in range(h):
        f=r[k]; l=bytearray(r[k+1:k+1+s]); k+=s+1
        for x in range(s):
            a=l[x-4] if x>3 else 0; u=prev[x]; c=prev[x-4] if x>3 else 0
            if f==1:l[x]=(l[x]+a)&255
            elif f==2:l[x]=(l[x]+u)&255
            elif f==3:l[x]=(l[x]+(a+u)//2)&255
            elif f==4:
                p=a+u-c; l[x]=(l[x]+min((abs(p-a),0,a),(abs(p-u),1,u),(abs(p-c),2,c))[2])&255
        prev=bytes(l); out.append([prev[x*4+3]/255 for x in range(w)])
    return out
def line(src,n):  # exact area average of one row
    m=len(src); q=m/n; o=[]
    for i in range(n):
        a,b=i*q,(i+1)*q; t=0; j=int(a)
        while j<b-1e-9 and j<m: t+=src[j]*(min(b,j+1)-max(a,j)); j+=1
        o.append(t/q)
    return o
def shrink(p,n):
    rows=[line(r,n) for r in p]; return [list(r) for r in zip(*[line(list(c),n) for c in zip(*rows)])]
def pixels(p): return [[tuple(round(b+(255-b)*a) for b in BLUE) for a in r] for r in p]
def png(px):
    n=len(px); raw=b''.join(b'\0'+b''.join(bytes(c)+b'\xff' for c in r) for r in px)
    ch=lambda t,d: struct.pack('>I',len(d))+t+d+struct.pack('>I',zlib.crc32(t+d))
    return b'\x89PNG\r\n\x1a\n'+ch(b'IHDR',struct.pack('>IIBBBBB',n,n,8,6,0,0,0))+ch(b'IDAT',zlib.compress(raw,9))+ch(b'IEND',b'')
def bmp(px):
    n=len(px); m=((n+31)//32*4)*n
    return struct.pack('<IiiHHIIiiII',40,n,n*2,1,32,0,n*n*4+m,0,0,0,0)+b''.join(bytes((b,g,r,255)) for row in reversed(px) for r,g,b in row)+bytes(m)

R=D+'../../../rust/apps/easycashaccount/'
big=alpha(256)
def warp(ax,n):
    """For each target pixel, the weights of the source columns; ax maps source to target."""
    inv=lambda t: next(s0+(t-t0)*(s1-s0)/(t1-t0) for (s0,t0),(s1,t1) in zip(ax,ax[1:]) if t<=t1+1e-9)
    return [(inv(i),inv(i+1)) for i in range(n)]
def area(v,w):
    o=[]
    for a,b in w:
        t=0; j=int(a)
        while j<b-1e-9 and j<len(v): t+=v[j]*(min(b,j+1)-max(a,j)); j+=1
        o.append(t/(b-a))
    return o
def fit(n):
    """Shrinks the picture so that the straight lines fall between pixels."""
    # Small ones need the room for the drawing. Large ones have the margin of the Qt version.
    m=round(n*.125) if n>=64 else max(1,round(n*.07)); k=(n-2*m)/213
    page=n-m-round(101*k); gap=max(1,round(9*k)); bar=max(1,round(12*k))
    x1=page-gap; x0=x1-bar; pen=x0-max(.5,10*k)
    xs=[(0,0),(21,m),(102,pen),(112,x0),(124,x1),(133,page),(234,n-m),(256,n)]
    h=round(170*k); h+=(n-h)%2; y=(n-h)//2
    ys=[(0,0),(43,y),(213,y+h),(256,n)]
    wx=warp(xs,n); wy=warp(ys,n)
    rows=[area(r,wx) for r in big]
    p=[list(r) for r in zip(*[area(c,wy) for c in zip(*rows)])]
    boost=1.5 if n<=24 else 1.2 if n<=32 else 1  # less gray in the curves of small ones
    return [[min(1,max(0,(a-.5)*boost+.5)) for a in r] for r in p]
SIZES=(16,20,24,28,30,32,36,40,42,48,60,64,72,80,96,112,128,256)
im={n:pixels(fit(n)) for n in SIZES}
def save():
    data=[(n,png(p) if n>=64 else bmp(p)) for n,p in im.items()]
    off=6+16*len(data); h=struct.pack('<HHH',0,1,len(data)); body=b''
    for n,d in data: h+=struct.pack('<BBBBHHII',n%256,n%256,0,0,1,32,len(d),off+len(body)); body+=d
    open(R+'windows/app.ico','wb').write(h+body)
    for n in (16,20,24,28,32,40,48,64,80,96,112,128): open(R+f'images/icon-{n}.png','wb').write(png(im[n]))
def sheet(path):
    W,H=1180,640; s=[[(235,235,235)]*W for _ in range(H)]
    def put(p,x,y,z=1):
        for j in range(len(p)*z):
            for i in range(len(p)*z): s[y+j][x+i]=p[j//z][i//z]
    x=10
    for n in (16,20,24,28,30,32,36,40,48,64,80,128): put(im[n],x,10); x+=n+12
    x=10
    for n in (16,20,24,28,32): put(im[n],x,150,8); x+=n*8+12
    x=10
    for n in (16,24,48): put(pixels(alpha(n)),x,430,4); x+=n*4+12
    for n in (36,48): put(im[n],x,430,4); x+=n*4+12
    raw=b''.join(b'\0'+b''.join(bytes(c) for c in r) for r in s); ch=lambda t,d: struct.pack('>I',len(d))+t+d+struct.pack('>I',zlib.crc32(t+d))
    open(path,'wb').write(b'\x89PNG\r\n\x1a\n'+ch(b'IHDR',struct.pack('>IIBBBBB',W,H,8,2,0,0,0))+ch(b'IDAT',zlib.compress(raw))+ch(b'IEND',b''))
if __name__=='__main__':
    import sys
    sheet('sheet2.png')
    if 'save' in sys.argv: save(); open(R+'linux/easycashaccount.png','wb').write(png(im[256]))
