import {invoke} from '@tauri-apps/api/core';
import {useEffect,useRef,useState} from 'react';
import {Modal} from './CoWritingReview';
import ChapterSummary from './ChapterSummary';
import {chapterLabel} from './cowriteTypes';
import type {LongMemoryReport} from './cowriteTypes';
import './LongMemory.css';

export function MemoryCoverage({report}:{report:LongMemoryReport}) {
 return <div className="long-memory-coverage"><p>{report.policy}</p>{report.chapters.length>0&&<p>前文材料：{report.originalCharacters.toLocaleString()} → {report.sentCharacters.toLocaleString()} 字符（含资料格式，不是token数）。</p>}
 {!report.chapters.length&&<p>目前没有需要承接的前文章节。第一章可以直接写，不必先准备大纲。</p>}
 {report.chapters.map(c=><article key={c.artifactId}><b>{chapterLabel(c.number)} · {c.title||'未起章名'}</b><p>{c.mode==='summary'?'总结＋原文片段':'全文'} · {c.reason}</p></article>)}
 <small>{report.limitation}</small></div>;
}

export default function LongMemory({projectId,input,onClose}:{projectId:string;input:string;onClose:()=>void}) {
 const [data,setData]=useState<LongMemoryReport|null>(null),[error,setError]=useState(''),[loading,setLoading]=useState(true);
 const [summary,setSummary]=useState<{id:string;number:number}|null>(null);
 const sequence=useRef(0);
 async function load(){const token=++sequence.current;setLoading(true);setError('');try{
   const next=await invoke<LongMemoryReport>('preview_cowrite_long_memory',{projectId,input});
   if(token===sequence.current)setData(next);
  }catch(e){if(token===sequence.current)setError(String(e));}finally{if(token===sequence.current)setLoading(false);}}
 useEffect(()=>{const counter=sequence;const token=++counter.current;
  void invoke<LongMemoryReport>('preview_cowrite_long_memory',{projectId,input}).then(next=>{if(token===counter.current)setData(next);}).catch(e=>{if(token===counter.current)setError(String(e));}).finally(()=>{if(token===counter.current)setLoading(false);});
  return()=>{counter.current++;};},[projectId,input]);
 if(summary)return <ChapterSummary projectId={projectId} artifactId={summary.id} versionLabel={`${chapterLabel(summary.number)} · 当前采用稿（不是眼前候选稿）`} returnLabel="返回前文记忆" onClose={()=>{setSummary(null);void load();}}/>;
 return <Modal title="前文记忆" onClose={onClose}><div className="long-memory"><p>看看接着写时，AI能读到哪些前文。只整理读取方式，不修改正文、设定或采用状态。</p>
 {error&&<p className="cowrite-error" role="alert">{error}</p>}{loading&&<p role="status">正在核对前文版本……</p>}
 {data&&<><MemoryCoverage report={data}/><p>{data.previewNotice}</p>
 {data.chapters.length>0&&<details><summary>查看或补充各章总结</summary><p>采用稿换了，旧版总结不会顶替新版。这里只在你点击生成时才调用模型，不自动批量处理。</p>{data.chapters.map(c=><article key={c.artifactId}><span>{chapterLabel(c.number)} · {c.title}</span><button disabled={loading} onClick={()=>setSummary({id:c.artifactId,number:c.number})}>查看采用稿总结</button></article>)}</details>}</>}
 <footer><button disabled={loading} onClick={()=>void load()}>重新核对，不调用模型</button><button onClick={onClose}>回到正文</button></footer></div></Modal>;
}
