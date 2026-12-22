// Compares the old way of choosing words with the new one, using a simple model of a learner.
const Q=require("./quiz.js");
function rng(s){return()=>(s=(s*16807)%2147483647)/2147483647}
const ymd=d=>{const x=new Date(Date.UTC(2026,0,1+d));return x.getUTCFullYear()*1e4+(x.getUTCMonth()+1)*100+x.getUTCDate()};
let o2;function run(kind,{words,known,perDay,days,skipDays=()=>false},seed){
 const rnd=rng(seed),LM=o2,W=Array.from({length:words},(_,i)=>({id:i,log:[],S:i<known?60:0,seen:i<known?0:null,hard:LM.h[0]+rnd()*LM.h[1],n:0,c:0}));
 const recall=(w,d)=>w.seen==null?0:Math.exp(-(d-w.seen)/w.S);
 let asked=0,easy=0,ahead=0;const firstWeek=new Set(),why={};
 for(let d=0;d<days;d++){if(skipDays(d))continue;const round={asked:[],recent:[]},today=ymd(d);
  for(let k=0;k<perDay;k++){let w;
   if(kind==="old"){const wt=x=>x.n?1+3*(x.n-x.c)/x.n:3;const l=W.filter(x=>x.id!==round.recent.at(-1));let r=rnd()*l.reduce((a,x)=>a+wt(x),0);w=l.find(x=>(r-=wt(x))<0)||l[0];round.recent.push(w.id)}
   else{const p=Q.pickWord(W,round,today,rnd);w=W[p.id];why[p.why]=(why[p.why]||0)+1}
   const R=recall(w,d),ok=rnd()<(R+(1-R)*.12);asked++;if(R>.95)easy++;   // 12%: lucky guesses
   // a right answer that was nearly forgotten helps the most; after a wrong one the answer is shown
   if(ok&&w.seen!=null)w.S*=1+LM.g*(1-R)/w.hard+.03;else w.S=Math.max(1.2/w.hard,w.S*.45);w.seen=d;
   w.n++;if(ok)w.c++;w.log.push({t:today*1e6+k,item:"word",ok});if(kind!=="old")Q.noteRound(round,w.id,ok);
   if(d<7)firstWeek.add(w.id)}}
 const end=days+14;return {"記得（隔天）":W.reduce((a,w)=>a+recall(w,days),0),"記得（停練 14 天後）":W.reduce((a,w)=>a+recall(w,end),0),"碰過的字":W.filter(w=>w.n).length,"第一週碰到的字":firstWeek.size,"太簡單的題 %":100*easy/asked,...(kind==="old"?{}:{"提前複習的題 %":100*(why.ahead||0)/asked})}}

const EXTRA={};
const SC={A:{words:500,known:0,perDay:40,days:60},B:{words:500,known:300,perDay:40,days:60},C:{words:60,known:0,perDay:30,days:14},D:{words:500,known:0,perDay:100,days:60},E:{words:500,known:0,perDay:60,days:90,skipDays:d=>d%3>0},F:{words:120,known:40,perDay:20,days:120}};
const LMs={avg:{h:[.6,.8],g:2.2},quick:{h:[.4,.4],g:3.5},slow:{h:[1,1],g:1.4}};
const V0={old:null,new:{},"learn 20":{learning:20},"no limit":{learning:1e9},"fresh 1":{share:{learn:5,review:4,fresh:1}},"fresh 4":{share:{learn:4,review:3,fresh:4}}};
const V=process.env.V?Object.fromEntries(Object.entries({...V0,...EXTRA}).filter(([k])=>process.env.V.split(",").includes(k))):V0;
const base={...Q.RULE};
for(const [ln,lm] of Object.entries(LMs).filter(([k])=>!process.env.L||process.env.L.split(",").includes(k))){o2=lm;console.log("\nlearner",ln,"  each: remembered next day / after 14 days without practice / words touched");
 for(const [vn,v] of Object.entries(V)){for(const k in Q.RULE)delete Q.RULE[k];Object.assign(Q.RULE,base,v||{});console.log(vn.padEnd(16),Object.entries(SC).map(([k,o])=>{const r=Array.from({length:6},(_,i)=>run(v?"new":"old",o,i*7919+13)),f=n=>Math.round(r.reduce((s,x)=>s+Object.values(x)[n],0)/r.length);return k+" "+[f(0),f(1),f(2)].join("/")}).join("   "))}}
