// helpers to split an instruction into prefix/opcode/modrm/disp/imm
const PFX=[0x26,0x2e,0x36,0x3e,0xf0,0xf2,0xf3];
function parse(bytes){let i=0;const pre=[];while(PFX.includes(bytes[i]))pre.push(bytes[i++]);const op=bytes[i++];const m=bytes[i++];const mod=m>>6,rm=m&7,reg=(m>>3)&7;
 const dlen=mod===1?1:mod===2?2:(mod===0&&rm===6)?2:0;return{pre,op,m,mod,rm,reg,dlen,rest:bytes.length-i-dlen};}
function eaKey(p){return p.mod===3?'reg':p.mod===0&&p.rm===6?'d16':['bx+si','bx+di','bp+si','bp+di','si','di','bp','bx'][p.rm]+(p.mod===1?'+d8':p.mod===2?'+d16':'');}
// build program: prefixes(after 2 each), opcode(after a0), modrm(after a1), disp bytes(after dd[]), then body steps, then end
function prog(t,a0,a1,disp,body){const p=parse(t.bytes);const s=[];for(const _ of p.pre)s.push({q:1,first:true,after:2});
 s.push({q:1,first:true,after:a0});s.push({q:1,after:a1});for(let k=0;k<p.dlen;k++)s.push({q:1,after:disp[k]||0});
 return s.concat(body,[{q:1,first:true,end:true}]);}
module.exports={parse,eaKey,prog,PFX};
