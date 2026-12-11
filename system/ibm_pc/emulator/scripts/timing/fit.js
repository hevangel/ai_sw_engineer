// usage: node fit.js FILE.json.gz  -- fits a template against cases
const fs=require('fs'),zlib=require('zlib');const {simulate,P}=require('./sim.js');
function load(f){return JSON.parse(zlib.gunzipSync(fs.readFileSync(f)));}
function real(t){return t.cycles.map(c=>[c[8],(c[8]==='T1'||c[8]==='T2')&&c[7]!=='PASV'?c[7]:'PASV',c[9]]);}
function cmp(sim,t){const r=real(t);if(sim.n!==t.cycles.length)return{ok:false,why:'n '+sim.n+' vs '+t.cycles.length};
 for(let k=0;k<r.length;k++){const s=sim.trace[k];if(!s||s[0]!==r[k][0]||s[1]!==r[k][1]||s[2]!==r[k][2])return{ok:false,why:`@${k} sim ${s} real ${r[k]}`};}return{ok:true};}
function fmt(tr){return tr.map((s,k)=>`${k}:${s[0]}${s[1]!=='PASV'?'/'+s[1]:''}${s[2]!=='-'?'['+s[2]+']':''}`).join(' ');}
function run(cases,template,params=P,show=2){let ok=0,okn=0,bad=[];for(const t of cases){const prog=template(t);const s=simulate(prog,t.initial.queue.length,params);const c=cmp(s,t);if(c.ok)ok++;else if(bad.length<show)bad.push([t,c,s]);else bad.length++;if(s.n===t.cycles.length)okn++;}
 return{ok,okn,total:cases.length,bad};}
module.exports={load,real,cmp,fmt,run};
