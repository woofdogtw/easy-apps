import os,re,json,glob,sys
src=open('template.html',encoding='utf-8').read()
d=sorted(glob.glob(os.path.expanduser('~/.cargo/registry/src/*/gpui-kit-assets-*/assets/icons/')))[-1]
names="menu palette plus refresh-cw ellipsis trash pencil copy-plus import save file-text chart-column settings info arrow-left x list-checks archive-restore triangle-alert external-link circle-check circle-x check search list-filter graduation-cap book-open-text layout-grid arrow-up-down arrow-up arrow-down skip-forward sliders-horizontal eraser wand-sparkles chevron-left chevron-right tag".split()
ic={}
for n in names:
    s=open(d+n+'.svg',encoding='utf-8').read()
    ic[n]=re.sub(r'\s+',' ',re.search(r'<svg[^>]*>(.*)</svg>',s,re.S).group(1)).strip()
out=src.replace('/*ICONS*/{}',json.dumps(ic,ensure_ascii=False))
# The rules of practice are shared with the desktop prototype.
q=open('../prototype/quiz.js',encoding='utf-8').read()+'\nreturn {RULE,skill,due,nextIn,pickWord,pickItem,newRound,noteRound};\n'
assert '/*QUIZ*/' in out
out=out.replace('/*QUIZ*/',q)
open(sys.argv[1],'w',encoding='utf-8').write(out)
print(len(out),'bytes; external refs:',re.findall(r'(?:src|href)="http[^"]*',out))
