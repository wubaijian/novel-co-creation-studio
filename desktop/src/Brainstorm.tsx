import {invoke} from '@tauri-apps/api/core';
import {useCallback,useEffect,useRef,useState} from 'react';
import {Modal} from './CoWritingReview';
import {useDiscussionInput} from './useDiscussionInput';
import './Brainstorm.css';
type Card={id:string;kind:string;title:string;content:string;relation:string;hook:string;risk:string;status:string;revision:number;parentId:string;draftId:string;requestId:string};
type Turn={id:string;feedback:string;summary?:string;question?:string;reply:{title:string;content:string}[]};
type Request={requestId:string;projectId:string;section:string;kind:string;mode:string;feedback:string;selectedIds:string[];targetId:string;expectedRevision:number};
export default function Brainstorm({projectId,section,onClose,onBusy,onReview}:{projectId:string;section:string;onClose:()=>void;onBusy:(busy:boolean)=>void;onReview:()=>Promise<void>}){
 const scope=`brainstorm-${projectId}-${section}`;
 const [feedback,setFeedback]=useDiscussionInput(`${scope}-feedback`,'');
 const [selected,setSelected]=useDiscussionInput<string[]>(`${scope}-selected`,[]);
 const [focus,setFocus]=useDiscussionInput<{id:string;mode:string}|null>(`${scope}-focus`,null);
 const [request,setRequest]=useDiscussionInput<Request|null>(`${scope}-request`,null);
 const [chatReady,setChatReady]=useDiscussionInput(`${scope}-chat-ready`,false);
 const [rows,setRows]=useState<Card[]>([]),[busy,setBusy]=useState(false),[loading,setLoading]=useState(true),[error,setError]=useState(''),[notice,setNotice]=useState('');
 const [turns,setTurns]=useState<Turn[]>([]);
 const lock=useRef(false),alive=useRef(true),editor=useRef<HTMLTextAreaElement>(null);
 const args={projectId,section};const active=rows.filter(c=>['candidate','kept'].includes(c.status));const latest=active.filter(c=>c.requestId===active[0]?.requestId);const current=active.find(c=>c.id===focus?.id)||(latest.length===1?latest[0]:undefined);const kept=rows.filter(c=>c.status==='kept');
 const legacy=useRef({chatReady,feedback,request,setFeedback,setChatReady});
 const load=useCallback(async()=>{const [data,records]=await Promise.all([invoke<Card[]>('load_brainstorm',{projectId,section}),invoke<Turn[]>('load_brainstorm_conversation',{projectId,section})]);if(alive.current){setRows(data);setTurns(records);const old=legacy.current;if(!old.chatReady){const last=records.at(-1);if(!old.request&&old.feedback.trim()&&last?.feedback.trim()===old.feedback.trim())old.setFeedback('');old.setChatReady(true);old.chatReady=true;}}},[projectId,section]);
 useEffect(()=>{alive.current=true;void load().catch(e=>{if(alive.current)setError(String(e));}).finally(()=>{if(alive.current)setLoading(false);});return()=>{alive.current=false;};},[load]);
 async function run(fn:()=>Promise<void>){if(lock.current)return;lock.current=true;setBusy(true);onBusy(true);setError('');setNotice('');try{await fn();}catch(e){if(alive.current)setError(String(e));}finally{lock.current=false;if(alive.current)setBusy(false);onBusy(false);}}
 function aim(c:Card,mode:string){setFocus({id:c.id,mode});if(mode==='new')setSelected(ids=>[...new Set([...ids,c.id])]);setNotice(`已选中“${c.title}”。写一句你的想法再生成；原输入保留。`);editor.current?.focus();}
 async function generate(retry=false){
  const r=retry?request:{requestId:crypto.randomUUID(),...args,kind:'custom',mode:'auto',feedback,selectedIds:selected.filter(id=>rows.some(c=>c.id===id)),targetId:current?.id||'',expectedRevision:current?.revision||0};
  if(!r)return;
  await run(async()=>{setRequest(r);const data=await invoke<Card[]>('generate_brainstorm',{request:r});setRows(data);const records=await invoke<Turn[]>('load_brainstorm_conversation',args);setTurns(records);if(feedback===r.feedback)setFeedback('');setRequest(null);const generated=data.filter(c=>c.requestId===r.requestId);if(generated.length===1)setFocus({id:generated[0].id,mode:'revise'});else if(generated.length>1)setFocus(null);setNotice('已回复，原话已保存到讨论记录。可以继续说想怎么调整；候选尚未写入正式设定。');});
 }
 async function change(c:Card,action:string){await run(async()=>{setRows(await invoke<Card[]>('update_brainstorm_card',{...args,cardId:c.id,expectedRevision:c.revision,action}));if(action==='keep')setSelected(ids=>[...new Set([...ids,c.id])]);if(action==='reject')setSelected(ids=>ids.filter(id=>id!==c.id));});}
 async function stage(){const ids=kept.filter(c=>selected.includes(c.id)).map(c=>c.id);if(!ids.length)return;await run(async()=>{setRows(await invoke<Card[]>('stage_brainstorm_cards',{...args,cardIds:ids}));setNotice('已放进当前讨论的待确认，尚未成为正式设定。');await onReview();});}
 async function confirmCurrent(){if(!current)return;await run(async()=>{if(current.status==='candidate')setRows(await invoke<Card[]>('update_brainstorm_card',{...args,cardId:current.id,expectedRevision:current.revision,action:'keep'}));setRows(await invoke<Card[]>('stage_brainstorm_cards',{...args,cardIds:[current.id]}));await onReview();});}
 const visible=current?[current]:latest;const history=rows.filter(c=>!visible.some(v=>v.id===c.id));
 const continuing=turns.length>0||rows.length>0;
 return <Modal title="帮我构思" onClose={()=>{if(!lock.current)onClose();}}><div className="brainstorm">
 <p>不必先回答问题。AI 默认先写一份草稿，接着按你的话细化；只有你要求比较时才给多个方向。所有内容都只是草稿，不会直接改设定或大纲。</p>
 {error&&<p role="alert" className="cowrite-error">{error}<button disabled={busy} onClick={()=>void run(load)}>重新载入已保存方案</button></p>}{notice&&<p role="status">{notice}</p>}
 {turns.length>0&&<section className="brain-conversation" aria-label="构思讨论记录"><h3>讨论记录 <small>最近 {turns.length} 次 · 不代表正式确认</small></h3>{turns.map((t,i)=><details key={t.id} open={i===turns.length-1}><summary>你：{t.feedback||'（请 AI 结合当前讨论先构思）'}</summary><p className="brain-author">{t.feedback||'（未填写额外要求）'}</p><b>共创助手 · 当时的回复</b>{t.summary&&<p>{t.summary}</p>}{t.question&&<p role="status">{t.question}</p>}{t.reply.map((c,j)=><div key={j}><h4>{c.title}</h4><p>{c.content}</p></div>)}</details>)}</section>}
 <div className="brain-controls">
 <p>正在讨论：{current?.title||'当前话题（可以直接说名称、合并或全部展开）'}。直接说想怎么改即可。</p>
 <label>{continuing?'继续讨论':'你想构思什么？直接说，也可以提出修改意见'}<textarea ref={editor} disabled={busy||loading} rows={3} value={feedback} onChange={e=>setFeedback(e.target.value)} placeholder={continuing?'哪里想调整？继续说你的想法，也可以换一个话题。':'直接说你的想法，或者说“我没想好，帮我想一些”。会结合当前这本小说和正在聊的内容构思。'}/></label>
 {selected.length>0&&<small>参考下方勾选的 {selected.filter(id=>rows.some(c=>c.id===id)).length} 张候选。勾选不代表确认。</small>}
 <button className="cowrite-primary" disabled={busy||loading||!!request||(continuing&&!feedback.trim())} onClick={()=>void generate()}>{busy?'正在回复并保存…':continuing?'发送':'帮我构思'}</button>
 <small>只有生成会调用当前讨论对应的模型并产生 API 用量；会读取已确认设定、最近讨论和选中候选。再次生成不丢弃已留下的卡片。</small>
 {request&&!busy&&<div><p>有一次请求尚未确认完成。先尝试找回，已保存结果不会重复生成；若上次未收到模型回复，重试可能再次产生用量。</p><button onClick={()=>void generate(true)}>找回或重试上次构思</button><button onClick={()=>setRequest(null)}>保留原卡，结束这次请求</button></div>}
 </div>
 {loading?<p>正在读取已保存的候选…</p>:!rows.length?<p className="brain-empty">还没有构思素材。直接说想要什么，或留空让 AI 结合当前讨论先写一份草稿。</p>:null}
 <div className={`brain-grid ${visible.length===1?'brain-single':''}`}>{visible.map(c=><article className="brain-card" key={c.id}><div><small>{c.status==='kept'?'已留下，未确认':'候选，未确认'}</small><h3>{c.title}<small>（候选）</small></h3></div><p>{c.content}</p><details><summary>与已有内容的联系</summary><p>{c.relation}</p><b>可选发展或用途</b><p>{c.hook}</p></details><p className="brain-risk">待核对：{c.risk}</p><label><input type="checkbox" disabled={busy} checked={selected.includes(c.id)} onChange={e=>setSelected(ids=>e.target.checked?[...new Set([...ids,c.id])]:ids.filter(id=>id!==c.id))}/>选作参考 / 整理对象</label><div className="brain-actions"><button disabled={busy||c.status==='kept'} onClick={()=>void change(c,'keep')}>{c.status==='kept'?'已留下':'留下这个'}</button><button disabled={busy} onClick={()=>aim(c,'revise')}>继续细化这份</button><button disabled={busy} onClick={()=>void change(c,'reject')}>不采用</button></div></article>)}</div>
 <footer>{current&&<button disabled={busy||loading} className="cowrite-primary" onClick={()=>void confirmCurrent()}>确认这份内容</button>}{kept.some(c=>selected.includes(c.id))&&<button disabled={busy} onClick={()=>void stage()}>整理选中且已留下的方案</button>}<small>点击确认后打开入档核对；不会直接改正式设定或正文。</small></footer>
 {history.length>0&&<details><summary>查看旧版本与其他记录 · {history.length}</summary>{history.map(c=><article key={c.id}><h4>{c.title} · {c.status==='staged'?'已送入待确认，最终状态请在讨论里查看':c.status==='rejected'?'不采用':['candidate','kept'].includes(c.status)?'其他草稿，未确认':'旧版本'}</h4><p>{c.content}</p><p>{c.risk}</p>{['candidate','kept'].includes(c.status)&&<button disabled={busy} onClick={()=>aim(c,'revise')}>继续讨论这份</button>}{['archived','rejected'].includes(c.status)&&<button disabled={busy} onClick={()=>void change(c,'restore')}>恢复为候选</button>}</article>)}</details>}
 </div></Modal>;
}
