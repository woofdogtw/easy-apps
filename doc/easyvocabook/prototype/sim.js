// Compares the old way of choosing words with the new one, using a simple model of a learner.
const Q=require("./quiz.js");
function rng(s){return()=>(s=(s*16807)%2147483647)/2147483647}
const ymd=d=>{const x=new Date(Date.UTC(2026,0,1+d));return x.getUTCFullYear()*1e4+(x.getUTCMonth()+1)*100+x.getUTCDate()};
function run(kind,{words,known,perDay,days,skipDays=()=>false},seed){
 const rnd=rng(seed),W=Array.from({length:words},(_,i)=>({id:i,log:[],S:i<known?60:0,seen:i<known?0:null,hard:.6+rnd()*.8,n:0,c:0}));
 const recall=(w,d)=>w.seen==null?0:Math.exp(-(d-w.seen)/w.S);
 let asked=0,easy=0,ahead=0;const firstWeek=new Set(),why={};
 for(let d=0;d<days;d++){if(skipDays(d))continue;const round={asked:[],recent:[]},today=ymd(d);
  for(let k=0;k<perDay;k++){let w;
   if(kind==="old"){const wt=x=>x.n?1+3*(x.n-x.c)/x.n:3;const l=W.filter(x=>x.id!==round.recent.at(-1));let r=rnd()*l.reduce((a,x)=>a+wt(x),0);w=l.find(x=>(r-=wt(x))<0)||l[0];round.recent.push(w.id)}
   else{const p=Q.pickWord(W,round,today,rnd);w=W[p.id];why[p.why]=(why[p.why]||0)+1}
   const R=recall(w,d),ok=rnd()<(R+(1-R)*.12);asked++;if(R>.95)easy++;   // 12%: lucky guesses
   // a right answer that was nearly forgotten helps the most; after a wrong one the answer is shown
   if(ok&&w.seen!=null)w.S*=1+2.2*(1-R)/w.hard+.03;else w.S=Math.max(1.2/w.hard,w.S*.45);w.seen=d;
   w.n++;if(ok)w.c++;w.log.push({t:today*1e6+k,item:"word",ok});if(kind!=="old")Q.noteRound(round,w.id,ok);
   if(d<7)firstWeek.add(w.id)}}
 const end=days+14;return {"記得（隔天）":W.reduce((a,w)=>a+recall(w,days),0),"記得（停練 14 天後）":W.reduce((a,w)=>a+recall(w,end),0),"碰過的字":W.filter(w=>w.n).length,"第一週碰到的字":firstWeek.size,"太簡單的題 %":100*easy/asked,...(kind==="old"?{}:{"提前複習的題 %":100*(why.ahead||0)/asked})}}
for(const [name,o] of Object.entries({"500 個全新，每天 40 題，60 天":{words:500,known:0,perDay:40,days:60},"500 個，其中 300 個已經會，每天 40 題，60 天":{words:500,known:300,perDay:40,days:60},"60 個（一課），每天 30 題，14 天":{words:60,known:0,perDay:30,days:14},"500 個全新，每天 100 題，60 天":{words:500,known:0,perDay:100,days:60},"500 個全新，每 3 天練一次 60 題，90 天":{words:500,known:0,perDay:60,days:90,skipDays:d=>d%3>0}})){
 console.log("\n"+name);for(const k of ["old","new"]){const r=Array.from({length:12},(_,i)=>run(k,o,i*7919+13)),a={};for(const f in r[0])a[f]=+(r.reduce((s,x)=>s+x[f],0)/r.length).toFixed(1);console.log(k,JSON.stringify(a))}}
const day=(...s)=>s.map((x,i)=>({t:(20260101+i)*1e6,item:"word",ok:x})).map(r=>r);
console.log("\nall right:",[1,2,3,4,5,6,7,8].map(n=>{const m=Q.skill(day(...Array(n).fill(true)));return n+":"+(m*100).toFixed(0)+"%/"+Q.gapOf(m)+"d"}).join(" "));
for(const s of ["0","01","011","0111","1110","11111110","111111100"]){const m=Q.skill(day(...[...s].map(c=>c==="1")));console.log(s,(m*100).toFixed(0)+"%",Q.gapOf(m)+"d")}
