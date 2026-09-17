import {invoke} from '@tauri-apps/api/core';
import {useEffect,useRef,useState} from 'react';
import {Modal} from './CoWritingReview';
import './ChapterSummary.css';
import './WritingAdvice.css';

type Suggestion={id:string;kind:string;title:string;reason:string;suggestion:string;quotes:string[];source?:{title:string;authority:string;quote:string}};
type Attempt={id:string;status:string;error:string;rawText:string;createdAt:string;recoverable:boolean;staleText:boolean;staleBasis:boolean};
type Preview={artifactId:string;title:string;content:string;basis:string;coverage:string;attempts:Attempt[];advice:null|{id:string;result:{suggestions:Suggestion[];warnings:string[]};staleText:boolean;staleBasis:boolean;provider:string;model:string}};
const labels:Record<string,string>={clarity:'理解与因果',pacing:'节奏与重复',character:'人物表达',emotion:'情绪支撑',expectation:'期待与收束',voice:'当前文风'};

export default function WritingAdvice({projectId,artifactId,versionLabel,onClose,onDiscuss}:{projectId:string;artifactId:string;versionLabel:string;onClose:()=>void;onDiscuss:(text:string)=>boolean}){
 const [data,setData]=useState<Preview|null>(null),[busy,setBusy]=useState(false),[error,setError]=useState(''),[notice,setNotice]=useState(''),[needsReload,setNeedsReload]=useState(false);
 const lock=useRef(false),epoch=useRef(0);
 useEffect(()=>{const token=++epoch.current;
  void invoke<Preview>('load_writing_advice',{projectId,artifactId}).then(p=>{if(epoch.current===token)setData(p);}).catch(e=>{if(epoch.current===token)setError(String(e));});
  return()=>{epoch.current=token+1;};
 },[projectId,artifactId]);
 async function run(action:'load'|'generate'|'recover'|'discuss',target?:string){
  if(lock.current||action!=='load'&&(!data||needsReload))return;
  const token=epoch.current;const current=()=>token===epoch.current;
  lock.current=true;setBusy(true);setError('');setNotice('');let saved=false;
  try{
   if(action==='discuss'){
    const text=await invoke<string>('discuss_writing_advice',{projectId,artifactId,adviceId:data!.advice!.id,itemId:target});
    if(!current())return;
    if(onDiscuss(text))onClose();else setNotice('输入框里还有未发送的想法，已保留。请先处理原输入，再带入这条建议。');
    return;
   }
   if(action==='generate'){
    await invoke('generate_writing_advice',{projectId,artifactId,requestId:crypto.randomUUID(),expectedContent:data!.content,expectedBasis:data!.basis});saved=true;
   }else if(action==='recover'){
    await invoke('recover_writing_advice',{projectId,artifactId,adviceId:target,requestId:crypto.randomUUID()});saved=true;
   }
   const p=await invoke<Preview>('load_writing_advice',{projectId,artifactId});
   if(current()){setData(p);setNeedsReload(false);if(saved)setNotice(action==='recover'?'已在本机恢复可用建议，没有调用模型。仍对应当时的正文和资料。':'建议已保存。正文、设定和采用状态均未改动。');}
  }catch(e){if(current()){
   setError(saved?'建议已经保存，但载入失败。请重新载入，不用再次生成。':String(e));setNeedsReload(true);
   if(!saved&&action!=='load'){
    const p=await invoke<Preview>('load_writing_advice',{projectId,artifactId}).catch(()=>null);
    if(p&&current()){setData(p);setNeedsReload(false);}
   }
  }}finally{lock.current=false;if(current())setBusy(false);}
 }
 const cached=data?.advice,result=cached?.result,stale=!!(cached?.staleText||cached?.staleBasis),last=data?.attempts[0];
 return <Modal title="看看哪里可以更好" onClose={()=>{if(!lock.current)onClose();}}><div className="chapter-summary writing-advice">
  <p className="summary-context">{data?`《${data.title}》 · ${versionLabel}`:'正在找回当前稿件……'}</p>
  <p>最多三条具体建议，不是评分或修改任务。你可以全部保留原样，也可以挑一条先聊聊。</p>
  {error&&<p className="cowrite-error" role="alert">{error}</p>}{notice&&<p role="status">{notice}</p>}
  {last?.status==='failed'&&<p className="cowrite-error" role="alert">上次未完成：{last.error||'未收到可用建议。'}{cached?'下面保留上次可用建议。':''}</p>}
  {last?.status==='running'&&!busy&&<p role="status">上次没有结束记录，可能仍在处理或曾被中断。不会自动再次调用模型，可先重新载入查看。</p>}
  {stale&&<p className="summary-stale" role="alert">{cached?.staleText?'正文已经改变，下面是旧稿的建议。':'作者要求、设定或文风已经改变，下面的建议可能过期。'}旧建议暂不能带回讨论。</p>}
  {result?<>
   {!!result.warnings.length&&<details open className="summary-partial"><summary>部分建议未能核对</summary>{result.warnings.map((w,i)=><p key={i}>{w}</p>)}</details>}
   {result.suggestions.length===0?<section className="summary-empty"><h3>这次没有提出具体建议</h3><p>不代表正文完全没有问题，也不需要为了修改而修改。可以继续写。</p></section>:result.suggestions.map(s=><article className="writing-advice-card" key={s.id}>
    <small>{labels[s.kind]||'可选建议'} · AI观点，可能误读</small><h3>{s.title}</h3>
    <div aria-label="对应的正文">{s.quotes.map((q,i)=><blockquote key={i}>{q}</blockquote>)}</div>
    <p><b>可能的阅读影响：</b>{s.reason}</p><p><b>可以考虑：</b>{s.suggestion}</p>
    {s.source&&<details><summary>查看对照要求 · {s.source.title}</summary><blockquote>{s.source.quote}</blockquote><small>这里只核对引文存在，不证明AI理解正确；未确认讨论仍不是正式设定。</small></details>}
    <button disabled={busy||needsReload||stale} onClick={()=>void run('discuss',s.id)}>带回讨论，不改正文</button>
   </article>)}
  </>:data&&<section className="summary-empty"><h3>先看原文，再提少量建议</h3><p>看看哪里可能读不懂、重复、情绪没接住，或与当前文风不合。不强加钩子、高潮，也不要求现在解释伏笔。</p></section>}
  {data&&<details><summary>检查范围与使用模型</summary><p>{data.coverage}</p>{cached&&<p>上次使用：{cached.provider} · {cached.model}。重新打开只读取已保存建议。</p>}<p>写作建议与“本章讲了什么”分别保存，不会自动写进正文、设定或前文记忆。</p></details>}
  {!!data?.attempts.length&&<details><summary>已有回复与失败记录（最近8次）</summary>{data.attempts.map(a=><article key={a.id}><p>{a.createdAt} · {a.status==='completed'?'已保存':a.status==='failed'?'未完成':'没有结束记录'}</p>{a.error&&<p>{a.error}</p>}{a.rawText&&<details><summary>查看原回复</summary><pre>{a.rawText}</pre></details>}{a.recoverable&&<><p>{a.staleText||a.staleBasis?'对应旧文字或资料，恢复后仍会标记过期。':'可以在本机重新检查已有回复；不能保证都能恢复。'}</p><button disabled={busy||needsReload} onClick={()=>void run('recover',a.id)}>恢复已有回复，不调用模型</button></>}</article>)}</details>}
  <footer>{data&&<><small>点击生成才会发送这版完整正文与相关资料，使用当前配置的写作模型并产生API用量。查看、恢复或带回输入框不调用模型。</small><button className="cowrite-primary" disabled={busy||needsReload||!data.content.trim()} onClick={()=>void run('generate')}>{busy?'正在处理…':cached?'按最新内容重新看看':'生成可选建议'}</button></>}
   <button disabled={busy} onClick={()=>void run('load')}>重新载入，不调用模型</button><button disabled={busy} onClick={onClose}>不改，回到正文</button>
  </footer>
 </div></Modal>;
}
