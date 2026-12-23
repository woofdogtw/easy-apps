import os,re,json,glob,sys
src=open('template.html',encoding='utf-8').read()
d=sorted(glob.glob(os.path.expanduser('~/.cargo/registry/src/*/gpui-kit-assets-*/assets/icons/')))[-1]
names="menu palette plus search refresh-cw calendar ellipsis trash pencil copy-plus funnel import save file-text chart-column list tags settings info arrow-left chevron-down minus square x list-checks text-cursor-input archive-restore lock triangle-alert loader-circle external-link wallet circle-check circle-x shield-alert folder-open".split()
ic={}
for n in names:
    s=open(d+n+'.svg',encoding='utf-8').read()
    ic[n]=re.sub(r'\s+',' ',re.search(r'<svg[^>]*>(.*)</svg>',s,re.S).group(1)).strip()
out=src.replace('/*ICONS*/{}',json.dumps(ic,ensure_ascii=False))
assert out!=src
open(sys.argv[1],'w',encoding='utf-8').write(out)
print(len(out),'bytes; external refs:',re.findall(r'(?:src|href)="http[^"]*',out))
