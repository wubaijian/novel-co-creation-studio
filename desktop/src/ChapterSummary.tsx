import {invoke} from '@tauri-apps/api/core';
import {useEffect,useRef,useState} from 'react';
import {Modal} from './CoWritingReview';
import './ChapterSummary.css';
type Fact={text:string;quote:string};
type Finding=Fact&{kind?:string;sourceTitle:string;sourceKey:string;sourceQuote:string;sourceField?:string;sourceAuthority?:string};
type Summary={overview:string;events:Fact[];goal:Fact;change:Fact;alignment:Finding[];unclear:(Fact|string)[];mysteries?:Fact[];unclassified?:Fact[];warnings?:string[];status:string};
type Attempt={id:string;status:string;error:string;rawText:string;createdAt:string;recoverable:boolean;staleText:boolean;staleBasis:boolean};
type Preview={artifactId:string;title:string;content:string;basis:string;basisCount:number;coverage:string;attempts:Attempt[];lastAttempt?:Attempt|null;summary:null|{id:string;legacy:boolean;result:Summary;staleText:boolean;staleBasis:boolean;provider:string;model:string}};
const labels:Record<string,string>={possible_deviation:'有可能冲突的地方，需你核对',unclear:'有可能影响本章理解的地方',incomplete:'检查信息不完整，暂不能据此判断是否跑偏',no_obvious_deviation:'本次有限检查未发现明显偏离，不代表完全正确',no_basis:'暂无足够对照依据，先看正文总结'};
const findingLabels:Record<string,string>={conflict:'可能冲突 · 需你核对',consistent:'与所引依据相符 · AI判断',uncertain:'暂不能判断 · 不算跑偏结论'};
function FactLine({label,fact}:{label:string;fact:Fact}){return <section><h3>{label}</h3><p>{fact.text}</p>{fact.quote&&<details><summary>查看正文依据</summary><blockquote>{fact.quote}</blockquote></details>}</section>;}
function FactList({label,facts,hint}:{label:string;facts:(Fact|string)[];hint:string}){return facts.length>0&&<section><h3>{label}</h3><small>{hint}</small><ul>{facts.map((f,i)=><li key={i}><p>{typeof f==='string'?f:f.text}</p>{typeof f!=='string'&&f.quote&&<details><summary>查看正文依据</summary><blockquote>{f.quote}</blockquote></details>}</li>)}</ul></section>;}
export default function ChapterSummary({projectId,artifactId,versionLabel,onClose,onDiscuss,returnLabel='回到正文'}:{projectId:string;artifactId:string;versionLabel:string;onClose:()=>void;onDiscuss?:(text:string)=>boolean;returnLabel?:string}){
 const [data,setData]=useState<Preview|null>(null),[busy,setBusy]=useState(false),[error,setError]=useState(''),[notice,setNotice]=useState(''),[needsReload,setNeedsReload]=useState(false);
 const lock=useRef(false),alive=useRef(true);
 useEffect(()=>{let active=true;alive.current=true;void invoke<Preview>('load_chapter_summary',{projectId,artifactId}).then(p=>{if(active)setData(p);}).catch(e=>{if(active)setError(String(e));});return()=>{active=false;alive.current=false;};},[projectId,artifactId]);
 async function load(){if(lock.current)return;try{setError('');const p=await invoke<Preview>('load_chapter_summary',{projectId,artifactId});if(alive.current){setData(p);setNeedsReload(false);}}catch(e){if(alive.current)setError(String(e));}}
 async function run(recovery?:Attempt){if(lock.current||!data||needsReload)return;lock.current=true;setBusy(true);setError('');setNotice('');let saved=false;
  try{const requestId=crypto.randomUUID();
   if(recovery)await invoke('recover_chapter_summary',{projectId,artifactId,summaryId:recovery.id,requestId});
   else await invoke('generate_chapter_summary',{projectId,artifactId,requestId,expectedContent:data.content,expectedBasis:data.basis});
   saved=true;const p=await invoke<Preview>('load_chapter_summary',{projectId,artifactId});if(alive.current){setData(p);setNotice(recovery?'已从原回复恢复可用部分，没有调用模型。仍对应当时的正文和资料；有更新会标为过期。':'总结已保存。未通过检查的部分会单独说明；正文、设定和采用状态没有改动。');}
  }catch(e){if(alive.current){setError(saved?'结果已保存，但载入失败。请重新载入，不用再次生成。':String(e));setNeedsReload(true);if(!saved){const p=await invoke<Preview>('load_chapter_summary',{projectId,artifactId}).catch(()=>null);if(p&&alive.current){setData(p);setNeedsReload(false);}}}}
  finally{lock.current=false;if(alive.current)setBusy(false);}
 }
 async function discuss(){if(lock.current||!data?.summary||needsReload||!onDiscuss)return;lock.current=true;setBusy(true);setError('');try{
  const p=await invoke<Preview>('load_chapter_summary',{projectId,artifactId});if(!alive.current)return;setData(p);
  if(!p.summary||p.summary.id!==data.summary.id||p.summary.staleText||p.summary.staleBasis||p.summary.legacy){setNotice('正文、资料或总结已经变化，请先查看最新结果，再带回讨论。');return;}
  const r=p.summary.result;const issues=[...r.alignment.filter(a=>a.kind!=='consistent').map(a=>`${findingLabels[a.kind||'uncertain']}：${a.text}\n正文：${a.quote}\n对照：${a.sourceQuote}`),...r.unclear.map(f=>typeof f==='string'?f:f.text)];
  const text=`先讨论，不修改正文。我看了《${p.title}》这版的AI总结，需要核对它有没有误读，以及正文是否偏离我的想法。\nAI概括（不是作者确认）：${r.overview}${issues.length?'\n待核对（不是已确认问题）：'+issues.join('；'):''}\n检查范围：${p.coverage}\n请结合原文说明，我再决定怎么改。不要把这段AI总结当作作者新设定，也不要要求现在补全伏笔。`;
  if(onDiscuss(text))onClose();else setNotice('输入框里还有未发送的想法，已保留。请先处理原输入，再把总结带入讨论。');
 }catch(e){if(alive.current)setError(String(e));}finally{lock.current=false;if(alive.current)setBusy(false);}}
 const cached=data?.summary,r=cached?.result,stale=!!(cached?.staleText||cached?.staleBasis||cached?.legacy);
 const failed=data?.lastAttempt?.status==='failed'?data.lastAttempt:null;
 const recovery=data?.attempts.find(a=>a.recoverable);
 return <Modal title="本章讲了什么" onClose={()=>{if(!lock.current)onClose();}}><div className="chapter-summary"><p className="summary-context">{data?`《${data.title}》 · ${versionLabel}`:'正在找回当前稿件……'}<br/>总结眼前这版正文，不是大纲，不会自动成为正式设定。</p>
 {error&&<p role="alert" className="cowrite-error">{error}</p>}{notice&&<p role="status">{notice}</p>}
 {failed&&<p role="alert" className="cowrite-error">上次总结未完成：{failed.error||'未收到可用结果。'} 原回复已保留。{cached?'下面仍保留上次可用总结。':''}</p>}
 {data?.lastAttempt?.status==='running'&&!busy&&<p role="status">上次尝试没有结束记录，可能仍在处理或曾被中断。不会自动再次调用模型；可重新载入查看。</p>}
 {recovery&&!cached&&<section className="summary-recovery"><p>已有收到的回复，可以先在本机恢复可用内容。{recovery.staleText||recovery.staleBasis?'它对应旧正文或旧资料，恢复后会明确标记，不能代替按最新意见检查。':''}</p><button disabled={busy||needsReload} onClick={()=>void run(recovery)}>恢复已有回复，不调用模型</button></section>}
 {stale&&<p role="alert" className="summary-stale">{cached?.legacy?'这是旧版检查结果，分类不能直接沿用。':cached?.staleText?'正文已经改变，下面是旧文字的总结。':'对照的设定或作者意见已经改变，下面的判断可能过期。'}请按最新内容重新生成后再判断。</p>}
 {r?<><section className="summary-overview"><h3>一句话看懂</h3><p>{r.overview}</p><small>AI概括，仍可能误读；引用检查不等于语义判断正确。</small></section>
 {!!r.warnings?.length&&<details open className="summary-partial"><summary>可用部分已保留 · 有些内容未能可靠核对</summary><ul>{r.warnings.map((s,i)=><li key={i}>{s}</li>)}</ul></details>}
 <FactList label="这章实际发生了什么" facts={r.events} hint="只展示引用能在本稿核对的条目。"/><div className="summary-pair"><FactLine label="主角想做什么" fact={r.goal}/><FactLine label="到章末有什么变化" fact={r.change}/></div>
 <section className="summary-alignment"><h3>{cached?.legacy?'旧版对照结果 · 请重新检查':labels[r.status]||'需要作者核对'}</h3>{r.alignment.map((a,i)=><article key={i}><b>{findingLabels[cached?.legacy?'uncertain':a.kind||'uncertain']}</b><p>{a.text}</p><details><summary>对照正文与原要求</summary><blockquote>正文：{a.quote}</blockquote><p>依据：{a.sourceTitle}{a.sourceField==='evidence'?' · 引用的是原始作者说法，不等于整理后的正式规则':''}</p><blockquote>{a.sourceQuote}</blockquote></details></article>)}<small>新方向未必是错误，是否调整由你决定。本次未检查跨章连续性、文风或字数。</small></section>
 <FactList label={cached?.legacy?'旧版未分类疑问（不等于缺陷）':'可能影响本章理解'} facts={r.unclear} hint="仅供核对，不要求把整本书解释清楚。"/>
 <FactList label="尚未揭晓的悬念" facts={r.mysteries||[]} hint="可以留到后面，不算跑偏，也不需要现在补设定。"/>
 <FactList label="暂不能区分：悬念还是理解问题" facts={r.unclassified||[]} hint="不据此判定正文有错；旧回复的未分类问题也放在这里。"/>
 </>:data&&<section className="summary-empty"><h3>快速看懂这章，不用重新通读一遍</h3><p>概括关键事件、主角目标与章末变化；有可靠依据才提示可能冲突。没有把握就说明，不替你编解释。</p></section>}
 {data&&<details><summary>检查了什么 · 没检查什么</summary><p>{data.coverage}</p>{cached&&<p>{cached.provider} · {cached.model}。总结绑定生成时的文字和资料；重新打开不调用模型。</p>}</details>}
 {!!data?.attempts.length&&<details><summary>查看收到的回复与失败记录（最近8次）</summary>{data.attempts.map(a=><article key={a.id}><p>{a.createdAt} · {a.status==='completed'?'已保存':a.status==='failed'?'未完成':'未有结束记录'}</p>{a.error&&<p>{a.error}</p>}{a.rawText&&<details><summary>查看原回复</summary><pre>{a.rawText}</pre></details>}{a.recoverable&&<><p>{a.staleText||a.staleBasis?'对应旧正文或旧资料，恢复后仍按旧结果标记。':'可在本机重新检查已有内容。'}</p><button disabled={busy||needsReload} onClick={()=>void run(a)}>恢复这一份，不调用模型</button></>}</article>)}</details>}
 <footer>{data&&<><small>重新生成会发送这版正文及 {data.basisCount} 条对照资料，使用写作模型并产生API用量。查看或恢复已有回复不调用模型。</small><div><button className="cowrite-primary" disabled={busy||needsReload||!data.content.trim()} onClick={()=>void run()}>{busy?'正在处理…':r||recovery?'按最新内容重新生成':'生成本章总结'}</button>{r&&onDiscuss&&<button disabled={busy||needsReload||stale} onClick={()=>void discuss()}>带回讨论，不改正文</button>}</div></>}
 <button disabled={busy} onClick={()=>void load()}>重新载入，不调用模型</button><button disabled={busy} onClick={onClose}>{returnLabel}</button></footer></div></Modal>;
}
