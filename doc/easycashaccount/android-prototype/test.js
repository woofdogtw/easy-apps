<script>
(async()=>{const R=[],errs=[];addEventListener("unhandledrejection",e=>{const p=document.createElement("pre");p.textContent="@@"+[...R,"FAIL crash "+(e.reason&&e.reason.stack||e.reason)].join("\n")+"@@";document.body.replaceChildren(p)});addEventListener("error",e=>errs.push(`${view.id}/${view.dev}/${view.theme}: ${e.message} @${e.lineno}`));
const wait=ms=>new Promise(r=>setTimeout(r,ms));
const ok=(c,m)=>R.push((c?"ok   ":"FAIL ")+m);
const q=s=>$(s,scr),click=s=>{const e=typeof s==="string"?q(s):s;if(!e){R.push("FAIL missing "+s);return}e.click()};
const text=()=>scr.textContent,title=()=>q(".top h2").textContent;
const type=(s,v)=>{const e=q(s);e.value=v;e.dispatchEvent(new Event("input",{bubbles:true}))};
for(const dev of["phone","tablet"])for(const th of["light","dark"]){view.dev=dev;view.theme=th;
 for(const c of ALL){setCase(c[0]);await wait(30);if(!scr.textContent.trim())R.push("FAIL empty "+c[0]+"/"+dev)}}
view.dev="phone";view.theme="light";
setCase("files");click('[data-act="fileTap"][data-v="0"]');ok(title()==="家用帳本","phone opens a book");
const atEnd=()=>{const l=q('[data-k="list"]');return l.scrollTop>0&&l.scrollHeight-l.scrollTop-l.clientHeight<2},toTop=()=>{q('[data-k="list"]').scrollTop=0};
ok(atEnd(),"the list starts at the newest");
setCase("tx-list");toTop();click('[data-act="txNew"]');type("#f-money","50");click("#dok");ok(!!S.dlg&&atEnd(),"adding scrolls to the bottom, keep adding");
S.keepAdding=false;toTop();type("#f-money","60");click("#dok");ok(!S.dlg&&atEnd(),"adding scrolls to the bottom");
setCase("tx-list");toTop();let first=q('[data-k="list"] .row');first.dispatchEvent(new MouseEvent("contextmenu",{bubbles:true}));render();click('[data-act="copyAs"]');
type("#f-date",findT(first.dataset.v).date);type("#f-money","70");click("#dok");{const l=q('[data-k="list"]'),n=Math.max(...cur().trans.map(x=>x.no)),r=q(`[data-k="list"] .row[data-v="${n}"]`).getBoundingClientRect(),b=l.getBoundingClientRect();
ok(r.top>=b.top&&r.bottom<=b.bottom+1&&!atEnd(),"create as shows the new one where it is")}
const drag=(s,dx,dy=0)=>{const e=q(s),r=e.getBoundingClientRect(),x=r.left+r.width/2,y=r.top+r.height/2,o={bubbles:true,clientX:x,clientY:y};
 e.dispatchEvent(new PointerEvent("pointerdown",o));e.dispatchEvent(new PointerEvent("pointermove",{...o,clientX:x+dx,clientY:y+dy}));
 e.dispatchEvent(new PointerEvent("pointerup",{...o,clientX:x+dx,clientY:y+dy}));(e.isConnected?e:scr).dispatchEvent(new MouseEvent("click",{bubbles:true}))};
setCase("tx-list");drag('[data-k="list"] .row',-120);ok(S.tab==="types"&&!S.dlg,"swipe left shows types");drag(".body",120);ok(S.tab==="trans","swipe right shows transactions");
drag('[data-k="list"] .row',120);ok(S.tab==="trans"&&!S.drawer,"no drawer by a swipe");drag('[data-k="list"] .row',-30,-80);ok(S.tab==="trans","a scroll is no swipe");
click('[data-act="drawer"]');drag(".drawer",-120);ok(!S.drawer,"swipe closes the drawer");
setCase("tx-list");{const r=q('[data-k="list"] .row');r.dispatchEvent(new PointerEvent("pointerdown",{bubbles:true}));r.dispatchEvent(new MouseEvent("contextmenu",{bubbles:true}));(r.isConnected?r:scr).dispatchEvent(new PointerEvent("pointerup",{bubbles:true}))}
drag(".body",-120);ok(S.tab==="trans"&&S.sel,"no swipe while selected");
setCase("st-percent");drag(".body",-120);ok(S.ptab===0,"swipe in the percent stats");
setCase("tx-list");toTop();click('[data-act="more"]');click('.pop [data-act="range"]');click('[data-act="rangeClear"]');ok(atEnd(),"clearing the range scrolls to the newest");
click('[data-act="sysBack"]');ok(title()==="資料庫列表","system back returns");
click('[data-act="sysBack"]');ok(logs[0][1].includes("離開"),"back at the top leaves");
setCase("tx-new");type("#f-money","12a");ok(!!q(".err")&&q("#dok").disabled,"bad money blocks");
type("#f-money","120");ok(!q("#dok").disabled,"good money allowed");const n=cur().trans.length;click("#dok");
ok(cur().trans.length===n+1&&!!S.dlg,"saves and keeps adding");ok(S.dlg.f.money==="","cleared after save");
click('[data-act="sysBack"]');ok(!S.dlg,"back closes the dialog");
setCase("tx-new");q("#f-money").focus();ok(S.kb==="num"&&!!q(".kb.pad"),"number keyboard");ok(q(".kb").offsetHeight>200,"the keyboard has its height");
for(const k of["1","2","bs","5"])click(`.kb [data-v="${k}"]`);ok(q("#f-money").value==="15","typing on the keypad");
ok(q(".foot").getBoundingClientRect().bottom<=q(".kb").getBoundingClientRect().top+1,"buttons stay above the keyboard");
click('.kb [data-v="next"]');ok(S.kbFor==="f-desc"&&S.kb==="text","next goes to the description");
click('.kb .cand [data-v="午餐"]');ok(q("#f-desc").value==="午餐","a candidate word");
click('.kb [data-v="next"]');click('.kb [data-v="next"]');ok(!S.kb,"done hides the keyboard");
q("#f-loc").focus();click('[data-act="sysBack"]');ok(!S.kb&&!!S.dlg,"back hides the keyboard first");
setCase("tx-list");click('[data-act="tap"]');ok(S.dlg?.k==="detail"&&!S.sel,"tap shows details");click('.foot [data-act="dlgNo"]');ok(!S.dlg,"details close");
setCase("tx-list");ok(!!q('[data-act="drawer"]'),"menu in a book");click('[data-act="drawer"]');click('[data-act="openPanel"][data-v="sync"]');ok(S.panel==="sync"&&title()==="家用帳本","sync options over the list");
setCase("tx-list");const row=q('[data-long="hold"]');row.dispatchEvent(new MouseEvent("contextmenu",{bubbles:true}));
ok(title().startsWith("已選取"),"long press selects");click('[data-act="edit"]');ok(S.dlg?.k==="tx"&&S.dlg.mode==="edit","long press then edit");
setCase("tx-list");click('[data-act="months"].mon, .mon');ok(!!q(".months"),"month grid");const mk=q(".months button").dataset.v;click('.months button');ok(!q(".months"),"jump back to list");{const l=q('[data-k="list"]');ok(Math.abs(q("#m-"+mk).getBoundingClientRect().top-l.getBoundingClientRect().top)<2,"jumped to the month")}
setCase("tx-list");const top0=q('[data-k="list"]').scrollTop;click('[data-act="tab"][data-v="types"]');click('[data-act="tab"][data-v="trans"]');ok(top0>0&&q('[data-k="list"]').scrollTop===top0,"the list keeps its scroll");
setCase("tx-list");click('[data-act="more"]');ok(!!q(".pop")&&q(".cmd.open"),"more shows labels and menu");click('.pop [data-act="range"]');ok(S.dlg?.k==="range","range from the menu");click('[data-act="dlgOk"]');ok(!!S.range,"range applied");
setCase("tx-list");click('[data-act="stats"]');click('.pop [data-v="percent"]');ok(title()==="百分比分析","stats page");click('[data-act="ptab"][data-v="0"]');ok(text().includes("薪水"),"income tab");
setCase("files-ro");click('[data-act="txNew"]');ok(S.snack&&S.snack.includes("舊版"),"disabled tells why");
setCase("ty-dup");ok(text().includes("已經存在"),"duplicate type");
setCase("ty-used");type("#y-name","餐飲");ok(text().includes("合併"),"merge warning");click('[data-act="dlgOk"]');ok(!cur().types.includes("書籍"),"merged");
setCase("files-new");type("#d-name","a/b");ok(text().includes("不可包含"),"bad file name");type("#d-name","new");click('.alert [data-act="dlgOk"]');ok(S.dbs.some(d=>d.file==="new.db"),"creates a file");
setCase("sync-run");await wait(2400);ok(!S.dlg&&S.snack?.includes("同步完成"),"sync finishes");
setCase("sync-conflict");await wait(1700);ok(S.dlg?.k==="msg","conflict asks");click('[data-act="pickRemote"]');ok(!S.dlg,"picked");
setCase("look");click('input[data-l="theme"][value="dark"]');ok(view.theme==="dark","theme at once");view.theme="light";
setCase("opt");click('input[data-o="type"][value="google"]');ok(!!q('[data-act="login"]'),"google login");click('[data-act="login"]');ok(text().includes("demo@gmail.com"),"logged in");
view.dev="tablet";setCase("tx-list");ok(!!q(".col.l")&&!!q(".gh"),"tablet two panes with a table");click('[data-act="fileTap"][data-v="1"]');ok(title()==="2013日本京都行","tablet switches books");
view.dev="phone";
R.push("note virtual ms "+Math.round(performance.now()));const p=document.createElement("pre");p.id="RES";p.textContent="@@"+[...errs.map(x=>"ERR "+x),...R].join("\n")+"@@";document.body.replaceChildren(p)})();
</script>
