import type {MemoryChange,Turn} from './cowriteTypes';
import {memoryStatus} from './memoryStatus';

export default function MemoryTurnStatus({turn,changes,busy,onReview,onRecover,alertStatus}:{turn:Turn;changes:MemoryChange[];busy:boolean;onReview:(id:string)=>void;onRecover:()=>void;alertStatus?:string}){
 const {records,missing:oldMissing}=memoryStatus(turn,changes);
 const missing=alertStatus?alertStatus==='unresolved':oldMissing;
 if(!records.length&&!missing)return null;
 return <section className="cowrite-pending-card" aria-label="这次设定的保存状态">
  <b>设定保存状态 · 以这里为准</b>
  {records.map(c=><div key={c.id}><p>{c.title} · {c.status==='pending'?'待你确认，尚未正式入档':c.status==='confirmed'?'已确认入档':'未采用，未入档'}</p>{c.status==='pending'&&<button disabled={busy} onClick={()=>onReview(c.id)}>核对并确认这条设定</button>}</div>)}
  {missing&&<><p>这次有想法尚未进入待确认；AI 的“已记录”说明不代表正式保存。</p><button disabled={busy} onClick={onRecover}>查看原因并找回设定</button></>}
  <small>确认设定不会自动改写第一章或其他已有正文。</small>
 </section>;
}
