const fs=require('fs');
const {parse:_parse,eaKey:_eaKey}=require('./modrm.js');
const HASM=op=>(op<0x40&&(op&4)===0)||(op>=0x80&&op<=0x8f)||op===0xc4||op===0xc5||op===0xc6||op===0xc7||(op>=0xd0&&op<=0xd3)||(op>=0xd8&&op<=0xdf)||op===0xf6||op===0xf7||op===0xfe||op===0xff;
const sigKey=(t,R)=>{const p=_parse(t.bytes);return (HASM(p.op)?_eaKey(p)+' ':'')+R.ev.map(e=>e.step.q?(e.step.end?'N':e.step.first?'F':'S'):e.flush?'E':e.step.b+(e.step.w?'w':'')).join(' ');};
// Infer the EU delay before each event from a real trace, given the BIU model in sim.js.
// usage: node infer.js DIR STEM [limit]  -> per-file table of delay ranges per event slot
const {load,real}=require('./fit.js');const {simulate,P}=require('./sim.js');
const FCONF=JSON.parse(fs.readFileSync(__dirname+'/flushconf.json','utf8'));let CUR_STEM='';
function setStem(x){CUR_STEM=x;}
let FLUSHN=1;
function structure(t){ FLUSHN=1; // events from the trace: q reads, EU bus cycles, flushes
  const ev=[];const c=t.cycles;let lastF=-1;
  for(let k=0;k<c.length;k++){const x=c[k];
    if(x[9]==='F'||x[9]==='S')ev.push({k,step:{q:1,first:x[9]==='F'}});
    if(x[9]==='E')ev.push({k,step:{fl:-1},flush:true});
    if(x[8]==='T1'&&x[7]!=='CODE'&&x[7]!=='PASV'){
      const p=ev.length?ev[ev.length-1]:null;
      if(p&&p.step.b===x[7]&&!p.step.w&&p.k+4===k&&p.addr+1===x[1]&&p.step.b!=='INTA'){p.step.w=true;}
      else ev.push({k,step:{b:x[7]},addr:x[1]});}
  }
  // a control transfer with EU bus cycles suspends prefetch before its first one
  {const cf=FCONF[CUR_STEM]||{at:'q',n:1,d:0,hold:false};let at=process.env.SUSAT||cf.at;FLUSHN=cf.n;const sd=process.env.SUSD!==undefined?+process.env.SUSD:cf.d;const hold=process.env.SUSAT?at.endsWith('h'):cf.hold;if(process.env.SUSAT&&hold)at=at.slice(0,-1);const fi=ev.findIndex(e=>e.flush);if(fi>0){
    if(at==='q'){let qi=-1;for(let j=0;j<fi;j++)if(ev[j].step.q)qi=j;if(qi>=0)ev[qi].step={...ev[qi].step,post:'sus',hold,sd};}
    else if(at[0]==='a'){const kk=+(at.slice(1)||0);let seen=-1;const bi=ev.findIndex(e=>e.step.b&&++seen===kk);if(bi>=0&&bi<fi)ev[bi].step={...ev[bi].step,post:'sus',hold,sd};}
    else if(at[0]==='b'){const kk=+(at.slice(1)||0);let seen=-1;const bi=ev.findIndex(e=>e.step.b&&++seen===kk);if(bi>=0&&bi<fi)ev[bi].step={...ev[bi].step,pre:'sus',hold,sd};}}}
  for(const e of ev)if(e.flush)e.step={fl:process.env.FLN!==undefined?+process.env.FLN:FLUSHN};
  // the next instruction's first byte: the final F (its time = trace length)
  ev.push({k:c.length,step:{q:1,first:true,end:true}});
  return ev;
}
function prefixOk(sim,r,upto){for(let k=0;k<=upto&&k<r.length;k++){const s=sim[k];if(!s||s[0]!==r[k][0]||s[1]!==r[k][1]||s[2]!==r[k][2])return false;}return true;}
function infer(t,maxX=120){
  const ev=structure(t),r=real(t),q0=t.initial.queue.length;const prog=[];const out=[];
  for(let i=0;i<ev.length;i++){const e=ev[i];const last=i===ev.length-1;
    let lo=-1,hi=-1;
    for(let x=0;x<=maxX;x++){
      let p;
      p=prog.concat(i===0||x===0?[]:[{d:x}],e.step.pre?[{sus:1,hold:e.step.hold}]:[],[e.step],e.step.post?(e.step.sd?[{d:e.step.sd}]:[]).concat([{sus:1,hold:e.step.hold}]):[]);
      const s=simulate(p,q0,P,last?r.length+2:e.k+1);
      const ok=last?(s.n===r.length&&prefixOk(s.trace,r,r.length-1)):prefixOk(s.trace,r,e.k);
      if(ok){if(lo<0)lo=x;hi=x;}else if(lo>=0)break;
      if(i===0&&!e.flush)break;
    }
    if(lo<0)return {ev,out,fail:i};
    out.push([lo,hi]);
    if(i>0&&lo>0)prog.push({d:lo});if(e.step.pre)prog.push({sus:1,hold:e.step.hold});prog.push(e.step);if(e.step.post){if(e.step.sd)prog.push({d:e.step.sd});prog.push({sus:1,hold:e.step.hold});}
  }
  return {ev,out};
}
module.exports={structure,infer,setStem};
if(require.main===module){
  const [D,stem,lim]=process.argv.slice(2);setStem(stem);const cases=load(D+'/'+stem+'.json.gz').slice(0,+(lim||500));
  const sig=new Map();let fails=0;
  for(const t of cases){const R=infer(t);if(R.fail!==undefined){fails++;if(fails<=2)console.log('FAIL',t.name,'at event',R.fail,R.ev.map(e=>e.k+':'+JSON.stringify(e.step)).join(' '));continue;}
    const key=sigKey(t,R);
    if(!sig.has(key))sig.set(key,{n:0,r:R.out.map(()=>[0,1e9]),vals:R.out.map(()=>new Map())});
    const g=sig.get(key);g.n++;R.out.forEach(([lo,hi],j)=>{g.r[j][0]=Math.max(g.r[j][0],lo);g.r[j][1]=Math.min(g.r[j][1],hi);const v=lo+'-'+hi;g.vals[j].set(v,(g.vals[j].get(v)||0)+1);});}
  console.log(stem,'cases',cases.length,'fail',fails);
  for(const [k,g] of [...sig].sort((a,b)=>b[1].n-a[1].n).slice(0,8)){
    console.log(' ',g.n,k);
    console.log('    common',g.r.map(([a,b])=>a<=b?(a===b?a:a+'..'+(b>=120?'*':b)):'X').join(' '));
    const varying=g.r.map(([a,b],j)=>a>b?j+':'+[...g.vals[j]].sort((x,y)=>y[1]-x[1]).slice(0,6).map(([v,c])=>v+'×'+c).join(','):null).filter(Boolean);
    if(varying.length)console.log('    varying',varying.join(' | '));}
}
