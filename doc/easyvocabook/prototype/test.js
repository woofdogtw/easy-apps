<script>
const R=[],errs=[];addEventListener("error",e=>/ResizeObserver/.test(e.message)||errs.push(`${view.id}/${view.w}: ${e.message} @${e.lineno}`));
const T=(n,c)=>R.push((c?"ok   ":"FAIL ")+n),q=s=>win.querySelector(s);
const click=s=>{const e=typeof s==="string"?q(s):s;if(!e){R.push(`FAIL missing ${s} in ${view.id}/${view.w}`);return}e.click()};
const type=(s,v)=>{const e=q(s);if(!e){R.push("FAIL missing "+s);return}e.value=v;e.dispatchEvent(new Event("input",{bubbles:true}))};
const key=(k,o={})=>document.body.dispatchEvent(new KeyboardEvent("keydown",{key:k,bubbles:true,...o}));
const wait=ms=>new Promise(r=>setTimeout(r,ms)),dlg=()=>[...win.querySelectorAll(".dlg")].pop();
const use=async(id,w="wide")=>{view.w=w;setW();await wait(40);setCase(id);await wait(10)};
const part=n=>/*PART*/0===n;
const W=t=>db().words.find(w=>w.word===t);
(async()=>{try{
 if(part(1)){ // the parts run at the same time, see run.sh
 for(const w of ["wide","mid","narrow"])for(const c of ALL){await use(c[0],w);const at=`${c[0]}/${w}`;
  if(win.scrollWidth>win.clientWidth+1)R.push("FAIL overflow "+at);
  const d=dlg();if(d){if(d.getBoundingClientRect().bottom>win.getBoundingClientRect().bottom+1)R.push("FAIL dialog tall "+at);const b=d.querySelector(".c");if(w!=="narrow"&&b.scrollHeight>b.clientHeight+1)R.push(`FAIL dialog scrolls ${b.scrollHeight}>${b.clientHeight} ${at}`);if(b.scrollWidth>b.clientWidth+1)R.push("FAIL dialog sideways "+at)}
  for(const x of win.querySelectorAll(".dlg .fl>span,.dlg .ck,.fr>span,.qf>label,.sec b,.sec .gh,.cmd .lead span,.f .btn,.piv>button"))if(x.getBoundingClientRect().height>38||x.matches("span,label:not(.ck),b")&&x.getBoundingClientRect().height>30){R.push(`FAIL wraps "${x.textContent}" ${at}`);break}
  for(const s of win.querySelectorAll(".scroll"))if(s.scrollWidth>s.clientWidth+1)R.push("FAIL list scrolls sideways "+at);
  for(const x of win.querySelectorAll(".dt.fx th,.dt td.m,.bdg"))if(x.scrollWidth>x.clientWidth+1){R.push(`FAIL cut "${x.textContent}" ${at}`);break}
  const cb=q(".detail .cmd")||q(".cmd");if(cb&&cb.scrollWidth>cb.clientWidth+1)R.push("FAIL commands cut "+at);
  if(/undefined|NaN|\[object/.test(win.textContent))R.push("FAIL undefined/NaN "+at);
  if(/資料庫/.test(win.textContent))R.push("FAIL wording "+at);
  if(w!=="narrow"&&c[0].startsWith("qz-")){const b=q("[data-k=quiz]");if(b&&b.scrollHeight>b.clientHeight+1)R.push(`FAIL quiz scrolls ${b.scrollHeight}>${b.clientHeight} ${at}`)}
  drawPane()}
 }if(part(2)){
 for(const ux of ["wide","narrow"]){
  await use("new-en",ux);let n=total(db());T(ux+" blank disabled",q("#dok").disabled);
  type("#f-word","borrow");T(ux+" meaning needed",q("#dok").disabled);type("#f-mean","借入\n借用\n借入");T(ux+" valid",!q("#dok").disabled);
  type("#f-pos","verb");T(ux+" forms appear, text kept",!!q("#f-v_past_tense")&&q("#f-mean").value.startsWith("借入")&&q("#f-word").value==="borrow");type("#f-v_past_tense","borrowed");
  click("[data-act=addSen]");type(".sn input","May I borrow it?");click("#dok");const w=W("borrow");
  T(ux+" saved",total(db())===n+1&&w.mean.length===2&&companion(w)==="borrowed"&&w.sent.length===1&&w.forms.length===1);T(ux+" goes on, same class",S.dlgs.length===1&&cur().f.pos==="verb"&&q("#f-word").value==="");
  click("input[name=again]");type("#f-word","x");type("#f-mean","y");click("#dok");T(ux+" closes",!S.dlgs.length);A.create();render();T(ux+" remembers off",!q("input[name=again]").checked);
  await use("new-auto",ux);click("[data-act=auto]");T(ux+" auto",q("#f-v_masu_form").value==="急ぎます"&&q("#f-v_te_form").value==="急いで"&&q("#f-r_nai_form").value==="いそがない"&&!q("#f-v_ta_form"));
  await use("new-dup",ux);T(ux+" duplicate warns",q("[data-info]").textContent.includes("已經有")&&!q("#dok").disabled);type("#f-pos","adverb");T(ux+" other class is no duplicate",!q("[data-info]").textContent);type("#f-pos","noun");type("#f-read","さめ");T(ux+" warning gone",!q("[data-info]").textContent);
  await use("new-mod",ux);const id=S.dlgs[0].id;type("#f-note","test");click("#dok");T(ux+" modified",word(id).note==="test"&&word(id).forms.length===3&&word(id).mean.length===2&&word(id).sent.length===1);
  await use("new-del",ux);n=total(db());click("#dok");T(ux+" deleted",total(db())===n-1);
  await use("new-fail",ux);n=total(db());click("#dok");T(ux+" failure keeps form",total(db())===n&&q("#f-word").value==="傘"&&dlg().textContent.includes("無法寫入"));
  await use("db-new",ux);type("#f-file","n5");type("#f-lang","ja");click("#dok");T(ux+" new book",db().file==="n5.db"&&db().lang==="ja"&&!!q(".empty"));A.create();T(ux+" word has the language",cur().f.lang==="ja");
  await use("db-import",ux);n=total(db());T(ux+" same language only",q("#f-file").options.length===2);click("#dok");await wait(1100);T(ux+" import, tags merged",total(db())===n+5&&dlg().textContent.includes("略過 1 個")&&dlg().textContent.includes("1 個加上了標籤")&&W("駅").tags.includes("旅遊會話")&&W("駅").tags.length===2);click("#dok");A.imp();cur().f.file="2";render();click("#dok");await wait(1100);T(ux+" again none",total(db())===n+5&&dlg().textContent.includes("略過 6")&&!dlg().textContent.includes("加上了標籤"));
  await use("w-find",ux);click("#dok");T(ux+" found "+pool().length,topPage().k==="find"&&pool().length>1&&pool().every(w=>w.lang==="ja"));click("[data-act=quiz]");T(ux+" quiz from result",pool().some(w=>w.id===zq().q.id)&&title().includes("搜尋結果"));click("[data-act=back]");T(ux+" back to the result",topPage().k==="find");click("[data-act=back]");T(ux+" back",topPage().k==="db"&&S.tab==="words");
  await use("w-view",ux);const a=S.dlgs[0].id;T(ux+" homophone",dlg().textContent.includes("糖果"));key("ArrowRight");T(ux+" next word",S.dlgs[0].id!==a);key("ArrowLeft");T(ux+" previous",S.dlgs[0].id===a);click("[data-act=vwEdit]");T(ux+" edit from view",S.dlgs.length===1&&cur().mode==="modify"&&cur().id===a);
  await use("w-zoom",ux);T(ux+" tiles "+win.querySelectorAll(".tiles button").length,win.querySelectorAll(".tiles button").length>4);click(".tiles button:last-child");T(ux+" jump",!S.zoom&&!!q("[data-grp]"));click("[data-grp] button");T(ux+" header zooms out",S.zoom);
  await use("sync-practice",ux);await wait(1900);T(ux+" merges practice",dlg().textContent.includes("本機 12 題"));
  for(const [c,re] of [["sync-ok","完成"],["sync-login","密碼錯誤"]]){await use(c,ux);await wait(3600);T(`${ux} ${c}`,dlg()?.textContent.includes(re))}
  await use("sync-conflict",ux);n=total(db());await wait(1900);click("#dok");T(ux+" conflict pulls",total(db())===n+1);
  await use("sync-vernew",ux);await wait(1900);click("[data-act=vfGo]");click(".dlg .btn.p");T(ux+" newer format",topPage().k==="update");
  await use("w-big",ux);T(ux+" loading",!!S.dload);await wait(4500);T(ux+" loaded",!S.dload&&recs().length===900);
  await use("st-all",ux);const k=weakest();click("[data-act=quizWeak]");T(ux+" practise the weak",k.some(w=>w.id===zq().q.id)&&pool().length===k.length);click("[data-act=back]");T(ux+" back to statistics",topPage().k==="stat");click("[data-act=back]");T(ux+" back to practice",onQuiz()&&!!q(".qz"));
  await use("st-clear",ux);click(".dlg .btn.p");T(ux+" cleared",db().words.every(w=>!w.log.length)&&!S.dlgs.length);
 }
 }if(part(3)){
 await use("w-ja");{const all=recs().length;q("#quick").focus();type("#quick","はし");T("quick filter "+recs().length,recs().length===2&&document.activeElement.id==="quick");type("#quick","ハシ");T("kana alike",recs().length===2);type("#quick","消え");T("forms match",recs().length===2);type("#quick","打開");T("meanings match",recs().length===2);type("#quick","zzz");T("nothing found",q(".detail").textContent.includes("沒有符合"));
  click(".empty [data-act=clearQuick]");T("cleared",recs().length===all&&document.activeElement.id==="quick");type("#quick","はし");q("#quick").dispatchEvent(new KeyboardEvent("keydown",{key:"Escape",bubbles:true}));T("Esc clears",recs().length===all);
  type("#quick","はし");A.tab({dataset:{v:"quiz"}});render();T("practice uses all",qpool().length===all&&!q("#quick"));A.tab({dataset:{v:"words"}});render();A.create();Object.assign(cur().f,{word:"傘",mean:"雨傘",again:false});A.dlgOk();render();T("a new word is visible",recs().some(w=>w.word==="傘")&&!topPage().q)}
 await use("w-find");click("input[name=c_word]");click("input[name=p_verb]");click("input[name='p_i-adj']");T("class ticks its condition",q("input[name=c_pos]").checked);click("#dok");T("two classes "+pool().length,pool().length>3&&new Set(pool().map(w=>w.pos)).size===2);type("#quick","高");T("filter in the result",recs().length===1);
 await use("w-twin");T("same spelling listed",dlg().textContent.includes("同一個字")&&dlg().textContent.includes("跑步"));
 {const o=Array.from({length:80},()=>ask(W("run"),"pick").opts);T("no meaning of the twin among the choices",o.every(x=>!x.includes("跑步")))}
 // the rules of the quiz
 const ask_=async(book,w,one,f)=>{await use(book==="w-ja"?"qz-type":"qz-en");quizOn(w,"type",W(w).mean[0],one);const x=W(w),k=x.log.length;Object.assign(zq().q.f,f);A.qSend();render();const add=x.log.slice(k);return {ok:zq().q.ok,n:new Set(add.map(r=>r.t)).size,c:add.length&&add.every(r=>r.ok)?1:0,r:zq().q.r,add}};
 let r=await ask_("w-ja","開ける","te_form",{word:"あける",te_form:" 開けて　"});T("readings accepted",r.ok&&r.n===1&&r.c===1&&Object.keys(r.r).length===2);
 r=await ask_("w-ja","開ける","te_form",{word:"開ける"});T("the form counts",!r.ok&&r.n===1&&r.c===0);T("each item logged "+JSON.stringify(r.add),r.add.length===2&&r.add[0].item==="word"&&r.add[0].ok&&r.add[1].item==="te_form"&&!r.add[1].ok&&zq().q.part&&q(".vd").textContent.includes("部分答對"));
 r=await ask_("w-ja","消える","trans",{word:"消える"});T("type must be chosen",!r.ok&&!r.r.trans);r=await ask_("w-ja","消える","trans",{word:"消える",trans:"intransitive"});T("type chosen",r.ok);
 // the same meaning as an intransitive and a transitive verb
 r=await ask_("w-ja","開ける","te_form",{word:"開く",te_form:"開けて"});T("the other kind is wrong",!r.ok&&!r.r.word&&r.r.te_form&&zq().q.hint==="transitive");await use("qz-hint");T("says why "+q(".vd").textContent,q(".qp").textContent.includes("他動詞")&&q(".vd").textContent.includes("部分答對，「開く」是自動詞"));
 quizOn("開ける","type","打開","te_form",{word:"あく"});grade(false);render();T("names the other verb",q(".vd").textContent.includes("「開く」是自動詞"));
 await use("qz-type");{const o=Array.from({length:300},()=>ask(W("開ける"),"type").one);T("a hinted question never asks the type",!o.includes("trans")&&o.includes("te_form"));T("no hint without need",!ask(W("消える"),"type","消失").hint&&!ask(W("食べる"),"type").hint)}
 // from one verb of a pair to the other
 for(const [w,a,kind] of [["開く","あける","他動詞"],["始める","始まる","自動詞"]]){await use("qz-mate");quizOn(w,"mate");render();T(`${w} asks for ${kind}`,q(".qt").textContent.includes("寫出對應的"+kind)&&win.querySelectorAll(".qf input").length===1);const k=W(w).log.length;type("#q-transitive_pair",a);key("Enter");const l=W(w).log.slice(k);T(w+" pair right, logged as the pair",zq().q.ok&&l.length===1&&l[0].item==="transitive_pair"&&l[0].ok)}
 T("one word can be asked again",Q.pickWord([{id:7,log:[]}],{asked:[7,7]},TODAY)?.id===7);
 await use("qz-mate");type("#q-transitive_pair","開く");key("Enter");T("the shown verb is wrong",!zq().q.ok);
 T("only verbs with a pair",!kinds(W("食べる")).includes("mate")&&!kinds(W("雨")).includes("mate")&&kinds(W("開く")).length===3);
 // kinds of question
 await use("qz-opt");const same_=zq().q;click("#dok");T("no change, same question",zq().q===same_&&!S.dlgs.length);
 click("[data-act=qOpt]");click("input[name=type]");click("input[name=pick]");T("one is enough",!q("#dok").disabled);click("input[name=mate]");T("none is not allowed",q("#dok").disabled);click("input[name=mate]");click("#dok");
 {let ok=true;for(let i=0;i<30;i++){ok=ok&&zq().q.mode==="mate";A.qNext()}T("only pairs "+qpool().length,ok&&qpool().length===8)}
 S.pages.push({k:"quiz",ids:new Set([W("雨").id])});startQuiz();render();T("no such question",q(".empty").textContent.includes("沒有這種題目"));
 await use("w-en");S.qcfg={type:false,pick:false,mate:true};A.tab({dataset:{v:"quiz"}});nextQ();render();T("English falls back to its own kinds",["type","pick"].includes(zq().q?.mode));A.qOpt();render();T("two kinds in English",win.querySelectorAll(".dlg .ck").length===2);
 r=await ask_("w-ja","食べる","transitive_pair",{word:"食べる"});T("no partner, blank is right",r.ok);r=await ask_("w-ja","食べる","transitive_pair",{word:"食べる",transitive_pair:"食べれる"});T("no partner, text is wrong",!r.ok);
 r=await ask_("w-ja","雨",undefined,{word:"アメ"});T("kana are not folded",!r.ok);r=await ask_("w-en","write","gerund",{word:" WRITE",gerund:"writing"});T("case and spaces",r.ok);
 r=await ask_("w-en","abandon","past_tense",{word:"forsake",past_tense:"forsook"});T("synonym with its own forms",r.ok);r=await ask_("w-en","abandon","past_tense",{word:"forsake",past_tense:"abandoned"});T("synonym with other forms",!r.ok);
 await use("qz-type");{const seen=new Set();for(let i=0;i<400;i++)seen.add(ask(W("消える"),"type").one);T("every item is asked "+[...seen],seen.size===5);T("missing forms are not asked",Array.from({length:60},()=>ask(W("もう"),"type")).every(x=>!x.one))}

 for(const l of `書く,かく,godan:書きます,書いて,書かない/かきます,かいて,かかない
急ぐ,いそぐ,godan:急ぎます,急いで,急がない/いそぎます,いそいで,いそがない
話す,はなす,godan:話します,話して,話さない/はなします,はなして,はなさない
待つ,まつ,godan:待ちます,待って,待たない/まちます,まって,またない
死ぬ,しぬ,godan:死にます,死んで,死なない/しにます,しんで,しなない
遊ぶ,あそぶ,godan:遊びます,遊んで,遊ばない/あそびます,あそんで,あそばない
飲む,のむ,godan:飲みます,飲んで,飲まない/のみます,のんで,のまない
帰る,かえる,godan:帰ります,帰って,帰らない/かえります,かえって,かえらない
買う,かう,godan:買います,買って,買わない/かいます,かって,かわない
行く,いく,godan:行きます,行って,行かない/いきます,いって,いかない
持って行く,もっていく,godan:持って行きます,持って行って,持って行かない/もっていきます,もっていって,もっていかない
描く,えがく,godan:描きます,描いて,描かない/えがきます,えがいて,えがかない
ある,,godan:あります,あって,ない/
問う,とう,godan:問います,問うて,問わない/といます,とうて,とわない
いらっしゃる,,godan:いらっしゃいます,いらっしゃって,いらっしゃらない/
食べる,たべる,ichidan:食べます,食べて,食べない/たべます,たべて,たべない
見る,みる,ichidan:見ます,見て,見ない/みます,みて,みない
来る,くる,irregular:来ます,来て,来ない/きます,きて,こない
勉強する,べんきょうする,irregular:勉強します,勉強して,勉強しない/べんきょうします,べんきょうして,べんきょうしない
愛する,あいする,irregular:愛します,愛して,/あいします,あいして,
終わる,おわる,ichidan:,,/,,
高い,たかい,i-adj:高くて,高くない,高かった/たかくて,たかくない,たかかった
いい,,i-adj:よくて,よくない,よかった/
良い,いい,i-adj:良くて,良くない,良かった/よくて,よくない,よかった
可愛い,かわいい,i-adj:可愛くて,可愛くない,可愛かった/かわいくて,かわいくない,かわいかった`.split("\n")){const [x,y]=l.split(":"),[w,rd,g]=x.split(","),[p,k]=y.split("/"),ad=g==="i-adj",ks=ad?["te_form","negative","past"]:["masu_form","te_form","nai_form"];
  await use("new-ja");Object.assign(cur().f,{word:w,read:rd,pos:ad?"i-adj":"verb",group:ad?"":g});A.auto();const f=cur().f,got=n=>ks.map(v=>f[n+v]||"").join();
  T(`auto ${w} ${got("v_")} ${got("r_")}`,got("v_")===p&&(!rd||got("r_")===k))}
 T("no ta form anywhere",!S.dbs.some(d=>d.words.some(w=>w.forms.some(f=>f.l==="ta_form"))));
 await use("qz-pick");T("all meanings offered",["銀行","河岸"].every(m=>zq().q.opts.includes(m))&&zq().q.opts.length===5);for(const m of ["銀行","河岸"])key(String(zq().q.opts.indexOf(m)+1));key("Enter");T("choice right",zq().q.ok&&zq().ok===1);const was=zq().q.id;key("Enter");T("Enter goes on",!zq().q.done&&zq().q.id!==was);
 key("1");if(zq().q.mode==="pick")A.qGive();else A.qGive();T("giving up is wrong",zq().n===2&&zq().ok===1);const m=zq().n;key("Enter");click("[data-act=qSkip]");T("skip is not counted",zq().n===m);
 {const id=zq().q.id;click("[data-act=tab][data-v=words]");T("to the words",!!q("table.dt.fx"));click("[data-act=tab][data-v=quiz]");T("the question stays",zq().q.id===id&&zq().n===m);A.tab({dataset:{v:"words"}});S.sel=id;A.del();render();click("#dok");A.tab({dataset:{v:"quiz"}});render();T("a deleted word is replaced",zq().q.id!==id&&!!q(".qz"))}
 for(const ux of ["wide","narrow"]){await use("w-ja",ux);const b=q(".qfl").getBoundingClientRect(),t=q("[data-k=t]").getBoundingClientRect(),v=q(".piv").getBoundingClientRect();T(`${ux} quick filter between tabs and list, width ${Math.round(b.width)}`,!q(".piv .qfl")&&b.top>=v.bottom&&b.bottom<=t.top&&b.width>250);A.tab({dataset:{v:"quiz"}});render();T(ux+" not in practice",!q("#quick"))}
 // tags
 for(const ux of ["wide","narrow"]){await use("new-ja",ux);const first=q("[data-sug] .tg").textContent.trim();click("[data-sug] .tg");T(ux+" suggested tag "+first,cur().f.tags[0]===first&&document.activeElement.id==="f-tag");
  type("#f-tag","第 1");T(ux+" suggestions follow",[...win.querySelectorAll("[data-sug] .tg")].every(b=>b.textContent.includes("第 1"))&&!!q("[data-sug] .tg"));
  type("#f-tag","新課、期中考");q("#f-tag").dispatchEvent(new KeyboardEvent("keydown",{key:"Enter",bubbles:true}));T(ux+" Enter adds, dialog stays",cur()?.k==="word"&&cur().f.tags.join()===[first,"新課","期中考"].join());
  q("#f-tag").dispatchEvent(new KeyboardEvent("keydown",{key:"Backspace",bubbles:true}));T(ux+" Backspace removes",cur().f.tags.length===2);type("#f-tag","沒按 Enter");click("#dok");
  T(ux+" tags saved, kept for the next word",W("読む").tags.join()===[first,"新課","沒按 Enter"].join()&&cur()?.f.tags.length===3&&q("#f-word").value==="");
  await use("new-dup",ux);const n=total(db()),o=W("雨"),had=o.tags.length;T(ux+" offers the existing word",!q("[data-dup]").hidden);type("#f-read","x");T(ux+" offer goes",q("[data-dup]").hidden);type("#f-read","あめ");click("[data-act=openDup]");T(ux+" opens it",cur().mode==="modify"&&cur().id===o.id&&o.tags.length===had);
  click("#dok");T(ux+" merged",total(db())===n&&W("雨").tags.includes("第 7 課")&&W("雨").tags.length===had+1&&W("雨").mean.join()==="雨,下雨天");T(ux+" goes on with the lesson",cur()?.mode==="create"&&cur().f.tags.join()==="第 7 課")}
 await use("w-tag");T("tag found alone",!q("#dok").disabled);click("#dok");T("tag result "+pool().length,pool().length>1&&pool().every(w=>w.tags.includes("第 3 課")));click("[data-act=quiz]");T("practise one lesson",word(zq().q.id).tags.includes("第 3 課"));
 await use("w-view");click(".dlg [data-act=tagFind]");T("tag in content "+title(),topPage().k==="find"&&title().includes("標籤 - 第")&&pool().every(w=>w.tags.includes(topPage().from)));
 await use("w-find");click("input[name=c_word]");click("input[name='t_第 10 課']");T("tag ticks its condition",q("input[name=c_tag]").checked);T("tags in natural order",tagList().indexOf("第 2 課")<tagList().indexOf("第 10 課"));
 await use("w-ja");type("#quick","第 3 課");T("quick filter by tag",recs().length>1&&recs().every(w=>w.tags.includes("第 3 課")));
 // other languages
 await use("w-other");T("initials "+groups(recs()).map(g=>g.n).join(""),groups(recs()).map(g=>g.n).join("")==="ㄱㅁㅃㅅㅇㅋㅎ");A.create();render();T("basic classes, no reading of forms",q("#f-pos").options.length===6&&!q("[data-act=auto]")&&dlg().textContent.includes("沒有固定的變化形"));
 for(let i=0;i<8;i++){const w=word(db().words[i].id),x=ask(w,"type");if(x.one)R.push("FAIL other language asks "+x.one)}
 T("accents",(()=>{const w={lang:"other",word:"Élan"};return initial(w)==="E"&&sound(w)==="elan"})());
 await use("db-new");type("#f-file","fr");type("#f-lang","other");click("#dok");T("other book",db().lang==="other");A.tab({dataset:{v:"quiz"}});render();T("empty practice",!!q(".empty"));
 // the rules come from quiz.js
 await use("qz-new");T("new word marked",!!q(".bdg.nw"));
 {await use("qz-type");const n=pool().length,seen=[];for(let i=0;i<n;i++){seen.push(zq().q.id);if(i%2)A.qGive();A.qNext()}T(`a word once per round ${new Set(seen).size}/${n}`,new Set(seen).size===n);
  const x=word(seen[1]);quizOn(x.word,"pick");A.qGive();const t=x.log.at(-1).t;quizOn(x.word,"pick");A.qGive();T("same second, next second",x.log.at(-1).t===t+1||x.log.at(-1).t>t)}
 {await use("qz-type");const id=zq().q.id,k=word(id).log.length;A.qSkip();T("skip logs nothing",word(id).log.length===k&&zq().round.asked.includes(id))}
 {await use("qz-pick");const w=word(zq().q.id),k=w.log.length;A.qGive();A.qGive();T("asked twice, logged once",w.log.length===k+1&&w.log.at(-1).item==="meaning"&&!w.log.at(-1).ok)}
 {await use("qz-type");A.stats();render();T("statistics in skill",q(".dt th:nth-child(4)").textContent==="該複習"&&!!q(".dt .sum"))}
 await use("db-list");click('[data-act=db][data-i="1"]');T(`opens with practice ${S.tab} ${topPage()?.k} ${!!q(".qz")} "${q(".piv [aria-selected=true]")?.textContent}"`,onQuiz()&&!!q(".qz")&&q(".piv [aria-selected=true]").textContent.trim()==="練習");
 await use("w-empty");A.tab({dataset:{v:"quiz"}});render();click(".empty [data-act=tab]");T("empty goes to the words",S.tab==="words");
 await use("w-key");key("ArrowLeft",{ctrlKey:true});T("Ctrl+left",S.tab==="quiz");key("2",{ctrlKey:true});T("Ctrl+2",S.tab==="words");
 await use("w-ja");T("groups "+groups(recs()).map(g=>g.n).join(""),/^あいか/.test(groups(recs()).map(g=>g.n).join(""))||groups(recs())[0].n==="あ");
 click("th [data-v=rate]");T("sorted by rate",S.sort.k==="rate"&&groups(recs())[0].n==="還沒練習");click("th [data-v=rate]");T("reversed "+groups(recs())[0].n,groups(recs())[0].n===BAND[Math.max(...recs().map(band))]);const rs=recs().map(w=>rate(w)??-1);T("rates descend",rs.every((x,i)=>!i||rs[i-1]>=x));
 for(const k of ["word","class","date"])for(const asc of [true,false]){S.sort={k,asc};const g=groups(recs()).map(x=>x.id);T(`groups stay together ${k} ${asc}`,new Set(g).size===g.length)}
 render();click("[data-act=more][data-key=t]");click(".menu [data-act=sort]");T("sort menu",win.querySelectorAll(".menu button").length===4);click(".menu [data-v=date]");T("by date",S.sort.k==="date"&&!S.menu);
 q("tr.t").dispatchEvent(new MouseEvent("contextmenu",{bubbles:true,clientX:600,clientY:300}));T("context menu",win.querySelectorAll(".menu button").length===4);
 q("tr.t").dispatchEvent(new MouseEvent("dblclick",{bubbles:true}));T("double click views",cur()?.k==="view");
 for(const [w,t] of [["wide",1],["mid",1],["narrow",0]]){await use("w-ja",w);T(`${w} ${t?"table":"two lines"}`,!!q("table.dt.fx")===!!t)}
 await use("w-key");key("f",{ctrlKey:true});T("Ctrl+F",cur()?.k==="find");await use("qz-type");key("g",{ctrlKey:true});T("Ctrl+G",topPage().k==="stat");await use("w-key");key("Enter");T("Enter views",cur()?.k==="view");
 }
 }catch(e){errs.push("THROW "+view.id+" "+e.stack)}
 const p=document.createElement("pre");p.textContent="@@"+[...errs.map(x=>"ERR "+x),...R].join("\n")+"@@";document.body.replaceChildren(p)})();
</script>
