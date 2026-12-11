// node gen_table.js DIR N MAXLEN > table.tsv : measured EU delay table from the corpus traces
const fs=require('fs');const {load}=require('./fit.js');const {infer,setStem}=require('./infer.js');const {parse,eaKey}=require('./modrm.js');
const HASM=op=>(op<0x40&&(op&4)===0)||(op>=0x80&&op<=0x8f)||op===0xc4||op===0xc5||op===0xc6||op===0xc7||(op>=0xd0&&op<=0xd3)||(op>=0xd8&&op<=0xdf)||op===0xf6||op===0xf7||op===0xfe||op===0xff;
const [D,N,MAXLEN]=process.argv.slice(2);
const files=fs.readdirSync(D).filter(f=>f.endsWith('.json.gz')).map(f=>f.slice(0,-8)).sort();
const conf=JSON.parse(fs.readFileSync(__dirname+'/flushconf.json','utf8'));
for(const stem of files){setStem(stem);let cases=load(D+'/'+stem+'.json.gz').filter(t=>t.cycles.length<=+MAXLEN);
  const pick=cases.slice(0,+N);cases=null;
  const sig=new Map();let fails=0;
  for(const t of pick){const R=infer(t,200);if(R.fail!==undefined){fails++;continue;}const p=parse(t.bytes);
    const key=(HASM(p.op)?eaKey(p):'-')+'\t'+R.ev.map(e=>e.step.q?(e.step.end?'N':e.step.first?'F':'S'):e.flush?'E':e.step.b+(e.step.w?'w':'')).join(' ');
    if(!sig.has(key))sig.set(key,{n:0,r:R.out.map(()=>[0,1e9]),vals:R.out.map(()=>new Map())});const g=sig.get(key);g.n++;
    R.out.forEach(([lo,hi],j)=>{g.r[j][0]=Math.max(g.r[j][0],lo);g.r[j][1]=Math.min(g.r[j][1],hi);for(let v=lo;v<=Math.min(hi,lo+40);v++)g.vals[j].set(v,(g.vals[j].get(v)||0)+1);});}
  const c=conf[stem];console.log(['#',stem,'sampled',pick.length,'fail',fails,'flush',c?`${c.at}${c.hold?'h':''}+${c.d}/${c.n}`:'-'].join(' '));
  for(const [k,g] of [...sig].sort((a,b)=>b[1].n-a[1].n)){let exact=true;
    const d=g.r.map(([a,b],j)=>{if(a<=b)return a;exact=false;return [...g.vals[j]].sort((x,y)=>y[1]-x[1]||x[0]-y[0])[0][0];});
    console.log([stem,k,d.join(','),g.n,exact?'':'approx'].join('\t'));}
}
