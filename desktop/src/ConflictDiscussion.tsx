import {invoke} from '@tauri-apps/api/core';
import {useCallback,useEffect,useRef,useState} from 'react';
import {Modal} from './CoWritingReview';
import {useDiscussionInput} from './useDiscussionInput';
import './ConflictDiscussion.css';
type Reply={understanding:string;difference:string;impacts:string;ready:boolean;needsOtherChanges:boolean;nextQuestion:string;proposal:string;changeKind:string};
type Item={id:string;title:string;content:string;conflict:string;status:string;sourceText:string};
type Turn={before?:string;id:string;input:string;reply:Reply|null;status:string};
type Data={basis:{item:Item;outline?:{content:string}|null;formal:{title:string;content:string}[];groupedOriginals:Item[]};history:Turn[];siblings:{id:string;title:string}[]};
type Request={requestId:string;projectId:string;kind:string;targetId:string;itemId:string;input:string};
export default function ConflictDiscussion({projectId,kind,targetId,itemId,onClose,onBusy,onUpdated}:{projectId:string;kind:string;targetId:string;itemId:string;onClose:()=>void;onBusy:(busy:boolean)=>void;onUpdated:()=>Promise<void>}){
 const args={projectId,kind,targetId,itemId};const key=['conflict',projectId,kind,targetId,itemId].join('-');
 const [text,setText]=useDiscussionInput(key+'-text','');const [request,setRequest]=useDiscussionInput<Request|null>(key+'-request',null);
 const [data,setData]=useState<Data|null>(null),[busy,setBusy]=useState(false),[error,setError]=useState(''),[group,setGroup]=useState<string[]>([]);
 const alive=useRef(true),lock=useRef(false);
 const load=useCallback(async()=>{const result=await invoke<Data>('load_preparation_conflict',{projectId,kind,targetId,itemId});if(alive.current)setData(result);return result;},[projectId,kind,targetId,itemId]);
 useEffect(()=>{alive.current=true;void load().catch(e=>setError(String(e)));return()=>{alive.current=false;};},[load]);
 async function run(fn:()=>Promise<void>){if(lock.current)return;lock.current=true;setBusy(true);onBusy(true);setError('');try{await fn();}catch(e){if(alive.current)setError(String(e));}finally{lock.current=false;if(alive.current)setBusy(false);onBusy(false);}}
 async function send(retry=false,help=false){const r=retry?request:{requestId:crypto.randomUUID(),...args,input:help?'请用简单的话解释这条问题，并给一个能继续修改的解决建议；不要新增其他冲突条目。':text.trim()};if(!r?.input)return;await run(async()=>{setRequest(r);await invoke('discuss_preparation_conflict',{request:r});await load();if(text.trim()===r.input)setText('');setRequest(null);});}
 const latest=data?.history.at(-1);const reply=latest?.reply;const editable=!!data&&['pending','deferred','provisional','unresolved'].includes(data.basis.item.status);
 const resolved=!!data&&['accepted','confirmed'].includes(data.basis.item.status);const rejected=data?.basis.item.status==='rejected';
 return <Modal title={data?'讨论这处：'+data.basis.item.title:'载入这条问题'} onClose={()=>{if(!lock.current)onClose();}}><div className="conflict-desk">
 <p>只处理这一条。每次回复都留在这里，不再新增整理条目；正式设定和正文暂时不动。</p>
 {error&&<div role="alert">{error}<button disabled={busy} onClick={()=>void run(async()=>{await load();})}>重新载入</button></div>}
 {!data?<p>正在读取原条目与讨论记录…</p>:<>
 <h3>{resolved?'已解决 · 内容已确认':rejected?'已结束 · 未采用':latest?.status==='applied'?'调整已放回原条目 · 等待最终确认':reply?.ready?'已有调整建议 · 待你核对':'还需讨论'}</h3>
 <div className="conflict-compare"><section><h4>已有内容</h4>{data.basis.outline?<details><summary>查看当前大纲原文</summary><p>{data.basis.outline.content||'当前大纲尚未填写'}</p></details>:<p>下方可对照已确认资料，AI 不会自动改它们。</p>}<details><summary>已确认资料（用于核对）</summary>{data.basis.formal.map((m,i)=><div key={i}><b>{m.title}</b><p>{m.content}</p></div>)}</details></section><section><h4>这次整理的内容</h4><p>{data.basis.item.content}</p><details><summary>原来的提醒与作者原话</summary><p>{data.basis.item.conflict}</p><p>{data.basis.item.sourceText}</p></details></section></div>
 <div className="conflict-log">{data.history.map((t,i)=><details key={t.id} open={i===data.history.length-1}><summary>你：{t.input}</summary>{t.reply?<><h4>我的理解</h4><p>{t.reply.understanding}</p><h4>具体差异</h4><p>{t.reply.difference}</p><h4>影响范围</h4><p>{t.reply.impacts}</p>{t.reply.nextQuestion&&<p className="conflict-question">还需要决定：{t.reply.nextQuestion}</p>}{t.reply.proposal&&<>{t.before&&<details><summary>对照调整前的原条目</summary><p>{t.before}</p></details>}<h4>当时的调整建议</h4><p>{t.reply.proposal}</p></>}</>:<p>尚未收到可用回复，原话已保留。</p>}</details>)}</div>
 {reply?.ready&&latest?.status==='completed'&&editable&&<section className="conflict-apply"><h4>改前 → 改后</h4><div className="conflict-compare"><p>{data.basis.item.content}</p><p>{reply.proposal}</p></div><button disabled={busy||!!request} onClick={()=>void run(async()=>{await invoke('apply_preparation_conflict',{...args,turnId:latest.id});await onUpdated();})}>采用这个调整，回到整理核对</button><p>只替换原条目的待确认稿；最后仍需在整理页确认，不会重复新增。</p></section>}
 {editable&&<><label>继续说你的想法<textarea rows={4} disabled={busy} value={text} onChange={e=>setText(e.target.value)} placeholder="比如：保留他对正义的坚持，只让他怀疑这次做法。也可以说哪里没看懂。"/></label><div className="conflict-actions"><button disabled={busy||!!request||!text.trim()} onClick={()=>void send()}>发送</button><button disabled={busy||!!request} onClick={()=>void send(false,true)}>解释清楚，帮我提个解决建议</button></div></>}
 {request&&!busy&&<div><p>上次回复尚未核实。重试会先找回已保存结果；没有收到过回复时可能再次产生 API 用量。</p><button onClick={()=>void send(true)}>找回或重试</button><button onClick={()=>setRequest(null)}>保留原话，结束这次请求</button></div>}
 <details><summary>归到这里的旧记录（{data.basis.groupedOriginals.length}）</summary>{data.basis.groupedOriginals.map(c=><section key={c.id}><b>{c.title}</b><p>{c.content}</p><p>{c.conflict}</p><p>{c.sourceText}</p></section>)}</details>
 {editable&&data.siblings.length>0&&<details><summary>整理重复条目 · 由你确认哪些是同一问题</summary><p>这里只列出同一会话的其他待处理内容，不代表它们一定重复。勾选确实属于这条问题的记录，归组后原文保留，后续一起讨论。</p>{data.siblings.map(c=><label key={c.id}><input type="checkbox" disabled={busy||!!request} checked={group.includes(c.id)} onChange={e=>setGroup(ids=>e.target.checked?[...ids,c.id]:ids.filter(id=>id!==c.id))}/>{c.title}</label>)}<button disabled={busy||!!request||!group.length} onClick={()=>void run(async()=>{await invoke('group_preparation_conflicts',{...args,childIds:group});setGroup([]);await load();})}>确认归为同一问题，保留原记录</button></details>}
 <small>发送才调用当前讨论的模型。讨论自动保存；“还需讨论”不会被当成已解决。</small>
 </>}</div></Modal>;
}
