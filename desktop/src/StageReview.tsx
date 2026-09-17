import {invoke} from '@tauri-apps/api/core';
import {useEffect,useRef,useState} from 'react';
import {Modal} from './CoWritingReview';
import './ChapterSummary.css';
import './StageReview.css';
type Chapter={id:string;number:number;title:string;ready:boolean};
type Scope={key:string;kind:string;title:string;status:string;startId:string;endId:string;error?:string;coveredKey?:string;coveredId?:string};
type History={id:string;key:string;title:string;status:string;decision:string;createdAt:string};
type Progress={dueCount:number;usedCount:number;chapters:Chapter[];scopes:Scope[];history:History[]};
type Evidence={chapterId:string;number:number;title:string;quote:string;text?:string};
type Finding={kind:string;title:string;reason:string;suggestion:string;evidence:Evidence[];source?:{title:string;authority:string;quote:string}};
type Result={overview:string;progress:Evidence[];findings:Finding[];mayLeave:Evidence[];warnings:string[]};
type Review={id:string;status:string;stale:boolean;result:Result;decision:string;provider:string;model:string;snapshot:{scope:{title:string};chapters:{number:number;title:string}[]}};
type Detail={key:string;title:string;snapshot:string|null;unavailable:string|null;coverage:string;review:Review|null;attempts:{id:string;status:string;error:string;recoverable:boolean;rawText:string;createdAt:string}[]};
const statuses:Record<string,string>={due:'可以回看',changed:'材料变了，可重新回看',reviewed:'已有回看',covered:'已随卷末回看 · 查看整卷结果',deferred:'暂时不看',unavailable:'暂缺已采用稿'};
const kinds:Record<string,string>={conflict:'可能与事实冲突 · 待核对',plan_change:'与原计划不同 · 不一定要改',new_direction:'可能值得保留的新方向',uncertain:'暂不能判断',reading:'整体阅读建议 · 可保留原样'};
function Quotes({rows}:{rows:Evidence[]}){return <>{rows.map((e,i)=><blockquote key={i}><small>第{e.number}章 · {e.title}</small><br/>{e.quote}</blockquote>)}</>;}

export default function StageReviewEntry({projectId,revisionKey,disabled,onDiscuss}:{projectId:string;revisionKey:unknown;disabled:boolean;onDiscuss:(text:string)=>boolean}){
 const [progress,setProgress]=useState<Progress|null>(null),[error,setError]=useState(''),[open,setOpen]=useState(false);
 useEffect(()=>{if(!revisionKey)return;let active=true;void invoke<Progress>('load_stage_progress',{projectId}).then(p=>{if(active){setProgress(p);setError('');}}).catch(e=>{if(active)setError(String(e));});return()=>{active=false;};},[projectId,revisionKey]);
 return <><span className="stage-review-entry"><button disabled={disabled} onClick={()=>setOpen(true)}>阶段回看{progress?.dueCount?` · ${progress.dueCount}组可看`:''}</button>{!!progress?.dueCount&&<small>故事可以接着写，回看不强制修改。</small>}{error&&<small>进度暂未载入，可打开后重试。</small>}</span>
 {open&&<StageReview key={projectId} projectId={projectId} initial={progress} onProgress={setProgress} onClose={()=>setOpen(false)} onDiscuss={onDiscuss}/>}</>;
}

function StageReview({projectId,initial,onProgress,onClose,onDiscuss}:{projectId:string;initial:Progress|null;onProgress:(p:Progress)=>void;onClose:()=>void;onDiscuss:(text:string)=>boolean}){
 const [progress,setProgress]=useState(initial),[data,setData]=useState<Detail|null>(null),[busy,setBusy]=useState(false),[error,setError]=useState(''),[notice,setNotice]=useState(''),[needsReload,setNeedsReload]=useState(false);
 const [volumeOpen,setVolumeOpen]=useState(false),[start,setStart]=useState(''),[end,setEnd]=useState(''),[name,setName]=useState(''),[withdraw,setWithdraw]=useState(false);
 const storageKey=`stage-decisions-${projectId}`;
 const [edits,setEdits]=useState<Record<string,string>>(()=>{try{const r=JSON.parse(localStorage.getItem(storageKey)||'{}');return r&&typeof r==='object'&&!Array.isArray(r)?r:{};}catch{return {};}});
 const lock=useRef(false),alive=useRef(true);
 useEffect(()=>{let active=true;alive.current=true;void invoke<Progress>('load_stage_progress',{projectId}).then(p=>{if(active){setProgress(p);onProgress(p);}}).catch(e=>{if(active)setError(String(e));});return()=>{active=false;alive.current=false;};},[projectId,onProgress]);
 async function refresh(){const p=await invoke<Progress>('load_stage_progress',{projectId});if(alive.current){setProgress(p);onProgress(p);}return p;}
 async function choose(key:string,id=''){
  if(lock.current)return;lock.current=true;setBusy(true);setError('');setNotice('');setWithdraw(false);
  try{const d=await invoke<Detail>('load_stage_review',{projectId,scopeKey:key,reviewId:id});if(alive.current){setData(d);setNeedsReload(false);}}
  catch(e){if(alive.current)setError(String(e));}finally{lock.current=false;if(alive.current)setBusy(false);}
 }
 function changeDecision(id:string,text:string){const next={...edits,[id]:text};setEdits(next);try{localStorage.setItem(storageKey,JSON.stringify(next));}catch{setNotice('本机暂存空间不足，当前输入仍在，请复制保留后再关闭。');}}
 async function run(action:'generate'|'recover'|'defer'|'resume'|'withdraw'|'decision'|'discuss'|'mark'|'reload',id=''){
  if(lock.current||needsReload&&action!=='reload')return;
  lock.current=true;setBusy(true);setError('');setNotice('');let saved=false;let key=data?.key||'';let selectedReview='';
  try{
   const common={projectId,scopeKey:key,expectedSnapshot:data?.snapshot};
   if(action==='discuss'){
    const text=await invoke<string>('discuss_stage_review',{projectId,reviewId:data!.review!.id});if(!alive.current)return;
    if(onDiscuss(text))onClose();else setNotice('输入框中还有未发送的想法，已保留。请先处理原输入，再带回阶段讨论。');return;
   }
   if(action==='generate'){await invoke('generate_stage_review',{...common,requestId:crypto.randomUUID()});saved=true;}
   if(action==='recover'){await invoke('recover_stage_review',{projectId,reviewId:id,requestId:crypto.randomUUID()});saved=true;}
   if(action==='defer'||action==='resume'){await invoke('defer_stage_review',{...common,later:action==='defer'});saved=true;}
   if(action==='withdraw'){await invoke('withdraw_stage_volume',{projectId,scopeKey:key});saved=true;key='';if(alive.current){setData(null);setWithdraw(false);}}
   if(action==='decision'){selectedReview=data!.review!.id;await invoke('save_stage_decision',{projectId,reviewId:selectedReview,decision:edits[selectedReview]??data!.review!.decision,expectedDecision:data!.review!.decision});saved=true;}
   if(action==='mark'){
    const first=progress?.chapters.find(c=>c.id===start),last=progress?.chapters.find(c=>c.id===end);
    const p=await invoke<Progress>('mark_stage_volume',{projectId,requestId:crypto.randomUUID(),startId:start,endId:end,title:name.trim()||`第${first?.number}—${last?.number}章 · 卷末`});saved=true;
    key=p.scopes.find(s=>s.kind==='volume'&&s.startId===start&&s.endId===end)?.key||'';if(alive.current)setVolumeOpen(false);
   }
   await refresh();if(key){const d=await invoke<Detail>('load_stage_review',{projectId,scopeKey:key,reviewId:selectedReview});if(alive.current){setData(d);if(action==='decision'&&d.review)changeDecision(d.review.id,d.review.decision);}}
   if(alive.current){setNeedsReload(false);setNotice(action==='decision'?'处理意见已记录，不表示正文或大纲已经改好。可以继续写，也可以先聊怎么梳理。':action==='mark'?'卷末范围已记录，还没有调用模型。':action==='withdraw'?'卷末标记已撤回，原检查仍在历史记录中。':action==='defer'?'这组暂不提醒；可以继续写，材料有变化时会再提醒。':action==='recover'?'已在本机恢复原回复；仍对应当时材料，不调用模型。':saved?'已保存。正文、设定、大纲和采用状态均未改动。':'已重新载入，没有调用模型。');}
  }catch(e){if(alive.current){setError(saved?'操作已保存，但载入失败。请重新载入，不必重复提交或重新调用模型。':String(e));setNeedsReload(true);
   if(!saved){try{await refresh();if(key){const d=await invoke<Detail>('load_stage_review',{projectId,scopeKey:key,reviewId:''});if(alive.current){setData(d);setNeedsReload(false);}}}catch{/* Keep visible result and require reload. */}}
  }}finally{lock.current=false;if(alive.current)setBusy(false);}
 }
 const r=data?.review?.status==='completed'?data.review:null,result=r?.result,stale=!!r?.stale,scope=progress?.scopes.find(s=>s.key===data?.key),decision=r?(edits[r.id]??r.decision):'';
 const blocked=busy||needsReload;let material:{chapters:{number:number;title:string}[]}|null=null;try{material=data?.snapshot?JSON.parse(data.snapshot):null;}catch{/* Saved result is still readable. */}
 return <Modal title="阶段回看" onClose={()=>{if(!lock.current)onClose();}}><div className="chapter-summary stage-review">
  <p>每五章回头看看故事走向；一卷写完，也可以选实际章节回看。不是考试，不要求修改，更不要求提前想好结尾。</p>
  {error&&<p className="cowrite-error" role="alert">{error}</p>}{notice&&<p role="status">{notice}</p>}
  <div className="stage-scope-list">{progress?.scopes.map(s=><button disabled={busy} aria-pressed={data?.key===s.key} key={s.key} onClick={()=>void choose(s.status==='covered'&&s.coveredKey?s.coveredKey:s.key,s.status==='covered'?s.coveredId:'')}><b>{s.title}</b><small>{statuses[s.status]||s.status}</small></button>)}</div>
  {progress&&!progress.scopes.length&&<p className="summary-empty">已采用 {progress.usedCount} 章。每满连续五章，会在正文上方提醒；同章多个版本、空章和未采用候选不计入。不必永久定稿。</p>}
  <button disabled={blocked||!progress} onClick={()=>setVolumeOpen(v=>!v)}>{volumeOpen?'收起卷末范围':'本卷写完了，选范围'}</button>
  {volumeOpen&&<section className="stage-volume"><h3>这卷实际写了哪些章？</h3><p>选已采用的工作稿，不必补分卷大纲。这里仅记录范围，不定稿、不调用模型。</p><div className="stage-volume-fields"><label>从哪章<select aria-label="卷末起始章节" disabled={busy} value={start} onChange={e=>setStart(e.target.value)}><option value="">选择起始章</option>{progress?.chapters.map(c=><option disabled={!c.ready} key={c.id} value={c.id}>第{c.number}章 · {c.title||'尚无采用稿'}</option>)}</select></label><label>到哪章<select aria-label="卷末结束章节" disabled={busy} value={end} onChange={e=>setEnd(e.target.value)}><option value="">选择结束章</option>{progress?.chapters.map(c=><option disabled={!c.ready} key={c.id} value={c.id}>第{c.number}章 · {c.title||'尚无采用稿'}</option>)}</select></label></div><label>卷名（可不填）<input aria-label="卷末标记名称" maxLength={80} disabled={busy} value={name} onChange={e=>setName(e.target.value)} placeholder="例如：第一卷·离开故乡"/></label><button disabled={blocked||!start||!end} onClick={()=>void run('mark')}>记下卷末范围，不生成</button></section>}
  {data&&<section className="stage-detail"><h3>{data.title}</h3>{data.unavailable&&<p className="summary-stale" role="alert">{data.unavailable}下方历史结果仍保留。</p>}{stale&&<p className="summary-stale" role="alert">采用稿、范围或对照资料已改变。下面是针对旧材料的回看，暂不能带入讨论或记录新决定。</p>}
   {data.attempts[0]?.status==='failed'&&<p className="cowrite-error" role="alert">上次回看未完成：{data.attempts[0].error}{r?'下面仍保留上次可用结果。':''}</p>}
   {data.attempts[0]?.status==='running'&&!busy&&<p>上次没有结束记录，可能仍在处理或曾被中断；可以先重新载入，不会自动重试。</p>}
   {result?<><section className="summary-overview"><h3>这段故事走到了哪里</h3><p>{result.overview}</p><small>AI概括，可能误读；引文核对不代表理解正确。</small></section>
    {!!result.warnings.length&&<details open className="summary-partial"><summary>部分内容未能核对，暂不能当作完整检查结论</summary>{result.warnings.map((w,i)=><p key={i}>{w}</p>)}</details>}
    <details><summary>实际推进了什么 · 对照原文</summary>{result.progress.map((e,i)=><section key={i}><p>{e.text}</p><Quotes rows={[e]}/></section>)}</details>
    {result.findings.map((f,i)=><article className="stage-finding" key={i}><small>{kinds[f.kind]||'待核对'}</small><h3>{f.title}</h3><p>{f.reason}</p><Quotes rows={f.evidence}/>{f.source&&<details><summary>原来的要求或计划 · {f.source.title}</summary><blockquote>{f.source.quote}</blockquote><small>{f.source.authority==='candidate'?'这是候选计划，不是必须执行的设定。':'请结合原话与语境判断，不以AI解释为准。'}</small></details>}<p>可以考虑：{f.suggestion}</p></article>)}
    {!result.findings.length&&<p>{result.warnings.length?'可用部分已保留，但对照不完整，不能据此判断没有偏离。':'这次没有提出需要提醒的具体事项，不代表完全没有问题。'}</p>}
    {!!result.mayLeave.length&&<details><summary>可以留到后面再想的事</summary>{result.mayLeave.map((e,i)=><section key={i}><p>{e.text}</p><Quotes rows={[e]}/></section>)}</details>}
    <section className="stage-decision"><h3>你想怎么处理？</h3><p>可以先不决定，也可以保留新方向、回原方向，或完全自定义。记录意见不会自动改书。</p><div>{['保留新方向，先讨论是否需要调整大纲。','保留原来的方向，先讨论正文哪些地方需要调整。','暂不调整，继续写，之后再回看。'].map((text,i)=><button key={text} disabled={blocked||stale} onClick={()=>changeDecision(r!.id,text)}>{['保留新方向','回原方向','先继续写'][i]}</button>)}</div><textarea aria-label="阶段回看处理意见" rows={3} maxLength={2000} disabled={busy||stale} value={decision} onChange={e=>changeDecision(r!.id,e.target.value)} placeholder="说说你的想法，不一定照AI建议来。"/>{decision!==r!.decision&&<p className="stage-unsaved">输入尚未记录，已在本机暂存；先记录后再带入讨论。<button disabled={busy} onClick={()=>changeDecision(r!.id,r!.decision)}>还原为已记录意见</button></p>}<div><button disabled={blocked||stale||!decision.trim()||decision===r!.decision} onClick={()=>void run('decision')}>记录意见，不改正文或大纲</button><button disabled={blocked||stale||decision!==r!.decision} onClick={()=>void run('discuss')}>先聊怎么梳理，不改书</button></div>{r!.decision&&<small>已保存的决定：{r!.decision}</small>}</section>
   </>:<p>先读取这组已采用稿，再看看实际走向。不会只看章节标题或把旧总结当作原文。</p>}
   <details><summary>这次读取哪些章节与资料</summary><p>{data.coverage}</p><p>{stale?'以下是旧结果当时读取的章节：':'当前范围内的已采用稿：'}</p>{(stale?r?.snapshot:material)?.chapters.map((c,i)=><p key={i}>第{c.number}章 · {c.title}</p>)}{r&&<p>上次使用：{r.provider} · {r.model}</p>}<small>仅点生成才使用配置的检查模型并产生API用量。本功能有15万字符保护上限，不代表模型的真实上下文上限；超限会停止，不偷偷截掉章节。</small></details>
   {!!data.attempts.length&&<details><summary>已有回复与失败记录（最近8次）</summary>{data.attempts.map(a=><article key={a.id}><p>{a.createdAt} · {a.status==='completed'?'已保存':a.status==='failed'?'未完成':'没有结束记录'}</p>{a.error&&<p>{a.error}</p>}{a.rawText&&<details><summary>查看原回复</summary><pre>{a.rawText}</pre></details>}{a.recoverable&&<button disabled={blocked} onClick={()=>void run('recover',a.id)}>在本机恢复这一份，不调用模型</button>}</article>)}</details>}
   <div className="stage-actions"><button className="cowrite-primary" disabled={blocked||!data.snapshot} onClick={()=>void run('generate')}>{busy?'正在处理…':r?'按最新材料重新回看':'生成这段回看'}</button><button disabled={blocked||!data.snapshot} onClick={()=>void run(scope?.status==='deferred'?'resume':'defer')}>{scope?.status==='deferred'?'恢复这组提醒':'暂时不看这组，继续写'}</button></div><small>生成会发送所列完整章节、相关设定/大纲与本组最近20条已保存处理意见，使用检查模型并产生API用量。查看、暂缓和记录决定都不调用模型。</small>
   {scope?.kind==='volume'&&<details><summary>范围选错了？</summary><p>撤回这份卷末标记后可重新选范围，历史检查不会删除。</p>{withdraw?<><button disabled={blocked} onClick={()=>void run('withdraw')}>确认撤回标记，保留旧检查</button><button disabled={busy} onClick={()=>setWithdraw(false)}>取消</button></>:<button disabled={blocked} onClick={()=>setWithdraw(true)}>撤回这份卷末标记</button>}</details>}
  </section>}
  {!!progress?.history.length&&<details><summary>找回历史回看（最近30次）</summary>{progress.history.map(h=><button className="stage-history-row" key={h.id} disabled={busy} onClick={()=>void choose(h.key,h.id)}>{h.title} · {h.status==='completed'?'已保存':'未完成'} · {new Date(h.createdAt).toLocaleString('zh-CN')}</button>)}</details>}
  <footer><button disabled={busy} onClick={()=>void run('reload')}>重新载入，不调用模型</button><button disabled={busy} onClick={onClose}>继续写，回到正文</button></footer>
 </div></Modal>;
}
