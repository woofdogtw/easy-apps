<script>
(async()=>{const R=[],errs=[];addEventListener("unhandledrejection",e=>{const p=document.createElement("pre");p.textContent="@@"+[...R,"FAIL crash "+(e.reason&&e.reason.stack||e.reason)].join("\n")+"@@";document.body.replaceChildren(p)});addEventListener("error",e=>errs.push(`${view.id}/${view.dev}/${view.theme}: ${e.message} @${e.lineno}`));
const wait=ms=>new Promise(r=>setTimeout(r,ms));
const ok=(c,m)=>R.push((c?"ok   ":"FAIL ")+m);
const q=s=>$(s,scr),click=s=>{const e=typeof s==="string"?q(s):s;if(!e){R.push("FAIL missing "+s);return}e.click()};
const text=()=>scr.textContent,title=()=>q(".top h2").textContent;
const type=(s,v)=>{const e=q(s);e.value=v;e.dispatchEvent(new Event("input",{bubbles:true}))};
const list=()=>q(`[data-k="list-${S.tab}"]`),atEnd=()=>{const l=list();return l.scrollTop>0&&l.scrollHeight-l.scrollTop-l.clientHeight<2},toTop=()=>{list().scrollTop=0};
const drag=(s,dx,dy=0)=>{const e=q(s),r=e.getBoundingClientRect(),x=r.left+r.width/2,y=r.top+r.height/2,o={bubbles:true,clientX:x,clientY:y};
 e.dispatchEvent(new PointerEvent("pointerdown",o));e.dispatchEvent(new PointerEvent("pointermove",{...o,clientX:x+dx,clientY:y+dy}));
 e.dispatchEvent(new PointerEvent("pointerup",{...o,clientX:x+dx,clientY:y+dy}));(e.isConnected?e:scr).dispatchEvent(new MouseEvent("click",{bubbles:true}))};
const hold=e=>{e.dispatchEvent(new PointerEvent("pointerdown",{bubbles:true}));e.dispatchEvent(new MouseEvent("contextmenu",{bubbles:true}));(e.isConnected?e:scr).dispatchEvent(new PointerEvent("pointerup",{bubbles:true}))};
for(const dev of["phone","tablet"])for(const th of["light","dark"]){view.dev=dev;view.theme=th;
 for(const c of ALL){setCase(c[0]);await wait(30);if(!scr.textContent.trim())R.push("FAIL empty "+c[0]+"/"+dev)}}
view.dev="phone";view.theme="light";
// list
setCase("files");click('[data-act="fileTap"][data-v="0"]');ok(title()==="我的健康紀錄"&&S.tab==="bw","opens at the weight tab");
ok(atEnd(),"the list starts at the newest");ok(!!q(".ogh")&&q(".ogh").children.length===10,"names fixed on top");
{const r=q(".row.nr"),og=$(".og",r);ok(og.children.length===10&&getComputedStyle(og).gridTemplateColumns.split(" ").length===5,"five values a line")}
ok([...scr.querySelectorAll(".row.nr .og span:first-child")].every(s=>/^\d+\.\d$/.test(s.textContent)),"same decimals in a column");
ok(q(".mon b").textContent.endsWith("月")&&!q(".mon span"),"month title has only the month");
click('[data-act="sysBack"]');ok(title()==="資料庫列表","system back returns");
// tabs and swipes
setCase("files");click('[data-act="fileTap"][data-v="1"]');const bwTop=list().scrollTop;drag(".row.nr",-120);ok(S.tab==="bp"&&atEnd(),"swipe to blood pressure, at the newest");
toTop();drag(".body",-120);ok(S.tab==="bg"&&!!q('.og[style*="--c:2"]'),"swipe to glucose, two values a line");drag(".body",-120);ok(S.tab==="bg","stops at the last tab");
drag(".body",120);ok(S.tab==="bp"&&list().scrollTop===0,"each tab keeps its scroll");drag(".body",120);ok(S.tab==="bw"&&list().scrollTop===bwTop,"weight keeps its scroll");
drag(".body",120);ok(S.tab==="bw"&&!S.drawer,"no drawer by a swipe");
click('[data-act="tab"][data-v="bg"]');ok(S.tab==="bg","tap a tab");
// details and selection
setCase("rec-list");click(q(".row.nr"));ok(S.dlg?.k==="detail"&&!S.sel,"tap shows details");
{const r=S.dlg.r,n=KIND.bw.f.filter(([f])=>r[f]).length;ok(q(".dl").children.length===(n+2)*2,"details list measured items only");}
click('.foot [data-act="dlgNo"]');ok(!S.dlg,"details close");
hold(q(".row.nr"));ok(!!S.sel&&title().includes("已選取"),"hold selects");drag(".body",-120);ok(S.tab==="bw","no swipe while selected");
click('[data-act="del"]');ok(S.dlg?.k==="del"&&!q(".alert").textContent.includes("骨量"),"delete lists measured items");const n0=cur().rec.bw.length;click('.alert [data-act="dlgOk"]');ok(cur().rec.bw.length===n0-1&&!S.sel,"deleted");
// new
setCase("rec-list");toTop();click('[data-act="recNew"]');ok(S.dlg?.k==="rec"&&!!q(".two #f-fat"),"weight form in two columns");
ok(q("#f-weight").placeholder.startsWith("上次 ")&&!q("#f-bone").placeholder,"last value as a hint");
ok(q("#dok").disabled&&q(".finfo").textContent.includes("體重必填"),"weight is required");
type("#f-weight","70");ok(!q("#dok").disabled&&!q(".finfo"),"can save");click("#dok");ok(!S.dlg&&atEnd()&&cur().rec.bw.at(-1).weight===70,"saved at the bottom");
ok(!text().includes("儲存後繼續新增"),"no keep adding");
setCase("rec-bad");ok(q("#dok").disabled&&$$(".err",scr).length===3,"number errors");ok(text().includes("小數最多兩位")&&text().includes("只能輸入整數")&&text().includes("只能輸入數字"),"error texts");
setCase("rec-reversed");ok(!q("#dok").disabled&&q(".finfo.wn")?.textContent.includes("填反"),"reversed warns but saves");
// keyboard
setCase("rec-kb");ok(S.kb==="num"&&!q('.kb [data-v="."]'),"integers have no decimal point");
for(const k of["1","2","8"])click(`.kb [data-v="${k}"]`);ok(q("#f-sys").value==="128","typing on the keypad");
click('.kb [data-v="next"]');ok(S.kbFor==="f-dia","next goes to diastolic");
ok(q(".foot").getBoundingClientRect().bottom<=q(".kb").getBoundingClientRect().top+1,"buttons stay above the keyboard");
setCase("rec-new");q("#f-weight").focus();ok(S.kb==="num"&&!!q('.kb [data-v="."]'),"decimals have a point");
q("#f-comment").focus();click('.kb .cand [data-v="空腹"]');ok(q("#f-comment").value==="空腹","a candidate word");
click('[data-act="sysBack"]');ok(!S.kb&&!!S.dlg,"back hides the keyboard first");
// copy and edit
setCase("rec-list");toTop();hold(q(".row.nr"));const first=findR(S.sel);click('[data-act="copyAs"]');ok(S.dlg?.mode==="copy"&&q("#f-weight").value===num(first.weight)&&q("#f-date").value===TODAY,"create as copies the values");
type("#f-date",first.dt.slice(0,10));click("#dok");{const l=list(),id=Math.max(...cur().rec.bw.map(r=>r.id)),r=q(`.row[data-v="${id}"]`).getBoundingClientRect(),b=l.getBoundingClientRect();
 ok(r.top>=b.top&&r.bottom<=b.bottom+1&&!atEnd(),"create as shows the new one where it is")}
setCase("rec-list");hold(q(".row.nr:last-child"));const er=findR(S.sel);er.bmi=23.456;click('[data-act="edit"]');ok(q("#f-bmi").value==="23.46","edit shows two decimals");
type("#f-comment","改了");click("#dok");ok(er.bmi===23.456&&er.comment==="改了","untouched fields keep the value");
// months
setCase("rec-list");click(".mon");ok(!!q(".months"),"month grid");ok(q(".months small").textContent.endsWith("筆"),"month count");const mk=q(".months button").dataset.v;click(".months button");ok(!q(".months"),"jump back");ok(Math.abs(q("#m-"+mk).getBoundingClientRect().top-list().getBoundingClientRect().top)<2,"jumped to the month");
// range
setCase("rec-list");click('[data-act="range"]');ok(S.dlg?.k==="range"&&S.dlg.f.from===cur().rec.bw[0].dt.slice(0,10),"range defaults to the tab");
click('[data-act="quick"][data-v="d30"]');ok(S.dlg.f.from===addDays(TODAY,-29)&&S.dlg.f.to===TODAY,"last 30 days");
click('[data-act="quick"][data-v="month"]');ok(S.dlg.f.from==="2026-12-01"&&S.dlg.f.to==="2026-12-31","this month");
click('[data-act="quick"][data-v="d30"]');click('.alert [data-act="dlgOk"]');ok(!!S.range&&recs().every(r=>r.dt>=addDays(TODAY,-29)),"range applied");
click('[data-act="tab"][data-v="bp"]');ok(text().includes("顯示範圍")&&recs().every(r=>r.dt>=addDays(TODAY,-29)),"range on all tabs");
// stats
setCase("st-bw");ok(title()==="體重分析"&&!!q(".chart"),"weight stats");ok(q(".dt.st tbody tr").cells.length===5&&!text().includes("骨量"),"rows without data hidden");
click('[data-act="stRow"][data-v="fat"]');ok(S.stSel==="fat"&&q(".chartbox h4").textContent==="體脂肪","row changes the chart");
{const c=q(".chart"),r=c.getBoundingClientRect();c.dispatchEvent(new MouseEvent("click",{bubbles:true,clientX:r.right-2,clientY:r.top+r.height/2}))}
ok(S.cpt===cur().rec.bw.filter(r=>r.fat).at(-1).id&&!!q(".chart text.lb"),"tap marks the nearest point");
setCase("st-bp");ok(!!q(".lgd")&&q(".chart").querySelectorAll("polyline").length===2,"pressure draws two lines");
setCase("st-bg");ok([...$$(".dt.st tbody td:first-child",scr)].map(x=>x.textContent).join()==="一般,飯前,飯後","glucose by meal");
click('[data-act="back"]');ok(title()==="爸爸","back from stats");
// others
setCase("rec-empty");ok(text().includes("還沒有體重紀錄")&&!!q('.empty [data-act="sync"]'),"empty new database");
setCase("rec-empty");click('[data-act="more"]');click('.pop [data-act="stats"]');ok(S.snack==="沒有紀錄","stats disabled");
setCase("files-ro");ok(!!q('[data-act="recNew"].off')&&text().includes("只能檢視"),"read only");
setCase("rec-list");click('[data-act="more"]');ok(!!q(".pop")&&q(".cmd.open"),"more menu");click('.pop [data-act="csv"]');ok(S.snack.includes("me-weight.csv"),"csv name");
setCase("rec-list");click('[data-act="more"]');click('.pop [data-act="import"]');ok(S.dlg?.k==="msg"&&text().includes("血壓：加入"),"import asks");click('[data-act="importOk"]');ok(!S.dlg&&S.snack.includes("已匯入"),"imported");
setCase("rec-load");ok(!!q(".spin")&&!q(".row"),"loading");await wait(3200);ok(!S.dload&&!!q(".row")&&atEnd(),"loaded at the newest");
setCase("sync-run");await wait(2400);ok(!S.dlg&&S.snack?.includes("同步完成"),"sync finishes");
setCase("sync-conflict");await wait(1700);ok(S.dlg?.k==="msg"&&text().includes("筆"),"conflict asks");click('[data-act="pickRemote"]');ok(!S.dlg,"picked");
setCase("nav");drag(".drawer",-120);ok(!S.drawer,"swipe closes the drawer");
setCase("look");click('input[data-l="theme"][value="dark"]');ok(view.theme==="dark","theme at once");view.theme="light";
// tablet
view.dev="tablet";setCase("rec-list");ok(!!q(".col.l")&&!!q(".ogh")&&!q(".gh"),"tablet weight stays narrow");
click('[data-act="tab"][data-v="bp"]');ok(!!q(".gh")&&!q(".ogh"),"tablet pressure as a table");click('[data-act="tab"][data-v="bg"]');ok(!!q(".gh")&&text().includes("飯前/飯後"),"tablet glucose as a table");
ok(q(".cmd .sum").textContent.includes("最新"),"tablet shows the newest");
click('[data-act="fileTap"][data-v="1"]');ok(title()==="爸爸"&&S.tab==="bw","tablet switches databases");
view.dev="phone";
R.push("note virtual ms "+Math.round(performance.now()));const p=document.createElement("pre");p.id="RES";p.textContent="@@"+[...errs.map(x=>"ERR "+x),...R].join("\n")+"@@";document.body.replaceChildren(p)})();
</script>
