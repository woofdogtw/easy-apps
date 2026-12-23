import os,re,json,glob,sys
src=open('template.html',encoding='utf-8').read()
d=sorted(glob.glob(os.path.expanduser('~/.cargo/registry/src/*/gpui-kit-assets-*/assets/icons/')))[-1]
names="menu palette plus refresh-cw ellipsis trash pencil copy-plus import save file-text chart-column settings info arrow-left minus square x list-checks text-cursor-input archive-restore lock triangle-alert loader-circle external-link circle-check circle-x shield-alert folder-open search list-filter graduation-cap book-open-text layout-grid arrow-up-down arrow-up arrow-down skip-forward sliders-horizontal eraser wand-sparkles chevron-left chevron-right".split()
ic={}
for n in names:
    s=open(d+n+'.svg',encoding='utf-8').read()
    ic[n]=re.sub(r'\s+',' ',re.search(r'<svg[^>]*>(.*)</svg>',s,re.S).group(1)).strip()
out=src.replace('/*ICONS*/{}',json.dumps(ic,ensure_ascii=False))
q=open('quiz.js',encoding='utf-8').read()+'\nreturn {RULE,skill,due,nextIn,pickWord,pickItem,newRound,noteRound};\n'
assert '/*QUIZ*/' in out
out=out.replace('/*QUIZ*/',q)
assert out!=src
open(sys.argv[1],'w',encoding='utf-8').write(out)
print(len(out),'bytes; external refs:',re.findall(r'(?:src|href)="http[^"]*',out))
