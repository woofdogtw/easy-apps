<script>
(async()=>{const R=[],errs=[];addEventListener("unhandledrejection",e=>{const p=document.createElement("pre");p.textContent="@@"+[...R,"FAIL crash "+(e.reason&&e.reason.stack||e.reason)].join("\n")+"@@";document.body.replaceChildren(p)});addEventListener("error",e=>errs.push(`${view.id}/${view.dev}/${view.theme}: ${e.message} @${e.lineno}`));
const wait=ms=>new Promise(r=>setTimeout(r,ms));
const ok=(c,m)=>R.push((c?"ok   ":"FAIL ")+m);
const q=s=>$(s,scr),click=s=>{const e=typeof s==="string"?q(s):s;if(!e){R.push("FAIL missing "+s);return}e.click()};
const text=()=>scr.textContent,ttl=()=>q(".top h2").textContent;
const type=(s,v)=>{const e=q(s);e.value=v;e.dispatchEvent(new Event("input",{bubbles:true}))};
const list=()=>q('[data-k^="list-"]');
const drag=(s,dx,dy=0)=>{const e=q(s),r=e.getBoundingClientRect(),x=r.left+r.width/2,y=r.top+r.height/2,o={bubbles:true,clientX:x,clientY:y};
 e.dispatchEvent(new PointerEvent("pointerdown",o));e.dispatchEvent(new PointerEvent("pointermove",{...o,clientX:x+dx,clientY:y+dy}));
 e.dispatchEvent(new PointerEvent("pointerup",{...o,clientX:x+dx,clientY:y+dy}));(e.isConnected?e:scr).dispatchEvent(new MouseEvent("click",{bubbles:true}))};
const hold=e=>{e.dispatchEvent(new PointerEvent("pointerdown",{bubbles:true}));e.dispatchEvent(new MouseEvent("contextmenu",{bubbles:true}));(e.isConnected?e:scr).dispatchEvent(new PointerEvent("pointerup",{bubbles:true}))};
const inView=e=>{const l=list(),r=e.getBoundingClientRect(),b=l.getBoundingClientRect();return r.top>=b.top-1&&r.bottom<=b.bottom+1};
const more=k=>click(`[data-act="more"][data-v="${k}"]`);
for(const dev of["phone","tablet"])for(const th of["light","dark"]){view.dev=dev;view.theme=th;
 for(const c of ALL){setCase(c[0]);await wait(30);if(!scr.textContent.trim())R.push("FAIL empty "+c[0]+"/"+dev)}}
view.dev="phone";view.theme="light";
// files
setCase("files");ok($$(".row",scr).length===6&&!!q(".row .warn"),"six books, the newer one warned");
click('[data-act="fileTap"][data-v="1"]');ok(ttl()==="日文 N4"&&S.tab==="quiz"&&!!zq().q,"opens at practice with a question");
ok(!!q('[data-act="back"]')&&!!q('[data-act="drawer"]'),"menu and back both shown");
click('[data-act="sysBack"]');ok(ttl()==="單字本列表","system back returns");
click('[data-act="fileTap"][data-v="4"]');ok(S.tab==="words"&&text().includes("還沒有單字")&&text().includes("從遠端同步"),"an empty book opens at words");
setCase("files");hold(q('[data-act="fileTap"][data-v="2"]'));ok(S.fsel?.has(2)&&ttl()==="已選取 1 個檔案","hold selects files");
click('[data-act="fileTap"][data-v="0"]');ok(S.fsel.size===2&&!S.pages[1],"tap adds while selecting");
click('[data-act="fRename"]');ok(!S.dlg&&S.snack.includes("一次只能改"),"rename needs one file");
click('[data-act="fDel"]');ok(S.dlg?.k==="fdel"&&q(".alert h3").textContent.includes("2 個"),"delete two files");click('.alert [data-act="dlgOk"]');ok(S.dbs.length===4&&!S.fsel,"deleted");
setCase("files-new");ok(!!q('.kseg [data-v="other"][aria-pressed="true"]'),"language chosen at creation");type("#d-name","eng/x");ok(q('.alert [data-act="dlgOk"]').disabled&&text().includes("檔名不可包含"),"bad file name");
type("#d-name","english");ok(text().includes("已經有同名的檔案"),"same name");type("#d-name","korean2");click('.alert [data-act="dlgOk"]');ok(ttl()==="韓文"&&S.tab==="words","new book opens");
setCase("files-newer");ok(text().includes("請更新程式")&&!q(".piv"),"newer file not read");
// practice: type
setCase("qz-kb");ok(text().includes("日文輸入法")&&$$(".kb .k.w",scr).some(e=>e.textContent==="あ"),"Japanese IME from the start");
setCase("qz-type");ok(q("#q-send").disabled&&!!q(".cmd"),"send needs an answer");ok(q("#q-word").lang==="ja","Japanese hint for the input");
click(q("#q-word"));q("#q-word").focus();await wait(10);ok(S.kb==="text"&&!q(".cmd")&&!!q(".qfoot"),"keyboard hides the command bar");
ok(q('.kb [data-v="next"]').textContent==="下一項"&&text().includes("日文輸入法"),"next field, Japanese IME");
type("#q-word","けす");click('.kb [data-v="next"]');ok(S.kbFor==="q-te_form"&&q('.kb [data-v="next"]').textContent==="送出","last field sends");
ok(q(".qfoot").getBoundingClientRect().bottom<=q(".kb").getBoundingClientRect().top+1,"buttons above the keyboard");
type("#q-te_form","けして");click('.kb [data-v="next"]');ok(zq().q.done&&zq().q.ok&&!S.kb,"sent by the keyboard, right");
ok(!!q(".ic.yes")&&q(".vd").textContent.includes("答對了")&&!!q(".rest"),"marks and other forms");ok(q(".cmd .sum").textContent.includes("這次 1 題，答對 1"),"count in the command bar");
const q1=zq().q.id;click("#q-next");ok(zq().q.id!==q1&&!zq().q.done,"next question");ok(S.kb==="text"&&document.activeElement?.id===S.kbFor,"keyboard comes up by itself");
setCase("qz-type");click('[data-act="qGive"]');ok(zq().q.done&&!zq().q.ok&&text().includes("已顯示答案")&&text().includes("けす"),"give up shows the answer");
ok(word(zq().q.id).log.slice(-2).every(r=>!r.ok),"give up is recorded as wrong");
setCase("qz-type");{const w=word(zq().q.id),n=w.log.length;click('[data-act="qSkip"]');ok(zq().q.id!==w.id&&w.log.length===n,"skip records nothing")}
// practice: other kinds
setCase("qz-hint");ok(text().includes("「開く」是自動詞")&&!!q(".bdg.hint"),"wrong transitivity explained");
setCase("qz-trans");ok($$('[data-act="qTrans"]',scr).length===3,"three choices of transitivity");type("#q-word","たべる");click('[data-act="qTrans"][data-v="transitive"]');click("#q-send");ok(zq().q.ok,"transitivity right");
setCase("qz-mate");ok(!q("#q-word")&&!!q("#q-transitive_pair"),"mate asks only the pair");type("#q-transitive_pair","しめる");click("#q-send");ok(zq().q.ok,"reading also counts");
setCase("qz-pick");{const w=word(zq().q.id);ok($$(".opt",scr).length===w.mean.length+3&&q("#q-send").disabled,"options as rows");
 zq().q.opts.forEach((o,i)=>{if(w.mean.includes(o))click(`.opt[data-v="${i}"]`)});ok($$(".opt.on",scr).length===w.mean.length,"pick by the whole row");
 click("#q-send");ok(zq().q.ok&&$$(".opt.y",scr).length===w.mean.length,"picked right")}
setCase("qz-part");ok(text().includes("部分答對")&&!!q(".ic.no")&&!!q(".ic.yes"),"partly right");
setCase("qz-syn");ok(zq().q.ok&&q(".syn").textContent.includes("abandon")&&text().includes("意思相同"),"a synonym counts");
setCase("qz-new");ok(!!q(".bdg.nw"),"new word marked");
setCase("qz-empty");ok(text().includes("還沒有可以練習的單字"),"nothing to practise");click('.empty [data-act="tab"]');ok(S.tab==="words","go to words");
// practice options
setCase("qz-opt");for(const k of kindsHere()){const e=q(`[data-qk="${k}"]`);e.checked=false;e.dispatchEvent(new Event("change",{bubbles:true}))}ok(q('.alert [data-act="dlgOk"]').disabled&&text().includes("至少要選一種"),"needs one kind");
setCase("qz-opt");{const a=zq().q;click('.alert [data-act="dlgOk"]');ok(zq().q===a,"unchanged keeps the question")}
setCase("qz-opt");{const a=zq().q,e=q('[data-qk="type"]');e.checked=false;e.dispatchEvent(new Event("change",{bubbles:true}));click('.alert [data-act="dlgOk"]');ok(zq().q!==a&&zq().q.mode!=="type","changed gives another question")}
setCase("qz-big");ok(text().includes("讀取單字中")&&!!q('.cmd .off[data-act="qSkip"]'),"loading");await wait(14200);ok(!S.dload&&!!q(".qz"),"question after loading");
// swipes and the drawer
setCase("qz-type");{const a=zq().q;drag(".qz",-120);ok(S.tab==="words","swipe to words");drag(".body",120);ok(S.tab==="quiz"&&zq().q===a,"back to the same question")}
drag(".body",120);ok(!S.drawer,"no drawer by a swipe");click('[data-act="drawer"]');ok(S.drawer,"menu opens the drawer");drag(".drawer",-120);ok(!S.drawer,"swipe left closes");
setCase("qz-kb");drag(".qz",-120);ok(S.tab==="quiz","no swipe while typing");
// words
setCase("w-list");ok(list().scrollTop===0&&$$(".mon",scr)[0].textContent==="A","starts at the top, by initial");
{const r=q(".row.wr");ok(!!$(".t1 .bdg",r)&&!!$(".t2b .mn",r),"two lines")}
click(q(".row.wr"));ok(S.dlg?.k==="view"&&q('[data-act="vwGo"][data-v="-1"]').disabled&&!S.sel,"tap shows the word");
const v0=S.dlg.id;click('[data-act="vwGo"][data-v="1"]');ok(S.dlg.id===recs()[1].id,"next in list order");
click('[data-act="vwEdit"]');ok(S.dlg?.k==="word"&&S.dlg.mode==="edit","edit from the view");click('.foot [data-act="dlgNo"]');ok(S.dlg?.k==="view","cancel returns to the view");
click('.foot [data-act="dlgNo"]');ok(!S.dlg,"view closes");
setCase("w-view");click('.card [data-act="tagFind"]');ok(ttl()==="標籤 - 第 1 課"&&!!q(".ban")&&S.pages.length===3,"tag opens its words");
click('[data-act="sysBack"]');ok(ttl()==="日文 N4"&&S.tab==="words","back to the book");
setCase("qz-right");click('[data-act="qView"]');ok(!q('.card [data-act="tagFind"]')&&!!q(".card .tg"),"tags not tappable while practising");
setCase("w-hold");ok(ttl().includes("已選取")&&!!q('[data-act="copyAs"]')&&!q('[data-act="wNew"]'),"hold selects a word");drag(".body",120);ok(S.tab==="words","no swipe while selected");
click(q('.row.wr:not(.sel)'));ok(S.sel!==byWord("child").id&&!S.dlg,"tap moves the selection");click('[data-act="selEnd"]');ok(S.sel==null,"end selection");
setCase("w-del");ok(q(".alert").textContent.includes("練習紀錄也會一起刪除"),"logs deleted too");click('.alert [data-act="dlgOk"]');ok(!byWord("child")&&S.sel==null,"deleted");
// new and keep adding
setCase("w-list");click('[data-act="wNew"]');ok(S.dlg?.k==="word"&&q("#dok").disabled&&q(".finfo").textContent.includes("單字和意思必填"),"word and meaning required");
ok(q("#f-keep").checked&&q(".keep").getBoundingClientRect().bottom<=q(".foot").getBoundingClientRect().top+1,"keep adding above the buttons");
type("#f-word","zebra");type("#f-mean","斑馬");type("#f-tag","動物、");ok(S.dlg.f.tags.includes("動物")&&!S.dlg.f.tag,"、 adds a tag");
click("#dok");ok(S.dlg?.mode==="new"&&!S.dlg.f.word&&S.dlg.f.tags.includes("動物"),"keeps adding with the tags");click('.foot [data-act="dlgNo"]');
{const r=q(`.row[data-v="${byWord("zebra").id}"]`);ok(!!r&&inView(r),"the new word is shown")}
setCase("w-list");list().scrollTop=300;const st=list().scrollTop;click('[data-act="wNew"]');q("#f-keep").click();type("#f-word","apple");type("#f-mean","蘋果");click("#dok");
{const r=q(`.row[data-v="${byWord("apple").id}"]`);ok(!S.dlg&&inView(r)&&list().scrollTop<st,"no keep adding, scrolled to the new word")}
setCase("w-list");hold(q(".row.wr"));const src=word(S.sel);click('[data-act="copyAs"]');ok(S.dlg?.mode==="copy"&&q("#f-word").value===src.word&&!q("#f-keep"),"create as copies");
type("#f-word",src.word+"s");click("#dok");ok(!S.dlg&&byWord(src.word+"s").log.length===0,"copy without logs");
// form details
setCase("w-new");ok(!!q('[data-act="auto"]')&&$$(".fr input",scr).length>4,"verb forms and auto fill");click('[data-act="auto"]');ok(q("#f-v_te_form").value==="泊めて"&&q("#f-r_te_form").value==="とめて"&&text().includes("已依規則填入"),"auto fill");
q("#f-v_te_form").focus();await wait(10);ok(S.kb==="text"&&text().includes("日文輸入法"),"Japanese IME for forms");
q("#f-tag").focus();await wait(10);type("#f-tag","N4");click('.kb [data-v="next"]');ok(S.dlg.f.tags.includes("N4")&&S.kbFor==="f-tag","Enter adds a tag and stays");
click('[data-act="rmTag"][data-v="N4"]');ok(!S.dlg.f.tags.includes("N4"),"remove a tag");
click('.tgs [data-act="addTag"]');ok(S.dlg.f.tags.length===2,"a suggestion adds a tag");
{const n=S.dlg.sn.length;click('[data-act="addSen"]');ok(S.dlg.sn.length===n+1&&!!q(".fr.sn"),"add a sentence")}
click('[data-act="addForm"]');ok(!!q(".fr.x"),"add another form");
setCase("w-new");q("#f-pos").value="noun";q("#f-pos").dispatchEvent(new Event("change",{bubbles:true}));ok(!q('[data-act="auto"]')&&text().includes("這個詞性沒有固定的變化形")&&!text().includes("動詞分類"),"forms follow the part of speech");
setCase("w-dup");ok(q(".finfo.wn")?.textContent.includes("已經有「駅」")&&!q("#dok").disabled,"duplicate warns but saves");
click('[data-act="openDup"]');ok(S.dlg.mode==="edit"&&S.dlg.f.tags.includes("旅遊會話")&&S.dlg.f.tags.length===2,"edit the old one, tags added");
click("#dok");ok(S.dlg?.mode==="new","then keep adding");
// quick filter, index, sort
setCase("w-quick");ok($$(".row.wr",scr).length===5&&!!q('[data-act="clearQuick"]'),"quick filter by tag");
type("#quick","アメ");ok($$(".row.wr",scr).length===2,"katakana matches hiragana");click('[data-act="sysBack"]');ok(!topPage().q&&$$(".row.wr",scr).length===db().words.length,"back clears it");
setCase("w-ja");ok($$(".mon",scr).map(e=>e.textContent).slice(0,3).join()==="あ,か,さ","grouped by kana rows");click(".mon");ok(!!q(".months.tiles"),"index");
const gid=$$(".months button",scr)[3].dataset.v;click($$(".months button",scr)[3]);{const m=q("#g-"+CSS.escape(gid));ok(Math.abs(m.getBoundingClientRect().top-list().getBoundingClientRect().top)<2,"jump to the group")}
setCase("w-list");more("words");click('.pop [data-act="sort"]');ok($$(".pop [data-act=setSort]",scr).length===4&&q('.pop [aria-checked="true"]').textContent.includes("單字"),"sort menu");
click('.pop [data-v="rate"]');ok(S.sort.k==="rate"&&q(".row.wr .cp").textContent.includes("%")||q(".row.wr .cp").textContent==="—","by rate shows the rate");ok(q(".mon").textContent==="還沒練習","grouped by rate");
more("words");click('.pop [data-act="sort"]');click('.pop [data-v="rate"]');ok(!S.sort.asc&&q(".mon").textContent==="85% 以上","again reverses");
// find
setCase("w-find");ok(!q("#dok").disabled&&q('[data-c="tag"]').checked,"tag chosen");type("#s-word","あ");ok(q('[data-c="word"]').checked,"typing checks the box");
q('[data-c="word"]').click();click("#dok");ok(ttl()==="搜尋結果 1"&&q(".ban").textContent.includes("5 個"),"found in a new page");
click('[data-act="quizThese"]');ok(ttl()==="練習 - 搜尋結果 1"&&pool().length===5,"practise only these");type("#q-word","x");click("#q-send");
click('[data-act="sysBack"]');ok(ttl()==="搜尋結果 1"&&S.snack.includes("這次練習 1 題"),"leaving tells the count");
click('[data-act="sysBack"]');ok(ttl()==="日文 N4"&&S.tab==="words","back to the book words");
setCase("w-found");hold(q(".row.wr"));ok(!q('[data-act="copyAs"]')&&!!q('[data-act="edit"]'),"no create as in results");
// import
setCase("w-import");ok($$('[name="imp"]',scr).length===1&&q('.alert [data-act="dlgOk"]').disabled,"same language only");
q('[name="imp"]').click();click('.alert [data-act="dlgOk"]');ok(S.snack.includes("加入 5 個，略過 1 個（1 個補上標籤）"),"import result");
// stats
setCase("st-all");ok(ttl()==="練習統計"&&q("tr.sum td").textContent==="全部"&&$$("[data-act=weakTap]",scr).length<=10,"stats page");
click("[data-act=weakTap]");ok(S.dlg?.k==="view"&&S.dlg.list.length===$$("[data-act=weakTap]",scr).length,"weakest open the view");click('.foot [data-act="dlgNo"]');
click('[data-act="quizWeak"]');ok(ttl()==="練習 - 最不熟"&&!!zq().q,"practise the weakest");
setCase("st-clear");click('.alert [data-act="clearOk"]');ok(db().words.every(w=>!w.log.length)&&text().includes("沒有不熟的單字"),"logs cleared");
// sync and settings
setCase("sync-run");await wait(2300);ok(!S.dlg&&S.snack.startsWith("同步完成"),"sync done");
setCase("sync-run");click('[data-act="sysBack"]');ok(!S.dlg&&S.snack.includes("已取消"),"back cancels sync");
setCase("sync-conflict");await wait(1600);ok(S.dlg?.k==="msg"&&text().includes("兩邊都改過")&&q(".acts.v"),"conflict asks");click('[data-act="pickLocal"]');ok(S.snack.includes("用本機的"),"local chosen");
setCase("w-list");S.opt.type="none";click('[data-act="sync"]');ok(text().includes("還沒有設定同步"),"sync needs settings");click('[data-act="goOpt"]');ok(S.panel==="sync","opens the settings");
setCase("opt");ok(q('[data-act="apply"]').disabled,"apply needs a change");type("#o-host","nas2");ok(!q('[data-act="apply"]').disabled,"can apply");
setCase("look");{const e=q('[data-l="theme"][value="dark"]');e.click();ok(view.theme==="dark"&&scr.classList.contains("dark"),"theme at once")}view.theme="light";
// back order
setCase("w-new");q("#f-word").focus();await wait(10);click('[data-act="sysBack"]');ok(!S.kb&&!!S.dlg,"back hides the keyboard first");click('[data-act="sysBack"]');ok(!S.dlg,"then the form");
setCase("w-zoom");click('[data-act="sysBack"]');ok(!S.zoom&&ttl()==="日文 N4","back leaves the index");
// disabled
setCase("qz-empty");click('[data-act="qSkip"]');ok(S.snack==="沒有題目","disabled says why");
// tablet
view.dev="tablet";setCase("w-list");ok(!!q(".gh")&&!!q(".row.gr")&&$$(".col",scr).length===2,"tablet table in two panes");
ok(q(".row.gr").getBoundingClientRect().width>=TABW-14,"the table fits");
click('.gh [data-act="setSort"][data-v="class"]');ok(S.sort.k==="class"&&!!q(".gh .ic"),"sort by the header");click('.gh [data-act="setSort"][data-v="class"]');ok(!S.sort.asc,"again reverses");
ok(Math.abs(q(".mon").getBoundingClientRect().top-q(".gh").getBoundingClientRect().bottom)<1,"group title under the header");
setCase("w-list");click(".mon");const g2=$$(".months button",scr)[2].dataset.v;click($$(".months button",scr)[2]);{const m=q("#g-"+CSS.escape(g2));ok(Math.abs(m.getBoundingClientRect().top-q(".gh").getBoundingClientRect().bottom)<2,"jump below the header")}
setCase("qz-type");ok(q(".cmd .sum").textContent.includes("從 "),"tablet shows more in the bar");ok(!q('[data-act="back"]'),"no back on the book in two panes");
click('[data-act="fileTap"][data-v="0"]');ok(ttl()==="英文單字"&&q('.row.sel[data-v="0"]'),"left pane opens another book");
view.dev="phone";
R.push(...errs.map(e=>"FAIL err "+e));
const p=document.createElement("pre");p.textContent="@@"+R.join("\n")+"@@";document.body.replaceChildren(p);
})();
</script>
