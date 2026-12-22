/* 練習的演算法（規格「練習規則」一章）。獨立的模組：換掉這個檔案就能換算法，其他程式不用改。
   輸入只有練習紀錄、這一輪問過的字和今天的日期，所以每台裝置算出來都一樣；資料庫只存原始紀錄，
   熟練度、到期日都是算出來的，不存。
   log：一個單字的紀錄 [{t:YYYYMMDDhhmmss, item, ok}]；同一題的各項 t 相同。
   對外：skill、nextIn、pickWord、pickItem、noteRound、newRound */
const RULE={
 fade:.85,          // 每往前一天，那天的得分少算 15%
 doubt:.5,          // 練得少時打折，答對一次是 67%，不是 100%
 known:.65,         // 熟練度到這裡就算「熟」，間隔從 1 天變 3 天
 learning:20,       // 不熟的字達到這個數目，有到期的字時就不加新字
 share:{learn:5,review:3,fresh:2},                      // 到期不熟、到期熟、新字的比例
 gap:[[.90,45],[.85,21],[.75,7],[.65,3],[0,1]]};        // 熟練度 → 間隔天數
const dayNo=n=>Math.round(Date.UTC(Math.floor(n/1e4),Math.floor(n/100)%100-1,n%100)/864e5);
const lastDay=log=>Math.floor(Math.max(...log.map(r=>r.t))/1e6);
/* 每天的得分：同一題各項平均，同一天各題再平均。由新到舊 */
function dayScores(log){const d=new Map();
 for(const r of log){const k=Math.floor(r.t/1e6);if(!d.has(k))d.set(k,new Map());const q=d.get(k);if(!q.has(r.t))q.set(r.t,[0,0]);const x=q.get(r.t);x[0]+=r.ok?1:0;x[1]++}
 return [...d].sort((a,b)=>b[0]-a[0]).map(([k,q])=>{const v=[...q.values()].map(([o,n])=>o/n);return [k,v.reduce((a,b)=>a+b,0)/v.length]})}
/* 熟練度 0–1；沒練習過是 null */
const memo=new WeakMap();
function skill(log){if(!log.length)return null;const c=memo.get(log);if(c&&c[0]===log.length)return c[1];
 let w=1,a=0,b=0;for(const [,s] of dayScores(log)){a+=w*s;b+=w;w*=RULE.fade}const v=a/(b+RULE.doubt);memo.set(log,[log.length,v]);return v}
const gapOf=m=>RULE.gap.find(([x])=>m+1e-9>=x)[1];
/* 到期程度：1 表示今天該練了 */
function due(log,today){const m=skill(log);return m==null?null:(dayNo(today)-dayNo(lastDay(log)))/gapOf(m)}
/* 再過幾天到期：0 或負數表示今天該練；沒練習過是 null */
function nextIn(log,today){const m=skill(log);return m==null?null:dayNo(lastDay(log))+gapOf(m)-dayNo(today)}
const draw=(l,w,rnd)=>{let r=rnd()*l.reduce((a,x)=>a+w(x),0);for(const x of l)if((r-=w(x))<0)return x;return l[l.length-1]};
/* 選下一個單字。pool:[{id,log}]；round 由 newRound 建立。回傳 {id, why}
   1. 這一輪還沒問過的字優先；全問過了才重來，但避開最近問過的一半
   2. 到期的字（learn 不熟、review 熟）和新字（fresh）照比例抽；不熟的字太多時，有到期的字就不加新字
   3. 沒有到期的字就加新字，連新字都沒有才提前複習（ahead：最接近到期的優先；都剛練過就挑最不熟的） */
function pickWord(pool,round,today,rnd=Math.random){
 if(!pool.length)return null;
 const asked=new Set(round.asked);let l=pool.filter(p=>!asked.has(p.id));
 if(!l.length){const near=new Set(round.asked.slice(round.asked.length-Math.floor(pool.length/2)));l=pool.filter(p=>!near.has(p.id))}
 const x=l.map(p=>({p,m:skill(p.log),d:due(p.log,today)}));
 const weak=pool.filter(p=>{const m=skill(p.log);return m!=null&&m<RULE.known}).length;
 const g={learn:x.filter(v=>v.m!=null&&v.m<RULE.known&&v.d>=1),review:x.filter(v=>v.m>=RULE.known&&v.d>=1),fresh:x.filter(v=>v.m==null)};
 if(weak>=RULE.learning&&(g.learn.length||g.review.length))g.fresh=[];
 const k=draw(Object.keys(g),n=>g[n].length?RULE.share[n]:0,rnd);
 if(g[k].length){const c=k==="fresh"?g[k][Math.floor(rnd()*g[k].length)]:draw(g[k],v=>(1-v.m)+Math.min(v.d,3),rnd);return {id:c.p.id,why:k}}
 const c=draw(x,v=>v.d**4+1e-3*(1.05-(v.m??0)),rnd);return {id:c.p.id,why:"ahead"};
}
/* 附加的一項（變化形、對應動詞、自他）：越不熟越常問，沒問過的最優先 */
const pickItem=(items,log,rnd=Math.random)=>items.length?draw(items,i=>1+2*(1-(skill(log.filter(r=>r.item===i))??0)),rnd):null;
/* 一輪練習：開啟單字本或開始練習時建立；問過（含跳過）就記下 */
const newRound=()=>({asked:[]});
function noteRound(round,id){round.asked.push(id)}
if(typeof module!=="undefined")module.exports={RULE,dayNo,dayScores,skill,gapOf,due,nextIn,pickWord,pickItem,newRound,noteRound};
