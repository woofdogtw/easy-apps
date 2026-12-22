<script>
const R=[],errs=[];addEventListener("error",e=>/ResizeObserver/.test(e.message)||errs.push(`${view.id}/${view.w}: ${e.message} @${e.lineno}`));
const T=(n,c)=>R.push((c?"ok   ":"FAIL ")+n),q=s=>win.querySelector(s);
const click=s=>{const e=typeof s==="string"?q(s):s;if(!e){R.push(`FAIL missing ${s} in ${view.id}/${view.w}`);return}e.click()};
const type=(s,v)=>{const e=q(s);if(!e){R.push("FAIL missing "+s);return}e.value=v;e.dispatchEvent(new Event("input",{bubbles:true}))};
const wait=ms=>new Promise(r=>setTimeout(r,ms)),dlg=()=>[...win.querySelectorAll(".dlg")].pop();
const use=async(id,w="wide")=>{view.w=w;setW();await wait(40);setCase(id);await wait(10)};
(async()=>{try{
 for(const w of ["wide","mid","narrow"])for(const c of ALL){await use(c[0],w);const at=`${c[0]}/${w}`;
  if(win.scrollWidth>win.clientWidth+1)R.push("FAIL overflow "+at);
  const d=dlg();if(d){if(d.getBoundingClientRect().bottom>win.getBoundingClientRect().bottom+1)R.push("FAIL dialog tall "+at);const b=d.querySelector(".c");if(w==="wide"&&b.scrollHeight>b.clientHeight+1)R.push("FAIL dialog scrolls "+at)}
  for(const x of win.querySelectorAll(".dlg .fl>span,.dlg .rad .ck"))if(x.getBoundingClientRect().height>30){R.push(`FAIL label wraps "${x.textContent}" ${at}`);break}
  for(const s of win.querySelectorAll(".scroll"))if(s.scrollWidth>s.clientWidth+1)R.push("FAIL list scrolls sideways "+at);
  for(const x of win.querySelectorAll(".dt.fx td.m,.dt.fx th.m,.dt.fx td.nw,.og span,.ogh span"))if(x.scrollWidth>x.clientWidth+1){R.push(`FAIL cut "${x.textContent}" ${at}`);break}
  if(/undefined|NaN/.test(win.textContent))R.push("FAIL undefined/NaN "+at)}
 let mores=0;for(const w of ["wide","mid","narrow"])for(const c of ALL){await use(c[0],w);
  for(const k of ["db","t"]){if(S.dlgs.length||S.sheet)break;const b=q(`[data-act=more][data-key=${k}]`);if(!b)continue;const n=b.dataset.sec?b.dataset.sec.split(",").length:0;click(b);mores++;
   if(win.querySelectorAll(".menu button").length!==n||![...win.querySelectorAll(".cmd.open span")].some(x=>x.offsetWidth))R.push(`FAIL more ${k} ${c[0]}/${w}`);click(`[data-act=more][data-key=${k}]`);if(q(".menu")||q(".cmd.open"))R.push(`FAIL more stays ${k} ${c[0]}/${w}`)}}
 T("more opens everywhere "+mores,mores>50);
 for(const ux of ["wide","narrow"]){
  await use("new-bw",ux);let n=db().rec.bw.length;
  T(ux+" blank disabled",q("#dok").disabled&&q("[data-info]").textContent.includes("必填"));T(ux+" blank starts empty",q("#f-weight").value==="");type("#f-fat","23");T(ux+" fat alone is not enough",q("#dok").disabled);type("#f-fat","");
  T(ux+" last shown",!!q(".last"));
  type("#f-weight","68.345");T(ux+" 3 decimals",q("[data-err=weight]").textContent.includes("兩位")&&q("#dok").disabled);
  type("#f-weight","68.3");T(ux+" valid",!q("#dok").disabled&&!q("[data-err=weight]").textContent);
  type("#f-time","25:00");T(ux+" bad time",q("#dok").disabled);type("#f-time","2035");T(ux+" time without colon",!q("#dok").disabled);
  type("#f-date","2026-01-05");click("#dok");const r=db().rec.bw.find(x=>x.weight===68.3&&String(x.date).startsWith("20260105"));
  T(ux+" saved and closed",!S.dlgs.length&&db().rec.bw.length===n+1&&r?.date===20260105203500&&r.fat===0&&S.sel===r.id);
  await use("new-bp",ux);T(ux+" swapped warns, allowed",q("[data-info]").textContent.includes("填反")&&!q("#dok").disabled);type("#f-sys","130");T(ux+" warning gone",!q("[data-info]").textContent);type("#f-pulse","70.5");T(ux+" integer only",q("[data-err=pulse]").textContent.includes("整數"));
  await use("new-bg",ux);type("#f-glu","5.6");click("input[name=meal][value='2']");click("#dok");T(ux+" meal saved",db().rec.bg.at(-1).meal===2&&db().rec.bg.at(-1).glu===5.6);
  await use("new-as",ux);T(ux+" copy has now",q("#f-date").value===n2i(TODAY)&&+q("#f-sys").value>0);
  await use("new-mod",ux);const id=S.sel;type("#f-weight","70.1");click("#dok");T(ux+" modified",db().rec.bw.find(x=>x.id===id).weight===70.1&&!S.dlgs.length);
  await use("new-del",ux);n=db().rec.bw.length;T(ux+" delete read only",[...dlg().querySelectorAll("input")].every(x=>x.readOnly||x.disabled));click("#dok");T(ux+" deleted",db().rec.bw.length===n-1);
  await use("new-fail",ux);n=db().rec.bp.length;click("#dok");T(ux+" failure keeps form",db().rec.bp.length===n&&q("#f-sys").value==="122"&&dlg().textContent.includes("無法寫入"));
  await use("st-ranged",ux);const last=db().rec.bp.filter(x=>day(x)===TODAY).length;T(ux+" last day within range "+last,last>0&&recs().filter(x=>day(x)===TODAY).length===last);T(ux+" range shown",!!q(".filter"));click("[data-act=tab][data-v=bg]");T(ux+" range for all kinds",recs().every(x=>day(x)>=db().range.from)&&!!q(".filter"));
  await use("io-import",ux);n=total(db());const k=total(S.dbs[1]);click("#dok");await wait(1100);T(ux+" import adds "+k,total(db())===n+k);click("#dok");A.imp();cur().f.file="1";render();click("#dok");await wait(1100);T(ux+" import again adds none",total(db())===n+k&&dlg().textContent.includes("略過 "+k));
  await use("st-bp",ux);T(ux+" stats rows",win.querySelectorAll(".st tbody tr").length===3);T(ux+" chart",!!q(".chart"));click("[data-act=back]");T(ux+" back to same kind",topPage().k==="db"&&S.tab==="bp");
  for(const [c,re] of [["sync-ok","完成"],["sync-newer","完成"],["sync-login","密碼錯誤"]]){await use(c,ux);await wait(3600);T(`${ux} ${c}`,dlg()?.textContent.includes(re))}
  await use("sync-conflict",ux);n=total(db());await wait(1900);T(ux+" conflict asks",dlg().textContent.includes("覆蓋本機"));click("#dok");T(ux+" conflict pulls",total(db())===n+1);
  await use("sync-vernew",ux);await wait(1900);click("[data-act=vfGo]");click(".dlg .btn.p");T(ux+" newer format page",topPage().k==="update");
  await use("rec-big",ux);T(ux+" loading",!!S.dload);await wait(6000);T(ux+" loaded",!S.dload&&recs("bp").length===1500);
  await use("db-ro",ux);T(ux+" read only",q(".detail [data-act=create]").disabled&&!q(".detail [data-act=stats]"));
 }
 const cols=()=>[...win.querySelectorAll(".dt.fx th")].map(x=>x.textContent);
 for(const [w,k,t] of [["wide","bw",1],["wide","bp",1],["wide","bg",1],["mid","bw",0],["mid","bp",1],["mid","bg",1],["narrow","bw",0],["narrow","bp",0],["narrow","bg",0]]){await use("db-open",w);click(`[data-act=tab][data-v=${k}]`);T(`${w} ${k} ${t?"table":"narrow"}`,!!q("table.dt.fx")===!!t&&!!q(".ogh")===!t)}
 await use("db-open");T("all columns "+cols().length,cols().length===12);T("no averages",!win.textContent.includes("平均"));
 await use("db-open","narrow");{const h=[...q(".ogh").children],c=[...q(".nr .og").children];T("values below their names",h.length===10&&c.length===10&&c.every((x,i)=>Math.abs(x.getBoundingClientRect().left-h[i].getBoundingClientRect().left)<1));T("rows have no names",!q(".nr").textContent.includes("體"))}
 await use("rec-key");for(const [k,v] of [["ArrowLeft","bw"],["ArrowRight","bp"],["ArrowRight","bg"],["ArrowRight","bg"],["ArrowLeft","bp"]]){document.body.dispatchEvent(new KeyboardEvent("keydown",{key:k,ctrlKey:true,bubbles:true}));T(`Ctrl+${k} ${v}`,S.tab===v)}
 await use("new-bp");T("warning has the error colour",getComputedStyle(q("[data-info]")).color==="rgb(220, 38, 38)");type("#f-pulse","");T("pulse is optional",!q("#dok").disabled);type("#f-dia","");T("diastolic needed",q("#dok").disabled);
 await use("new-bg");T("glucose needed",q("#dok").disabled);
 const s=statRows("bw",db().rec.bw).find(x=>x.id==="weight"),w=db().rec.bw.map(x=>x.weight);T("stats right",s.min===Math.min(...w)&&s.max===Math.max(...w)&&Math.abs(s.avg-w.reduce((a,b)=>a+b)/w.length)<1e-9);
 await use("st-bw");click("tr[data-id=fat]");T("chart follows row",q(".chartbox h4").textContent==="體脂肪"&&q("tr[data-id=fat]").classList.contains("sel"));
 await use("st-bp");T("two lines",win.querySelectorAll(".chart polyline").length===2);click("tr[data-id=pulse]");T("pulse alone",win.querySelectorAll(".chart polyline").length===1);
 await use("db-open");q("tr.t").dispatchEvent(new MouseEvent("contextmenu",{bubbles:true,clientX:600,clientY:300}));T("context menu",win.querySelectorAll(".menu button").length===3);click(".menu [data-act=modify]");T("context modify",S.dlgs.length===1);
 await use("db-open");click(".gbar button,.dt tr.g button");T("months",S.months);click("[data-act=mon]");T("months back",!S.months);
 await use("rec-empty");click(".empty [data-act=create]");T("empty create right kind",cur().kind==="bp");
 await use("db-empty");click("[data-act=dbCreate]");type("#f-file","mine");click("#dok");T("new file opens",S.cur===0&&db().file==="mine.db"&&!!q(".empty"));
 await use("rec-key");document.body.dispatchEvent(new KeyboardEvent("keydown",{key:"g",ctrlKey:true,bubbles:true}));T("Ctrl+G",topPage().k==="stat");
 await use("st-range");click("[data-act=quick][data-v=d30]");const d30=(n2d(i2n(cur().f.to))-n2d(i2n(cur().f.from)))/864e5+1;T("30 days "+d30,Math.round(d30)===30);
 }catch(e){errs.push("THROW "+e.stack)}
 const p=document.createElement("pre");p.textContent="@@"+[...errs.map(x=>"ERR "+x),...R].join("\n")+"@@";document.body.replaceChildren(p)})();
</script>
