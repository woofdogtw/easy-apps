"""The icons of EHR: the same drawing as ECA with another letter and colour, so this only changes the inputs.
python3 make_icon.py [save]  writes sheet.png to the scratch folder given by $OUT, or the icons into the project."""
import os,sys
s=open(os.path.dirname(os.path.abspath(__file__))+'/../../easycashaccount/icons/make_icon.py').read().split("if __name__")[0]
for a,b in (('BLUE=(0,0x80,0xC0)','BLUE=(0,0xA0,0x20)'),('/rust/apps/easycashaccount/','/rust/apps/easyhealthrecord/'),
            # The same drawing, 1.047 times as large, with its edges at other places.
            ('xs=[(0,0),(21,m),(102,pen),(112,x0),(124,x1),(133,page),(234,n-m),(256,n)]','xs=[(0,0),(16,m),(99.2,pen),(110.5,x0),(123.7,x1),(132.7,page),(238.9,n-m),(256,n)]'),
            ('ys=[(0,0),(43,y),(213,y+h),(256,n)]','ys=[(0,0),(39,y),(216.9,y+h),(256,n)]')):
    assert a in s,a; s=s.replace(a,b)
exec(s)
sheet(os.environ.get('OUT','.')+'/sheet.png')
if 'save' in sys.argv:
    save(); open(R+'linux/easyhealthrecord.png','wb').write(png(im[256]))
