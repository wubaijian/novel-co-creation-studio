import {invoke} from '@tauri-apps/api/core';
import {useEffect,useState} from 'react';

type Preview={summary:null|{legacy:boolean;staleText:boolean;staleBasis:boolean;result:{overview:string;events:{text:string}[];change:{text:string}}}};
/** Read saved summaries only: opening the panel never spends model quota. */
export default function ChapterOverview({projectId,artifactId,content,revision,onOpen}:{projectId:string;artifactId?:string;content?:string;revision:number;onOpen:()=>void}){
 const [data,setData]=useState<Preview|null>(null),[error,setError]=useState('');
 useEffect(()=>{let active=true;if(artifactId)void invoke<Preview>('load_chapter_summary',{projectId,artifactId}).then(value=>{if(active){setData(value);setError('');}}).catch(e=>{if(active)setError(String(e));});return()=>{active=false;};},[projectId,artifactId,content,revision]);
 const summary=data?.summary;
 return <div className="desk-panel"><h2>本章概览</h2><p className="desk-muted">总结眼前这版正文，不是预先规定的剧情，也不是正式设定。</p>
 {!artifactId?<p>还没有正文。可以先聊一个方向，或让 AI 试写，不必先补全大纲。</p>:<>
 {error?<p role="alert">暂时无法载入总结：{error}</p>:!data?<p role="status">正在读取已保存的总结……</p>:summary?<>
 {(summary.legacy||summary.staleText||summary.staleBasis)&&<p className="desk-warning">这是旧版总结：正文或对照资料已经变化，请重新核对。</p>}
 <article><small>一句话看懂 · AI 概括</small><p>{summary.result.overview}</p></article>
 <article><h3>主要事件</h3><ol>{summary.result.events.map((event,i)=><li key={i}>{event.text}</li>)}</ol></article>
 <article><h3>到章末有什么变化</h3><p>{summary.result.change.text}</p></article>
 </>:<p>这版正文还没有总结。你可以生成一份，快速核对有没有跑偏。</p>}
 <button onClick={onOpen}>{summary?'查看依据 / 更新总结':'打开总结工具'}</button><p className="desk-muted">查看不调用模型；生成前会显示用量提示。</p>
 </>}
 </div>;
}
